# Security Policy — SSD Guardian

## Privilege Model
- **Standard User Execution**: SSD Guardian runs all dashboard, process I/O monitoring (`GetProcessIoCounters`), SQLite analytics, and user-scoped optimizations (`%LOCALAPPDATA%\Temp`, `HKCU\Environment`) without Administrator privileges.
- **Elevation**: Raw NVMe SMART/Health `DeviceIoControl` queries on `\\.\PhysicalDriveN` may require Administrator privileges depending on the storage driver. When denied, SSD Guardian degrades gracefully and reports `Unavailable`.

## Filesystem & Execution Safety
- All optimization file operations validate paths via `guardian_optimizer::validate_safe_user_path`:
  - Rejects empty paths and `..` path traversal.
  - Rejects `C:\Windows`, `C:\Program Files`, `C:\Program Files (x86)`, `C:\ProgramData\Microsoft`, `$Recycle.Bin`, and `System Volume Information`.
- No arbitrary shell command execution from recommendations.
- Explicit user confirmation (`ContentDialog` in UI + `user_confirmed = true` in FFI) is enforced before applying any non-dry-run optimization.

## Native Interop Safety
- `guardian_ffi.dll` enforces ABI version checking (`guardian_abi_version() == 1`).
- Every FFI entry point validates pointers for null and invalid UTF-8.
- Managed code wraps the native handle in `GuardianEngineSafeHandle` and frees all Rust-allocated UTF-8 strings via `guardian_string_free` in `finally` blocks.
