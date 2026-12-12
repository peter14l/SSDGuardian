pub mod engine;
pub mod folder_guard;
pub mod safety;
pub mod throttle;

pub use engine::{
    execute_optimization, execute_optimization_with_profile, rollback_optimization,
};
pub use folder_guard::{enforce_folder_cap, FolderGuardWatcher};
pub use safety::validate_safe_user_path;
pub use throttle::{is_protected_system_process, ProcessThrottleRegistry, ThrottleResult};
