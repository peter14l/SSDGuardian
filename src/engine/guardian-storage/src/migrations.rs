use rusqlite::Connection;

pub const CURRENT_SCHEMA_VERSION: i64 = 1;

const MIGRATION_V1: &str = r#"
CREATE TABLE IF NOT EXISTS schema_migrations (
    version INTEGER PRIMARY KEY,
    applied_at_ms INTEGER NOT NULL
);

CREATE TABLE IF NOT EXISTS drives (
    drive_id TEXT PRIMARY KEY,
    physical_index INTEGER NOT NULL,
    model TEXT NOT NULL,
    manufacturer TEXT NOT NULL,
    firmware TEXT NOT NULL,
    capacity_bytes INTEGER NOT NULL,
    bus_type TEXT NOT NULL,
    updated_at_ms INTEGER NOT NULL
);

CREATE TABLE IF NOT EXISTS health_snapshots (
    id INTEGER PRIMARY KEY AUTOINCREMENT,
    drive_id TEXT NOT NULL,
    collected_at_ms INTEGER NOT NULL,
    smart_supported INTEGER NOT NULL,
    percentage_used INTEGER,
    available_spare_pct INTEGER,
    temperature_celsius INTEGER,
    host_bytes_written INTEGER,
    power_on_hours INTEGER,
    provenance TEXT NOT NULL,
    FOREIGN KEY(drive_id) REFERENCES drives(drive_id) ON DELETE CASCADE
);

CREATE INDEX IF NOT EXISTS idx_health_drive_time
    ON health_snapshots(drive_id, collected_at_ms DESC);

CREATE TABLE IF NOT EXISTS process_activity (
    id INTEGER PRIMARY KEY AUTOINCREMENT,
    pid INTEGER NOT NULL,
    process_name TEXT NOT NULL,
    exe_path TEXT,
    category TEXT NOT NULL,
    total_write_bytes INTEGER NOT NULL,
    total_read_bytes INTEGER NOT NULL,
    provenance TEXT NOT NULL,
    recorded_at_ms INTEGER NOT NULL
);

CREATE INDEX IF NOT EXISTS idx_process_time
    ON process_activity(recorded_at_ms DESC);

CREATE TABLE IF NOT EXISTS aggregated_timeseries (
    bucket_start_ms INTEGER PRIMARY KEY,
    write_bytes INTEGER NOT NULL,
    read_bytes INTEGER NOT NULL,
    write_rate_bps REAL NOT NULL,
    provenance TEXT NOT NULL
);

CREATE TABLE IF NOT EXISTS optimization_history (
    id INTEGER PRIMARY KEY AUTOINCREMENT,
    recommendation_id TEXT NOT NULL,
    dry_run INTEGER NOT NULL,
    success INTEGER NOT NULL,
    message TEXT NOT NULL,
    bytes_saved INTEGER NOT NULL,
    rollback_token TEXT,
    executed_at_ms INTEGER NOT NULL
);

CREATE TABLE IF NOT EXISTS user_settings (
    key TEXT PRIMARY KEY,
    value TEXT NOT NULL,
    updated_at_ms INTEGER NOT NULL
);
"#;

pub fn apply_migrations(conn: &Connection, now_ms: i64) -> rusqlite::Result<()> {
    conn.execute_batch(
        "CREATE TABLE IF NOT EXISTS schema_migrations (version INTEGER PRIMARY KEY, applied_at_ms INTEGER NOT NULL);",
    )?;
    let current: i64 = conn
        .query_row(
            "SELECT COALESCE(MAX(version), 0) FROM schema_migrations",
            [],
            |r| r.get(0),
        )
        .unwrap_or(0);

    if current < 1 {
        conn.execute_batch(MIGRATION_V1)?;
        conn.execute(
            "INSERT OR IGNORE INTO schema_migrations (version, applied_at_ms) VALUES (?1, ?2)",
            rusqlite::params![1, now_ms],
        )?;
    }

    Ok(())
}
