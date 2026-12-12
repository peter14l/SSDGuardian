# Performance Report

Measured on `Microsoft Windows NT 10.0.26320.0` (x64) using the Release build (`dist\SSDGuardian-v0.1.0-win-x64\SSDGuardian.App.exe`).

## Resource Measurements

| Metric | Measured Value | Target | Notes |
|---|---|---|---|
| Dashboard Private Memory (`PrivateMemorySize64`) | **89.95 MB** | 50–100 MB | Within target (self-contained WinUI 3 + Windows App SDK 1.8 + Rust DLL) |
| Dashboard Working Set (`WorkingSet64`) | **178.93 MB** | — | Includes shared OS/WinUI/DirectX runtime pages |
| Startup + Initial 5s Monitoring CPU Time | **2.141 s** | < 2s startup | Includes initial physical drive discovery + 2s monitoring ticks |
| `guardian_ffi.dll` Release Binary Size | **2.86 MB** | — | `opt-level = 3`, thin LTO, stripped symbols |
| Portable Release Archive (`SSDGuardian-v0.1.0-win-x64.zip`) | **54.97 MB** | — | Self-contained x64 distribution |
| SQLite Persistence Cadence | Every 10s (5 ticks) | < 100 MB cap | Batched transactions in WAL mode; bounded 30-day / 64 MB retention |

## Memory & Write Bounds

- In-memory raw event ring buffer capped at `4096` events (`BoundedRingBuffer<IoEvent>`).
- Tracked processes map capped at `512` entries with lowest-write eviction.
- Time-series ring buffer capped at `720` buckets.
- SQLite `enforce_retention` prunes expired records and checkpoints WAL automatically.
