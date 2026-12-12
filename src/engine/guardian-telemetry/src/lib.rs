pub mod discovery;
pub mod endurance;
pub mod nvme;
pub mod os_storage;

pub use discovery::discover_drives;
pub use endurance::{estimate_remaining_endurance, EnduranceProjection};
pub use nvme::{nvme_data_units_to_bytes, parse_nvme_smart_log, NvmeSmartLog};
pub use os_storage::{query_ntfs_trim_status, query_system_storage_health, SystemStorageHealth, VolumeSpaceStatus};
