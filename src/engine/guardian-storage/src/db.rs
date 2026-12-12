use crate::migrations::apply_migrations;
use chrono::Utc;
use guardian_core::error::{GuardianError, Result};
use guardian_core::types::{
    DriveHealthTelemetry, OptimizationExecutionResult, ProcessWriteSummary, TimeSeriesPoint,
};
use rusqlite::{params, Connection};
use std::path::Path;

pub struct GuardianDb {
    conn: Connection,
}

impl GuardianDb {
    /// Opens (or creates) the SQLite database in WAL mode with corruption recovery.
    pub fn open(path: &Path) -> Result<Self> {
        if let Some(parent) = path.parent() {
            std::fs::create_dir_all(parent)?;
        }

        let conn = Self::open_and_verify(path)?;
        let now_ms = Utc::now().timestamp_millis();
        apply_migrations(&conn, now_ms).map_err(|e| GuardianError::Database(e.to_string()))?;
        Ok(Self { conn })
    }

    /// Opens an in-memory SQLite database (for unit and integration tests).
    pub fn open_in_memory() -> Result<Self> {
        let conn = Connection::open_in_memory().map_err(|e| GuardianError::Database(e.to_string()))?;
        apply_migrations(&conn, Utc::now().timestamp_millis())
            .map_err(|e| GuardianError::Database(e.to_string()))?;
        Ok(Self { conn })
    }

    fn open_and_verify(path: &Path) -> Result<Connection> {
        let conn = Connection::open(path).map_err(|e| GuardianError::Database(e.to_string()))?;
        let _ = conn.execute_batch(
            "PRAGMA journal_mode = WAL;
             PRAGMA synchronous = NORMAL;
             PRAGMA busy_timeout = 3000;
             PRAGMA foreign_keys = ON;",
        );

        let integrity: std::result::Result<String, _> =
            conn.query_row("PRAGMA quick_check", [], |r| r.get(0));
        match integrity {
            Ok(ref res) if res.eq_ignore_ascii_case("ok") => Ok(conn),
            _ => {
                drop(conn);
                let backup = path.with_extension(format!("corrupt.{}", Utc::now().timestamp()));
                let _ = std::fs::rename(path, &backup);
                let fresh = Connection::open(path).map_err(|e| GuardianError::Database(e.to_string()))?;
                fresh
                    .execute_batch(
                        "PRAGMA journal_mode = WAL;
                         PRAGMA synchronous = NORMAL;
                         PRAGMA busy_timeout = 3000;
                         PRAGMA foreign_keys = ON;",
                    )
                    .map_err(|e| GuardianError::Database(e.to_string()))?;
                Ok(fresh)
            }
        }
    }

    /// Persists a batch of drives, process summaries, and time-series buckets in a single transaction
    /// to minimize disk write amplification.
    pub fn persist_batch(
        &mut self,
        drives: &[DriveHealthTelemetry],
        processes: &[ProcessWriteSummary],
        timeseries: &[TimeSeriesPoint],
    ) -> Result<()> {
        let tx = self
            .conn
            .transaction()
            .map_err(|e| GuardianError::Database(e.to_string()))?;
        let now_ms = Utc::now().timestamp_millis();

        {
            let mut drive_stmt = tx
                .prepare_cached(
                    "INSERT INTO drives (drive_id, physical_index, model, manufacturer, firmware, capacity_bytes, bus_type, updated_at_ms)
                     VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8)
                     ON CONFLICT(drive_id) DO UPDATE SET
                        model=excluded.model,
                        firmware=excluded.firmware,
                        capacity_bytes=excluded.capacity_bytes,
                        bus_type=excluded.bus_type,
                        updated_at_ms=excluded.updated_at_ms",
                )
                .map_err(|e| GuardianError::Database(e.to_string()))?;

            let mut snap_stmt = tx
                .prepare_cached(
                    "INSERT INTO health_snapshots (drive_id, collected_at_ms, smart_supported, percentage_used, available_spare_pct, temperature_celsius, host_bytes_written, power_on_hours, provenance)
                     VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9)",
                )
                .map_err(|e| GuardianError::Database(e.to_string()))?;

            for d in drives {
                drive_stmt
                    .execute(params![
                        d.drive_id,
                        d.physical_index,
                        d.model,
                        d.manufacturer,
                        d.firmware,
                        d.capacity_bytes as i64,
                        format!("{:?}", d.bus_type),
                        now_ms
                    ])
                    .map_err(|e| GuardianError::Database(e.to_string()))?;

                snap_stmt
                    .execute(params![
                        d.drive_id,
                        d.collected_at_ms,
                        d.smart_supported as i32,
                        d.percentage_used.map(|v| v as i64),
                        d.available_spare_pct.map(|v| v as i64),
                        d.temperature_celsius.map(|v| v as i64),
                        d.host_bytes_written.map(|v| v as i64),
                        d.power_on_hours.map(|v| v as i64),
                        format!("{:?}", d.provenance)
                    ])
                    .map_err(|e| GuardianError::Database(e.to_string()))?;
            }
        }

        {
            let mut proc_stmt = tx
                .prepare_cached(
                    "INSERT INTO process_activity (pid, process_name, exe_path, category, total_write_bytes, total_read_bytes, provenance, recorded_at_ms)
                     VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8)",
                )
                .map_err(|e| GuardianError::Database(e.to_string()))?;

            for p in processes.iter().take(50) {
                proc_stmt
                    .execute(params![
                        p.pid as i64,
                        p.process_name,
                        p.exe_path,
                        p.category.as_str(),
                        p.total_write_bytes as i64,
                        p.total_read_bytes as i64,
                        format!("{:?}", p.provenance),
                        now_ms
                    ])
                    .map_err(|e| GuardianError::Database(e.to_string()))?;
            }
        }

        {
            let mut ts_stmt = tx
                .prepare_cached(
                    "INSERT OR REPLACE INTO aggregated_timeseries (bucket_start_ms, write_bytes, read_bytes, write_rate_bps, provenance)
                     VALUES (?1, ?2, ?3, ?4, ?5)",
                )
                .map_err(|e| GuardianError::Database(e.to_string()))?;

            for pt in timeseries {
                ts_stmt
                    .execute(params![
                        pt.bucket_start_ms,
                        pt.write_bytes as i64,
                        pt.read_bytes as i64,
                        pt.write_rate_bps,
                        format!("{:?}", pt.provenance)
                    ])
                    .map_err(|e| GuardianError::Database(e.to_string()))?;
            }
        }

        tx.commit()
            .map_err(|e| GuardianError::Database(e.to_string()))?;
        Ok(())
    }

    pub fn record_optimization(&self, res: &OptimizationExecutionResult) -> Result<()> {
        self.conn
            .execute(
                "INSERT INTO optimization_history (recommendation_id, dry_run, success, message, bytes_saved, rollback_token, executed_at_ms)
                 VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7)",
                params![
                    res.recommendation_id,
                    res.dry_run as i32,
                    res.success as i32,
                    res.message,
                    res.bytes_reclaimed_or_saved as i64,
                    res.rollback_token,
                    res.executed_at_ms
                ],
            )
            .map_err(|e| GuardianError::Database(e.to_string()))?;
        Ok(())
    }

    pub fn get_optimization_history(&self, limit: usize) -> Result<Vec<OptimizationExecutionResult>> {
        let mut stmt = self
            .conn
            .prepare(
                "SELECT recommendation_id, dry_run, success, message, bytes_saved, rollback_token, executed_at_ms
                 FROM optimization_history ORDER BY executed_at_ms DESC LIMIT ?1",
            )
            .map_err(|e| GuardianError::Database(e.to_string()))?;

        let rows = stmt
            .query_map([limit as i64], |r| {
                Ok(OptimizationExecutionResult {
                    recommendation_id: r.get(0)?,
                    dry_run: r.get::<_, i32>(1)? != 0,
                    success: r.get::<_, i32>(2)? != 0,
                    message: r.get(3)?,
                    affected_paths: Vec::new(),
                    bytes_reclaimed_or_saved: r.get::<_, i64>(4)?.max(0) as u64,
                    rollback_token: r.get(5)?,
                    executed_at_ms: r.get(6)?,
                })
            })
            .map_err(|e| GuardianError::Database(e.to_string()))?;

        let mut out = Vec::new();
        for r in rows {
            out.push(r.map_err(|e| GuardianError::Database(e.to_string()))?);
        }
        Ok(out)
    }

    /// Enforces retention days and max database size cap.
    pub fn enforce_retention(&self, retention_days: u32, max_size_mb: u64) -> Result<()> {
        let cutoff_ms = Utc::now().timestamp_millis() - (retention_days as i64) * 86_400_000;
        self.conn
            .execute("DELETE FROM health_snapshots WHERE collected_at_ms < ?1", [cutoff_ms])
            .map_err(|e| GuardianError::Database(e.to_string()))?;
        self.conn
            .execute("DELETE FROM process_activity WHERE recorded_at_ms < ?1", [cutoff_ms])
            .map_err(|e| GuardianError::Database(e.to_string()))?;
        self.conn
            .execute(
                "DELETE FROM aggregated_timeseries WHERE bucket_start_ms < ?1",
                [cutoff_ms],
            )
            .map_err(|e| GuardianError::Database(e.to_string()))?;

        let size_bytes = self.estimated_size_bytes();
        let max_bytes = max_size_mb * 1024 * 1024;
        if size_bytes > max_bytes {
            self.conn
                .execute(
                    "DELETE FROM process_activity WHERE id IN (SELECT id FROM process_activity ORDER BY recorded_at_ms ASC LIMIT 1000)",
                    [],
                )
                .map_err(|e| GuardianError::Database(e.to_string()))?;
            let _ = self.conn.execute_batch("PRAGMA wal_checkpoint(TRUNCATE);");
        }
        Ok(())
    }

    pub fn estimated_size_bytes(&self) -> u64 {
        let page_count: i64 = self
            .conn
            .query_row("PRAGMA page_count", [], |r| r.get(0))
            .unwrap_or(0);
        let page_size: i64 = self
            .conn
            .query_row("PRAGMA page_size", [], |r| r.get(0))
            .unwrap_or(4096);
        (page_count.max(0) as u64).saturating_mul(page_size.max(0) as u64)
    }

    pub fn schema_version(&self) -> i64 {
        self.conn
            .query_row("SELECT COALESCE(MAX(version), 0) FROM schema_migrations", [], |r| r.get(0))
            .unwrap_or(0)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use guardian_core::types::{DataProvenance, StorageBusType, WorkloadCategory};

    #[test]
    fn migrations_and_batch_persistence_work() {
        let mut db = GuardianDb::open_in_memory().expect("in-memory db");
        assert_eq!(db.schema_version(), 1);

        let drive = DriveHealthTelemetry {
            drive_id: "physical-0".into(),
            physical_index: 0,
            model: "Test NVMe".into(),
            manufacturer: "Test".into(),
            firmware: "1.0".into(),
            capacity_bytes: 1_000_000_000_000,
            bus_type: StorageBusType::Nvme,
            mount_points: vec!["C:".into()],
            smart_supported: true,
            unavailable_reason: None,
            percentage_used: Some(2),
            health_remaining_pct: Some(98),
            available_spare_pct: Some(100),
            temperature_celsius: Some(38),
            critical_warnings: Some(0),
            data_units_written: Some(1000),
            host_bytes_written: Some(512_000_000),
            nand_bytes_written: None,
            power_on_hours: Some(100),
            provenance: DataProvenance::DirectlyMeasured,
            collected_at_ms: Utc::now().timestamp_millis(),
        };

        let proc_summary = ProcessWriteSummary {
            pid: 1234,
            process_name: "cargo.exe".into(),
            exe_path: None,
            category: WorkloadCategory::BuildSystems,
            total_write_bytes: 1024 * 1024,
            total_read_bytes: 512,
            write_rate_bps: 1000.0,
            sample_count: 1,
            provenance: DataProvenance::DirectlyMeasured,
            first_seen_ms: Utc::now().timestamp_millis(),
            last_seen_ms: Utc::now().timestamp_millis(),
        };

        let ts = TimeSeriesPoint {
            bucket_start_ms: Utc::now().timestamp_millis(),
            write_bytes: 1024 * 1024,
            read_bytes: 512,
            write_rate_bps: 1000.0,
            provenance: DataProvenance::DirectlyMeasured,
        };

        db.persist_batch(&[drive], &[proc_summary], &[ts])
            .expect("batch persist");
        db.enforce_retention(30, 64).expect("retention");
    }

    #[test]
    fn optimization_history_roundtrip() {
        let db = GuardianDb::open_in_memory().expect("in-memory db");
        let res = OptimizationExecutionResult {
            recommendation_id: "opt_temp_cleanup".into(),
            dry_run: true,
            success: true,
            message: "Previewed 12 expired files".into(),
            affected_paths: vec![],
            bytes_reclaimed_or_saved: 4096,
            rollback_token: None,
            executed_at_ms: Utc::now().timestamp_millis(),
        };
        db.record_optimization(&res).expect("record");
        let hist = db.get_optimization_history(10).expect("query");
        assert_eq!(hist.len(), 1);
        assert_eq!(hist[0].recommendation_id, "opt_temp_cleanup");
    }
}
