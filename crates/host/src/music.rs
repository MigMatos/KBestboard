//! Only the locally confirmed 382-byte RGB music report is writable here.
use crate::platform::{self, Handle, wide};
use k500_core::{
    layout::KeyboardLayout,
    music::{HEADER, MusicFrame, REPORT_LEN},
};
use std::cell::Cell;
use std::sync::{
    Arc, Mutex,
    atomic::{AtomicBool, AtomicU8, AtomicU32, Ordering},
};
use std::time::{Duration, Instant};
pub const VERIFIED_MAX_HZ: u32 = 20;
use windows::{
    Win32::{
        Devices::{DeviceAndDriverInstallation::*, HumanInterfaceDevice::*},
        Foundation::*,
        Storage::FileSystem::*,
        System::Threading::*,
    },
    core::PCWSTR,
};

#[derive(Clone, Debug, serde::Serialize)]
pub struct Status {
    pub connected: bool,
    pub phase: String,
    pub retry_attempts: u32,
    pub recoveries: u64,
    pub replaced_frames: u64,
    pub rate_limit_hz: u32,
    pub last_send_age_ms: Option<u64>,
    pub frame_age_ms: u64,
    pub guard_ms: f64,
    pub schedule_late_ms: f64,
    pub sent: u64,
    pub last_transfer_ms: u64,
    pub error: Option<String>,
    pub output_hz: u32,
    pub requested_hz: u32,
    pub p95_transfer_ms: u64,
    pub actual_hz: f64,
    pub brightness_ceiling: u16,
    pub jitter_ms: f64,
    #[serde(skip)]
    pub last_packet: Vec<u8>,
}
impl Default for Status {
    fn default() -> Self {
        Self {
            connected: false,
            phase: "disconnected".into(),
            retry_attempts: 0,
            recoveries: 0,
            replaced_frames: 0,
            rate_limit_hz: VERIFIED_MAX_HZ,
            last_send_age_ms: None,
            frame_age_ms: 0,
            guard_ms: 0.,
            schedule_late_ms: 0.,
            sent: 0,
            last_transfer_ms: 0,
            error: None,
            output_hz: 5,
            requested_hz: 5,
            p95_transfer_ms: 0,
            actual_hz: 0.,
            brightness_ceiling: 255,
            jitter_ms: 0.,
            last_packet: vec![],
        }
    }
}
struct Device {
    handle: Handle,
    _lock: Handle,
    last_original_check: Cell<Instant>,
    path: String,
}
// Enumeration and descriptor queries do not acquire a writable device handle or send reports.
fn hid_paths() -> anyhow::Result<Vec<String>> {
    unsafe {
        let guid = HidD_GetHidGuid();
        let devices = SetupDiGetClassDevsW(
            Some(&guid),
            None,
            None,
            DIGCF_PRESENT | DIGCF_DEVICEINTERFACE,
        )?;
        let result = (|| {
            let mut paths = vec![];
            for i in 0..1024 {
                let mut interface = SP_DEVICE_INTERFACE_DATA {
                    cbSize: std::mem::size_of::<SP_DEVICE_INTERFACE_DATA>() as u32,
                    ..Default::default()
                };
                if SetupDiEnumDeviceInterfaces(devices, None, &guid, i, &mut interface).is_err() {
                    break;
                }
                let mut needed = 0;
                let _ = SetupDiGetDeviceInterfaceDetailW(
                    devices,
                    &interface,
                    None,
                    0,
                    Some(&mut needed),
                    None,
                );
                if needed < 8 {
                    continue;
                }
                let mut memory = vec![0u64; (needed as usize).div_ceil(8)];
                let detail = memory
                    .as_mut_ptr()
                    .cast::<SP_DEVICE_INTERFACE_DETAIL_DATA_W>();
                (*detail).cbSize = std::mem::size_of::<SP_DEVICE_INTERFACE_DETAIL_DATA_W>() as u32;
                if SetupDiGetDeviceInterfaceDetailW(
                    devices,
                    &interface,
                    Some(detail),
                    needed,
                    None,
                    None,
                )
                .is_err()
                {
                    continue;
                }
                paths.push(PCWSTR(std::ptr::addr_of!((*detail).DevicePath).cast()).to_string()?);
            }
            Ok(paths)
        })();
        let _ = SetupDiDestroyDeviceInfoList(devices);
        result
    }
}
#[derive(serde::Serialize)]
struct Descriptor {
    vendor_id: u16,
    product_id: u16,
    revision: u16,
    usage_page: u16,
    usage: u16,
    input_report_length: u16,
    output_report_length: u16,
    feature_report_length: u16,
}
impl Descriptor {
    fn confirmed(&self) -> bool {
        let adapter = k500_core::devices::confirmed();
        (
            self.vendor_id,
            self.product_id,
            self.revision,
            self.usage_page,
            self.usage,
            self.input_report_length,
            self.output_report_length,
            self.feature_report_length,
        ) == (
            adapter.vendor_id,
            adapter.product_id,
            adapter.revision,
            adapter.usage_page,
            adapter.usage,
            0,
            0,
            adapter.feature_report_length,
        )
    }
}
fn descriptor(handle: HANDLE) -> anyhow::Result<Descriptor> {
    unsafe {
        let mut attrs = HIDD_ATTRIBUTES {
            Size: std::mem::size_of::<HIDD_ATTRIBUTES>() as u32,
            ..Default::default()
        };
        anyhow::ensure!(
            HidD_GetAttributes(handle, &mut attrs),
            "Cannot read HID attributes"
        );
        let mut prep = PHIDP_PREPARSED_DATA::default();
        anyhow::ensure!(
            HidD_GetPreparsedData(handle, &mut prep),
            "Cannot read HID descriptor"
        );
        let mut caps = HIDP_CAPS::default();
        let status = HidP_GetCaps(prep, &mut caps);
        HidD_FreePreparsedData(prep);
        anyhow::ensure!(status.0 >= 0, "Cannot read HID capabilities");
        Ok(Descriptor {
            vendor_id: attrs.VendorID,
            product_id: attrs.ProductID,
            revision: attrs.VersionNumber,
            usage_page: caps.UsagePage,
            usage: caps.Usage,
            input_report_length: caps.InputReportByteLength,
            output_report_length: caps.OutputReportByteLength,
            feature_report_length: caps.FeatureReportByteLength,
        })
    }
}
pub fn diagnose() -> anyhow::Result<serde_json::Value> {
    let mut candidates = vec![];
    let mut confirmed_count = 0;
    for path in hid_paths()? {
        if !path.to_ascii_lowercase().contains("vid_258a&pid_0049") {
            continue;
        }
        let result = (|| -> anyhow::Result<Descriptor> {
            let w = wide(&path);
            let handle = Handle(unsafe {
                CreateFileW(
                    PCWSTR(w.as_ptr()),
                    0,
                    FILE_SHARE_READ | FILE_SHARE_WRITE,
                    None,
                    OPEN_EXISTING,
                    FILE_FLAGS_AND_ATTRIBUTES(0),
                    None,
                )?
            });
            descriptor(handle.0)
        })();
        match result {
            Ok(desc) => {
                let confirmed = desc.confirmed() && confirmed_interface_path(&path);
                confirmed_count += usize::from(confirmed);
                candidates.push(serde_json::json!({"descriptor":desc,"revision_hex":format!("{:04X}",desc.revision),"confirmed":confirmed}));
            }
            Err(e) => candidates.push(serde_json::json!({"confirmed":false,"error":e.to_string()})),
        }
    }
    Ok(serde_json::json!({
        "version":env!("CARGO_PKG_VERSION"), "physical_output_enabled":false,
        "expected_adapter":k500_core::devices::confirmed(), "candidates":candidates,
        "confirmed_count":confirmed_count, "original_controller_running":platform::original_running(),
    }))
}
fn matching(handle: HANDLE) -> bool {
    descriptor(handle).is_ok_and(|d| d.confirmed())
}
fn confirmed_interface_path(path: &str) -> bool {
    path.to_ascii_lowercase()
        .contains("vid_258a&pid_0049&mi_01&col08#")
}
impl Device {
    fn open() -> anyhow::Result<Self> {
        Self::open_expected(None)
    }
    fn open_expected(expected: Option<&str>) -> anyhow::Result<Self> {
        unsafe {
            anyhow::ensure!(
                !platform::original_running(),
                SafetyError("Sal del programa original desde la bandeja antes de conectar")
            );
            let lock_name = wide(r"Local\K500StudioConfirmedMusicOutput");
            let lock = CreateMutexW(None, false, PCWSTR(lock_name.as_ptr()))?;
            let existed = GetLastError() == ERROR_ALREADY_EXISTS;
            let lock = Handle(lock);
            anyhow::ensure!(!existed, "Otro motor ya controla la iluminación");
            let result = (|| -> anyhow::Result<(Handle, String)> {
                let mut paths = vec![];
                for path in hid_paths()? {
                    if !confirmed_interface_path(&path) {
                        continue;
                    }
                    let w = wide(&path);
                    let h = Handle(CreateFileW(
                        PCWSTR(w.as_ptr()),
                        0,
                        FILE_SHARE_READ | FILE_SHARE_WRITE,
                        None,
                        OPEN_EXISTING,
                        FILE_FLAGS_AND_ATTRIBUTES(0),
                        None,
                    )?);
                    if matching(h.0) {
                        paths.push(path);
                    }
                }
                if paths.is_empty() {
                    return Err(windows::core::Error::from_hresult(
                        windows::core::HRESULT::from_win32(ERROR_DEVICE_NOT_CONNECTED.0),
                    )
                    .into());
                }
                anyhow::ensure!(
                    paths.len() == 1,
                    SafetyError("Ambiguous keyboard interface")
                );
                anyhow::ensure!(
                    expected.is_none_or(|p| p.eq_ignore_ascii_case(&paths[0])),
                    SafetyError("Keyboard identity changed; reconnect manually")
                );
                let path = wide(&paths[0]);
                let h = Handle(CreateFileW(
                    PCWSTR(path.as_ptr()),
                    GENERIC_READ.0 | GENERIC_WRITE.0,
                    FILE_SHARE_READ | FILE_SHARE_WRITE,
                    None,
                    OPEN_EXISTING,
                    FILE_FLAGS_AND_ATTRIBUTES(0),
                    None,
                )?);
                anyhow::ensure!(matching(h.0), "El descriptor cambió al abrir el teclado");
                Ok((h, paths.remove(0)))
            })();
            let (handle, path) = result?;
            Ok(Self {
                handle,
                path,
                _lock: lock,
                last_original_check: Cell::new(Instant::now() - Duration::from_secs(1)),
            })
        }
    }
    fn check_original(&self) -> anyhow::Result<()> {
        if self.last_original_check.get().elapsed() >= Duration::from_millis(250) {
            anyhow::ensure!(
                !platform::original_running(),
                SafetyError("Original lighting controller reopened; output stopped")
            );
            self.last_original_check.set(Instant::now());
        }
        Ok(())
    }
    fn write_report(&self, frame: &MusicFrame) -> anyhow::Result<Duration> {
        anyhow::ensure!(
            frame[..4] == HEADER,
            SafetyError("Solo se admite el fotograma RGB verificado")
        );
        let start = Instant::now();
        if !unsafe { HidD_SetFeature(self.handle.0, frame.as_ptr().cast(), REPORT_LEN as u32) } {
            return Err(windows::core::Error::from_thread().into());
        }
        Ok(start.elapsed())
    }
    fn write(&self, frame: &MusicFrame) -> anyhow::Result<Duration> {
        self.check_original()?;
        self.write_report(frame)
    }
}
#[derive(Debug)]
struct SafetyError(&'static str);
impl std::fmt::Display for SafetyError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(self.0)
    }
}
impl std::error::Error for SafetyError {}
fn transient(error: &anyhow::Error) -> bool {
    error
        .downcast_ref::<windows::core::Error>()
        .is_some_and(|e| {
            [31, 121, 433, 995, 1167]
                .iter()
                .any(|code| e.code() == windows::core::HRESULT::from_win32(*code))
        })
}
trait OutputDevice {
    fn identity(&self) -> &str;
    fn check_original(&self) -> anyhow::Result<()>;
    fn write_report(&self, frame: &MusicFrame) -> anyhow::Result<Duration>;
}
impl OutputDevice for Device {
    fn identity(&self) -> &str {
        &self.path
    }
    fn check_original(&self) -> anyhow::Result<()> {
        Device::check_original(self)
    }
    fn write_report(&self, frame: &MusicFrame) -> anyhow::Result<Duration> {
        Device::write_report(self, frame)
    }
}
pub struct Stream {
    queue: Arc<crate::reliability::Latest<(MusicFrame, Instant)>>,
    enabled: Arc<AtomicBool>,
    status: Arc<Mutex<Status>>,
    requested_hz: Arc<AtomicU32>,
    rate_limit: Arc<AtomicU32>,
    brightness_limit: AtomicU8,
    last_sent: Arc<Mutex<Option<Instant>>>,
}
struct Flight {
    started: Option<Instant>,
    cancelled: bool,
}
impl Flight {
    fn cancel_due(&mut self, now: Instant, enabled: bool) -> bool {
        if !self.cancelled
            && self
                .started
                .is_some_and(|at| now.duration_since(at) >= Duration::from_secs(2) || !enabled)
        {
            self.cancelled = true;
            true
        } else {
            false
        }
    }
}
impl Stream {
    pub fn open() -> anyhow::Result<Arc<Self>> {
        let device = Device::open()?;
        let stream = Arc::new(Self {
            queue: Arc::new(crate::reliability::Latest::default()),
            enabled: Arc::new(AtomicBool::new(true)),
            status: Arc::new(Mutex::new(Status {
                connected: true,
                phase: "streaming".into(),
                ..Default::default()
            })),
            requested_hz: Arc::new(AtomicU32::new(5)),
            rate_limit: Arc::new(AtomicU32::new(VERIFIED_MAX_HZ)),
            brightness_limit: AtomicU8::new(255),
            last_sent: Arc::new(Mutex::new(None)),
        });
        let queue = stream.queue.clone();
        let on = stream.enabled.clone();
        let stats = stream.status.clone();
        let requested = stream.requested_hz.clone();
        let cap = stream.rate_limit.clone();
        let last_sent = stream.last_sent.clone();
        let flight = Arc::new(Mutex::new(Flight {
            started: None,
            cancelled: false,
        }));
        let inflight = flight.clone();
        let finished = Arc::new(AtomicBool::new(false));
        let done = finished.clone();
        let worker = std::thread::Builder::new()
            .name("rgb-output".into())
            .spawn(move || {
                let result = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
                    send_frames(
                        device,
                        &queue,
                        &on,
                        &stats,
                        &requested,
                        &cap,
                        &last_sent,
                        &inflight,
                        &mut |id| Device::open_expected(Some(id)),
                    )
                }));
                let mut s = stats.lock().unwrap_or_else(|e| e.into_inner());
                s.connected = false;
                if result.is_err() {
                    s.error = Some("RGB worker failed".into());
                    s.phase = "faulted".into();
                } else if s.error.is_some() {
                    s.phase = "faulted".into();
                } else {
                    s.phase = "disconnected".into();
                }
                on.store(false, Ordering::Release);
                done.store(true, Ordering::Release);
            })?;
        let thread_handle = unsafe {
            use std::os::windows::io::AsRawHandle;
            let mut copy = HANDLE::default();
            if let Err(e) = DuplicateHandle(
                GetCurrentProcess(),
                HANDLE(worker.as_raw_handle()),
                GetCurrentProcess(),
                &mut copy,
                0,
                false,
                DUPLICATE_SAME_ACCESS,
            ) {
                stream.stop();
                return Err(e.into());
            }
            Handle(copy)
        };
        let on = stream.enabled.clone();
        let stats = stream.status.clone();
        std::thread::Builder::new().name("rgb-watchdog".into()).spawn(move || {
            let thread_handle=thread_handle;
            while !finished.load(Ordering::Acquire) {
                {
                    let mut f=flight.lock().unwrap();
                    if let Some(at)=f.started {
                        if f.cancel_due(Instant::now(),on.load(Ordering::Acquire)) {
                            let result=unsafe {windows::Win32::System::IO::CancelSynchronousIo(thread_handle.0)};
                            // The sender may have been descheduled just before entering the syscall.
                            if result.is_err_and(|e|e.code()==windows::core::HRESULT::from_win32(ERROR_NOT_FOUND.0)) {f.cancelled=false;}
                            crate::devlog::system_event("rgb cancellation requested");
                        }
                        if at.elapsed()>=Duration::from_secs(3) {
                            let mut s=stats.lock().unwrap();
                            if s.phase!="blocked" {crate::devlog::system_event("rgb driver did not complete cancellation; reopening blocked");}
                            s.connected=false;s.phase="blocked".into();s.error=Some("USB operation has not completed; reopening is blocked".into());on.store(false,Ordering::Release);
                        }
                    }
                }
                std::thread::sleep(Duration::from_millis(50));
            }
        })?;
        drop(worker); // The device and exclusive lock remain owned until this worker finishes.
        Ok(stream)
    }
    pub fn submit(&self, layout: &KeyboardLayout, colors: &[[u8; 3]]) -> anyhow::Result<()> {
        anyhow::ensure!(
            self.enabled.load(Ordering::Acquire),
            "Output stopped; reconnect manually"
        );
        let frame = k500_core::music::encode_with_ceiling(
            layout,
            colors,
            self.brightness_limit.load(Ordering::Relaxed),
        )?;
        self.queue.put((frame, Instant::now()));
        Ok(())
    }
    pub fn stop(&self) {
        self.enabled.store(false, Ordering::Release);
        self.queue.take();
        self.queue.notify();
        let mut s = self.status.lock().unwrap_or_else(|e| e.into_inner());
        s.connected = false;
        if s.phase != "blocked" && s.phase != "faulted" {
            s.phase = "disconnected".into();
        }
    }
    pub fn set_brightness_limit(&self, limit: u8) {
        self.brightness_limit.store(limit, Ordering::Relaxed);
        self.status.lock().unwrap().brightness_ceiling = limit as u16;
    }
    pub fn set_fps(&self, requested: u32, limit: Option<u32>) {
        self.requested_hz
            .store(requested.clamp(1, 30), Ordering::Relaxed);
        self.rate_limit.store(
            limit.unwrap_or(VERIFIED_MAX_HZ).clamp(1, VERIFIED_MAX_HZ),
            Ordering::Relaxed,
        );
    }
    pub fn status(&self) -> Status {
        let mut s = self.status.lock().unwrap().clone();
        s.replaced_frames = self.queue.replaced();
        s.rate_limit_hz = self.rate_limit.load(Ordering::Relaxed);
        s.last_send_age_ms = self
            .last_sent
            .lock()
            .unwrap()
            .map(|at| at.elapsed().as_millis() as u64);
        if !s.connected || s.last_send_age_ms.is_none_or(|age| age > 3000) {
            s.actual_hz = 0.;
            s.jitter_ms = 0.;
        }
        s
    }
}
impl Drop for Stream {
    fn drop(&mut self) {
        self.stop();
    }
}
fn interruptible_wait(on: &AtomicBool, until: Instant) {
    while on.load(Ordering::Acquire) && Instant::now() < until {
        std::thread::sleep(
            until
                .saturating_duration_since(Instant::now())
                .min(Duration::from_millis(25)),
        );
    }
}
struct AdaptiveRate {
    samples: std::collections::VecDeque<(Instant, u64)>,
    ceiling: u32,
    raised: Instant,
}
impl AdaptiveRate {
    fn new(now: Instant) -> Self {
        Self {
            samples: Default::default(),
            ceiling: VERIFIED_MAX_HZ,
            raised: now,
        }
    }
    fn record(&mut self, now: Instant, took: Duration) -> u64 {
        self.samples.push_back((now, took.as_micros() as u64));
        while self.samples.len() > 1
            && now.duration_since(self.samples.front().unwrap().0) > Duration::from_secs(4)
        {
            self.samples.pop_front();
        }
        let mut sorted: Vec<_> = self.samples.iter().map(|(_, v)| *v).collect();
        sorted.sort_unstable();
        let p95 = sorted[(sorted.len() * 95 / 100).min(sorted.len() - 1)];
        if self.samples.len() >= 8 {
            let ceiling = (950_000 / p95.max(1)).clamp(1, VERIFIED_MAX_HZ as u64) as u32;
            if ceiling < self.ceiling {
                self.ceiling = ceiling;
                self.raised = now;
            } else if ceiling > self.ceiling
                && now.duration_since(self.raised) >= Duration::from_secs(2)
            {
                self.ceiling += 1;
                self.raised = now;
            }
        }
        p95
    }
}
#[allow(clippy::too_many_arguments)]
fn send_frames<D: OutputDevice>(
    mut device: D,
    queue: &crate::reliability::Latest<(MusicFrame, Instant)>,
    on: &AtomicBool,
    stats: &Mutex<Status>,
    requested: &AtomicU32,
    cap: &AtomicU32,
    last_sent: &Mutex<Option<Instant>>,
    flight: &Mutex<Flight>,
    reopen: &mut impl FnMut(&str) -> anyhow::Result<D>,
) {
    let identity = device.identity().to_string();
    let mut retry = crate::reliability::Retry::default();
    let mut stable = Instant::now();
    let mut next = Instant::now();
    let mut pending = None;
    let mut sent_frame = None;
    let mut rate = AdaptiveRate::new(Instant::now());
    let mut completions = std::collections::VecDeque::new();
    while on.load(Ordering::Acquire) {
        queue.wait(Duration::from_millis(100));
        if let Some(v) = queue.take() {
            pending = Some(v);
        }
        let Some((mut frame, mut submitted)) = pending else {
            continue;
        };
        let wanted = requested.load(Ordering::Relaxed).clamp(1, 30);
        let actual = wanted
            .min(cap.load(Ordering::Relaxed))
            .min(rate.ceiling)
            .max(1);
        {
            let mut s = stats.lock().unwrap();
            s.requested_hz = wanted;
            s.output_hz = actual;
        }
        interruptible_wait(on, next);
        if let Some((f, at)) = queue.take() {
            frame = f;
            submitted = at;
            pending = Some((f, at));
        }
        if !on.load(Ordering::Acquire) {
            break;
        }
        let period = Duration::from_secs_f64(1. / actual as f64);
        if sent_frame == Some(frame)
            && last_sent
                .lock()
                .unwrap()
                .is_some_and(|at| at.elapsed() < Duration::from_secs(1))
        {
            next = crate::reliability::next_deadline(next, period, Instant::now());
            continue;
        }
        let guard = Instant::now();
        if let Err(e) = device.check_original() {
            let mut s = stats.lock().unwrap();
            s.error = Some(e.to_string());
            crate::devlog::system_event(&format!("rgb safety stop: {e}"));
            break;
        }
        let guard_ms = guard.elapsed().as_secs_f64() * 1000.;
        let started = Instant::now();
        {
            let mut f = flight.lock().unwrap();
            f.started = Some(started);
            f.cancelled = false;
        }
        let result = device.write_report(&frame);
        {
            flight.lock().unwrap().started = None;
        }
        if !on.load(Ordering::Acquire) {
            break;
        }
        match result {
            Ok(transfer) => {
                sent_frame = Some(frame);
                let now = Instant::now();
                *last_sent.lock().unwrap() = Some(now);
                let p95 = rate.record(now, transfer);
                completions.push_back(now);
                while completions.len() > 1
                    && now.duration_since(*completions.front().unwrap()) > Duration::from_secs(3)
                {
                    completions.pop_front();
                }
                let mut s = stats.lock().unwrap();
                s.sent += 1;
                s.last_packet = frame.to_vec();
                s.last_transfer_ms = transfer.as_millis() as u64;
                s.p95_transfer_ms = p95.div_ceil(1000);
                s.guard_ms = guard_ms;
                s.frame_age_ms = started.duration_since(submitted).as_millis() as u64;
                s.schedule_late_ms = started.saturating_duration_since(next).as_secs_f64() * 1000.;
                s.error = None;
                s.phase = "streaming".into();
                if completions.len() > 1 {
                    s.actual_hz = (completions.len() - 1) as f64
                        / now
                            .duration_since(*completions.front().unwrap())
                            .as_secs_f64();
                    let gaps: Vec<_> = completions
                        .iter()
                        .zip(completions.iter().skip(1))
                        .map(|(a, b)| b.duration_since(*a).as_secs_f64() * 1000.)
                        .collect();
                    let mean = gaps.iter().sum::<f64>() / gaps.len() as f64;
                    s.jitter_ms = (gaps.iter().map(|v| (v - mean).powi(2)).sum::<f64>()
                        / gaps.len() as f64)
                        .sqrt();
                }
                if transfer > Duration::from_secs(1) {
                    crate::devlog::system_event(
                        "rgb slow successful transfer; continuing with adaptive pacing",
                    );
                }
                if stable.elapsed() >= Duration::from_secs(10) {
                    retry.reset();
                    s.retry_attempts = 0;
                }
            }
            Err(error) => {
                crate::devlog::system_event(&format!("rgb transfer failed: {error}"));
                {
                    let mut s = stats.lock().unwrap();
                    s.connected = false;
                    s.error = Some(error.to_string());
                    s.phase = "recovering".into();
                }
                if !transient(&error) {
                    break;
                }
                drop(device);
                queue.take();
                pending = None;
                sent_frame = None;
                let reopened = loop {
                    let Some(delay) = retry.next_delay() else {
                        break None;
                    };
                    {
                        stats.lock().unwrap().retry_attempts += 1;
                    }
                    interruptible_wait(on, Instant::now() + delay);
                    if !on.load(Ordering::Acquire) {
                        break None;
                    }
                    match reopen(&identity) {
                        Ok(d) => break Some(d),
                        Err(e) => {
                            stats.lock().unwrap().error = Some(e.to_string());
                            if !transient(&e) {
                                break None;
                            }
                        }
                    }
                };
                let Some(d) = reopened else {
                    return;
                };
                device = d;
                queue.take();
                {
                    let mut s = stats.lock().unwrap();
                    s.connected = true;
                    s.phase = "streaming".into();
                    s.recoveries += 1;
                }
                crate::devlog::system_event("rgb connection recovered; waiting for a fresh frame");
                rate = AdaptiveRate::new(Instant::now());
                completions.clear();
                stable = Instant::now();
            }
        }
        next = crate::reliability::next_deadline(next, period, Instant::now());
    }
}

#[derive(serde::Serialize)]
pub struct CalibrationStep {
    pub requested_hz: u32,
    pub actual_hz: f64,
    pub reports: u32,
    pub p95_ms: u64,
    pub max_ms: u64,
    pub missed_deadlines: u32,
}
#[derive(serde::Serialize)]
pub struct Calibration {
    pub version: u32,
    pub vendor_id: u16,
    pub product_id: u16,
    pub device_version: u16,
    pub report_length: usize,
    pub steps: Vec<CalibrationStep>,
    pub safe_fps: u32,
    pub max_proven_fps: u32,
    pub stopped_before_hz: Option<u32>,
    pub note: String,
}
pub fn calibrate() -> anyhow::Result<Calibration> {
    let device = Device::open()?;
    let layout = k500_core::layout::reference();
    let mut result=Calibration{version:1,vendor_id:0x258a,product_id:0x0049,device_version:0x0103,report_length:382,steps:vec![],safe_fps:1,max_proven_fps:1,stopped_before_hz:None,note:"Capacidad de envío observada, no medición del refresco interno del LED. Una llamada en vuelo; sin cambios de modo ni configuración.".into()};
    let mut previous_p95 = 0;
    for rate in [5, 8, 10, 12, 15, 18, 20] {
        let budget = 1000. / rate as f64;
        if previous_p95 as f64 >= budget {
            result.stopped_before_hz = Some(rate);
            break;
        }
        let color = match rate % 3 {
            0 => [100, 0, 100],
            1 => [0, 100, 100],
            _ => [100, 80, 0],
        };
        let frame = k500_core::music::encode(&layout, &vec![color; layout.keys.len()])?;
        eprintln!("Calibración: {rate} Hz durante 6 segundos");
        let start = Instant::now();
        let mut next = start;
        let mut times = vec![];
        let mut missed = 0;
        while start.elapsed() < Duration::from_secs(6) {
            std::thread::sleep(next.saturating_duration_since(Instant::now()));
            let t = Instant::now();
            device.write(&frame)?;
            times.push(t.elapsed().as_millis() as u64);
            next += Duration::from_secs_f64(1. / rate as f64);
            if next < Instant::now() {
                missed += 1;
                next = Instant::now();
            }
        }
        let elapsed = start.elapsed().as_secs_f64();
        let count = times.len() as u32;
        times.sort_unstable();
        let p95 = times[(times.len() * 95 / 100).min(times.len() - 1)];
        previous_p95 = p95;
        let actual = count as f64 / elapsed;
        if actual >= rate as f64 * 0.95 && missed <= 2 {
            result.max_proven_fps = rate;
        }
        if actual >= rate as f64 * 0.95 && p95 as f64 <= budget * 0.9 && missed <= 1 {
            result.safe_fps = rate;
        }
        result.steps.push(CalibrationStep {
            requested_hz: rate,
            actual_hz: actual,
            reports: count,
            p95_ms: p95,
            max_ms: *times.last().unwrap_or(&0),
            missed_deadlines: missed,
        });
        if missed > 2 {
            result.stopped_before_hz = Some(rate + 1);
            break;
        }
        std::thread::sleep(Duration::from_millis(500));
    }
    Ok(result)
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn adapter_discovery_is_independent_of_unit_and_machine_identity() {
        for path in [
            r"\\?\hid#vid_258a&pid_0049&mi_01&col08#unit-a#{interface}",
            r"\\?\HID#VID_258A&PID_0049&MI_01&COL08#another-unit-on-another-host#{interface}",
        ] {
            assert!(confirmed_interface_path(path));
        }
        for path in [
            r"\\?\hid#vid_258a&pid_0049&mi_01&col07#mouse#{interface}",
            r"\\?\hid#vid_258a&pid_002a&mi_01&col08#mixed-light#{interface}",
            r"\\?\hid#vid_258a&pid_010c&mi_01&col08#other-model#{interface}",
        ] {
            assert!(!confirmed_interface_path(path));
        }
    }
    #[test]
    fn descriptor_requires_every_confirmed_field() {
        let mut d = Descriptor {
            vendor_id: 0x258a,
            product_id: 0x0049,
            revision: 0x0103,
            usage_page: 0xff00,
            usage: 1,
            input_report_length: 0,
            output_report_length: 0,
            feature_report_length: 382,
        };
        assert!(d.confirmed());
        d.revision += 1;
        assert!(!d.confirmed());
        d.revision -= 1;
        d.usage_page = 1;
        d.usage = 2; // Mouse collection, even with the same VID/PID.
        assert!(!d.confirmed());
        d.usage_page = 0xff00;
        d.usage = 1;
        d.input_report_length = 1;
        assert!(!d.confirmed());
        d.input_report_length = 0;
        d.output_report_length = 1;
        assert!(!d.confirmed());
        d.output_report_length = 0;
        d.feature_report_length -= 1;
        assert!(!d.confirmed());
        d.feature_report_length += 1;
        d.product_id += 1;
        assert!(!d.confirmed());
        d.product_id -= 1;
        d.vendor_id += 1;
        assert!(!d.confirmed());
    }
    #[test]
    fn watchdog_cancels_once_and_manual_stop_cancels_immediately() {
        let start = Instant::now();
        let mut f = Flight {
            started: Some(start),
            cancelled: false,
        };
        assert!(!f.cancel_due(start + Duration::from_secs(1), true));
        assert!(f.cancel_due(start + Duration::from_secs(2), true));
        assert!(!f.cancel_due(start + Duration::from_secs(3), true));
        f.started = None;
        f.cancelled = false;
        assert!(!f.cancel_due(start, false));
        f.started = Some(start);
        assert!(f.cancel_due(start, false));
    }
    #[test]
    fn transfer_outliers_expire_and_rate_recovers() {
        let start = Instant::now();
        let mut rate = AdaptiveRate::new(start);
        for i in 0..8 {
            rate.record(
                start + Duration::from_millis(i * 70),
                Duration::from_millis(200),
            );
        }
        assert_eq!(rate.ceiling, 4);
        for i in 8..800 {
            rate.record(
                start + Duration::from_millis(i * 70),
                Duration::from_millis(40),
            );
        }
        assert_eq!(rate.ceiling, VERIFIED_MAX_HZ);
    }
    #[test]
    fn safety_and_permission_failures_are_never_retried() {
        assert!(!transient(&anyhow::Error::new(SafetyError(
            "descriptor changed"
        ))));
        for (code, expected) in [
            (5, false),
            (31, true),
            (121, true),
            (433, true),
            (995, true),
            (1167, true),
        ] {
            let error =
                windows::core::Error::from_hresult(windows::core::HRESULT::from_win32(code));
            assert_eq!(transient(&error.into()), expected);
        }
    }
    struct FakeOutput {
        on: Arc<AtomicBool>,
        queue: Arc<crate::reliability::Latest<(MusicFrame, Instant)>>,
        writes: Arc<Mutex<Vec<u8>>>,
        fail: bool,
        dropped: Arc<AtomicBool>,
    }
    impl OutputDevice for FakeOutput {
        fn identity(&self) -> &str {
            "fixture-only"
        }
        fn check_original(&self) -> anyhow::Result<()> {
            Ok(())
        }
        fn write_report(&self, frame: &MusicFrame) -> anyhow::Result<Duration> {
            let mut writes = self.writes.lock().unwrap();
            writes.push(frame[4]);
            if self.fail {
                return Err(windows::core::Error::from_hresult(
                    windows::core::HRESULT::from_win32(433),
                )
                .into());
            }
            if writes.len() >= 3 {
                self.on.store(false, Ordering::Release);
            }
            let mut next = *frame;
            next[4] += 1;
            self.queue.put((next, Instant::now()));
            // A successful two-second transfer must not permanently stop the output.
            Ok(Duration::from_secs(2))
        }
    }
    impl Drop for FakeOutput {
        fn drop(&mut self) {
            self.dropped.store(true, Ordering::Release);
        }
    }
    #[test]
    fn recovery_closes_old_device_and_waits_for_fresh_frame() {
        let queue = Arc::new(crate::reliability::Latest::default());
        let on = Arc::new(AtomicBool::new(true));
        let writes = Arc::new(Mutex::new(vec![]));
        let dropped = Arc::new(AtomicBool::new(false));
        let device = FakeOutput {
            on: on.clone(),
            queue: queue.clone(),
            writes: writes.clone(),
            fail: true,
            dropped: dropped.clone(),
        };
        let stats = Arc::new(Mutex::new(Status::default()));
        let worker_stats = stats.clone();
        let worker_queue = queue.clone();
        let worker_on = on.clone();
        let worker_writes = writes.clone();
        let old_dropped = dropped.clone();
        let worker = std::thread::spawn(move || {
            send_frames(
                device,
                &worker_queue,
                &worker_on,
                &worker_stats,
                &AtomicU32::new(30),
                &AtomicU32::new(15),
                &Mutex::new(None),
                &Mutex::new(Flight {
                    started: None,
                    cancelled: false,
                }),
                &mut |id| {
                    assert_eq!(id, "fixture-only");
                    assert!(old_dropped.load(Ordering::Acquire));
                    Ok(FakeOutput {
                        on: worker_on.clone(),
                        queue: worker_queue.clone(),
                        writes: worker_writes.clone(),
                        fail: false,
                        dropped: Arc::new(AtomicBool::new(false)),
                    })
                },
            )
        });
        let mut frame = [0; REPORT_LEN];
        frame[..4].copy_from_slice(&HEADER);
        frame[4] = 1;
        queue.put((frame, Instant::now()));
        let deadline = Instant::now() + Duration::from_secs(4);
        while stats.lock().unwrap().recoveries == 0 {
            assert!(Instant::now() < deadline);
            std::thread::sleep(Duration::from_millis(10));
        }
        assert_eq!(*writes.lock().unwrap(), vec![1]);
        frame[4] = 9;
        queue.put((frame, Instant::now()));
        worker.join().unwrap();
        assert_eq!(*writes.lock().unwrap(), vec![1, 9, 10]);
        assert!(stats.lock().unwrap().output_hz <= 15);
    }
    #[test]
    fn disconnect_during_backoff_prevents_reopening() {
        let queue = Arc::new(crate::reliability::Latest::default());
        let on = Arc::new(AtomicBool::new(true));
        let stats = Arc::new(Mutex::new(Status::default()));
        let device = FakeOutput {
            on: on.clone(),
            queue: queue.clone(),
            writes: Arc::new(Mutex::new(vec![])),
            fail: true,
            dropped: Arc::new(AtomicBool::new(false)),
        };
        let q = queue.clone();
        let enabled = on.clone();
        let s = stats.clone();
        let worker = std::thread::spawn(move || {
            send_frames(
                device,
                &q,
                &enabled,
                &s,
                &AtomicU32::new(15),
                &AtomicU32::new(15),
                &Mutex::new(None),
                &Mutex::new(Flight {
                    started: None,
                    cancelled: false,
                }),
                &mut |_| -> anyhow::Result<FakeOutput> { panic!("disconnect must cancel retries") },
            )
        });
        queue.put(([0; REPORT_LEN], Instant::now()));
        let deadline = Instant::now() + Duration::from_secs(2);
        while stats.lock().unwrap().phase != "recovering" {
            assert!(Instant::now() < deadline);
            std::thread::sleep(Duration::from_millis(5));
        }
        let stopped = Instant::now();
        on.store(false, Ordering::Release);
        queue.notify();
        worker.join().unwrap();
        assert!(stopped.elapsed() < Duration::from_millis(250));
    }
}
