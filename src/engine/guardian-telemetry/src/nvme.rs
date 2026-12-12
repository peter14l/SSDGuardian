/// NVMe Specification: 1 Data Unit = 1000 * 512 bytes = 512,000 bytes.
pub const NVME_DATA_UNIT_BYTES: u128 = 512_000;

/// Parsed fields from the 512-byte NVMe SMART / Health Information Log (Log Identifier 02h).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct NvmeSmartLog {
    pub critical_warning: u8,
    pub temperature_celsius: i16,
    pub available_spare_pct: u8,
    pub available_spare_threshold_pct: u8,
    pub percentage_used: u8,
    pub data_units_written: u128,
    pub host_bytes_written: u64,
    pub power_on_hours: u64,
    pub unsafe_shutdowns: u64,
    pub media_errors: u64,
}

/// Converts NVMe Data Units Written (512 KB * 1000 per unit) to bytes, saturating at `u64::MAX`.
pub fn nvme_data_units_to_bytes(units: u128) -> u64 {
    units
        .saturating_mul(NVME_DATA_UNIT_BYTES)
        .min(u64::MAX as u128) as u64
}

/// Parses a 512-byte NVMe SMART/Health Information Log buffer (little-endian).
pub fn parse_nvme_smart_log(buf: &[u8]) -> Option<NvmeSmartLog> {
    if buf.len() < 192 {
        return None;
    }

    let critical_warning = buf[0];
    let temp_kelvin = u16::from_le_bytes([buf[1], buf[2]]);
    let temperature_celsius = (temp_kelvin as i32 - 273).clamp(i16::MIN as i32, i16::MAX as i32) as i16;
    let available_spare_pct = buf[3];
    let available_spare_threshold_pct = buf[4];
    let percentage_used = buf[5];

    let data_units_written = read_u128_le(&buf[48..64]);
    let host_bytes_written = nvme_data_units_to_bytes(data_units_written);
    let power_on_hours = read_u128_le(&buf[128..144]).min(u64::MAX as u128) as u64;
    let unsafe_shutdowns = read_u128_le(&buf[144..160]).min(u64::MAX as u128) as u64;
    let media_errors = read_u128_le(&buf[160..176]).min(u64::MAX as u128) as u64;

    Some(NvmeSmartLog {
        critical_warning,
        temperature_celsius,
        available_spare_pct,
        available_spare_threshold_pct,
        percentage_used,
        data_units_written,
        host_bytes_written,
        power_on_hours,
        unsafe_shutdowns,
        media_errors,
    })
}

fn read_u128_le(slice: &[u8]) -> u128 {
    let mut arr = [0u8; 16];
    arr.copy_from_slice(&slice[..16]);
    u128::from_le_bytes(arr)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn converts_nvme_data_units_accurately() {
        // 1,000,000 units * 512,000 bytes = 512,000,000,000 bytes (512 GB decimal)
        assert_eq!(nvme_data_units_to_bytes(1_000_000), 512_000_000_000);
        assert_eq!(nvme_data_units_to_bytes(0), 0);
    }

    #[test]
    fn parses_nvme_smart_log_buffer() {
        let mut buf = [0u8; 512];
        buf[0] = 0x00; // no critical warnings
        // 315 K = 42 C
        buf[1..3].copy_from_slice(&315u16.to_le_bytes());
        buf[3] = 100; // 100% spare
        buf[4] = 10;  // 10% threshold
        buf[5] = 4;   // 4% used -> 96% remaining
        // 2,000,000 data units written = 1.024 TB
        buf[48..64].copy_from_slice(&2_000_000u128.to_le_bytes());
        // 1234 power-on hours
        buf[128..144].copy_from_slice(&1234u128.to_le_bytes());

        let parsed = parse_nvme_smart_log(&buf).expect("valid 512-byte buffer");
        assert_eq!(parsed.temperature_celsius, 42);
        assert_eq!(parsed.available_spare_pct, 100);
        assert_eq!(parsed.percentage_used, 4);
        assert_eq!(parsed.host_bytes_written, 1_024_000_000_000);
        assert_eq!(parsed.power_on_hours, 1234);
    }

    #[test]
    fn rejects_short_buffer() {
        assert!(parse_nvme_smart_log(&[0u8; 64]).is_none());
    }
}
