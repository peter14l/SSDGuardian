use guardian_core::error::{GuardianError, Result};
use std::path::{Component, Path, PathBuf};

/// Validates that a target path is safe for user-scoped optimization operations.
/// Rejects empty paths, path traversal (`..`), and protected system directories.
pub fn validate_safe_user_path(path: &Path) -> Result<PathBuf> {
    if path.as_os_str().is_empty() {
        return Err(GuardianError::InvalidInput("Path cannot be empty".into()));
    }
    for comp in path.components() {
        if matches!(comp, Component::ParentDir) {
            return Err(GuardianError::InvalidInput("Path traversal ('..') is not permitted".into()));
        }
    }

    let lower = path.to_string_lossy().to_ascii_lowercase();
    #[cfg(target_os = "windows")]
    {
        let forbidden = [
            "c:\\windows", "c:\\program files", "c:\\program files (x86)",
            "c:\\programdata\\microsoft", "c:\\$recycle.bin", "c:\\system volume information",
        ];
        for prefix in forbidden {
            if lower.starts_with(prefix) {
                return Err(GuardianError::PermissionDenied(format!("Refusing to modify protected system path: {}", path.display())));
            }
        }
    }
    #[cfg(target_os = "macos")]
    {
        let forbidden = ["/system", "/library", "/usr", "/bin", "/sbin", "/private/var/db", "/applications"];
        for prefix in forbidden {
            if lower == prefix || lower.starts_with(&format!("{}/", prefix)) {
                // allow /Library/Caches under home is handled by caller; block system locations
                if !lower.contains("/library/caches") && !lower.contains("/library/logs") && !lower.contains("/library/developer") {
                    return Err(GuardianError::PermissionDenied(format!("Refusing to modify protected system path: {}", path.display())));
                }
            }
        }
    }
    Ok(path.to_path_buf())
}
