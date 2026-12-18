#[cfg(any(target_os = "windows", target_os = "macos"))]
pub mod aggregator;
#[cfg(target_os = "windows")]
pub mod etw;
#[cfg(target_os = "windows")]
pub mod windows_io;
#[cfg(target_os = "macos")]
pub mod macos_io;

#[cfg(any(target_os = "windows", target_os = "macos"))]
pub use aggregator::IoAggregator;
#[cfg(target_os = "windows")]
pub use etw::is_process_elevated;
#[cfg(target_os = "windows")]
pub use windows_io::ProcessIoSampler;
#[cfg(target_os = "macos")]
pub use macos_io::{is_process_elevated, ProcessIoSampler};
