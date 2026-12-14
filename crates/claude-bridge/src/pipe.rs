use std::{
    fs::File,
    io::{Read, Write},
    time::{Duration, Instant},
};
use windows::{
    Win32::{
        Foundation::{HLOCAL, LocalFree},
        Security::{Authorization::ConvertSidToStringSidW, *},
        System::{Pipes::WaitNamedPipeW, Threading::*},
    },
    core::{PCWSTR, PWSTR},
};

pub fn default_name() -> anyhow::Result<String> {
    unsafe {
        let mut token = Default::default();
        OpenProcessToken(GetCurrentProcess(), TOKEN_QUERY, &mut token)?;
        let mut len = 0;
        let _ = GetTokenInformation(token, TokenUser, None, 0, &mut len);
        let mut bytes = vec![0u64; (len as usize).div_ceil(8)];
        let filled = GetTokenInformation(
            token,
            TokenUser,
            Some(bytes.as_mut_ptr().cast()),
            len,
            &mut len,
        );
        let _ = windows::Win32::Foundation::CloseHandle(token);
        filled?;
        let user = &*(bytes.as_ptr() as *const TOKEN_USER);
        let mut sid = PWSTR::null();
        ConvertSidToStringSidW(user.User.Sid, &mut sid)?;
        let text = sid.to_string()?;
        let _ = LocalFree(Some(HLOCAL(sid.0.cast())));
        Ok(format!("K500Studio-{text}"))
    }
}

fn open(path: &str) -> anyhow::Result<File> {
    let deadline = Instant::now() + Duration::from_secs(3);
    loop {
        match File::options().read(true).write(true).open(path) {
            Ok(f) => return Ok(f),
            Err(e) if e.raw_os_error() == Some(231) && Instant::now() < deadline => {
                let wide: Vec<u16> = path.encode_utf16().chain([0]).collect();
                unsafe {
                    let _ = WaitNamedPipeW(PCWSTR(wide.as_ptr()), 250);
                }
            }
            Err(e) => return Err(e.into()),
        }
    }
}

pub fn request(name: &str, message: &serde_json::Value) -> anyhow::Result<serde_json::Value> {
    let mut pipe = open(&format!(r"\\.\pipe\{name}"))?;
    let body = serde_json::to_vec(message)?;
    pipe.write_all(&(body.len() as u32).to_le_bytes())?;
    pipe.write_all(&body)?;
    let mut header = [0u8; 4];
    pipe.read_exact(&mut header)?;
    let size = u32::from_le_bytes(header) as usize;
    anyhow::ensure!(size > 0 && size <= 8 * 1024 * 1024, "Respuesta inválida");
    let mut data = vec![0; size];
    pipe.read_exact(&mut data)?;
    let _ = pipe.write_all(&[1]);
    let response: serde_json::Value = serde_json::from_slice(&data)?;
    if response["ok"].as_bool() == Some(true) {
        Ok(response["result"].clone())
    } else {
        anyhow::bail!(
            "{}",
            response["error"].as_str().unwrap_or("Error del motor")
        )
    }
}
