//! Receive session display notifications. Never controls display power.
use std::sync::atomic::{AtomicBool, AtomicI32, AtomicU32, Ordering};
use windows::{
    Win32::{
        Foundation::*,
        System::{LibraryLoader::*, Power::*, SystemInformation::*},
        UI::WindowsAndMessaging::*,
    },
    core::{GUID, w},
};
const SESSION_DISPLAY: GUID = GUID::from_u128(0x2b84c20e_ad23_4ddf_93db_05ffbd7efca5);
static DISPLAY: AtomicU32 = AtomicU32::new(1);
static OVERRIDE: AtomicI32 = AtomicI32::new(-1);
static READY: AtomicBool = AtomicBool::new(false);
pub fn is_off() -> bool {
    let v = OVERRIDE.load(Ordering::Relaxed);
    if v < 0 {
        DISPLAY.load(Ordering::Relaxed) == 0
    } else {
        v == 0
    }
}
pub fn status() -> serde_json::Value {
    serde_json::json!({"listener_ready":READY.load(Ordering::Relaxed),"off":is_off(),"simulated":OVERRIDE.load(Ordering::Relaxed)>=0,"system_state":DISPLAY.load(Ordering::Relaxed)})
}
pub fn test_override(value: Option<bool>) {
    OVERRIDE.store(
        value.map_or(-1, |off| if off { 0 } else { 1 }),
        Ordering::Relaxed,
    );
}
pub fn clock() -> [u8; 3] {
    let t = unsafe { GetLocalTime() };
    [t.wHour as u8, t.wMinute as u8, t.wSecond as u8]
}
unsafe extern "system" fn procedure(w: HWND, m: u32, p: WPARAM, l: LPARAM) -> LRESULT {
    unsafe {
        if m == WM_POWERBROADCAST && p.0 as u32 == PBT_POWERSETTINGCHANGE && l.0 != 0 {
            let setting = &*(l.0 as *const POWERBROADCAST_SETTING);
            if setting.PowerSetting == SESSION_DISPLAY && setting.DataLength == 4 {
                let v = std::ptr::read_unaligned(setting.Data.as_ptr().cast::<u32>());
                if v <= 2 {
                    DISPLAY.store(v, Ordering::Relaxed);
                }
            }
            return LRESULT(1);
        }
        DefWindowProcW(w, m, p, l)
    }
}
pub fn start_listener() {
    std::thread::spawn(|| unsafe {
        let Ok(h) = GetModuleHandleW(None) else {
            return;
        };
        let class = w!("K500DisplayNotifications");
        let wc = WNDCLASSW {
            hInstance: h.into(),
            lpszClassName: class,
            lpfnWndProc: Some(procedure),
            ..Default::default()
        };
        if RegisterClassW(&wc) == 0 {
            return;
        }
        let Ok(hwnd) = CreateWindowExW(
            WINDOW_EX_STYLE(0),
            class,
            w!("K500 display observer"),
            WINDOW_STYLE(0),
            0,
            0,
            0,
            0,
            None,
            None,
            Some(h.into()),
            None,
        ) else {
            return;
        };
        let Ok(notification) = RegisterPowerSettingNotification(
            HANDLE(hwnd.0),
            &SESSION_DISPLAY,
            DEVICE_NOTIFY_WINDOW_HANDLE,
        ) else {
            let _ = DestroyWindow(hwnd);
            return;
        };
        READY.store(true, Ordering::Relaxed);
        let mut msg = MSG::default();
        while GetMessageW(&mut msg, None, 0, 0).0 > 0 {
            let _ = TranslateMessage(&msg);
            DispatchMessageW(&msg);
        }
        READY.store(false, Ordering::Relaxed);
        let _ = UnregisterPowerSettingNotification(notification);
        let _ = DestroyWindow(hwnd);
    });
}
