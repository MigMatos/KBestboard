use crate::{
    pipe,
    render::{self, KEYS},
    state::{self, Activity},
};
use serde_json::{Value, json};
use std::{
    os::windows::process::CommandExt,
    time::{Duration, Instant},
};
use windows::{
    Win32::{
        Foundation::{CloseHandle, ERROR_ALREADY_EXISTS, FILETIME, GetLastError, SYSTEMTIME},
        System::{
            Threading::{CreateMutexW, OpenMutexW, SYNCHRONIZATION_SYNCHRONIZE},
            Time::{FileTimeToSystemTime, SystemTimeToTzSpecificLocalTime},
        },
    },
    core::PCWSTR,
};

const APP_ID: &str = "anthropic.claude-code";
const APP_NAME: &str = "Claude Code";
const LINGER: Duration = Duration::from_secs(15 * 60);

fn mutex_name() -> Vec<u16> {
    let pipe = pipe::default_name().unwrap_or_default();
    format!(r"Local\K500Claude-{pipe}")
        .encode_utf16()
        .chain([0])
        .collect()
}

pub fn ensure_running() {
    let name = mutex_name();
    unsafe {
        if let Ok(h) = OpenMutexW(SYNCHRONIZATION_SYNCHRONIZE, false, PCWSTR(name.as_ptr())) {
            let _ = CloseHandle(h);
            return;
        }
    }
    let installed = state::home().join("kbestboard-claude.exe");
    let Some(exe) = installed
        .exists()
        .then_some(installed)
        .or_else(|| std::env::current_exe().ok())
    else {
        return;
    };
    const DETACHED: u32 = 0x0000_0008;
    const NO_WINDOW: u32 = 0x0800_0000;
    const NEW_GROUP: u32 = 0x0000_0200;
    const BREAKAWAY: u32 = 0x0100_0000;
    let spawn = |flags: u32| {
        std::process::Command::new(&exe)
            .arg("run")
            .stdin(std::process::Stdio::null())
            .stdout(std::process::Stdio::null())
            .stderr(std::process::Stdio::null())
            .creation_flags(flags)
            .spawn()
    };
    if spawn(DETACHED | NO_WINDOW | NEW_GROUP | BREAKAWAY).is_err() {
        let _ = spawn(DETACHED | NO_WINDOW | NEW_GROUP);
    }
}

pub fn local_clock(unix: u64) -> String {
    let Some(ticks) = unix
        .checked_add(11_644_473_600)
        .and_then(|v| v.checked_mul(10_000_000))
    else {
        return "--:--".into();
    };
    let ft = FILETIME {
        dwLowDateTime: ticks as u32,
        dwHighDateTime: (ticks >> 32) as u32,
    };
    let mut utc = SYSTEMTIME::default();
    let mut local = SYSTEMTIME::default();
    unsafe {
        if FileTimeToSystemTime(&ft, &mut utc).is_err()
            || SystemTimeToTzSpecificLocalTime(None, &utc, &mut local).is_err()
        {
            return "--:--".into();
        }
    }
    let days = (unix as i64 - state::now_ms() as i64 / 1000) / 86_400;
    if days >= 1 {
        format!(
            "{:02}/{:02} {:02}:{:02}",
            local.wDay, local.wMonth, local.wHour, local.wMinute
        )
    } else {
        format!("{:02}:{:02}", local.wHour, local.wMinute)
    }
}

fn log(line: &str) {
    use std::io::Write;
    let path = state::home().join("bridge.log");
    if std::fs::metadata(&path).is_ok_and(|m| m.len() > 256 * 1024) {
        let _ = std::fs::remove_file(&path);
    }
    if let Ok(mut f) = std::fs::OpenOptions::new()
        .create(true)
        .append(true)
        .open(path)
    {
        let _ = writeln!(f, "{} {line}", state::now_ms());
    }
}

struct Link {
    pipe: String,
    session: Option<String>,
    retry_at: Instant,
}

impl Link {
    fn authorize(&mut self) -> anyhow::Result<bool> {
        let identity =
            json!({"op":"api.authorize","id":APP_ID,"name":APP_NAME,"kind":"plugin","keys":KEYS});
        let started = Instant::now();
        loop {
            let r = pipe::request(&self.pipe, &identity)?;
            match r["status"].as_str() {
                Some("approved") => {
                    self.session = r["session"].as_str().map(String::from);
                    log("sesión aprobada");
                    return Ok(true);
                }
                Some("denied") => {
                    log("permiso rechazado; revócalo en KBestboard para reintentar");
                    self.retry_at = Instant::now() + Duration::from_secs(30 * 60);
                    return Ok(false);
                }
                _ if started.elapsed() > Duration::from_secs(125) => {
                    log("permiso pendiente sin respuesta");
                    self.retry_at = Instant::now() + Duration::from_secs(10 * 60);
                    return Ok(false);
                }
                _ => std::thread::sleep(Duration::from_millis(500)),
            }
        }
    }

    fn send(&mut self, colors: &[[u8; 3]; 6]) {
        if self.session.is_none() {
            if Instant::now() < self.retry_at {
                return;
            }
            match self.authorize() {
                Ok(true) => {}
                Ok(false) => return,
                Err(e) => {
                    self.retry_at = Instant::now() + Duration::from_secs(3);
                    log(&format!("motor no disponible: {e}"));
                    return;
                }
            }
        }
        let mut frame = vec![Value::Null; 95];
        for (key, color) in KEYS.iter().zip(colors) {
            frame[*key as usize - 1] = json!(color);
        }
        let message = json!({"op":"api.frame","session":self.session,"colors":frame,"blend":"normal","opacity":1});
        if let Err(e) = pipe::request(&self.pipe, &message) {
            log(&format!("fotograma rechazado: {e}"));
            self.session = None;
            self.retry_at = Instant::now() + Duration::from_secs(2);
        }
    }

    fn close(&mut self) {
        if let Some(s) = self.session.take() {
            let _ = pipe::request(&self.pipe, &json!({"op":"api.close","session":s}));
        }
    }
}

pub fn run() -> anyhow::Result<()> {
    if state::home().join("stop").exists() {
        return Ok(());
    }
    let name = mutex_name();
    let _mutex = unsafe { CreateMutexW(None, false, PCWSTR(name.as_ptr()))? };
    if unsafe { GetLastError() } == ERROR_ALREADY_EXISTS {
        return Ok(());
    }
    let mut link = Link {
        pipe: pipe::default_name()?,
        session: None,
        retry_at: Instant::now(),
    };
    let start = Instant::now();
    let mut pulse = render::Pulse::default();
    let mut last = Instant::now();
    let mut last_sent: Option<[[u8; 3]; 6]> = None;
    let mut sent_at = Instant::now();
    let mut snapshot = state::snapshot();
    let mut read_at = Instant::now();
    let mut seen_at = Instant::now();
    loop {
        if read_at.elapsed() >= Duration::from_millis(250) {
            snapshot = state::snapshot();
            read_at = Instant::now();
            if snapshot.activity != Activity::Idle || has_sessions() {
                seen_at = Instant::now();
            }
        }
        if seen_at.elapsed() > LINGER || state::home().join("stop").exists() {
            link.close();
            return Ok(());
        }
        let dt = last.elapsed().as_secs_f32().min(0.5);
        last = Instant::now();
        let now = state::now_ms();
        let bar = render::bar(snapshot.window);
        let colors = [
            pulse.key(&snapshot, dt, start.elapsed().as_secs_f32()),
            bar[0],
            bar[1],
            bar[2],
            bar[3],
            render::reset_key(snapshot.window, now),
        ];
        let animated = snapshot.activity != Activity::Idle;
        if last_sent != Some(colors) || sent_at.elapsed() >= Duration::from_millis(1500) {
            link.send(&colors);
            last_sent = Some(colors);
            sent_at = Instant::now();
        }
        std::thread::sleep(Duration::from_millis(if animated { 66 } else { 250 }));
    }
}

fn has_sessions() -> bool {
    std::fs::read_dir(state::home().join("sessions"))
        .map(|mut d| d.next().is_some())
        .unwrap_or(false)
}
