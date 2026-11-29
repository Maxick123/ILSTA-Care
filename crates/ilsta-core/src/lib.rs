//! Offline-first, unprivileged application runtime.

pub mod config;
pub mod error;
pub mod event_bus;
pub mod health;
pub mod module_manager;
pub mod resource;
pub mod runtime;
pub mod scheduler;
pub mod state;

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
pub use state::{RuntimePhase, StateManager, StateSnapshot};
