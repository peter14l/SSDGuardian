use std::sync::Once;
use tracing_subscriber::EnvFilter;

static INIT_LOG: Once = Once::new();

/// Initializes structured logging once for the process.
/// Keeps output compact and avoids unbounded log file writes.
pub fn init_logging() {
    INIT_LOG.call_once(|| {
        let filter = EnvFilter::try_from_default_env()
            .unwrap_or_else(|_| EnvFilter::new("info"));
        let _ = tracing_subscriber::fmt()
            .with_env_filter(filter)
            .with_target(false)
            .compact()
            .try_init();
    });
}
