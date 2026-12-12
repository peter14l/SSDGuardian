# Changelog

## [0.1.0] - 2026-12-08

### Added
- **Rust Core & Monitoring Engine (`src/engine/`)**:
  - `guardian-core`: Configuration validation, bounded `BoundedRingBuffer<T>`, structured logging, and explicit error types.
  - `guardian-monitor`: Windows `GetProcessIoCounters` delta sampler with PID-reuse protection and bounded `IoAggregator`.
  - `guardian-telemetry`: Physical drive discovery via `CreateFileW` / `DeviceIoControl`, `IOCTL_STORAGE_QUERY_PROPERTY`, `IOCTL_DISK_GET_LENGTH_INFO`, and NVMe SMART/Health log parsing with exact `512,000`-byte data unit conversion.
  - `guardian-storage`: SQLite WAL persistence, schema migrations (v1), batched transactions, corruption recovery, and retention/size-cap enforcement.
  - `guardian-intelligence`: Workload classification across 9 categories, pattern detection, and evidence-backed optimization recommendations.
  - `guardian-optimizer`: Dry-run and user-confirmed safe optimizations (`opt_temp_cleanup`, `opt_build_cache_env`, `opt_npm_pnpm_cache`, `opt_log_retention`, `opt_ram_temp_scoped`), path validation, and `HKCU\Environment` rollback tokens.
  - `guardian-ffi`: Stable C ABI (`guardian_ffi.dll`, ABI v1) with explicit memory ownership.
- **WinUI 3 Desktop Application (`src/desktop/`)**:
  - .NET 10 + Windows App SDK 1.8 MVVM desktop app implementing the dark-first `#0C0F14` / `#FFE547` Google Stitch design system across all 7 screens (`Overview`, `Write Monitor`, `Applications`, `Optimization`, `SSD Health`, `Insights`, `Settings`).
  - Asynchronous P/Invoke interop with `GuardianEngineSafeHandle` and `guardian_string_free`.
- **Testing, Scripts & Docs**:
  - Automated offline-capable build (`scripts/build.ps1`), test (`scripts/test.ps1`), and Release packaging (`scripts/package.ps1`) scripts.
  - 15 Rust unit tests + 4 .NET unit/P-Invoke integration tests.
