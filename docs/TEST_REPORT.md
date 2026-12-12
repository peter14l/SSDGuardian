# Test Report

Executed on `Microsoft Windows NT 10.0.26320.0` against Release configuration (`scripts/test.ps1 -Configuration Release`).

## Rust Test Suite (`cargo test --release --offline`)

| Crate | Passed | Failed | Scope |
|---|---|---|---|
| `guardian-core` | 3 | 0 | Ring buffer capacity & drop tracking, config validation, polling bounds |
| `guardian-monitor` | 1 | 0 | Batch I/O aggregation, process totals, time-series buckets |
| `guardian-telemetry` | 3 | 0 | NVMe 512,000-byte data unit conversion, SMART log parsing, short-buffer guard |
| `guardian-storage` | 2 | 0 | Schema migrations (v1), batch WAL persistence, retention, optimization history |
| `guardian-intelligence` | 2 | 0 | Workload classification, pattern detection, evidence-backed recommendations |
| `guardian-optimizer` | 3 | 0 | Path traversal & system-path rejection, confirmation guard, dry-run temp cleanup |
| `guardian-ffi` | 1 | 0 | C ABI v1 lifecycle, null-pointer guards, JSON serialization & string free |
| **Total** | **15** | **0** | **100% pass** |

## .NET Test Suite (`dotnet test -c Release`)

| Test | Result | Duration | Scope |
|---|---|---|---|
| `ByteFormatter_FormatsBytesAndRates` | Passed | < 1 ms | Byte & rate formatting |
| `SettingsService_SanitizesOutOfBoundsAndCorruptFiles` | Passed | 327 ms | Settings clamping & corrupt JSON recovery |
| `NativeEngine_PInvokeIntegration_LifecycleWorks` | Passed | 473 ms | Real P/Invoke to `guardian_ffi.dll`, start/stop, drive query, dry-run |
| `ViewModels_HandleUnsupportedUsbDriveAndFilteringGracefully` | Passed | 37 ms | USB bridge `Unavailable` state, search & category filtering, breakdown |
| **Total** | **4** | **0** | **100% pass** |
