use k500_core::profiles::Foreground;
use std::{
    sync::atomic::{AtomicBool, Ordering},
    time::Instant,
};
use windows::{
    Win32::{
        Foundation::*,
        System::{Diagnostics::ToolHelp::*, ProcessStatus::*, Threading::*},
        UI::{Accessibility::*, WindowsAndMessaging::*},
    },
    core::{PCWSTR, PWSTR},
};
pub static FOREGROUND_DIRTY: AtomicBool = AtomicBool::new(true);
pub fn wide(s: &str) -> Vec<u16> {
    s.encode_utf16().chain(Some(0)).collect()
}
pub fn text(s: &[u16]) -> String {
    String::from_utf16_lossy(&s[..s.iter().position(|&x| x == 0).unwrap_or(s.len())])
}
pub struct Handle(pub HANDLE);
unsafe impl Send for Handle {}
impl Drop for Handle {
    fn drop(&mut self) {
        unsafe {
            if !self.0.is_invalid() {
                let _ = CloseHandle(self.0);
            }
        }
    }
}
pub fn foreground() -> Foreground {
    unsafe {
        let w = GetForegroundWindow();
        let mut pid = 0;
        GetWindowThreadProcessId(w, Some(&mut pid));
        let mut title = vec![0u16; 2048];
        let n = GetWindowTextW(w, &mut title);
        title.truncate(n.max(0) as usize);
        let mut executable = String::new();
        if let Ok(h) = OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, false, pid) {
            let h = Handle(h);
            let mut p = vec![0u16; 32768];
            let mut len = p.len() as u32;
            if QueryFullProcessImageNameW(h.0, PROCESS_NAME_WIN32, PWSTR(p.as_mut_ptr()), &mut len)
                .is_ok()
            {
                p.truncate(len as usize);
                executable = String::from_utf16_lossy(&p);
            }
        }
        Foreground {
            executable,
            title: String::from_utf16_lossy(&title),
        }
    }
}
unsafe extern "system" fn fg_event(
    _: HWINEVENTHOOK,
    _: u32,
    _: HWND,
    _: i32,
    _: i32,
    _: u32,
    _: u32,
) {
    FOREGROUND_DIRTY.store(true, Ordering::Relaxed);
}
pub fn start_foreground_listener() {
    std::thread::spawn(|| unsafe {
        let hook = SetWinEventHook(
            EVENT_SYSTEM_FOREGROUND,
            EVENT_SYSTEM_FOREGROUND,
            None,
            Some(fg_event),
            0,
            0,
            WINEVENT_OUTOFCONTEXT | WINEVENT_SKIPOWNPROCESS,
        );
        if hook.is_invalid() {
            return;
        }
        let mut msg = MSG::default();
        while GetMessageW(&mut msg, None, 0, 0).as_bool() {
            let _ = TranslateMessage(&msg);
            DispatchMessageW(&msg);
        }
        let _ = UnhookWinEvent(hook);
    });
}
pub fn original_running() -> bool {
    unsafe {
        let Ok(h) = CreateToolhelp32Snapshot(TH32CS_SNAPPROCESS, 0) else {
            return true;
        };
        let h = Handle(h);
        let mut p = PROCESSENTRY32W {
            dwSize: std::mem::size_of::<PROCESSENTRY32W>() as u32,
            ..Default::default()
        };
        if Process32FirstW(h.0, &mut p).is_ok() {
            loop {
                if text(&p.szExeFile).eq_ignore_ascii_case("KeyboardDrv.exe") {
                    return true;
                }
                if Process32NextW(h.0, &mut p).is_err() {
                    break;
                }
            }
        }
        false
    }
}
#[derive(Clone, Default, serde::Serialize)]
pub struct Metrics {
    pub working_set_mb: f64,
    pub private_mb: f64,
    pub cpu_percent: f64,
    pub render_us: u64,
    pub effective_fps: u32,
}
pub struct Meter {
    last: Instant,
    cpu: u64,
    cores: f64,
}
impl Meter {
    pub fn new() -> Self {
        Self {
            last: Instant::now(),
            cpu: cpu_time(),
            cores: std::thread::available_parallelism().map_or(1, |n| n.get()) as f64,
        }
    }
    pub fn sample(&mut self) -> Metrics {
        unsafe {
            let mut mem = PROCESS_MEMORY_COUNTERS_EX {
                cb: std::mem::size_of::<PROCESS_MEMORY_COUNTERS_EX>() as u32,
                ..Default::default()
            };
            let _ = GetProcessMemoryInfo(
                GetCurrentProcess(),
                (&mut mem as *mut PROCESS_MEMORY_COUNTERS_EX).cast(),
                mem.cb,
            );
            let now = cpu_time();
            let dt = self.last.elapsed().as_secs_f64().max(0.001);
            let cpu = now.saturating_sub(self.cpu) as f64 / 10_000_000. / dt / self.cores * 100.;
            self.cpu = now;
            self.last = Instant::now();
            Metrics {
                working_set_mb: mem.WorkingSetSize as f64 / 1048576.,
                private_mb: mem.PrivateUsage as f64 / 1048576.,
                cpu_percent: cpu,
                ..Default::default()
            }
        }
    }
}
fn cpu_time() -> u64 {
    unsafe {
        let mut c = FILETIME::default();
        let mut e = c;
        let mut k = c;
        let mut u = c;
        let _ = GetProcessTimes(GetCurrentProcess(), &mut c, &mut e, &mut k, &mut u);
        ((k.dwHighDateTime as u64) << 32 | k.dwLowDateTime as u64)
            + ((u.dwHighDateTime as u64) << 32 | u.dwLowDateTime as u64)
    }
}
pub fn set_autostart(enable: bool, exe: &std::path::Path) -> anyhow::Result<()> {
    use windows::Win32::System::Registry::*;
    unsafe {
        let mut h = HKEY::default();
        let path = wide(r"Software\Microsoft\Windows\CurrentVersion\Run");
        RegCreateKeyExW(
            HKEY_CURRENT_USER,
            PCWSTR(path.as_ptr()),
            None,
            None,
            REG_OPTION_NON_VOLATILE,
            KEY_SET_VALUE,
            None,
            &mut h,
            None,
        )
        .ok()?;
        // Migrate the previous application name so Windows starts only one engine.
        let old_name = wide("K500Studio");
        let _ = RegDeleteValueW(h, PCWSTR(old_name.as_ptr()));
        let name = wide("KBestboard");
        let result = if enable {
            let command = wide(&format!("\"{}\" --background", exe.display()));
            let bytes =
                std::slice::from_raw_parts(command.as_ptr().cast::<u8>(), command.len() * 2);
            RegSetValueExW(h, PCWSTR(name.as_ptr()), None, REG_SZ, Some(bytes)).ok()
        } else {
            let r = RegDeleteValueW(h, PCWSTR(name.as_ptr()));
            if r == ERROR_FILE_NOT_FOUND {
                Ok(())
            } else {
                r.ok()
            }
        };
        let _ = RegCloseKey(h);
        result?;
    }
    Ok(())
}
