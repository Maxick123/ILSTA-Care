//! Offline-first, unprivileged application runtime.

pub mod adaptive;
pub mod cache;
pub mod config;
pub mod connectivity;
pub mod download;
pub mod error;
pub mod event_bus;
pub mod feedback;
pub mod health;
pub mod module_manager;
pub mod resource;
pub mod runtime;
pub mod scheduler;
pub mod security;
pub mod state;
pub mod storage;

pub use adaptive::{BudgetTargets, Capabilities, Profile};
pub use config::{ConfigurationManager, RuntimeConfig};
pub use error::{CoreError, ErrorHandler};
pub use event_bus::{CoreEvent, EventBus, EventEnvelope};
pub use module_manager::{
    CoreModule, HealthFuture, ModuleContext, ModuleFuture, ModuleHealth, ModuleManager,
    ModuleManifest, ModuleState, ResourceClass, StartupMode,
};
pub use resource::{ResourceManager, ResourceSnapshot};
pub use runtime::CoreRuntime;
pub use scheduler::{TaskContext, TaskHandle, TaskPriority, TaskScheduler, TaskSpec};
pub use security::{Action, Permission, PolicyEngine, PolicyError};
pub use state::{RuntimePhase, StateManager, StateSnapshot};
