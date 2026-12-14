//! Read-only key events for lighting. Never injects, records text or suppresses a key.
use std::{
    collections::{BTreeSet, VecDeque},
    sync::{
        Mutex,
        atomic::{AtomicBool, Ordering},
    },
};
use windows::Win32::{Foundation::*, UI::WindowsAndMessaging::*};
static READY: AtomicBool = AtomicBool::new(false);
pub fn ready() -> bool {
    READY.load(Ordering::Relaxed)
}
static ENABLED: AtomicBool = AtomicBool::new(false);
static EVENTS: Mutex<VecDeque<(u16, bool)>> = Mutex::new(VecDeque::new());
static WAKE: std::sync::Condvar = std::sync::Condvar::new();
pub fn wait(timeout: std::time::Duration) {
    const COARSE: std::time::Duration = std::time::Duration::from_millis(17);
    let deadline = std::time::Instant::now() + timeout;
    if timeout > COARSE {
        let q = EVENTS.lock().unwrap();
        if !q.is_empty() {
            return;
        }
        let (q, _) = WAKE.wait_timeout(q, timeout - COARSE).unwrap();
        if !q.is_empty() {
            return;
        }
    }
    std::thread::sleep(deadline.saturating_duration_since(std::time::Instant::now()));
}
pub fn enabled(value: bool) {
    if ENABLED.swap(value, Ordering::Relaxed) != value {
        EVENTS.lock().unwrap().clear();
    }
}
pub fn test_event(vk: u16, down: bool) {
    let mut q = EVENTS.lock().unwrap();
    if q.len() < 256 {
        q.push_back((vk, down));
    }
}
pub fn drain() -> Vec<(u16, bool)> {
    EVENTS.lock().unwrap().drain(..).collect()
}
unsafe extern "system" fn hook(code: i32, w: WPARAM, l: LPARAM) -> LRESULT {
    unsafe {
        if code >= 0 && ENABLED.load(Ordering::Relaxed) && l.0 != 0 {
            let k = &*(l.0 as *const KBDLLHOOKSTRUCT);
            if !k.flags.contains(LLKHF_INJECTED) {
                let mut q = EVENTS.lock().unwrap();
                if q.len() >= 256 {
                    q.pop_front();
                }
                if [WM_KEYDOWN, WM_SYSKEYDOWN, WM_KEYUP, WM_SYSKEYUP].contains(&(w.0 as u32)) {
                    q.push_back((
                        k.vkCode as u16,
                        [WM_KEYDOWN, WM_SYSKEYDOWN].contains(&(w.0 as u32)),
                    ));
                    WAKE.notify_one();
                }
            }
        }
        CallNextHookEx(None, code, w, l)
    }
}
pub fn start() {
    std::thread::spawn(|| unsafe {
        let module = windows::Win32::System::LibraryLoader::GetModuleHandleW(None).ok();
        let Ok(h) = SetWindowsHookExW(WH_KEYBOARD_LL, Some(hook), module.map(Into::into), 0) else {
            return;
        };
        READY.store(true, Ordering::Relaxed);
        let mut msg = MSG::default();
        while GetMessageW(&mut msg, None, 0, 0).0 > 0 {
            let _ = TranslateMessage(&msg);
            DispatchMessageW(&msg);
        }
        let _ = UnhookWindowsHookEx(h);
        READY.store(false, Ordering::Relaxed);
    });
}
#[derive(Default)]
pub struct Reactive {
    down: BTreeSet<u16>,
    cooldown: std::collections::BTreeMap<String, f64>,
    pub runs: Vec<k500_core::automation::ActionRun>,
    profile: String,
}
impl Reactive {
    pub fn clear(&mut self) {
        self.down.clear();
        self.runs.clear();
    }
    pub fn update(
        &mut self,
        profile: &k500_core::model::Profile,
        now: f64,
        layout: &k500_core::layout::KeyboardLayout,
        events: &[(u16, bool)],
    ) {
        if self.profile != profile.id {
            self.runs.clear();
            self.down.clear();
            self.cooldown.clear();
            self.profile = profile.id.clone();
        }

        self.runs.retain(|r| {
            (now - r.at) * 1000. < (r.spec.delay_ms + r.spec.duration_ms) as f64
                && profile
                    .actions
                    .iter()
                    .any(|a| a.enabled && a.id == r.spec.id)
        });
        for &(vk, pressed) in events {
            let Some(key) = layout.keys.iter().find(|k| k.vk == vk) else {
                continue;
            };
            let was = self.down.clone();
            if pressed {
                if !self.down.insert(key.id) {
                    continue;
                }
            } else {
                self.down.remove(&key.id);
            }
            for a in profile.actions.iter().filter(|a| a.enabled) {
                let keys = if pressed { &self.down } else { &was };
                if (a.event == "press") != pressed
                    || (!a.keys.is_empty()
                        && (!a.keys.contains(&key.id) || !a.keys.iter().all(|k| keys.contains(k))))
                {
                    continue;
                }
                if self
                    .cooldown
                    .get(&a.id)
                    .is_some_and(|t| (now - t) * 1000. < a.cooldown_ms as f64)
                {
                    continue;
                }
                self.cooldown.insert(a.id.clone(), now);
                if self.runs.len() >= 32 {
                    self.runs.remove(0);
                }
                self.runs.push(k500_core::automation::ActionRun {
                    spec: a.clone(),
                    keys: if a.keys.is_empty() {
                        vec![key.id]
                    } else {
                        a.keys.clone()
                    },
                    at: now,
                });
            }
        }
    }
}
