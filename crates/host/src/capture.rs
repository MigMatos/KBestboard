//! Native capture runs in a disposable child. Rendering never waits for COM/GPU/audio.
use crate::{
    audio,
    reliability::{Latest, Retry},
    video,
};
use k500_core::model::{CaptureSettings, Color};
use serde::{Deserialize, Serialize};
use std::{
    collections::BTreeMap,
    hash::{Hash, Hasher},
    io::{Read, Write},
    os::windows::{io::AsRawHandle, process::CommandExt},
    process::{Child, Command, Stdio},
    sync::{
        Arc, Mutex, OnceLock,
        atomic::{AtomicBool, AtomicU64, Ordering},
    },
    time::{Duration, Instant},
};
use windows::Win32::{Foundation::*, System::JobObjects::*};

const MAX_MESSAGE: usize = 8 * 1024 * 1024;
const WATCHDOG: Duration = Duration::from_secs(4);
static HUB: OnceLock<Arc<Mutex<Hub>>> = OnceLock::new();
static NEXT_CONSUMER: AtomicU64 = AtomicU64::new(1);

#[derive(Clone, Default, Serialize, Deserialize)]
pub struct Sample {
    pub level: f32,
    pub bands: [f32; 16],
    pub screen: Vec<Color>,
    pub screen_valid: bool,
    #[serde(default)]
    pub screen_aspect: f32,
    pub audio: String,
    pub video: String,
}
#[derive(Clone, Serialize, Deserialize)]
struct Job {
    id: u64,
    settings: CaptureSettings,
    audio_hz: u32,
    video_hz: u32,
}
#[derive(Clone, Serialize, Deserialize)]
struct Request {
    revision: u64,
    jobs: Vec<Job>,
    fault: Option<String>,
}
#[derive(Serialize, Deserialize)]
struct Reply {
    revision: u64,
    samples: Vec<(u64, Sample)>,
}
#[derive(Clone, Default, Serialize)]
pub struct Status {
    pub phase: String,
    pub pid: Option<u32>,
    pub restarts: u64,
    pub error: Option<String>,
    pub last_progress_ms: Option<u64>,
}
struct Hub {
    requests: BTreeMap<u64, (Job, Instant)>,
    samples: BTreeMap<u64, (Sample, Instant)>,
    revision: u64,
    status: Status,
    progress: Option<Instant>,
    fault: Option<String>,
    log: std::path::PathBuf,
}

pub fn init(log: std::path::PathBuf, fault: Option<String>) {
    let hub = Arc::new(Mutex::new(Hub {
        requests: BTreeMap::new(),
        samples: BTreeMap::new(),
        revision: 0,
        status: Status {
            phase: "idle".into(),
            ..Default::default()
        },
        progress: None,
        fault,
        log,
    }));
    if HUB.set(hub.clone()).is_ok() {
        std::thread::Builder::new()
            .name("capture-supervisor".into())
            .spawn(move || supervise(hub))
            .expect("capture supervisor");
    }
}
pub fn status() -> Status {
    HUB.get()
        .map(|h| {
            let h = h.lock().unwrap();
            let mut s = h.status.clone();
            s.last_progress_ms = h.progress.map(|t| t.elapsed().as_millis() as u64);
            s
        })
        .unwrap_or_default()
}
pub fn retry() {
    if let Some(h) = HUB.get() {
        h.lock().unwrap().revision += 1;
    }
}

pub struct Source {
    consumer: u64,
}
impl Source {
    pub fn new() -> Self {
        Self {
            consumer: NEXT_CONSUMER.fetch_add(1, Ordering::Relaxed),
        }
    }
    pub fn poll(&self, settings: &CaptureSettings, audio_hz: u32, video_hz: u32) -> Sample {
        let Some(h) = HUB.get() else {
            return Sample::default();
        };
        let mut h = h.lock().unwrap();
        if audio_hz == 0 && video_hz == 0 {
            h.requests.remove(&self.consumer);
            return Sample::default();
        }
        let mut source = settings.clone();
        source.audio_fps = 0;
        source.video_fps = 0;
        source.smoothing_ms = 0;
        source.spatial_content_aspect = None;
        source.spatial_edge_hold_ms = 0;
        source.fast_transients = false;
        source.fallback = [0.; 3];
        let mut hash = std::collections::hash_map::DefaultHasher::new();
        serde_json::to_string(&source).unwrap().hash(&mut hash);
        let id = hash.finish();
        h.requests.insert(
            self.consumer,
            (
                Job {
                    id,
                    settings: settings.clone(),
                    audio_hz,
                    video_hz,
                },
                Instant::now(),
            ),
        );
        h.samples
            .get(&id)
            .filter(|(_, at)| at.elapsed() < Duration::from_millis(750))
            .map(|(v, _)| v.clone())
            .unwrap_or_else(|| Sample {
                audio: h
                    .status
                    .error
                    .clone()
                    .unwrap_or_else(|| "Capture recovering".into()),
                video: h
                    .status
                    .error
                    .clone()
                    .unwrap_or_else(|| "Capture recovering".into()),
                ..Default::default()
            })
    }
}
impl Drop for Source {
    fn drop(&mut self) {
        if let Some(h) = HUB.get() {
            h.lock().unwrap().requests.remove(&self.consumer);
        }
    }
}

fn send<T: Serialize>(writer: &mut impl Write, v: &T) -> anyhow::Result<()> {
    let bytes = serde_json::to_vec(v)?;
    anyhow::ensure!(bytes.len() <= MAX_MESSAGE, "Capture message too large");
    writer.write_all(&(bytes.len() as u32).to_le_bytes())?;
    writer.write_all(&bytes)?;
    writer.flush()?;
    Ok(())
}
fn receive<T: serde::de::DeserializeOwned>(reader: &mut impl Read) -> anyhow::Result<T> {
    let mut size = [0; 4];
    reader.read_exact(&mut size)?;
    let size = u32::from_le_bytes(size) as usize;
    anyhow::ensure!(
        size > 0 && size <= MAX_MESSAGE,
        "Invalid capture message length"
    );
    let mut bytes = vec![0; size];
    reader.read_exact(&mut bytes)?;
    Ok(serde_json::from_slice(&bytes)?)
}
struct Process {
    child: Child,
    _job: crate::platform::Handle,
    input: Arc<Latest<Request>>,
    alive: Arc<AtomicBool>,
    threads: Vec<std::thread::JoinHandle<()>>,
}
impl Drop for Process {
    fn drop(&mut self) {
        self.alive.store(false, Ordering::Release);
        self.input.notify();
        let _ = self.child.kill();
        let _ = self.child.wait();
        for thread in self.threads.drain(..) {
            let _ = thread.join();
        }
    }
}
fn launch(hub: Arc<Mutex<Hub>>) -> anyhow::Result<Process> {
    // Closing the parent's job handle also kills a blocked child on parent exit.
    let job = unsafe {
        let job = crate::platform::Handle(CreateJobObjectW(None, None)?);
        let mut limits = JOBOBJECT_EXTENDED_LIMIT_INFORMATION::default();
        limits.BasicLimitInformation.LimitFlags = JOB_OBJECT_LIMIT_KILL_ON_JOB_CLOSE;
        SetInformationJobObject(
            job.0,
            JobObjectExtendedLimitInformation,
            (&limits as *const JOBOBJECT_EXTENDED_LIMIT_INFORMATION).cast(),
            std::mem::size_of_val(&limits) as u32,
        )?;
        job
    };
    let mut child = Command::new(std::env::current_exe()?)
        .args(["--capture-worker", "--no-lighting"])
        .creation_flags(0x08000000)
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::null())
        .spawn()?;
    if let Err(e) = unsafe { AssignProcessToJobObject(job.0, HANDLE(child.as_raw_handle())) } {
        let _ = child.kill();
        let _ = child.wait();
        return Err(e.into());
    }
    let mut stdin = child.stdin.take().unwrap();
    let mut stdout = child.stdout.take().unwrap();
    let input = Arc::new(Latest::<Request>::default());
    let alive = Arc::new(AtomicBool::new(true));
    let queue = input.clone();
    let on = alive.clone();
    let writer = std::thread::spawn(move || {
        while on.load(Ordering::Acquire) {
            queue.wait(Duration::from_millis(100));
            if let Some(v) = queue.take()
                && send(&mut stdin, &v).is_err()
            {
                break;
            }
        }
    });
    let on = alive.clone();
    let reader = std::thread::spawn(move || {
        while on.load(Ordering::Acquire) {
            let Ok(reply) = receive::<Reply>(&mut stdout) else {
                break;
            };
            // The helper is our executable, but reject malformed or oversized samples too.
            if reply.samples.len() > 256
                || reply.samples.iter().any(|(_, s)| {
                    s.screen.len() > 384
                        || s.screen
                            .iter()
                            .flatten()
                            .chain(s.bands.iter())
                            .chain(std::iter::once(&s.level))
                            .any(|v| !v.is_finite())
                })
            {
                break;
            }
            let mut h = hub.lock().unwrap();
            if reply.revision != h.revision {
                continue;
            }
            let now = Instant::now();
            h.progress = Some(now);
            for (id, sample) in reply.samples {
                h.samples.insert(id, (sample, now));
            }
        }
        on.store(false, Ordering::Release);
    });
    Ok(Process {
        child,
        _job: job,
        input,
        alive,
        threads: vec![writer, reader],
    })
}
fn supervise(hub: Arc<Mutex<Hub>>) {
    let mut process: Option<Process> = None;
    let mut retry = Retry::default();
    let mut next = Instant::now();
    let mut signature = Vec::new();
    let mut revision = 0;
    let mut sent = Vec::new();
    let mut started = Instant::now();
    let mut healthy = false;
    let mut launches = 0;
    loop {
        let (request, log) = {
            let mut h = hub.lock().unwrap();
            h.requests
                .retain(|_, (_, at)| at.elapsed() < Duration::from_secs(1));
            let mut jobs: BTreeMap<u64, Job> = BTreeMap::new();
            for (v, _) in h.requests.values() {
                let j = jobs.entry(v.id).or_insert_with(|| v.clone());
                j.audio_hz = j.audio_hz.max(v.audio_hz);
                j.video_hz = j.video_hz.max(v.video_hz);
            }
            h.samples.retain(|id, _| jobs.contains_key(id));
            let jobs = jobs.into_values().collect::<Vec<_>>();
            let bytes = serde_json::to_vec(&jobs).unwrap();
            if bytes != signature || revision != h.revision {
                signature = bytes.clone();
                revision = h.revision;
                retry.reset();
                next = Instant::now();
                if h.status.phase == "faulted" {
                    h.status.phase = "idle".into();
                }
            }
            (
                Request {
                    revision,
                    jobs,
                    fault: h.fault.clone(),
                },
                h.log.clone(),
            )
        };
        if request.jobs.is_empty() {
            if process.take().is_some() {
                crate::devlog::event(&log, "capture idle");
            }
            let mut h = hub.lock().unwrap();
            h.status.pid = None;
            h.status.phase = "idle".into();
            h.progress = None;
            h.samples.clear();
        } else {
            let failed = process.as_mut().and_then(|p| {
                if let Ok(Some(exit)) = p.child.try_wait() {
                    return Some(format!("Capture worker exited: {exit}"));
                }
                let progress = hub.lock().unwrap().progress.unwrap_or(started);
                if !p.alive.load(Ordering::Acquire) {
                    Some("Capture worker channel closed".into())
                } else if progress.elapsed() > WATCHDOG {
                    Some("Capture worker timed out".into())
                } else {
                    None
                }
            });
            if let Some(error) = failed {
                drop(process.take());
                let mut h = hub.lock().unwrap();
                h.samples.clear();
                h.progress = None;
                h.status.pid = None;
                h.status.error = Some(error.clone());
                if let Some(delay) = retry.next_delay() {
                    next = Instant::now() + delay;
                    h.status.phase = "recovering".into();
                } else {
                    h.status.phase = "faulted".into();
                }
                crate::devlog::event(&log, &error);
            }
            let phase = hub.lock().unwrap().status.phase.clone();
            if process.is_none() && phase != "faulted" && Instant::now() >= next {
                match launch(hub.clone()) {
                    Ok(p) => {
                        let mut h = hub.lock().unwrap();
                        h.status.pid = Some(p.child.id());
                        h.status.phase = "running".into();
                        h.status.restarts = launches;
                        launches += 1;
                        h.progress = None;
                        started = Instant::now();
                        healthy = false;
                        sent.clear();
                        process = Some(p);
                        crate::devlog::event(&log, "capture worker started");
                    }
                    Err(e) => {
                        let mut h = hub.lock().unwrap();
                        h.status.error = Some(e.to_string());
                        if let Some(delay) = retry.next_delay() {
                            next = Instant::now() + delay;
                            h.status.phase = "recovering".into();
                        } else {
                            h.status.phase = "faulted".into();
                        }
                        crate::devlog::event(&log, &format!("capture launch: {e}"));
                    }
                }
            }
            if let Some(p) = &process {
                let encoded = serde_json::to_vec(&request).unwrap();
                if encoded != sent {
                    p.input.put(request);
                    sent = encoded;
                }
                if !healthy
                    && started.elapsed() > Duration::from_secs(10)
                    && hub.lock().unwrap().progress.is_some()
                {
                    retry.reset();
                    healthy = true;
                    hub.lock().unwrap().status.error = None;
                }
            }
        }
        std::thread::sleep(Duration::from_millis(20));
    }
}

struct Hardware {
    sound: Option<audio::Audio>,
    screen: Option<video::Video>,
    sample: Sample,
    last_audio: Instant,
    last_video: Instant,
    audio_retry: Instant,
    video_retry: Instant,
}
impl Hardware {
    fn new() -> Self {
        let past = Instant::now() - Duration::from_secs(10);
        Self {
            sound: None,
            screen: None,
            sample: Sample::default(),
            last_audio: past,
            last_video: past,
            audio_retry: past,
            video_retry: past,
        }
    }
    fn update(&mut self, job: &Job) {
        let settings = &job.settings;
        let now = Instant::now();
        if job.audio_hz > 0 {
            if self.sound.is_none() && now >= self.audio_retry {
                match audio::Audio::open(&settings.audio_device, &settings.audio_application) {
                    Ok(a) => {
                        self.sound = Some(a);
                        self.sample.audio = "WASAPI · en vivo".into();
                    }
                    Err(e) => {
                        self.sample.audio = e.to_string();
                        self.audio_retry = Instant::now() + Duration::from_secs(5);
                    }
                }
            }
            if self.last_audio.elapsed() >= Duration::from_secs_f64(1. / job.audio_hz as f64) {
                self.last_audio = Instant::now();
                if let Some(a) = &mut self.sound {
                    match a.read() {
                        Ok((level, bands)) => {
                            self.sample.level = level;
                            self.sample.bands = bands;
                        }
                        Err(e) => {
                            self.sound = None;
                            self.sample.level = 0.;
                            self.sample.bands = [0.; 16];
                            self.sample.audio = e.to_string();
                            self.audio_retry = Instant::now() + Duration::from_secs(5);
                        }
                    }
                }
            }
        } else {
            self.sound = None;
            self.sample.level = 0.;
            self.sample.bands = [0.; 16];
            self.sample.audio = "Inactivo · sin consumidor".into();
        }
        if job.video_hz > 0 {
            if self.screen.as_ref().is_some_and(|v| {
                settings.application.is_empty()
                    && settings.follow_active_monitor
                    && video::monitor_for_foreground() != v.monitor
            }) {
                self.screen = None;
                self.sample.screen_valid = false;
                self.video_retry = Instant::now();
            }
            if self.screen.is_none() && Instant::now() >= self.video_retry {
                match video::Video::open(settings) {
                    Ok(v) => {
                        self.screen = Some(v);
                        self.sample.video = if settings.application.is_empty() {
                            "DXGI · en vivo".into()
                        } else {
                            "Windows Graphics Capture · ventana".into()
                        };
                    }
                    Err(e) => {
                        self.sample.video = e.to_string();
                        self.video_retry = Instant::now() + Duration::from_millis(750);
                    }
                }
            }
            if self.last_video.elapsed() >= Duration::from_secs_f64(1. / job.video_hz as f64) {
                self.last_video = Instant::now();
                if let Some(v) = &mut self.screen {
                    match v.capture(settings) {
                        Ok(Some(colors)) => {
                            self.sample.screen_aspect = v.aspect();
                            self.sample.screen = colors;
                            self.sample.screen_valid = true;
                        }
                        Ok(None) => {}
                        Err(e) => {
                            self.screen = None;
                            self.sample.screen_valid = false;
                            self.sample.video = e.to_string();
                            self.video_retry = Instant::now() + Duration::from_millis(750);
                        }
                    }
                }
            }
        } else {
            self.screen = None;
            self.sample.screen_valid = false;
            self.sample.screen.clear();
            self.sample.video = "Inactivo · sin consumidor".into();
        }
    }
}

/// Private mode branches before configuration, tray, hooks, IPC and USB initialization.
pub fn worker() -> anyhow::Result<()> {
    unsafe {
        let _ = windows::Win32::System::Com::CoInitializeEx(
            None,
            windows::Win32::System::Com::COINIT_MULTITHREADED,
        );
        let _ = windows::Win32::System::WinRT::RoInitialize(
            windows::Win32::System::WinRT::RO_INIT_MULTITHREADED,
        );
    }
    let input = Arc::new(Latest::<Request>::default());
    let queue = input.clone();
    let on = Arc::new(AtomicBool::new(true));
    let alive = on.clone();
    std::thread::spawn(move || {
        let mut stdin = std::io::stdin().lock();
        while let Ok(v) = receive::<Request>(&mut stdin) {
            queue.put(v);
        }
        alive.store(false, Ordering::Release);
    });
    let mut hardware: BTreeMap<u64, Hardware> = BTreeMap::new();
    let mut request = Request {
        revision: 0,
        jobs: vec![],
        fault: None,
    };
    let mut stdout = std::io::stdout().lock();
    let mut last_reply = Instant::now() - Duration::from_secs(1);
    while on.load(Ordering::Acquire) {
        if let Some(v) = input.take() {
            anyhow::ensure!(v.jobs.len() <= 256, "Too many capture sources");
            for j in &v.jobs {
                let mut config = k500_core::model::Config::default();
                config.settings.capture = j.settings.clone();
                config.validate()?;
                anyhow::ensure!(
                    j.audio_hz <= 120 && j.video_hz <= 60,
                    "Invalid capture rate"
                );
            }
            request = v;
            hardware.retain(|id, _| request.jobs.iter().any(|j| j.id == *id));
        }
        let hz = request
            .jobs
            .iter()
            .map(|j| j.audio_hz.max(j.video_hz))
            .max()
            .unwrap_or(0)
            .clamp(5, 60);
        let interval = Duration::from_secs_f64(1. / hz as f64);
        if !request.jobs.is_empty() {
            match request.fault.as_deref() {
                Some("exit") => std::process::exit(78),
                Some("hang") => std::thread::sleep(Duration::from_secs(60)),
                _ => {}
            }
            for j in &request.jobs {
                hardware.entry(j.id).or_insert_with(Hardware::new).update(j);
                // Report between sources too: several normal audio activations can each take seconds.
                if last_reply.elapsed() >= interval {
                    send(
                        &mut stdout,
                        &Reply {
                            revision: request.revision,
                            samples: hardware
                                .iter()
                                .map(|(id, v)| (*id, v.sample.clone()))
                                .collect(),
                        },
                    )?;
                    last_reply = Instant::now();
                }
            }
        }
        if last_reply.elapsed() >= interval {
            send(
                &mut stdout,
                &Reply {
                    revision: request.revision,
                    samples: hardware
                        .iter()
                        .map(|(id, v)| (*id, v.sample.clone()))
                        .collect(),
                },
            )?;
            last_reply = Instant::now();
        }
        std::thread::sleep(Duration::from_millis(4));
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn private_channel_rejects_unbounded_or_truncated_messages() {
        assert!(receive::<Reply>(&mut &u32::MAX.to_le_bytes()[..]).is_err());
        assert!(receive::<Reply>(&mut &[10, 0, 0, 0, b'{'][..]).is_err());
    }
}
