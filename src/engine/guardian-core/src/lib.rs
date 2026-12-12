pub mod buffer;
pub mod config;
pub mod error;
pub mod logging;
pub mod types;

pub const ABI_VERSION: u32 = 1;

pub fn crate_version() -> &'static str {
    env!("CARGO_PKG_VERSION")
}
