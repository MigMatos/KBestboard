use crate::platform::{Handle, wide};
use windows::{
    Win32::{Media::Audio::*, System::Com::*},
    core::PCWSTR,
};
pub struct Audio {
    client: IAudioClient,
    capture: IAudioCaptureClient,
    format: Format,
    event: Handle,
    history: [f32; 1024],
    head: usize,
    sample_rate: f32,
}
struct Format {
    channels: usize,
    stride: usize,
    bits: u16,
    float: bool,
}
pub fn devices() -> anyhow::Result<Vec<String>> {
    unsafe {
        let e: IMMDeviceEnumerator = CoCreateInstance(&MMDeviceEnumerator, None, CLSCTX_ALL)?;
        let collection = e.EnumAudioEndpoints(eRender, DEVICE_STATE_ACTIVE)?;
        let mut out = vec![];
        for i in 0..collection.GetCount()? {
            let d = collection.Item(i)?;
            let id = d.GetId()?;
            let s = id.to_string()?;
            CoTaskMemFree(Some(id.0.cast()));
            out.push(s);
        }
        Ok(out)
    }
}
#[windows_core::implement(IActivateAudioInterfaceCompletionHandler)]
struct Activation(usize);
impl IActivateAudioInterfaceCompletionHandler_Impl for Activation_Impl {
    fn ActivateCompleted(
        &self,
        _: windows_core::Ref<IActivateAudioInterfaceAsyncOperation>,
    ) -> windows_core::Result<()> {
        unsafe {
            windows::Win32::System::Threading::SetEvent(windows::Win32::Foundation::HANDLE(
                self.0 as _,
            ))
        }
    }
}
pub fn process_for(executable: &str) -> Option<u32> {
    use windows::Win32::System::Diagnostics::ToolHelp::*;
    unsafe {
        let snapshot = Handle(CreateToolhelp32Snapshot(TH32CS_SNAPPROCESS, 0).ok()?);
        let mut entry = PROCESSENTRY32W {
            dwSize: std::mem::size_of::<PROCESSENTRY32W>() as u32,
            ..Default::default()
        };
        let name = std::path::Path::new(executable)
            .file_name()?
            .to_string_lossy()
            .to_lowercase();
        let mut more = Process32FirstW(snapshot.0, &mut entry).is_ok();
        while more {
            let len = entry.szExeFile.iter().position(|c| *c == 0).unwrap_or(260);
            if String::from_utf16_lossy(&entry.szExeFile[..len]).to_lowercase() == name
                && crate::ipc::Peer::for_pid(entry.th32ProcessID)
                    .is_ok_and(|p| p.executable.eq_ignore_ascii_case(executable))
            {
                return Some(entry.th32ProcessID);
            }
            more = Process32NextW(snapshot.0, &mut entry).is_ok();
        }
        None
    }
}
fn process_client(pid: u32) -> anyhow::Result<IAudioClient> {
    use windows::Win32::System::{Com::StructuredStorage::*, Threading::*, Variant::VT_BLOB};
    unsafe {
        let mut params = AUDIOCLIENT_ACTIVATION_PARAMS {
            ActivationType: AUDIOCLIENT_ACTIVATION_TYPE_PROCESS_LOOPBACK,
            Anonymous: AUDIOCLIENT_ACTIVATION_PARAMS_0 {
                ProcessLoopbackParams: AUDIOCLIENT_PROCESS_LOOPBACK_PARAMS {
                    TargetProcessId: pid,
                    ProcessLoopbackMode: PROCESS_LOOPBACK_MODE_INCLUDE_TARGET_PROCESS_TREE,
                },
            },
        };
        // The blob points at `params` on this stack frame; PropVariantClear would free it.
        let mut variant = std::mem::ManuallyDrop::new(PROPVARIANT::default());
        let inner = &mut *variant.Anonymous.Anonymous;
        inner.vt = VT_BLOB;
        inner.Anonymous.blob = BLOB {
            cbSize: std::mem::size_of::<AUDIOCLIENT_ACTIVATION_PARAMS>() as u32,
            pBlobData: (&mut params as *mut AUDIOCLIENT_ACTIVATION_PARAMS).cast(),
        };
        let done = Handle(CreateEventW(None, true, false, None)?);
        let handler: IActivateAudioInterfaceCompletionHandler =
            Activation(done.0.0 as usize).into();
        let operation = ActivateAudioInterfaceAsync(
            VIRTUAL_AUDIO_DEVICE_PROCESS_LOOPBACK,
            &<IAudioClient as windows_core::Interface>::IID,
            Some(&*variant),
            &handler,
        )?;
        anyhow::ensure!(
            WaitForSingleObject(done.0, 3000) == windows::Win32::Foundation::WAIT_OBJECT_0,
            "La captura del proceso no respondió"
        );
        let mut result = windows_core::HRESULT(0);
        let mut unknown = None;
        operation.GetActivateResult(&mut result, &mut unknown)?;
        result.ok()?;
        Ok(windows_core::Interface::cast(&unknown.ok_or_else(
            || anyhow::anyhow!("Captura de proceso sin cliente"),
        )?)?)
    }
}
impl Audio {
    pub fn open(id: &str, application: &str) -> anyhow::Result<Self> {
        unsafe {
            let process = if application.is_empty() {
                None
            } else {
                let pid = process_for(application)
                    .ok_or_else(|| anyhow::anyhow!("Aplicación de audio cerrada"))?;
                Some(process_client(pid)?)
            };
            let (client, f, owned) = if let Some(client) = process {
                let f = Box::into_raw(Box::new(WAVEFORMATEX {
                    wFormatTag: 1,
                    nChannels: 2,
                    nSamplesPerSec: 48000,
                    nAvgBytesPerSec: 48000 * 4,
                    nBlockAlign: 4,
                    wBitsPerSample: 16,
                    cbSize: 0,
                }));
                (client, f, true)
            } else {
                let e: IMMDeviceEnumerator =
                    CoCreateInstance(&MMDeviceEnumerator, None, CLSCTX_ALL)?;
                let d = if id.is_empty() {
                    e.GetDefaultAudioEndpoint(eRender, eConsole)?
                } else {
                    let id = wide(id);
                    e.GetDevice(PCWSTR(id.as_ptr()))?
                };
                let client: IAudioClient = d.Activate(CLSCTX_ALL, None)?;
                let f = client.GetMixFormat()?;
                (client, f, false)
            };
            let wf = *f;
            let is_float = if wf.wFormatTag == 0xfffe {
                (*(f as *const WAVEFORMATEXTENSIBLE)).SubFormat.data1 == 3
            } else {
                wf.wFormatTag == 3
            };
            let format = Format {
                channels: wf.nChannels as usize,
                stride: wf.nBlockAlign as usize,
                bits: wf.wBitsPerSample,
                float: is_float,
            };
            let init = client.Initialize(
                AUDCLNT_SHAREMODE_SHARED,
                AUDCLNT_STREAMFLAGS_LOOPBACK
                    | AUDCLNT_STREAMFLAGS_EVENTCALLBACK
                    | if owned {
                        AUDCLNT_STREAMFLAGS_AUTOCONVERTPCM
                    } else {
                        0
                    },
                if owned { 200_000 } else { 1_000_000 },
                0,
                f,
                None,
            );
            if owned {
                drop(Box::from_raw(f));
            } else {
                CoTaskMemFree(Some(f.cast()));
            }
            init?;
            anyhow::ensure!(
                format.channels > 0
                    && format.channels <= 32
                    && [16, 24, 32].contains(&format.bits)
                    && format.stride >= format.channels * (format.bits as usize / 8),
                "Formato de audio no compatible"
            );
            anyhow::ensure!(
                !format.float || format.bits == 32,
                "Formato flotante no compatible"
            );
            let event = Handle(windows::Win32::System::Threading::CreateEventW(
                None, false, false, None,
            )?);
            client.SetEventHandle(event.0)?;
            let capture = client.GetService::<IAudioCaptureClient>()?;
            client.Start()?;
            Ok(Self {
                client,
                capture,
                format,
                event,
                history: [0.; 1024],
                head: 0,
                sample_rate: wf.nSamplesPerSec as f32,
            })
        }
    }
    pub fn read(&mut self) -> anyhow::Result<(f32, [f32; 16])> {
        unsafe {
            let _ = windows::Win32::System::Threading::WaitForSingleObject(self.event.0, 0);
            while self.capture.GetNextPacketSize()? > 0 {
                let mut ptr = std::ptr::null_mut();
                let mut frames = 0;
                let mut flags = 0;
                self.capture
                    .GetBuffer(&mut ptr, &mut frames, &mut flags, None, None)?;
                if flags & AUDCLNT_BUFFERFLAGS_SILENT.0 as u32 != 0 {
                    for _ in 0..frames {
                        self.history[self.head] = 0.;
                        self.head = (self.head + 1) % 1024;
                    }
                } else if !ptr.is_null() {
                    let bytes =
                        std::slice::from_raw_parts(ptr, frames as usize * self.format.stride);
                    let bps = self.format.bits as usize / 8;
                    for frame in bytes.chunks_exact(self.format.stride) {
                        let mut v = 0.;
                        for ch in 0..self.format.channels {
                            let s = &frame[ch * bps..ch * bps + bps];
                            v += if self.format.float {
                                f32::from_le_bytes(s.try_into().unwrap())
                            } else {
                                match bps {
                                    2 => i16::from_le_bytes(s.try_into().unwrap()) as f32 / 32768.,
                                    3 => {
                                        ((s[0] as i32)
                                            | ((s[1] as i32) << 8)
                                            | ((s[2] as i32) << 16))
                                            .wrapping_shl(8)
                                            as f32
                                            / 2147483648.
                                    }
                                    _ => {
                                        i32::from_le_bytes(s.try_into().unwrap()) as f32
                                            / 2147483648.
                                    }
                                }
                            };
                        }
                        v /= self.format.channels as f32;
                        self.history[self.head] = if v.is_finite() { v.clamp(-1., 1.) } else { 0. };
                        self.head = (self.head + 1) % 1024;
                    }
                }
                self.capture.ReleaseBuffer(frames)?;
            }
            let mut samples = [0.; 1024];
            for (i, v) in samples.iter_mut().enumerate() {
                *v = self.history[(self.head + i) % 1024];
            }
            Ok(analyze(&samples, self.sample_rate))
        }
    }
}
impl Drop for Audio {
    fn drop(&mut self) {
        unsafe {
            let _ = self.client.Stop();
        }
    }
}
pub fn analyze(samples: &[f32; 1024], rate: f32) -> (f32, [f32; 16]) {
    let rms = (samples.iter().map(|s| s * s).sum::<f32>() / 1024.).sqrt();
    let mut re = [0.; 1024];
    let mut im = [0.; 1024];
    for (i, sample) in samples.iter().enumerate() {
        let j = i.reverse_bits() >> (usize::BITS - 10);
        re[j] = sample * (0.5 - 0.5 * (std::f32::consts::TAU * i as f32 / 1023.).cos());
    }
    let mut size = 2;
    while size <= 1024 {
        for start in (0..1024).step_by(size) {
            for j in 0..size / 2 {
                let a = -std::f32::consts::TAU * j as f32 / size as f32;
                let p = start + j;
                let q = p + size / 2;
                let tr = re[q] * a.cos() - im[q] * a.sin();
                let ti = re[q] * a.sin() + im[q] * a.cos();
                re[q] = re[p] - tr;
                im[q] = im[p] - ti;
                re[p] += tr;
                im[p] += ti;
            }
        }
        size *= 2;
    }
    let mut bands = [0f32; 16];
    for (i, v) in bands.iter_mut().enumerate() {
        let lo = (40. * (500f32).powf(i as f32 / 16.) / rate * 1024.).floor() as usize;
        let hi = (40. * 500f32.powf((i + 1) as f32 / 16.) / rate * 1024.).ceil() as usize;
        for j in lo.max(1)..hi.max(lo + 1).min(512) {
            *v = v.max((re[j] * re[j] + im[j] * im[j]).sqrt() / 128.);
        }
        *v = v.sqrt().clamp(0., 1.);
    }
    ((rms * 4.).clamp(0., 1.), bands)
}
#[cfg(test)]
mod tests {
    #[test]
    fn spectrum_tracks_tone() {
        let mut x = [0.; 1024];
        for (i, v) in x.iter_mut().enumerate() {
            *v = (std::f32::consts::TAU * 1000. * i as f32 / 48000.).sin() * 0.5;
        }
        let (level, b) = super::analyze(&x, 48000.);
        assert!(level > 0.5);
        let peak = b
            .iter()
            .enumerate()
            .max_by(|a, b| a.1.total_cmp(b.1))
            .unwrap()
            .0;
        assert!((7..=9).contains(&peak));
        assert_eq!(super::analyze(&[0.; 1024], 48000.).0, 0.);
    }
}
