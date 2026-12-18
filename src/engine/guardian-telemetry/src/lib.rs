#[cfg(target_os = "windows")]
pub mod discovery;
pub mod endurance;
pub mod nvme;
#[cfg(target_os = "windows")]
pub mod os_storage;
#[cfg(target_os = "macos")]
pub mod macos;

#[cfg(target_os = "windows")]
pub use discovery::discover_drives;
#[cfg(target_os = "macos")]
pub use macos::discover_drives;
pub use endurance::{estimate_remaining_endurance, EnduranceProjection};
pub use nvme::{nvme_data_units_to_bytes, parse_nvme_smart_log, NvmeSmartLog};
#[cfg(target_os = "windows")]
pub use os_storage::{query_ntfs_trim_status, query_system_storage_health, SystemStorageHealth, VolumeSpaceStatus};
