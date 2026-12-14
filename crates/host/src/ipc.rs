use crate::platform::{Handle, wide};
use std::{
    io::{Read, Write},
    os::windows::io::{AsRawHandle, FromRawHandle},
    sync::{
        Arc,
        atomic::{AtomicUsize, Ordering},
    },
    time::{Duration, Instant},
};
use windows::{
    Win32::{
        Foundation::*,
        Security::{Authorization::*, *},
        Storage::FileSystem::*,
        System::{Pipes::*, Threading::*},
    },
    core::{HRESULT, PCWSTR, PWSTR},
};
pub fn user_sid() -> anyhow::Result<String> {
    unsafe {
        let mut token = HANDLE::default();
        OpenProcessToken(GetCurrentProcess(), TOKEN_QUERY, &mut token)?;
        let token = Handle(token);
        let mut len = 0;
        let _ = GetTokenInformation(token.0, TokenUser, None, 0, &mut len);
        let mut bytes = vec![0u64; (len as usize).div_ceil(8)];
        GetTokenInformation(
            token.0,
            TokenUser,
            Some(bytes.as_mut_ptr().cast()),
            len,
            &mut len,
        )?;
        let user = &*(bytes.as_ptr() as *const TOKEN_USER);
        let mut sid = PWSTR::null();
        ConvertSidToStringSidW(user.User.Sid, &mut sid)?;
        let s = sid.to_string()?;
        let _ = LocalFree(Some(HLOCAL(sid.0.cast())));
        Ok(s)
    }
}
fn logon_sid() -> anyhow::Result<String> {
    unsafe {
        let mut token = HANDLE::default();
        OpenProcessToken(GetCurrentProcess(), TOKEN_QUERY, &mut token)?;
        let token = Handle(token);
        let mut len = 0;
        let _ = GetTokenInformation(token.0, TokenGroups, None, 0, &mut len);
        let mut bytes = vec![0u64; (len as usize).div_ceil(8)];
        GetTokenInformation(
            token.0,
            TokenGroups,
            Some(bytes.as_mut_ptr().cast()),
            len,
            &mut len,
        )?;
        let groups = &*(bytes.as_ptr() as *const TOKEN_GROUPS);
        let entries =
            std::slice::from_raw_parts(groups.Groups.as_ptr(), groups.GroupCount as usize);
        const LOGON_ID_MASK: u32 = 0xC0000000;
        for group in entries {
            if group.Attributes & LOGON_ID_MASK == LOGON_ID_MASK {
                let mut sid = PWSTR::null();
                ConvertSidToStringSidW(group.Sid, &mut sid)?;
                let text = sid.to_string()?;
                let _ = LocalFree(Some(HLOCAL(sid.0.cast())));
                return Ok(text);
            }
        }
        anyhow::bail!("No se pudo determinar la sesión del usuario")
    }
}
const MAX: usize = 8 * 1024 * 1024;
fn transfer(file: &mut std::fs::File, data: &mut [u8], write: bool) -> anyhow::Result<()> {
    let deadline = Instant::now() + Duration::from_secs(3);
    let mut offset = 0;
    while offset < data.len() {
        let end = (offset + 16 * 1024).min(data.len());
        let result = if write {
            file.write(&data[offset..end])
        } else {
            file.read(&mut data[offset..end])
        };
        match result {
            // PIPE_NOWAIT may report success with zero bytes while the other side
            // is preparing its first packet. Broken pipes report an OS error.
            Ok(0) => {
                anyhow::ensure!(Instant::now() < deadline, "Tiempo de IPC agotado");
                std::thread::sleep(Duration::from_millis(2));
            }
            Ok(n) => offset += n,
            Err(e) if [Some(232), Some(535), Some(536)].contains(&e.raw_os_error()) => {
                anyhow::ensure!(Instant::now() < deadline, "Tiempo de IPC agotado");
                std::thread::sleep(Duration::from_millis(2));
            }
            Err(e) => return Err(e.into()),
        }
    }
    Ok(())
}
fn receive(f: &mut std::fs::File) -> anyhow::Result<serde_json::Value> {
    let mut header = [0u8; 4];
    transfer(f, &mut header, false)?;
    let size = u32::from_le_bytes(header) as usize;
    anyhow::ensure!(size > 0 && size <= MAX, "Mensaje demasiado grande");
    let mut data = vec![0; size];
    transfer(f, &mut data, false)?;
    Ok(serde_json::from_slice(&data)?)
}
fn send(f: &mut std::fs::File, v: &serde_json::Value) -> anyhow::Result<()> {
    let mut data = serde_json::to_vec(v)?;
    anyhow::ensure!(data.len() <= MAX, "Respuesta demasiado grande");
    transfer(f, &mut (data.len() as u32).to_le_bytes(), true)?;
    transfer(f, &mut data, true)
}
pub fn serve(
    name: String,
    sid: String,
    handler: Arc<dyn Fn(serde_json::Value, Peer) -> serde_json::Value + Send + Sync>,
) -> anyhow::Result<()> {
    unsafe {
        let name = wide(&format!(r"\\.\pipe\{name}"));
        // A restricted token must also pass its restricted-SID access check. The
        // logon SID is confined to this user session; never grant Everyone access.
        let logon = logon_sid()?;
        let sddl = wide(&format!("D:P(A;;GA;;;{sid})(A;;GA;;;{logon})"));
        let mut sd = PSECURITY_DESCRIPTOR::default();
        ConvertStringSecurityDescriptorToSecurityDescriptorW(
            PCWSTR(sddl.as_ptr()),
            SDDL_REVISION_1,
            &mut sd,
            None,
        )?;
        let security = SECURITY_ATTRIBUTES {
            nLength: std::mem::size_of::<SECURITY_ATTRIBUTES>() as u32,
            lpSecurityDescriptor: sd.0,
            bInheritHandle: false.into(),
        };
        let active = Arc::new(AtomicUsize::new(0));
        loop {
            let pipe = CreateNamedPipeW(
                PCWSTR(name.as_ptr()),
                PIPE_ACCESS_DUPLEX,
                PIPE_TYPE_BYTE | PIPE_READMODE_BYTE | PIPE_WAIT | PIPE_REJECT_REMOTE_CLIENTS,
                8,
                65536,
                65536,
                3000,
                Some(&security),
            );
            if pipe.is_invalid() {
                let _ = LocalFree(Some(HLOCAL(sd.0)));
                anyhow::bail!(
                    "No se pudo crear el canal local: {}",
                    windows::core::Error::from_thread()
                );
            }
            if let Err(e) = ConnectNamedPipe(pipe, None)
                && e.code() != HRESULT::from_win32(ERROR_PIPE_CONNECTED.0)
            {
                let _ = CloseHandle(pipe);
                continue;
            }
            while active.load(Ordering::Relaxed) >= 4 {
                std::thread::sleep(Duration::from_millis(2));
            }
            active.fetch_add(1, Ordering::Relaxed);
            let active = active.clone();
            let handler = handler.clone();
            let raw = pipe.0 as usize;
            std::thread::spawn(move || {
                let pipe = HANDLE(raw as *mut _);
                let mut file = std::fs::File::from_raw_handle(pipe.0);
                let mode = PIPE_READMODE_BYTE | PIPE_NOWAIT;
                let _ = SetNamedPipeHandleState(pipe, Some(&mode), None, None);
                let result = receive(&mut file);
                let response = match result {
                    Ok(v) => match Peer::from_pipe(pipe) {
                        Ok(peer) => handler(v, peer),
                        Err(e) => serde_json::json!({"ok":false,"error":e.to_string()}),
                    },
                    Err(e) => serde_json::json!({"ok":false,"error":e.to_string()}),
                };
                if send(&mut file, &response).is_ok() {
                    let mut ack = [0u8];
                    let _ = transfer(&mut file, &mut ack, false);
                }
                let _ = DisconnectNamedPipe(pipe);
                drop(file);
                active.fetch_sub(1, Ordering::Relaxed);
            });
        }
    }
}
pub fn request(name: &str, message: &serde_json::Value) -> anyhow::Result<serde_json::Value> {
    unsafe {
        let path = wide(&format!(r"\\.\pipe\{name}"));
        let handle = CreateFileW(
            PCWSTR(path.as_ptr()),
            GENERIC_READ.0 | GENERIC_WRITE.0,
            FILE_SHARE_MODE(0),
            None,
            OPEN_EXISTING,
            FILE_FLAGS_AND_ATTRIBUTES(0),
            None,
        )?;
        let mut f = std::fs::File::from_raw_handle(handle.0);
        let mode = PIPE_READMODE_BYTE | PIPE_NOWAIT;
        SetNamedPipeHandleState(HANDLE(f.as_raw_handle()), Some(&mode), None, None)?;
        send(&mut f, message)?;
        let r = receive(&mut f)?;
        transfer(&mut f, &mut [1], true)?;
        Ok(r)
    }
}

#[derive(Clone, Debug, serde::Serialize, PartialEq, Eq)]
pub struct Peer {
    pub pid: u32,
    pub created: u64,
    pub executable: String,
}
impl Peer {
    fn from_pipe(pipe: HANDLE) -> anyhow::Result<Self> {
        let mut pid = 0;
        unsafe {
            GetNamedPipeClientProcessId(pipe, &mut pid)?;
        }
        Self::for_pid(pid)
    }
    pub fn for_pid(pid: u32) -> anyhow::Result<Self> {
        unsafe {
            let h = Handle(OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, false, pid)?);
            let mut name = vec![0u16; 32768];
            let mut size = name.len() as u32;
            QueryFullProcessImageNameW(
                h.0,
                PROCESS_NAME_WIN32,
                PWSTR(name.as_mut_ptr()),
                &mut size,
            )?;
            let mut born = FILETIME::default();
            let mut exit = FILETIME::default();
            let mut kernel = FILETIME::default();
            let mut user = FILETIME::default();
            GetProcessTimes(h.0, &mut born, &mut exit, &mut kernel, &mut user)?;
            anyhow::ensure!(
                exit.dwLowDateTime == 0 && exit.dwHighDateTime == 0,
                "El proceso cliente ha terminado"
            );
            Ok(Self {
                pid,
                created: ((born.dwHighDateTime as u64) << 32) | born.dwLowDateTime as u64,
                executable: String::from_utf16_lossy(&name[..size as usize]),
            })
        }
    }
    pub fn alive(&self) -> bool {
        Self::for_pid(self.pid).is_ok_and(|p| p == *self)
    }
    pub fn internal(&self, host: &std::path::Path) -> bool {
        let path = std::path::Path::new(&self.executable);
        [
            Some(host.to_path_buf()),
            host.parent().map(|p| p.join("KBestboard.exe")),
        ]
        .into_iter()
        .flatten()
        .any(|p| {
            std::fs::canonicalize(p)
                .ok()
                .zip(std::fs::canonicalize(path).ok())
                .is_some_and(|(a, b)| a == b)
        })
    }
}
