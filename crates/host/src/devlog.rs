use serde_json::{Value, json};
use std::sync::{
    OnceLock,
    mpsc::{self, SyncSender},
};
use std::{
    collections::{BTreeMap, VecDeque},
    io::Write,
    path::PathBuf,
    time::{Duration, SystemTime, UNIX_EPOCH},
};
static WRITER: OnceLock<SyncSender<(PathBuf, String)>> = OnceLock::new();
static DIRECTORY: OnceLock<PathBuf> = OnceLock::new();
pub fn system_event(line: &str) {
    if let Some(dir) = DIRECTORY.get() {
        event(dir, line);
    }
}

pub fn event(dir: &std::path::Path, line: &str) {
    let writer = WRITER.get_or_init(|| {
        let (tx, rx) = mpsc::sync_channel::<(PathBuf, String)>(256);
        std::thread::Builder::new()
            .name("diagnostic-log".into())
            .spawn(move || {
                while let Ok((dir, line)) = rx.recv() {
                    let _ = std::fs::create_dir_all(&dir);
                    let path = dir.join("host.log");
                    if std::fs::metadata(&path).is_ok_and(|m| m.len() > 1024 * 1024) {
                        let old = dir.join("host.old.log");
                        let _ = std::fs::remove_file(&old);
                        let _ = std::fs::rename(&path, old);
                    }
                    if let Ok(mut f) = std::fs::OpenOptions::new()
                        .create(true)
                        .append(true)
                        .open(path)
                    {
                        let _ = writeln!(f, "{} {line}", unix_ms());
                    }
                }
            })
            .expect("diagnostic writer");
        tx
    });
    let _ = writer.try_send((dir.to_path_buf(), bounded(line, 16384)));
}
pub fn install_panic_log(dir: PathBuf) {
    let _ = DIRECTORY.set(dir.clone());
    std::panic::set_hook(Box::new(move |info| {
        event(
            &dir,
            &format!(
                "panic thread={:?}: {info}; {}",
                std::thread::current().name(),
                std::backtrace::Backtrace::force_capture()
            ),
        );
    }));
}

const RING: usize = 240;
const QUIET: [&str; 2] = ["api.frame", "api.heartbeat"];
const MAX_COUNTERS: usize = 256;
fn bounded(value: &str, limit: usize) -> String {
    value
        .chars()
        .filter(|c| !c.is_control())
        .take(limit)
        .collect()
}

#[derive(Default, Clone, serde::Serialize)]
pub struct Counter {
    pub count: u64,
    pub errors: u64,
    pub last_ms: f64,
    pub last_at: u64,
    pub last_error: Option<String>,
}

pub struct DevLog {
    entries: VecDeque<Value>,
    counters: BTreeMap<String, Counter>,
    dir: PathBuf,
}

fn unix_ms() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap_or_default()
        .as_millis() as u64
}

pub fn short_exe(path: &str) -> String {
    std::path::Path::new(path)
        .file_name()
        .map(|n| n.to_string_lossy().into_owned())
        .unwrap_or_else(|| path.into())
}

impl DevLog {
    pub fn new(dir: PathBuf) -> Self {
        Self {
            entries: VecDeque::with_capacity(RING),
            counters: BTreeMap::new(),
            dir,
        }
    }
    pub fn path(&self) -> PathBuf {
        self.dir.join("host.log")
    }
    pub fn record(&mut self, client: &str, op: &str, error: Option<&str>, took: Duration) {
        let client = bounded(client, 128);
        let op = bounded(op, 64);
        let error = error.map(|e| bounded(e, 1024));
        let error = error.as_deref();
        let at = unix_ms();
        let ms = took.as_secs_f64() * 1000.;
        let key = format!("{client}|{op}");
        if !self.counters.contains_key(&key)
            && self.counters.len() >= MAX_COUNTERS
            && let Some(oldest) = self
                .counters
                .iter()
                .min_by_key(|(_, v)| v.last_at)
                .map(|(k, _)| k.clone())
        {
            self.counters.remove(&oldest);
        }
        let counter = self.counters.entry(key).or_default();
        counter.count = counter.count.saturating_add(1);
        counter.last_ms = ms;
        counter.last_at = at;
        if let Some(e) = error {
            counter.errors = counter.errors.saturating_add(1);
            counter.last_error = Some(e.into());
        }
        if error.is_none() && QUIET.contains(&op.as_str()) {
            return;
        }
        if self.entries.len() == RING {
            self.entries.pop_front();
        }
        self.entries
            .push_back(json!({"at":at,"client":client,"op":op,"ok":error.is_none(),"error":error,"ms":(ms * 100.).round() / 100.}));
        if let Some(e) = error {
            self.write_line(&format!("{client} {op}: {e}"));
        }
    }
    pub fn entries(&self) -> &VecDeque<Value> {
        &self.entries
    }
    pub fn counters(&self) -> &BTreeMap<String, Counter> {
        &self.counters
    }
    pub fn write_line(&self, line: &str) {
        event(&self.dir, line);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn diagnostic_cardinality_and_fields_are_bounded() {
        let mut log = DevLog::new(std::env::temp_dir().join("kbestboard-devlog-test"));
        for i in 0..1200 {
            log.record(&format!("client-{i}"), "api.get", None, Duration::ZERO);
        }
        assert!(log.counters.len() <= MAX_COUNTERS);
        assert!(log.entries.len() <= RING);
        assert_eq!(bounded(&"a".repeat(5000), 64).chars().count(), 64);
        assert!(!bounded("a\nb\rc", 64).contains(['\n', '\r']));
    }
}
