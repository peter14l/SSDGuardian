# SSD Guardian — Architecture

## High-Level Design

SSD Guardian is a hybrid Windows desktop application:
- **Rust Core & Engine (`src/engine/`)**: Compiles to a native Windows DLL (`guardian_ffi.dll`) exposing a C ABI. Owns ETW/process storage monitoring, NVMe/SMART device telemetry, SQLite persistence, write-pattern intelligence, and safe reversible optimizations.
- **C# / WinUI 3 Desktop UI (`src/desktop/`)**: .NET 10 + Windows App SDK 1.8 WinUI 3 MVVM application using `Microsoft.Extensions.DependencyInjection` and P/Invoke bindings to `guardian_ffi.dll`.

## Workspace Layout

```
SSDGuardian/
├── designs/
│   ├── stitch_ssd_guardian_desktop_app.zip   (preserved original)
│   └── extracted/
├── docs/                                     (architecture, specs, reports, progress)
├── src/
│   ├── engine/                               (Cargo workspace)
│   │   ├── guardian-core/                    (types, config, bounded ring buffers, errors, logging)
│   │   ├── guardian-monitor/                 (Windows ETW / process I/O / performance counter monitoring)
│   │   ├── guardian-telemetry/               (PhysicalDrive discovery, IOCTL_STORAGE_QUERY_PROPERTY, NVMe SMART)
│   │   ├── guardian-storage/                 (SQLite WAL, migrations, batched writes, bounded retention)
│   │   ├── guardian-intelligence/            (workload classification, pattern detection, confidence scoring)
│   │   ├── guardian-optimizer/               (dry-run, preconditions, rollback, audit trail, safe policies)
│   │   └── guardian-ffi/                     (cdylib C ABI exports, explicit FFI memory ownership)
│   └── desktop/                              (.NET 10 solution)
│       ├── SSDGuardian.Core/                 (domain models, interfaces, formatting, validation)
│       ├── SSDGuardian.Interop/              (P/Invoke declarations, SafeHandle, UTF-8/JSON marshaling)
│       ├── SSDGuardian.Infrastructure/       (DI registration, engine service, settings, demo/fallback)
│       └── SSDGuardian.App/                  (WinUI 3 app, AppShell, 7 screens, ViewModels, XAML styles)
├── tests/
│   ├── dotnet/                               (xUnit unit & interop tests)
│   └── performance/                          (benchmark & resource measurement scripts)
└── scripts/                                  (setup, build, test, package PowerShell scripts)
```

## Stitch Screen Mapping

| Stitch Folder | WinUI 3 Page | ViewModel | Primary Purpose |
|---|---|---|---|
| `overview_dashboard` | `OverviewPage` | `OverviewViewModel` | Primary drive summary, 24h host write chart, top write apps, optimization opportunities |
| `write_monitor` | `WriteMonitorPage` | `WriteMonitorViewModel` | Live write throughput, 24h period summary, per-process write attribution & confidence |
| `applications` | `ApplicationsPage` | `ApplicationsViewModel` | Application list, category filtering, detail drawer/panel (process breakdown, paths) |
| `optimization_center` | `OptimizationPage` | `OptimizationViewModel` | Reversible optimization cards, dry-run preview, confirmation dialog, rollback history |
| `ssd_health` | `SsdHealthPage` | `SsdHealthViewModel` | Drive selector, SMART/NVMe telemetry, unsupported USB bridge notice, endurance projection |
| `insights` | `InsightsPage` | `InsightsViewModel` | 4-week baseline vs. optimized comparison, workload breakdown, detected repeated patterns |
| `settings` | `SettingsPage` | `SettingsViewModel` | Monitoring cadence, retention/DB size cap, protection profile, privacy/offline status |

## Data Integrity & Attribution Contract

Every metric exposed across FFI and rendered in the UI carries an explicit `DataProvenance` tag:
1. `DirectlyMeasured` — Device SMART/NVMe counters or direct process I/O counters.
2. `Correlated` — Process attribution derived from ETW/process-handle correlation.
3. `Estimated` — Avoidable writes, endurance projections, potential optimization savings.
4. `Unavailable` — Unsupported hardware/bridge (e.g., USB-SATA bridge without SMART passthrough) or access-denied metrics.
