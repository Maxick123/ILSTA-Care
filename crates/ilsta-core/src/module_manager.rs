use std::collections::{HashMap, HashSet};
use std::future::Future;
use std::pin::Pin;
use std::sync::{Arc, Mutex};
use std::time::Duration;

use tokio::sync::Mutex as AsyncMutex;
use tokio::time::timeout;

use crate::error::{CoreError, ErrorHandler};
use crate::event_bus::{CoreEvent, EventBus};
use crate::scheduler::TaskScheduler;

pub type ModuleFuture<'a> = Pin<Box<dyn Future<Output = Result<(), CoreError>> + Send + 'a>>;
pub type HealthFuture<'a> = Pin<Box<dyn Future<Output = ModuleHealth> + Send + 'a>>;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum StartupMode {
    Eager,
    Lazy,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ResourceClass {
    Light,
    Heavy,
}

#[derive(Debug, Clone)]
pub struct ModuleManifest {
    pub module_id: String,
    pub api_version: u16,
    pub dependencies: Vec<String>,
    pub startup_mode: StartupMode,
    pub required: bool,
    pub resource_class: ResourceClass,
    pub capabilities: Vec<String>,
    /// Non-empty permissions are rejected until Security Foundation is implemented.
    pub permissions: Vec<String>,
    pub health_check: bool,
}

impl ModuleManifest {
    pub fn basic(id: impl Into<String>) -> Self {
        Self {
            module_id: id.into(),
            api_version: 1,
            dependencies: Vec::new(),
            startup_mode: StartupMode::Eager,
            required: true,
            resource_class: ResourceClass::Light,
            capabilities: Vec::new(),
            permissions: Vec::new(),
            health_check: true,
        }
    }

    fn validate(&self) -> Result<(), CoreError> {
        let valid_id = !self.module_id.is_empty()
            && self.module_id.len() <= 64
            && self.module_id.bytes().all(|c| {
                c.is_ascii_lowercase() || c.is_ascii_digit() || matches!(c, b'.' | b'_' | b'-')
            });
        if !valid_id || self.api_version != 1 || !self.permissions.is_empty() {
            return Err(CoreError::InvalidModule(self.module_id.clone()));
        }
        Ok(())
    }
}

#[derive(Clone)]
pub struct ModuleContext {
    pub scheduler: Arc<TaskScheduler>,
    pub events: Arc<EventBus>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ModuleHealth {
    Healthy,
    Degraded,
    Unhealthy,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ModuleState {
    Registered,
    Running,
    Unavailable,
    Failed,
    Stopped,
}

pub trait CoreModule: Send + Sync {
    fn manifest(&self) -> ModuleManifest;
    fn start(&self, context: ModuleContext) -> ModuleFuture<'_>;
    fn stop(&self) -> ModuleFuture<'_>;
    /// Health probes are async so a slow module cannot block a Tokio worker.
    fn health(&self) -> HealthFuture<'_>;
}

struct ModuleEntry {
    manifest: ModuleManifest,
    module: Arc<dyn CoreModule>,
}

pub struct ModuleManager {
    entries: HashMap<String, ModuleEntry>,
    order: Vec<String>,
    states: Mutex<HashMap<String, ModuleState>>,
    operation: AsyncMutex<()>,
}

impl Default for ModuleManager {
    fn default() -> Self {
        Self {
            entries: HashMap::new(),
            order: Vec::new(),
            states: Mutex::new(HashMap::new()),
            operation: AsyncMutex::new(()),
        }
    }
}

impl ModuleManager {
    pub fn register(&mut self, module: Arc<dyn CoreModule>) -> Result<(), CoreError> {
        let manifest = module.manifest();
        manifest.validate()?;
        if self.entries.len() >= 128 {
            return Err(CoreError::ResourceLimit);
        }
        if self.entries.contains_key(&manifest.module_id) {
            return Err(CoreError::DuplicateModule(manifest.module_id));
        }
        let id = manifest.module_id.clone();
        self.entries
            .insert(id.clone(), ModuleEntry { manifest, module });
        self.order.clear();
        self.states
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .insert(id, ModuleState::Registered);
        Ok(())
    }

    pub fn validate(&mut self) -> Result<(), CoreError> {
        let mut marks = HashMap::new();
        let mut path = Vec::new();
        let mut order = Vec::new();
        let mut ids: Vec<_> = self.entries.keys().cloned().collect();
        ids.sort();
        for id in ids {
            self.visit(&id, &mut marks, &mut path, &mut order)?;
        }
        self.order = order;
        Ok(())
    }

    fn visit(
        &self,
        id: &str,
        marks: &mut HashMap<String, u8>,
        path: &mut Vec<String>,
        order: &mut Vec<String>,
    ) -> Result<(), CoreError> {
        if marks.get(id) == Some(&2) {
            return Ok(());
        }
        if marks.get(id) == Some(&1) {
            let position = path.iter().position(|item| item == id).unwrap_or(0);
            let mut cycle = path[position..].to_vec();
            cycle.push(id.to_owned());
            return Err(CoreError::DependencyCycle(cycle));
        }
        marks.insert(id.to_owned(), 1);
        path.push(id.to_owned());
        let entry = &self.entries[id];
        for dependency in &entry.manifest.dependencies {
            if !self.entries.contains_key(dependency) {
                return Err(CoreError::MissingDependency {
                    module: id.to_owned(),
                    dependency: dependency.clone(),
                });
            }
            self.visit(dependency, marks, path, order)?;
        }
        path.pop();
        marks.insert(id.to_owned(), 2);
        order.push(id.to_owned());
        Ok(())
    }

    pub fn len(&self) -> usize {
        self.entries.len()
    }

    pub fn is_empty(&self) -> bool {
        self.entries.is_empty()
    }

    pub fn states(&self) -> HashMap<String, ModuleState> {
        self.states
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .clone()
    }

    pub fn running_for_health(&self) -> Vec<(String, Arc<dyn CoreModule>)> {
        let states = self.states();
        self.entries
            .iter()
            .filter(|(id, entry)| {
                states.get(*id) == Some(&ModuleState::Running) && entry.manifest.health_check
            })
            .map(|(id, entry)| (id.clone(), Arc::clone(&entry.module)))
            .collect()
    }

    pub async fn start_eager(
        &self,
        context: ModuleContext,
        start_timeout: Duration,
        stop_timeout: Duration,
        errors: &ErrorHandler,
    ) -> Result<(), CoreError> {
        let _operation = self.operation.lock().await;
        if self.order.len() != self.entries.len() {
            return Err(CoreError::InvalidConfig("module graph must be validated"));
        }
        let mut selected = HashSet::new();
        for entry in self.entries.values() {
            if entry.manifest.startup_mode == StartupMode::Eager {
                self.select_dependencies(&entry.manifest.module_id, &mut selected);
            }
        }
        self.start_selected(&selected, context, start_timeout, stop_timeout, errors)
            .await
    }

    pub async fn start_module(
        &self,
        id: &str,
        context: ModuleContext,
        start_timeout: Duration,
        stop_timeout: Duration,
        errors: &ErrorHandler,
    ) -> Result<(), CoreError> {
        let _operation = self.operation.lock().await;
        if self.order.len() != self.entries.len() {
            return Err(CoreError::InvalidConfig("module graph must be validated"));
        }
        if !self.entries.contains_key(id) {
            return Err(CoreError::InvalidModule(id.to_owned()));
        }
        let mut selected = HashSet::new();
        self.select_dependencies(id, &mut selected);
        self.start_selected(&selected, context, start_timeout, stop_timeout, errors)
            .await
    }

    fn select_dependencies(&self, id: &str, selected: &mut HashSet<String>) {
        if selected.insert(id.to_owned()) {
            for dependency in &self.entries[id].manifest.dependencies {
                self.select_dependencies(dependency, selected);
            }
        }
    }

    async fn start_selected(
        &self,
        selected: &HashSet<String>,
        context: ModuleContext,
        start_timeout: Duration,
        stop_timeout: Duration,
        errors: &ErrorHandler,
    ) -> Result<(), CoreError> {
        for id in &self.order {
            if !selected.contains(id) || self.states().get(id) == Some(&ModuleState::Running) {
                continue;
            }
            let entry = &self.entries[id];
            let dependency_failed = entry
                .manifest
                .dependencies
                .iter()
                .any(|dependency| self.states().get(dependency) != Some(&ModuleState::Running));
            let result = if dependency_failed {
                Err(CoreError::ModuleFailed {
                    module: id.clone(),
                    reason: "dependency unavailable".to_owned(),
                })
            } else {
                let module = Arc::clone(&entry.module);
                let module_context = context.clone();
                let mut task = tokio::spawn(async move { module.start(module_context).await });
                match timeout(start_timeout, &mut task).await {
                    Ok(Ok(result)) => result,
                    Ok(Err(_)) => Err(CoreError::ModulePanic(id.clone())),
                    Err(_) => {
                        task.abort();
                        Err(CoreError::ModuleFailed {
                            module: id.clone(),
                            reason: "startup timeout".to_owned(),
                        })
                    }
                }
            };
            match result {
                Ok(()) => {
                    self.set_state(id, ModuleState::Running);
                    context
                        .events
                        .publish("modules", CoreEvent::ModuleStarted { module: id.clone() });
                }
                Err(error) => {
                    errors.record(&error);
                    if entry.manifest.required {
                        self.set_state(id, ModuleState::Failed);
                        let _ = self.stop_internal(stop_timeout, errors).await;
                        return Err(error);
                    }
                    self.set_state(id, ModuleState::Unavailable);
                    context.events.publish(
                        "modules",
                        CoreEvent::ModuleUnavailable { module: id.clone() },
                    );
                }
            }
        }
        Ok(())
    }

    pub async fn stop_all(
        &self,
        stop_timeout: Duration,
        errors: &ErrorHandler,
    ) -> Result<(), CoreError> {
        let _operation = self.operation.lock().await;
        self.stop_internal(stop_timeout, errors).await
    }

    async fn stop_internal(
        &self,
        stop_timeout: Duration,
        errors: &ErrorHandler,
    ) -> Result<(), CoreError> {
        let mut first_error = None;
        for id in self.order.iter().rev() {
            if self.states().get(id) != Some(&ModuleState::Running) {
                continue;
            }
            let module = Arc::clone(&self.entries[id].module);
            let mut task = tokio::spawn(async move { module.stop().await });
            let result = match timeout(stop_timeout, &mut task).await {
                Ok(Ok(result)) => result,
                Ok(Err(_)) => Err(CoreError::ModulePanic(id.clone())),
                Err(_) => {
                    task.abort();
                    Err(CoreError::ModuleFailed {
                        module: id.clone(),
                        reason: "shutdown timeout".to_owned(),
                    })
                }
            };
            match result {
                Ok(()) => self.set_state(id, ModuleState::Stopped),
                Err(error) => {
                    self.set_state(id, ModuleState::Failed);
                    errors.record(&error);
                    first_error.get_or_insert(error);
                }
            }
        }
        first_error.map_or(Ok(()), Err)
    }

    fn set_state(&self, id: &str, state: ModuleState) {
        self.states
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .insert(id.to_owned(), state);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::config::RuntimeConfig;
    use crate::runtime::CoreRuntime;
    use ilsta_contracts::CoreState;

    struct TestModule {
        manifest: ModuleManifest,
        actions: Arc<Mutex<Vec<String>>>,
        fail_start: bool,
        panic_start: bool,
        panic_health: bool,
        slow_health: bool,
    }

    impl CoreModule for TestModule {
        fn manifest(&self) -> ModuleManifest {
            self.manifest.clone()
        }

        fn start(&self, _context: ModuleContext) -> ModuleFuture<'_> {
            Box::pin(async move {
                self.actions
                    .lock()
                    .unwrap()
                    .push(format!("start:{}", self.manifest.module_id));
                assert!(!self.panic_start, "module panic under test");
                if self.fail_start {
                    return Err(CoreError::ModuleFailed {
                        module: self.manifest.module_id.clone(),
                        reason: "test failure".to_owned(),
                    });
                }
                Ok(())
            })
        }

        fn stop(&self) -> ModuleFuture<'_> {
            Box::pin(async move {
                self.actions
                    .lock()
                    .unwrap()
                    .push(format!("stop:{}", self.manifest.module_id));
                Ok(())
            })
        }

        fn health(&self) -> HealthFuture<'_> {
            Box::pin(async move {
                if self.slow_health {
                    std::future::pending::<()>().await;
                }
                assert!(!self.panic_health, "health panic under test");
                ModuleHealth::Healthy
            })
        }
    }

    fn module(id: &str, actions: &Arc<Mutex<Vec<String>>>) -> TestModule {
        TestModule {
            manifest: ModuleManifest::basic(id),
            actions: Arc::clone(actions),
            fail_start: false,
            panic_start: false,
            panic_health: false,
            slow_health: false,
        }
    }

    #[test]
    fn rejects_missing_and_cyclic_dependencies() {
        let actions = Arc::new(Mutex::new(Vec::new()));
        let mut missing = ModuleManager::default();
        let mut first = module("first", &actions);
        first.manifest.dependencies.push("absent".to_owned());
        missing.register(Arc::new(first)).unwrap();
        assert!(matches!(
            missing.validate(),
            Err(CoreError::MissingDependency { .. })
        ));

        let mut cyclic = ModuleManager::default();
        let mut a = module("a", &actions);
        a.manifest.dependencies.push("b".to_owned());
        let mut b = module("b", &actions);
        b.manifest.dependencies.push("a".to_owned());
        cyclic.register(Arc::new(a)).unwrap();
        cyclic.register(Arc::new(b)).unwrap();
        assert!(matches!(
            cyclic.validate(),
            Err(CoreError::DependencyCycle(_))
        ));
    }

    #[tokio::test]
    async fn starts_dependencies_before_dependents_and_stops_in_reverse_order() {
        let actions = Arc::new(Mutex::new(Vec::new()));
        let mut base = module("base", &actions);
        base.manifest.startup_mode = StartupMode::Lazy;
        let mut dependent = module("dependent", &actions);
        dependent.manifest.dependencies.push("base".to_owned());
        let mut later = module("later", &actions);
        later.manifest.startup_mode = StartupMode::Lazy;
        let runtime = CoreRuntime::start(
            RuntimeConfig::default(),
            vec![Arc::new(dependent), Arc::new(later), Arc::new(base)],
        )
        .await
        .unwrap();
        assert_eq!(runtime.status().modules_running, 2);
        runtime.start_module("later").await.unwrap();
        assert_eq!(runtime.status().modules_running, 3);
        runtime.shutdown().await.unwrap();
        assert_eq!(runtime.status().state, CoreState::Stopped);
        assert_eq!(
            *actions.lock().unwrap(),
            vec![
                "start:base",
                "start:dependent",
                "start:later",
                "stop:later",
                "stop:dependent",
                "stop:base"
            ]
        );
    }

    #[tokio::test]
    async fn optional_failure_is_isolated_and_required_failure_rolls_back() {
        let actions = Arc::new(Mutex::new(Vec::new()));
        let mut optional = module("optional", &actions);
        optional.manifest.required = false;
        optional.fail_start = true;
        let runtime = CoreRuntime::start(
            RuntimeConfig::default(),
            vec![Arc::new(optional), Arc::new(module("required", &actions))],
        )
        .await
        .unwrap();
        assert_eq!(runtime.status().state, CoreState::Degraded);
        assert_eq!(runtime.status().modules_running, 1);
        runtime.shutdown().await.unwrap();

        let actions = Arc::new(Mutex::new(Vec::new()));
        let mut failure = module("z_failure", &actions);
        failure.panic_start = true;
        let result = CoreRuntime::start(
            RuntimeConfig::default(),
            vec![Arc::new(module("a_started", &actions)), Arc::new(failure)],
        )
        .await;
        assert!(matches!(result, Err(CoreError::ModulePanic(_))));
        assert_eq!(
            *actions.lock().unwrap(),
            vec!["start:a_started", "start:z_failure", "stop:a_started"]
        );
    }

    #[tokio::test]
    async fn health_panic_degrades_status_without_restart_loop() {
        let actions = Arc::new(Mutex::new(Vec::new()));
        let mut faulty = module("faulty", &actions);
        faulty.panic_health = true;
        let runtime = CoreRuntime::start(RuntimeConfig::default(), vec![Arc::new(faulty)])
            .await
            .unwrap();
        assert_eq!(runtime.status().state, CoreState::Degraded);
        assert_eq!(runtime.status().modules_running, 1);
        assert_eq!(runtime.errors().total(), 1);
        runtime.shutdown().await.unwrap();
        assert_eq!(
            *actions.lock().unwrap(),
            vec!["start:faulty", "stop:faulty"]
        );
    }

    #[tokio::test]
    async fn slow_health_check_times_out_without_stalling_startup_forever() {
        let actions = Arc::new(Mutex::new(Vec::new()));
        let mut slow = module("slow", &actions);
        slow.slow_health = true;
        let config = RuntimeConfig {
            health_check_timeout: Duration::from_millis(10),
            ..RuntimeConfig::default()
        };
        let runtime = CoreRuntime::start(config, vec![Arc::new(slow)])
            .await
            .unwrap();
        assert_eq!(runtime.status().state, CoreState::Degraded);
        assert_eq!(runtime.errors().total(), 1);
        runtime.shutdown().await.unwrap();
    }
}
