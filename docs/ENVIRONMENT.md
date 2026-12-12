# Environment Discovery

Discovered during Phase 0 on `Microsoft Windows NT 10.0.26320.0`.

## Toolchains

| Component | Version / Path | Status |
|---|---|---|
| Rust (`rustc`) | `1.96.0 (ac68faa20 2026-05-25)` (`x86_64-pc-windows-msvc`) | Installed |
| Cargo | `1.96.0 (30a34c682 2026-05-25)` | Installed |
| .NET SDK | `10.0.301` (`C:\Program Files\dotnet\sdk`), `9.0.315` | Installed |
| Visual Studio Build Tools | `2022` (`C:\Program Files (x86)\Microsoft Visual Studio\Installer\vswhere.exe` -> `C:\Program Files (x86)\Microsoft Visual Studio\2022\BuildTools`) | Installed |
| Windows SDK | `10.0.26100.0` (`C:\Program Files (x86)\Windows Kits\10\Include`) | Installed |
| Git | Available on PATH (`D:\SSDGuardian` is not yet a git repository) | Available |

## Disk Space

- `C:\`: `25.22 GB` free
- `D:\` (`D:\SSDGuardian`): `7.39 GB` free

## Cached Package Stores (Offline-Prioritized)

### Cargo Cache (`C:\Users\LOQ\.cargo\registry\cache`)
Key cached crates available without network download:
- `rusqlite` `0.39.0` / `0.38.0` / `0.31.0` (`libsqlite3-sys` `0.37.0`)
- `windows` `0.62.2` / `0.54.0`, `windows-sys` `0.61.2` / `0.60.2` / `0.59.0`
- `serde` `1.0.229`, `serde_json` `1.0.154`
- `thiserror` `2.0.21`, `anyhow` `1.0.104`
- `tracing` `0.1.44`, `tracing-subscriber` `0.3.23`
- `chrono` `0.4.45`, `crossbeam-channel` `0.5.17`, `parking_lot` `0.13.0`, `winreg` `0.55.0`, `uuid` `1.28.0`

### NuGet Cache (`C:\Users\LOQ\.nuget\packages`)
Key cached packages available without network download:
- `Microsoft.WindowsAppSDK` `1.8.260317003` (also `1.7.250909003`, `2.3.1`, `2.4.0`)
- `Microsoft.Windows.SDK.BuildTools` `10.0.26100.7705` (also `10.0.26100.4654`)
- `Microsoft.Windows.SDK.BuildTools.MSIX` `1.7.251221100`
- `Microsoft.Windows.SDK.NET.Ref` `10.0.26100.57`
- `CommunityToolkit.Mvvm` `8.4.2`
- `CommunityToolkit.WinUI` `7.1.2`
- `Microsoft.Extensions.DependencyInjection` `9.0.2`
- `Microsoft.Extensions.Logging` `9.0.0`
- `Microsoft.Extensions.Configuration.Json` `9.0.0`
- `Microsoft.NET.Test.Sdk` `17.12.0`
- `xunit` `2.9.2`, `xunit.runner.visualstudio` `2.8.2`

## Design Reference Extraction

- Source archive: `designs/stitch_ssd_guardian_desktop_app.zip` (44,458 bytes, preserved unmodified)
- Extracted to: `designs/extracted/stitch_ssd_guardian_desktop_app/`
- Contains `ssd_guardian_design_system.md` and 7 screen HTML files (`overview_dashboard`, `write_monitor`, `applications`, `optimization_center`, `ssd_health`, `insights`, `settings`).

## Notes & Constraints

- `D:\` has `7.39 GB` free; keep build artifacts clean and avoid bloated intermediate caches.
- Package restoration will use `--offline` / local NuGet cache and `cargo --offline` wherever possible.
