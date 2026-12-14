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
    mpsc::{self, SyncSender, TrySendError},
};
use std::time::{Duration, Instant};
pub const VERIFIED_RECOMMENDED_HZ: u32 = 12;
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
}
fn matching(handle: HANDLE) -> bool {
    unsafe {
        let mut attrs = HIDD_ATTRIBUTES {
            Size: std::mem::size_of::<HIDD_ATTRIBUTES>() as u32,
            ..Default::default()
        };
        let adapter = k500_core::devices::confirmed();
        if !HidD_GetAttributes(handle, &mut attrs)
            || (attrs.VendorID, attrs.ProductID, attrs.VersionNumber)
                != (adapter.vendor_id, adapter.product_id, adapter.revision)
        {
            return false;
        }
        let mut prep = PHIDP_PREPARSED_DATA::default();
        if !HidD_GetPreparsedData(handle, &mut prep) {
            return false;
        }
        let mut caps = HIDP_CAPS::default();
        let status = HidP_GetCaps(prep, &mut caps);
        HidD_FreePreparsedData(prep);
        status.0 >= 0
            && (
                caps.UsagePage,
                caps.Usage,
                caps.InputReportByteLength,
                caps.OutputReportByteLength,
                caps.FeatureReportByteLength,
            ) == (
                adapter.usage_page,
                adapter.usage,
                0,
                0,
                adapter.feature_report_length,
            )
    }
}
impl Device {
    fn open() -> anyhow::Result<Self> {
        unsafe {
            anyhow::ensure!(
                !platform::original_running(),
                "Sal del programa original desde la bandeja antes de conectar"
            );
            let lock_name = wide(r"Local\K500StudioConfirmedMusicOutput");
            let lock = CreateMutexW(None, false, PCWSTR(lock_name.as_ptr()))?;
            let existed = GetLastError() == ERROR_ALREADY_EXISTS;
            let lock = Handle(lock);
            anyhow::ensure!(!existed, "Otro motor ya controla la iluminación");
            let guid = HidD_GetHidGuid();
            let devices = SetupDiGetClassDevsW(
                Some(&guid),
                None,
                None,
                DIGCF_PRESENT | DIGCF_DEVICEINTERFACE,
            )?;
            let result = (|| -> anyhow::Result<Handle> {
                let mut paths = vec![];
                for i in 0..1024 {
                    let mut interface = SP_DEVICE_INTERFACE_DATA {
                        cbSize: std::mem::size_of::<SP_DEVICE_INTERFACE_DATA>() as u32,
                        ..Default::default()
                    };
                    if SetupDiEnumDeviceInterfaces(devices, None, &guid, i, &mut interface).is_err()
                    {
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
                    (*detail).cbSize =
                        std::mem::size_of::<SP_DEVICE_INTERFACE_DETAIL_DATA_W>() as u32;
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
                    let path =
                        PCWSTR(std::ptr::addr_of!((*detail).DevicePath).cast()).to_string()?;
                    let lower = path.to_lowercase();
                    if !lower.contains("vid_258a&pid_0049&mi_01&col08#") {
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
                anyhow::ensure!(
                    paths.len() == 1,
                    "Se esperaba exactamente una interfaz K500-B94 0103 / Feature 382"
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
                Ok(h)
            })();
            let _ = SetupDiDestroyDeviceInfoList(devices);
            Ok(Self {
                handle: result?,
                _lock: lock,
                last_original_check: Cell::new(Instant::now() - Duration::from_secs(1)),
            })
        }
    }
    fn write(&self, frame: &MusicFrame) -> anyhow::Result<()> {
        unsafe {
            anyhow::ensure!(
                frame[..4] == HEADER,
                "Solo se admite el fotograma RGB verificado"
            );
            if self.last_original_check.get().elapsed() >= Duration::from_millis(250) {
                anyhow::ensure!(
                    !platform::original_running(),
                    "El programa original volvió a abrirse; salida detenida"
                );
                self.last_original_check.set(Instant::now());
            }
            anyhow::ensure!(
                HidD_SetFeature(self.handle.0, frame.as_ptr().cast(), REPORT_LEN as u32),
                "Error USB al enviar colores: {}",
                windows::core::Error::from_thread()
            );
            Ok(())
        }
    }
}
pub struct Stream {
    sender: SyncSender<MusicFrame>,
    enabled: Arc<AtomicBool>,
    status: Arc<Mutex<Status>>,
    requested_hz: Arc<AtomicU32>,
    brightness_limit: AtomicU8,
}
impl Stream {
    pub fn open() -> anyhow::Result<Arc<Self>> {
        let device = Device::open()?;
        let (sender, receiver) = mpsc::sync_channel::<MusicFrame>(1);
        let enabled = Arc::new(AtomicBool::new(true));
        let status = Arc::new(Mutex::new(Status {
            connected: true,
            ..Default::default()
        }));
        let on = enabled.clone();
        let stats = status.clone();
        let requested_hz = Arc::new(AtomicU32::new(5));
        let requested = requested_hz.clone();
        std::thread::spawn(move || {
            let mut last = Instant::now() - Duration::from_secs(1);
            let mut timings = std::collections::VecDeque::new();
            let mut completions = std::collections::VecDeque::new();
            let mut measured_ceiling = VERIFIED_MAX_HZ;
            let mut sent_frame = [0u8; REPORT_LEN];
            while on.load(Ordering::Acquire) {
                let mut frame = match receiver.recv_timeout(Duration::from_millis(250)) {
                    Ok(f) => f,
                    Err(mpsc::RecvTimeoutError::Timeout) => continue,
                    Err(_) => break,
                };
                let wanted = requested.load(Ordering::Relaxed).clamp(1, 30);
                let actual = wanted.min(measured_ceiling).max(1);
                {
                    let mut s = stats.lock().unwrap();
                    s.requested_hz = wanted;
                    s.output_hz = actual;
                }
                std::thread::sleep(
                    Duration::from_secs_f64(1. / actual as f64).saturating_sub(last.elapsed()),
                );
                while let Ok(new) = receiver.try_recv() {
                    frame = new;
                }
                if !on.load(Ordering::Acquire) {
                    break;
                }
                if frame == sent_frame && last.elapsed() < Duration::from_secs(1) {
                    continue;
                }
                let start = Instant::now();
                match device.write(&frame) {
                    Ok(()) => {
                        sent_frame = frame;
                        let mut s = stats.lock().unwrap();
                        s.sent += 1;
                        s.last_packet = frame.to_vec();
                        let completed = Instant::now();
                        completions.push_back(completed);
                        while completions.len() > 1
                            && completed.duration_since(*completions.front().unwrap())
                                > Duration::from_secs(3)
                        {
                            completions.pop_front();
                        }
                        if completions.len() > 2 {
                            let gaps: Vec<f64> = completions
                                .iter()
                                .zip(completions.iter().skip(1))
                                .map(|(a, b)| b.duration_since(*a).as_secs_f64() * 1000.)
                                .collect();
                            let mean = gaps.iter().sum::<f64>() / gaps.len() as f64;
                            s.jitter_ms = (gaps.iter().map(|g| (g - mean).powi(2)).sum::<f64>()
                                / gaps.len() as f64)
                                .sqrt();
                        }
                        if completions.len() > 1 {
                            s.actual_hz = (completions.len() - 1) as f64
                                / completed
                                    .duration_since(*completions.front().unwrap())
                                    .as_secs_f64()
                                    .max(0.001);
                        }
                        s.last_transfer_ms = start.elapsed().as_millis() as u64;
                        timings.push_back(s.last_transfer_ms.max(1));
                        if timings.len() > 64 {
                            timings.pop_front();
                        }
                        let mut sorted: Vec<_> = timings.iter().copied().collect();
                        sorted.sort_unstable();
                        s.p95_transfer_ms = sorted[(sorted.len() * 95 / 100).min(sorted.len() - 1)];
                        if timings.len() >= 20 {
                            let margin = if wanted > VERIFIED_RECOMMENDED_HZ {
                                980
                            } else {
                                850
                            };
                            measured_ceiling = VERIFIED_MAX_HZ
                                .min((margin / s.p95_transfer_ms.max(1)) as u32)
                                .max(1);
                        }
                        if s.last_transfer_ms > 1000 {
                            s.error = Some(
                                "Transferencia USB excesivamente lenta; salida detenida".into(),
                            );
                            s.connected = false;
                            on.store(false, Ordering::Release);
                            break;
                        }
                    }
                    Err(e) => {
                        let mut s = stats.lock().unwrap();
                        s.error = Some(e.to_string());
                        s.connected = false;
                        on.store(false, Ordering::Release);
                        break;
                    }
                }
                last = start;
            }
            stats.lock().unwrap().connected = false;
        });
        Ok(Arc::new(Self {
            sender,
            enabled,
            status,
            requested_hz,
            brightness_limit: AtomicU8::new(255),
        }))
    }
    pub fn submit(&self, layout: &KeyboardLayout, colors: &[[u8; 3]]) -> anyhow::Result<()> {
        anyhow::ensure!(
            self.enabled.load(Ordering::Acquire),
            "La salida se detuvo; vuelve a conectar manualmente"
        );
        let frame = k500_core::music::encode_with_ceiling(
            layout,
            colors,
            self.brightness_limit.load(Ordering::Relaxed),
        )?;
        match self.sender.try_send(frame) {
            Ok(()) | Err(TrySendError::Full(_)) => Ok(()),
            Err(TrySendError::Disconnected(_)) => anyhow::bail!("El emisor USB se desconectó"),
        }
    }
    pub fn stop(&self) {
        self.enabled.store(false, Ordering::Release);
    }
    pub fn set_brightness_limit(&self, limit: u8) {
        self.brightness_limit.store(limit, Ordering::Relaxed);
        self.status.lock().unwrap().brightness_ceiling = limit as u16;
    }
    pub fn set_fps(&self, requested: u32) {
        self.requested_hz
            .store(requested.clamp(1, 30), Ordering::Relaxed);
    }
    pub fn status(&self) -> Status {
        self.status.lock().unwrap().clone()
    }
}
impl Drop for Stream {
    fn drop(&mut self) {
        self.stop();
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
