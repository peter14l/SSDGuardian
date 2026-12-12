use guardian_core::buffer::BoundedRingBuffer;
use guardian_core::types::{
    DataProvenance, IoEvent, ProcessWriteSummary, TimeSeriesPoint, WorkloadCategory,
};
use std::collections::HashMap;

const MAX_TRACKED_PROCESSES: usize = 512;

/// Aggregates raw I/O events into bounded per-process summaries and time-series buckets.
pub struct IoAggregator {
    processes: HashMap<(u32, String), ProcessWriteSummary>,
    timeseries: BoundedRingBuffer<TimeSeriesPoint>,
    events: BoundedRingBuffer<IoEvent>,
    total_events_processed: u64,
}

impl IoAggregator {
    pub fn new(max_events: usize, max_buckets: usize) -> Self {
        Self {
            processes: HashMap::with_capacity(128),
            timeseries: BoundedRingBuffer::new(max_buckets),
            events: BoundedRingBuffer::new(max_events),
            total_events_processed: 0,
        }
    }

    /// Records a batch of I/O events from a single sampling interval.
    pub fn ingest_batch<F>(&mut self, batch: Vec<IoEvent>, bucket_start_ms: i64, interval_ms: u64, classifier: F)
    where
        F: Fn(&str, Option<&str>) -> WorkloadCategory,
    {
        let mut bucket_write = 0u64;
        let mut bucket_read = 0u64;
        let interval_secs = (interval_ms.max(1) as f64) / 1000.0;

        for ev in batch {
            self.total_events_processed = self.total_events_processed.saturating_add(1);
            bucket_write = bucket_write.saturating_add(ev.write_bytes);
            bucket_read = bucket_read.saturating_add(ev.read_bytes);

            let key = (ev.pid, ev.process_name.clone());
            if !self.processes.contains_key(&key) && self.processes.len() >= MAX_TRACKED_PROCESSES {
                // Evict the oldest, lowest-write process to keep memory strictly bounded.
                if let Some(evict_key) = self
                    .processes
                    .iter()
                    .min_by_key(|(_, v)| (v.total_write_bytes, v.last_seen_ms))
                    .map(|(k, _)| k.clone())
                {
                    self.processes.remove(&evict_key);
                }
            }

            let entry = self.processes.entry(key).or_insert_with(|| ProcessWriteSummary {
                pid: ev.pid,
                process_name: ev.process_name.clone(),
                exe_path: ev.exe_path.clone(),
                category: classifier(&ev.process_name, ev.exe_path.as_deref()),
                total_write_bytes: 0,
                total_read_bytes: 0,
                write_rate_bps: 0.0,
                sample_count: 0,
                provenance: ev.provenance,
                first_seen_ms: ev.timestamp_ms,
                last_seen_ms: ev.timestamp_ms,
            });

            entry.total_write_bytes = entry.total_write_bytes.saturating_add(ev.write_bytes);
            entry.total_read_bytes = entry.total_read_bytes.saturating_add(ev.read_bytes);
            entry.write_rate_bps = (ev.write_bytes as f64) / interval_secs;
            entry.sample_count = entry.sample_count.saturating_add(1);
            entry.last_seen_ms = ev.timestamp_ms;
            if entry.exe_path.is_none() && ev.exe_path.is_some() {
                entry.exe_path = ev.exe_path.clone();
            }

            self.events.push(ev);
        }

        self.timeseries.push(TimeSeriesPoint {
            bucket_start_ms,
            write_bytes: bucket_write,
            read_bytes: bucket_read,
            write_rate_bps: (bucket_write as f64) / interval_secs,
            provenance: DataProvenance::DirectlyMeasured,
        });
    }

    pub fn top_processes(&self, limit: usize) -> Vec<ProcessWriteSummary> {
        let mut list: Vec<ProcessWriteSummary> = self.processes.values().cloned().collect();
        list.sort_by(|a, b| b.total_write_bytes.cmp(&a.total_write_bytes));
        list.truncate(limit);
        list
    }

    pub fn timeseries(&self) -> Vec<TimeSeriesPoint> {
        self.timeseries.iter().cloned().collect()
    }

    pub fn dropped_events(&self) -> u64 {
        self.events.dropped_count()
    }

    pub fn total_events_processed(&self) -> u64 {
        self.total_events_processed
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn aggregator_tracks_process_totals_and_timeseries() {
        let mut agg = IoAggregator::new(16, 10);
        let batch = vec![
            IoEvent {
                timestamp_ms: 1000,
                pid: 42,
                process_name: "cargo.exe".into(),
                exe_path: Some("C:\\rust\\cargo.exe".into()),
                drive_index: Some(0),
                read_bytes: 100,
                write_bytes: 4096,
                provenance: DataProvenance::DirectlyMeasured,
            },
            IoEvent {
                timestamp_ms: 1000,
                pid: 99,
                process_name: "chrome.exe".into(),
                exe_path: None,
                drive_index: Some(0),
                read_bytes: 50,
                write_bytes: 1024,
                provenance: DataProvenance::DirectlyMeasured,
            },
        ];

        agg.ingest_batch(batch, 1000, 2000, |name, _| {
            if name.contains("cargo") {
                WorkloadCategory::BuildSystems
            } else {
                WorkloadCategory::Browsers
            }
        });

        let top = agg.top_processes(10);
        assert_eq!(top.len(), 2);
        assert_eq!(top[0].process_name, "cargo.exe");
        assert_eq!(top[0].total_write_bytes, 4096);
        assert_eq!(agg.timeseries().len(), 1);
        assert_eq!(agg.timeseries()[0].write_bytes, 5120);
    }
}
