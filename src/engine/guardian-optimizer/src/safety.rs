use guardian_core::error::{GuardianError, Result};
use std::path::{Component, Path, PathBuf};

/// Validates that a target path is safe for user-scoped optimization operations.
/// Rejects empty paths, path traversal (`..`), and protected Windows system directories.
pub fn validate_safe_user_path(path: &Path) -> Result<PathBuf> {
    if path.as_os_str().is_empty() {
        return Err(GuardianError::InvalidInput("Path cannot be empty".into()));
    }
    for comp in path.components() {
        if matches!(comp, Component::ParentDir) {
            return Err(GuardianError::InvalidInput(
                "Path traversal ('..') is not permitted".into(),
            ));
        }
    }

    let lower = path.to_string_lossy().to_ascii_lowercase();
    let forbidden_prefixes = [
        "c:\\windows",
        "c:\\program files",
        "c:\\program files (x86)",
        "c:\\programdata\\microsoft",
        "c:\\$recycle.bin",
        "c:\\system volume information",
    ];
    for prefix in forbidden_prefixes {
        if lower.starts_with(prefix) {
            return Err(GuardianError::PermissionDenied(format!(
                "Refusing to modify protected system path: {}",
                path.display()
            )));
        }
    }

    Ok(path.to_path_buf())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn rejects_system_paths_and_traversal() {
        assert!(validate_safe_user_path(Path::new("C:\\Windows\\System32")).is_err());
        assert!(validate_safe_user_path(Path::new("C:\\Users\\Test\\..\\Windows")).is_err());
        assert!(validate_safe_user_path(Path::new("C:\\Users\\Test\\AppData\\Local\\Temp")).is_ok());
    }
}
