# SSD Guardian

**Windows-first Intelligent SSD Longevity Platform**

SSD Guardian monitors storage write activity on Windows, attributes writes to processes and workload categories, reads supported NVMe/SMART health telemetry, and provides safe, explainable, reversible storage optimizations—100% offline.

## Architecture

- **Rust Engine (`src/engine/`)**: Compiles to `guardian_ffi.dll` (C ABI v1). Handles process I/O monitoring (`GetProcessIoCounters`), physical drive discovery & NVMe SMART queries (`DeviceIoControl`), SQLite WAL persistence (`rusqlite`), workload classification, and safe optimization execution/rollback.
- **Desktop UI (`src/desktop/`)**: .NET 10 + WinUI 3 (Windows App SDK 1.8) MVVM application using `Microsoft.Extensions.DependencyInjection` and P/Invoke bindings to `guardian_ffi.dll`.

## Building & Testing (Offline-Capable)

```powershell
# Build Debug (uses local Cargo & NuGet caches by default)
pwsh -NoProfile -File scripts\build.ps1 -Configuration Debug

# Run Rust + .NET test suites
pwsh -NoProfile -File scripts\test.ps1 -Configuration Debug

# Build Release portable ZIP package
pwsh -NoProfile -File scripts\package.ps1 -Version 0.1.0
```

## Installation & Uninstallation

- **Portable Release**: Extract `dist\SSDGuardian-v0.1.0-win-x64.zip` to any folder and run `SSDGuardian.App.exe`.
- **Uninstall**: Close `SSDGuardian.App.exe` and delete the extracted folder. Local database and settings are stored in `%LOCALAPPDATA%\SSDGuardian\` and can be deleted if desired.

## Documentation

- [Environment Discovery](docs/ENVIRONMENT.md)
- [Architecture](docs/ARCHITECTURE.md)
- [Product Specification](docs/PRODUCT_SPECIFICATION.md)
- [Security Policy](docs/SECURITY.md)
- [Privacy Policy](docs/PRIVACY.md)
- [Known Limitations](docs/KNOWN_LIMITATIONS.md)
- [Test Report](docs/TEST_REPORT.md)
- [Performance Report](docs/PERFORMANCE_REPORT.md)
- [Final Audit](docs/FINAL_AUDIT.md)

## macOS (preview port)

This repo now includes a **minimal macOS SwiftUI app** (`src/macos/SSDGuardianMac`) backed by the Rust engine.

- **What works (real, measured):** per-process disk I/O (read/write bytes & rates) via macOS `proc_pid_rusage`, process list, live sampling, local SQLite history, and safe user-scope cleanup dry-run/apply for a small set of macOS cache/log locations.
- **What is not fabricated:** SSD SMART/NVMe health counters. On macOS this build reports SMART telemetry as *Unavailable* when not directly supported (no fake percentages/temperatures).
- **UI:** SwiftUI “liquid glass” style (translucent materials) for a lightweight native feel.

### Build locally (macOS)
```bash
./scripts/build-macos.sh
open dist/SSDGuardian.app
```

### CI / Releases
GitHub Actions workflow `.github/workflows/release.yml` builds:
- Windows portable ZIP (WinUI 3 app)
- macOS universal (Intel + Apple Silicon) `.dmg`

Trigger by pushing a tag like `v0.2.0` or running the workflow manually.
