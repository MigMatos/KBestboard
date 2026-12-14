use std::sync::{Arc, OnceLock};
use windows::{
    Win32::{
        Foundation::*,
        System::LibraryLoader::*,
        UI::{Shell::*, WindowsAndMessaging::*},
    },
    core::{PCWSTR, w},
};
static ACTION: OnceLock<Arc<dyn Fn(u32) + Send + Sync>> = OnceLock::new();
type Translator = Arc<dyn Fn(&str) -> String + Send + Sync>;
static LABELS: OnceLock<Translator> = OnceLock::new();
fn label(source: &str) -> Vec<u16> {
    crate::platform::wide(
        &LABELS
            .get()
            .map(|f| f(source))
            .unwrap_or_else(|| source.into()),
    )
}
const TRAY: u32 = WM_APP + 1;
unsafe extern "system" fn procedure(w: HWND, m: u32, p: WPARAM, l: LPARAM) -> LRESULT {
    unsafe {
        match m {
            TRAY => {
                if l.0 as u32 == WM_LBUTTONDBLCLK {
                    if let Some(a) = ACTION.get() {
                        a(1);
                    }
                } else if l.0 as u32 == WM_RBUTTONUP
                    && let Ok(menu) = CreatePopupMenu()
                {
                    let _ = AppendMenuW(
                        menu,
                        MF_STRING,
                        1,
                        PCWSTR(label("Open KBestboard").as_ptr()),
                    );
                    let _ =
                        AppendMenuW(menu, MF_STRING, 2, PCWSTR(label("Pause / resume").as_ptr()));
                    let _ = AppendMenuW(menu, MF_SEPARATOR, 0, PCWSTR::null());
                    let _ = AppendMenuW(
                        menu,
                        MF_STRING,
                        3,
                        PCWSTR(label("Exit background engine").as_ptr()),
                    );
                    let mut pt = POINT::default();
                    let _ = GetCursorPos(&mut pt);
                    let _ = SetForegroundWindow(w);
                    let id = TrackPopupMenu(
                        menu,
                        TPM_RETURNCMD | TPM_RIGHTBUTTON,
                        pt.x,
                        pt.y,
                        None,
                        w,
                        None,
                    )
                    .0 as u32;
                    if let Some(a) = ACTION.get() {
                        a(id);
                    }
                    let _ = DestroyMenu(menu);
                }
                LRESULT(0)
            }
            WM_DESTROY => {
                PostQuitMessage(0);
                LRESULT(0)
            }
            _ => DefWindowProcW(w, m, p, l),
        }
    }
}
pub fn run(labels: Translator, action: Arc<dyn Fn(u32) + Send + Sync>) -> anyhow::Result<()> {
    unsafe {
        let _ = ACTION.set(action);
        let _ = LABELS.set(labels);
        let h = GetModuleHandleW(None)?;
        let class = w!("K500StudioResident");
        let wc = WNDCLASSW {
            hInstance: h.into(),
            lpszClassName: class,
            lpfnWndProc: Some(procedure),
            ..Default::default()
        };
        RegisterClassW(&wc);
        let hwnd = CreateWindowExW(
            WINDOW_EX_STYLE(0),
            class,
            w!("KBestboard"),
            WINDOW_STYLE(0),
            0,
            0,
            0,
            0,
            None,
            None,
            Some(h.into()),
            None,
        )?;
        let icon_path = crate::platform::wide(
            &std::env::current_exe()?
                .parent()
                .unwrap()
                .join("KBestboard.ico")
                .to_string_lossy(),
        );
        let icon = LoadImageW(
            None,
            PCWSTR(icon_path.as_ptr()),
            IMAGE_ICON,
            16,
            16,
            LR_LOADFROMFILE,
        )
        .map(|h| HICON(h.0))
        .unwrap_or(LoadIconW(None, IDI_APPLICATION)?);
        let mut data = NOTIFYICONDATAW {
            cbSize: std::mem::size_of::<NOTIFYICONDATAW>() as u32,
            hWnd: hwnd,
            uID: 1,
            uFlags: NIF_MESSAGE | NIF_ICON | NIF_TIP,
            uCallbackMessage: TRAY,
            hIcon: icon,
            ..Default::default()
        };
        let tip = crate::platform::wide("KBestboard · perfiles e iluminación RGB");
        data.szTip[..tip.len()].copy_from_slice(&tip);
        let _ = Shell_NotifyIconW(NIM_ADD, &data);
        let mut msg = MSG::default();
        while GetMessageW(&mut msg, None, 0, 0).as_bool() {
            let _ = TranslateMessage(&msg);
            DispatchMessageW(&msg);
        }
        let _ = Shell_NotifyIconW(NIM_DELETE, &data);
        Ok(())
    }
}
