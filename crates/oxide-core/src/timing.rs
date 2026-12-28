use serde::{Deserialize, Serialize};
use std::collections::VecDeque;
use std::sync::{Arc, Mutex};
use std::time::{Instant, SystemTime, UNIX_EPOCH};

const MAX_TIMING_ENTRIES: usize = 512;

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct TimingEntry {
    pub op: String,
    pub backend: String,
    pub duration_ms: f64,
    pub items: usize,
    pub parallel: bool,
    pub cache_hit: bool,
    pub note: String,
    pub ts_ms: u64,
}

#[derive(Clone)]
pub struct TimingLog {
    inner: Arc<Mutex<VecDeque<TimingEntry>>>,
}

impl Default for TimingLog {
    fn default() -> Self {
        Self::new()
    }
}

impl TimingLog {
    pub fn new() -> Self {
        Self {
            inner: Arc::new(Mutex::new(VecDeque::with_capacity(MAX_TIMING_ENTRIES))),
        }
    }

    #[allow(clippy::too_many_arguments)]
    pub fn record(
        &self,
        op: impl Into<String>,
        backend: impl Into<String>,
        duration_ms: f64,
        items: usize,
        parallel: bool,
        cache_hit: bool,
        note: impl Into<String>,
    ) {
        let ts_ms = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .map(|d| d.as_millis() as u64)
            .unwrap_or(0);
        let entry = TimingEntry {
            op: op.into(),
            backend: backend.into(),
            duration_ms,
            items,
            parallel,
            cache_hit,
            note: note.into(),
            ts_ms,
        };
        if let Ok(mut q) = self.inner.lock() {
            if q.len() >= MAX_TIMING_ENTRIES {
                q.pop_front();
            }
            q.push_back(entry);
        }
    }

    pub fn scope(&self, op: impl Into<String>, backend: impl Into<String>) -> TimingScope {
        TimingScope {
            log: self.clone(),
            op: op.into(),
            backend: backend.into(),
            start: Instant::now(),
            items: 0,
            parallel: false,
            cache_hit: false,
            note: String::new(),
            finished: false,
        }
    }

    pub fn recent(&self, limit: usize) -> Vec<TimingEntry> {
        self.inner
            .lock()
            .map(|q| q.iter().rev().take(limit).cloned().collect())
            .unwrap_or_default()
    }

    pub fn clear(&self) {
        if let Ok(mut q) = self.inner.lock() {
            q.clear();
        }
    }
}

pub struct TimingScope {
    log: TimingLog,
    op: String,
    backend: String,
    start: Instant,
    items: usize,
    parallel: bool,
    cache_hit: bool,
    note: String,
    finished: bool,
}

impl TimingScope {
    pub fn set_items(&mut self, items: usize) {
        self.items = items;
    }
    pub fn set_parallel(&mut self, parallel: bool) {
        self.parallel = parallel;
    }
    pub fn set_cache_hit(&mut self, hit: bool) {
        self.cache_hit = hit;
    }
    pub fn set_note(&mut self, note: impl Into<String>) {
        self.note = note.into();
    }
    pub fn elapsed_ms(&self) -> f64 {
        self.start.elapsed().as_secs_f64() * 1000.0
    }
    pub fn finish(mut self) -> f64 {
        self.finished = true;
        let ms = self.elapsed_ms();
        self.log.record(
            std::mem::take(&mut self.op),
            std::mem::take(&mut self.backend),
            ms,
            self.items,
            self.parallel,
            self.cache_hit,
            std::mem::take(&mut self.note),
        );
        ms
    }
}

impl Drop for TimingScope {
    fn drop(&mut self) {
        if !self.finished {
            let ms = self.elapsed_ms();
            self.log.record(
                std::mem::take(&mut self.op),
                std::mem::take(&mut self.backend),
                ms,
                self.items,
                self.parallel,
                self.cache_hit,
                std::mem::take(&mut self.note),
            );
        }
    }
}
