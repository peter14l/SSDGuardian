# Known Limitations

1. **USB Bridges & Non-NVMe Controllers**: External USB-to-NVMe/SATA bridges often block SMART passthrough. SSD Guardian detects `BusType::Usb` and honestly reports `Unavailable` with `"Drive SMART telemetry not supported over USB bridge"`.
2. **Standard User Raw SMART Access**: Windows restricts `GENERIC_READ` on `\\.\PhysicalDriveN` for non-elevated processes on some configurations. Standard users still get full process write monitoring and drive capacity/model discovery, while raw SMART fields show `Unavailable` unless run elevated.
3. **Kernel ETW Session Privileges**: Kernel disk ETW tracing requires Administrator or `Performance Log Users` privileges. Non-elevated sessions use `GetProcessIoCounters` (`DirectlyMeasured` per-process transfer bytes) without requiring elevation.
4. **NAND Writes**: Consumer NVMe SMART logs report `DataUnitsWritten` (host writes), not raw internal NAND flash writes. SSD Guardian never fabricates NAND writes using an arbitrary write-amplification multiplier.
