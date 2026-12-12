use guardian_core::types::{DataProvenance, DriveHealthTelemetry};
use serde::{Deserialize, Serialize};

/// Honest, explicitly estimated remaining endurance projection.
/// Never presented as a guaranteed physical failure date.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct EnduranceProjection {
    pub drive_id: String,
    pub available: bool,
    pub observed_avg_write_rate_bps: f64,
    pub estimated_daily_writes_bytes: u64,
    pub estimated_remaining_years: Option<f64>,
    pub summary_text: String,
    pub disclaimer: String,
    pub provenance: DataProvenance,
}

/// Computes an honest remaining-lifespan estimate from SMART `percentage_used`,
/// `power_on_hours`, `host_bytes_written`, and the observed session/average write rate.
/// Returns `available = false` when SMART endurance counters are unavailable.
pub fn estimate_remaining_endurance(
    drive: &DriveHealthTelemetry,
    observed_avg_write_rate_bps: f64,
) -> EnduranceProjection {
    let disclaimer = "Estimate only, derived from manufacturer SMART Percentage Used and observed write rate. Never a guaranteed physical failure date.".to_string();
    let daily_writes = (observed_avg_write_rate_bps.max(0.0) * 86_400.0) as u64;

    if !drive.smart_supported {
        return EnduranceProjection {
            drive_id: drive.drive_id.clone(),
            available: false,
            observed_avg_write_rate_bps,
            estimated_daily_writes_bytes: daily_writes,
            estimated_remaining_years: None,
            summary_text: "Unavailable — SMART endurance counters are not supported on this drive.".into(),
            disclaimer,
            provenance: DataProvenance::Unavailable,
        };
    }

    let Some(pct_used) = drive.percentage_used else {
        return EnduranceProjection {
            drive_id: drive.drive_id.clone(),
            available: false,
            observed_avg_write_rate_bps,
            estimated_daily_writes_bytes: daily_writes,
            estimated_remaining_years: None,
            summary_text: "Unavailable — drive does not report SMART Percentage Used.".into(),
            disclaimer,
            provenance: DataProvenance::Unavailable,
        };
    };

    let remaining_pct = 100u8.saturating_sub(pct_used) as f64;
    if remaining_pct <= 0.0 {
        return EnduranceProjection {
            drive_id: drive.drive_id.clone(),
            available: true,
            observed_avg_write_rate_bps,
            estimated_daily_writes_bytes: daily_writes,
            estimated_remaining_years: Some(0.0),
            summary_text: "SMART Percentage Used has reached 100% of manufacturer rated endurance.".into(),
            disclaimer,
            provenance: DataProvenance::Estimated,
        };
    }

    // Method 1: If we have host_bytes_written and percentage_used >= 1, we can infer rated TBW
    // and project remaining bytes / observed_daily_writes.
    if pct_used >= 1 {
        if let (Some(host_written), true) = (drive.host_bytes_written, daily_writes > 0) {
            let inferred_total_rated_bytes = (host_written as f64) / (pct_used as f64 / 100.0);
            let remaining_rated_bytes = inferred_total_rated_bytes * (remaining_pct / 100.0);
            let remaining_days = remaining_rated_bytes / (daily_writes as f64);
            let years = (remaining_days / 365.25).min(99.9);
            return EnduranceProjection {
                drive_id: drive.drive_id.clone(),
                available: true,
                observed_avg_write_rate_bps,
                estimated_daily_writes_bytes: daily_writes,
                estimated_remaining_years: Some(years),
                summary_text: format!(
                    "~{:.1} years at current write rate ({:.2} GB/day, {}% rated endurance remaining)",
                    years,
                    daily_writes as f64 / 1_000_000_000.0,
                    remaining_pct as u8
                ),
                disclaimer,
                provenance: DataProvenance::Estimated,
            };
        }

        // Method 2: Fallback to SMART power-on hours pace if current session write rate is 0.
        if let Some(poh) = drive.power_on_hours {
            if poh > 0 {
                let remaining_hours = (poh as f64) * (remaining_pct / pct_used as f64);
                let years = (remaining_hours / 8766.0).min(99.9);
                return EnduranceProjection {
                    drive_id: drive.drive_id.clone(),
                    available: true,
                    observed_avg_write_rate_bps,
                    estimated_daily_writes_bytes: daily_writes,
                    estimated_remaining_years: Some(years),
                    summary_text: format!(
                        "~{:.1} years based on historical SMART wear pace ({} power-on hours, {}% used)",
                        years, poh, pct_used
                    ),
                    disclaimer,
                    provenance: DataProvenance::Estimated,
                };
            }
        }
    }

    EnduranceProjection {
        drive_id: drive.drive_id.clone(),
        available: true,
        observed_avg_write_rate_bps,
        estimated_daily_writes_bytes: daily_writes,
        estimated_remaining_years: None,
        summary_text: format!(
            "{}% rated endurance remaining (0% used so far — too early for wear-rate projection).",
            remaining_pct as u8
        ),
        disclaimer,
        provenance: DataProvenance::Estimated,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use guardian_core::types::StorageBusType;

    #[test]
    fn projects_remaining_lifespan_when_smart_and_rate_available() {
        let drive = DriveHealthTelemetry {
            drive_id: "physical-0".into(),
            physical_index: 0,
            model: "NVMe Test".into(),
            manufacturer: "Test".into(),
            firmware: "1.0".into(),
            capacity_bytes: 1_000_000_000_000,
            bus_type: StorageBusType::Nvme,
            mount_points: vec!["C:".into()],
            smart_supported: true,
            unavailable_reason: None,
            percentage_used: Some(5),
            health_remaining_pct: Some(95),
            available_spare_pct: Some(100),
            temperature_celsius: Some(40),
            critical_warnings: Some(0),
            data_units_written: Some(58_593_750),
            host_bytes_written: Some(30_000_000_000_000), // 30 TB written -> 600 TB inferred rated
            nand_bytes_written: None,
            power_on_hours: Some(2000),
            provenance: DataProvenance::DirectlyMeasured,
            collected_at_ms: 0,
        };

        // 50 GB/day ~ 578,703 B/s -> 570 TB remaining / 50 GB/day ~ 11,400 days ~ 31.2 years
        let proj = estimate_remaining_endurance(&drive, 578_703.7);
        assert!(proj.available);
        assert_eq!(proj.provenance, DataProvenance::Estimated);
        let years = proj.estimated_remaining_years.expect("years");
        assert!(years > 25.0 && years < 40.0);
    }

    #[test]
    fn returns_unavailable_for_unsupported_drive() {
        let drive = DriveHealthTelemetry {
            drive_id: "physical-1".into(),
            physical_index: 1,
            model: "USB SSD".into(),
            manufacturer: "Generic".into(),
            firmware: "1.0".into(),
            capacity_bytes: 500_000_000_000,
            bus_type: StorageBusType::Usb,
            mount_points: vec!["E:".into()],
            smart_supported: false,
            unavailable_reason: Some("USB bridge".into()),
            percentage_used: None,
            health_remaining_pct: None,
            available_spare_pct: None,
            temperature_celsius: None,
            critical_warnings: None,
            data_units_written: None,
            host_bytes_written: None,
            nand_bytes_written: None,
            power_on_hours: None,
            provenance: DataProvenance::Unavailable,
            collected_at_ms: 0,
        };
        let proj = estimate_remaining_endurance(&drive, 1000.0);
        assert!(!proj.available);
        assert_eq!(proj.provenance, DataProvenance::Unavailable);
    }
}
