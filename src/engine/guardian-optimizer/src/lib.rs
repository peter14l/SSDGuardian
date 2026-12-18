#[cfg(target_os = "windows")]
pub mod engine;
#[cfg(target_os = "macos")]
pub mod macos_engine;
#[cfg(target_os = "windows")]
pub mod folder_guard;
pub mod safety;
#[cfg(target_os = "windows")]
pub mod throttle;
#[cfg(target_os = "macos")]
pub mod macos_stubs;

#[cfg(target_os = "windows")]
pub use engine::{execute_optimization, execute_optimization_with_profile, rollback_optimization};
#[cfg(target_os = "macos")]
pub use macos_engine::{execute_optimization, execute_optimization_with_profile, rollback_optimization};
#[cfg(target_os = "windows")]
pub use folder_guard::{enforce_folder_cap, FolderGuardWatcher};
pub use safety::validate_safe_user_path;
#[cfg(target_os = "windows")]
pub use throttle::{is_protected_system_process, ProcessThrottleRegistry, ThrottleResult};
#[cfg(target_os = "macos")]
pub use macos_stubs::{enforce_folder_cap, is_protected_system_process, FolderGuardWatcher, ProcessThrottleRegistry, ThrottleResult};
