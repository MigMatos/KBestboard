use k500_core::model::{CaptureSettings, Color};
use windows::{
    Win32::{
        Foundation::*,
        Graphics::{
            Direct3D::*,
            Direct3D11::*,
            Dxgi::{Common::*, *},
            Gdi::*,
        },
        UI::WindowsAndMessaging::GetForegroundWindow,
    },
    core::Interface,
};
pub struct Video {
    device: ID3D11Device,
    ctx: ID3D11DeviceContext,
    dup: Option<IDXGIOutputDuplication>,
    window: Option<WindowCapture>,
    output: ID3D11Texture2D,
    stage: ID3D11Texture2D,
    uav: ID3D11UnorderedAccessView,
    shader: ID3D11ComputeShader,
    constants: ID3D11Buffer,
    source: Option<ID3D11Texture2D>,
    srv: Option<ID3D11ShaderResourceView>,
    source_size: (u32, u32),
    rotation: u32,
    pub monitor: isize,
    fullscreen: Option<isize>,
    mode_checked: std::time::Instant,
}
/// Monitor fully covered by the window, if any. Capturing such a window with
/// Windows Graphics Capture hides the game's own cursor, so it is captured
/// through desktop duplication of that monitor instead.
fn fullscreen_monitor(hwnd: HWND) -> Option<isize> {
    use windows::Win32::UI::WindowsAndMessaging::GetWindowRect;
    unsafe {
        let mut rect = RECT::default();
        GetWindowRect(hwnd, &mut rect).ok()?;
        let monitor = MonitorFromWindow(hwnd, MONITOR_DEFAULTTONEAREST);
        let mut info = MONITORINFO {
            cbSize: std::mem::size_of::<MONITORINFO>() as u32,
            ..Default::default()
        };
        GetMonitorInfoW(monitor, &mut info).ok().ok()?;
        let m = info.rcMonitor;
        (rect.left <= m.left
            && rect.top <= m.top
            && rect.right >= m.right
            && rect.bottom >= m.bottom)
            .then_some(monitor.0 as isize)
    }
}
fn application_fullscreen(settings: &CaptureSettings) -> Option<isize> {
    if settings.application.is_empty() {
        return None;
    }
    find_window(&settings.application, settings.application_foreground_only)
        .and_then(fullscreen_monitor)
}
pub fn monitor_for_foreground() -> isize {
    unsafe { MonitorFromWindow(GetForegroundWindow(), MONITOR_DEFAULTTONEAREST).0 as isize }
}
pub fn session_available() -> bool {
    use windows::Win32::System::StationsAndDesktops::*;
    unsafe {
        if let Ok(d) = OpenInputDesktop(DESKTOP_CONTROL_FLAGS(0), false, DESKTOP_READOBJECTS) {
            let _ = CloseDesktop(d);
            true
        } else {
            false
        }
    }
}
pub fn monitors() -> anyhow::Result<Vec<String>> {
    unsafe {
        let f: IDXGIFactory1 = CreateDXGIFactory1()?;
        let mut result = vec![];
        for a in 0..16 {
            let Ok(adapter) = f.EnumAdapters1(a) else {
                break;
            };
            for o in 0..16 {
                let Ok(output) = adapter.EnumOutputs(o) else {
                    break;
                };
                let d = output.GetDesc()?;
                if d.AttachedToDesktop.as_bool() {
                    result.push(crate::platform::text(&d.DeviceName));
                }
            }
        }
        Ok(result)
    }
}
impl Video {
    pub fn aspect(&self) -> f32 {
        let (w, h) = self.source_size;
        if self.rotation == 2 || self.rotation == 4 {
            h as f32 / w.max(1) as f32
        } else {
            w as f32 / h.max(1) as f32
        }
    }
    pub fn open(settings: &CaptureSettings) -> anyhow::Result<Self> {
        unsafe {
            let factory: IDXGIFactory1 = CreateDXGIFactory1()?;
            let fullscreen = application_fullscreen(settings);
            let wanted = if let Some(monitor) = fullscreen {
                monitor
            } else if settings.application.is_empty() && settings.follow_active_monitor {
                monitor_for_foreground()
            } else {
                0
            };
            let window_mode = !settings.application.is_empty() && fullscreen.is_none();
            let mut index = 0;
            for a in 0..16 {
                let Ok(adapter) = factory.EnumAdapters1(a) else {
                    break;
                };
                for o in 0..16 {
                    let Ok(out) = adapter.EnumOutputs(o) else {
                        break;
                    };
                    let desc = out.GetDesc()?;
                    if !desc.AttachedToDesktop.as_bool() {
                        continue;
                    }
                    let selected = if window_mode {
                        index == 0
                    } else if wanted != 0 {
                        desc.Monitor.0 as isize == wanted
                    } else {
                        index == settings.monitor
                    };
                    index += 1;
                    if !selected {
                        continue;
                    }
                    let mut device = None;
                    let mut ctx = None;
                    D3D11CreateDevice(
                        &adapter,
                        D3D_DRIVER_TYPE_UNKNOWN,
                        HMODULE::default(),
                        D3D11_CREATE_DEVICE_BGRA_SUPPORT,
                        Some(&[D3D_FEATURE_LEVEL_11_0]),
                        D3D11_SDK_VERSION,
                        Some(&mut device),
                        None,
                        Some(&mut ctx),
                    )?;
                    let device = device.unwrap();
                    let ctx = ctx.unwrap();
                    let window = if !window_mode {
                        None
                    } else {
                        Some(WindowCapture::open(&device, settings)?)
                    };
                    let dup = if window.is_some() {
                        None
                    } else {
                        Some(out.cast::<IDXGIOutput1>()?.DuplicateOutput(&device)?)
                    };
                    let desc2 = D3D11_TEXTURE2D_DESC {
                        Width: 32,
                        Height: 12,
                        MipLevels: 1,
                        ArraySize: 1,
                        Format: DXGI_FORMAT_R32G32B32A32_FLOAT,
                        SampleDesc: DXGI_SAMPLE_DESC {
                            Count: 1,
                            Quality: 0,
                        },
                        Usage: D3D11_USAGE_DEFAULT,
                        BindFlags: D3D11_BIND_UNORDERED_ACCESS.0 as u32,
                        ..Default::default()
                    };
                    let mut output = None;
                    device.CreateTexture2D(&desc2, None, Some(&mut output))?;
                    let output = output.unwrap();
                    let mut uav = None;
                    device.CreateUnorderedAccessView(&output, None, Some(&mut uav))?;
                    let sd = D3D11_TEXTURE2D_DESC {
                        Usage: D3D11_USAGE_STAGING,
                        BindFlags: 0,
                        CPUAccessFlags: D3D11_CPU_ACCESS_READ.0 as u32,
                        ..desc2
                    };
                    let mut stage = None;
                    device.CreateTexture2D(&sd, None, Some(&mut stage))?;
                    let mut shader = None;
                    device.CreateComputeShader(
                        include_bytes!("../../../assets/downsample.cso"),
                        None,
                        Some(&mut shader),
                    )?;
                    let bd = D3D11_BUFFER_DESC {
                        ByteWidth: 32,
                        Usage: D3D11_USAGE_DEFAULT,
                        BindFlags: D3D11_BIND_CONSTANT_BUFFER.0 as u32,
                        ..Default::default()
                    };
                    let mut constants = None;
                    device.CreateBuffer(&bd, None, Some(&mut constants))?;
                    return Ok(Self {
                        device,
                        ctx,
                        dup,
                        window,
                        output,
                        stage: stage.unwrap(),
                        uav: uav.unwrap(),
                        shader: shader.unwrap(),
                        constants: constants.unwrap(),
                        source: None,
                        srv: None,
                        source_size: (0, 0),
                        rotation: desc.Rotation.0 as u32,
                        monitor: desc.Monitor.0 as isize,
                        fullscreen,
                        mode_checked: std::time::Instant::now(),
                    });
                }
            }
            anyhow::bail!("Monitor no disponible")
        }
    }
    pub fn capture(&mut self, settings: &CaptureSettings) -> anyhow::Result<Option<Vec<Color>>> {
        if !settings.application.is_empty() && self.mode_checked.elapsed().as_millis() >= 1000 {
            self.mode_checked = std::time::Instant::now();
            anyhow::ensure!(
                application_fullscreen(settings) == self.fullscreen,
                "La aplicación cambió entre ventana y pantalla completa"
            );
        }
        unsafe {
            if let Some(window) = &mut self.window {
                let Some((texture, frame)) = window.next(settings)? else {
                    return Ok(None);
                };
                let result = self.sample_texture(&texture, settings, 0);
                frame.Close()?;
                return result;
            }
            let dup = self
                .dup
                .clone()
                .ok_or_else(|| anyhow::anyhow!("Missing capture source"))?;
            let mut info = DXGI_OUTDUPL_FRAME_INFO::default();
            let mut resource = None;
            if let Err(e) = dup.AcquireNextFrame(0, &mut info, &mut resource) {
                if e.code() == DXGI_ERROR_WAIT_TIMEOUT {
                    return Ok(None);
                }
                return Err(e.into());
            }
            let result = (|| -> anyhow::Result<Option<Vec<Color>>> {
                anyhow::ensure!(
                    !info.ProtectedContentMaskedOut.as_bool(),
                    "Contenido protegido; captura suspendida"
                );
                let texture = resource
                    .ok_or_else(|| anyhow::anyhow!("Captura vacía"))?
                    .cast::<ID3D11Texture2D>()?;
                self.sample_texture(&texture, settings, self.rotation)
            })();
            let release = dup.ReleaseFrame();
            release?;
            result
        }
    }
    fn sample_texture(
        &mut self,
        texture: &ID3D11Texture2D,
        settings: &CaptureSettings,
        rotation: u32,
    ) -> anyhow::Result<Option<Vec<Color>>> {
        unsafe {
            let mut desc = D3D11_TEXTURE2D_DESC::default();
            texture.GetDesc(&mut desc);
            if self.source_size != (desc.Width, desc.Height) {
                let d = D3D11_TEXTURE2D_DESC {
                    Usage: D3D11_USAGE_DEFAULT,
                    BindFlags: D3D11_BIND_SHADER_RESOURCE.0 as u32,
                    CPUAccessFlags: 0,
                    MiscFlags: 0,
                    ..desc
                };
                let mut source = None;
                self.device.CreateTexture2D(&d, None, Some(&mut source))?;
                let mut srv = None;
                self.device.CreateShaderResourceView(
                    source.as_ref().unwrap(),
                    None,
                    Some(&mut srv),
                )?;
                self.source = source;
                self.srv = srv;
                self.source_size = (desc.Width, desc.Height);
            }
            self.ctx
                .CopyResource(self.source.as_ref().unwrap(), texture);
            let crop = settings.region.unwrap_or([0., 0., 1., 1.]);
            let params = [
                crop[0],
                crop[1],
                crop[2],
                crop[3],
                desc.Width as f32,
                desc.Height as f32,
                rotation as f32,
                0.,
            ];
            self.ctx
                .UpdateSubresource(&self.constants, 0, None, params.as_ptr().cast(), 0, 0);
            self.ctx
                .CSSetConstantBuffers(0, Some(&[Some(self.constants.clone())]));
            self.ctx.CSSetShader(&self.shader, None);
            self.ctx
                .CSSetShaderResources(0, Some(std::slice::from_ref(&self.srv)));
            self.ctx
                .CSSetUnorderedAccessViews(0, 1, Some([Some(self.uav.clone())].as_ptr()), None);
            self.ctx.Dispatch(4, 3, 1);
            self.ctx.CSSetShaderResources(0, Some(&[None]));
            self.ctx
                .CSSetUnorderedAccessViews(0, 1, Some([None].as_ptr()), None);
            self.ctx.CopyResource(&self.stage, &self.output);
            let mut mapped = D3D11_MAPPED_SUBRESOURCE::default();
            self.ctx
                .Map(&self.stage, 0, D3D11_MAP_READ, 0, Some(&mut mapped))?;
            let mut colors = Vec::with_capacity(384);
            for y in 0..12 {
                let row = std::slice::from_raw_parts(
                    (mapped.pData as *const u8)
                        .add(y * mapped.RowPitch as usize)
                        .cast::<f32>(),
                    32 * 4,
                );
                for p in row.as_chunks::<4>().0 {
                    colors.push([p[0].clamp(0., 1.), p[1].clamp(0., 1.), p[2].clamp(0., 1.)]);
                }
            }
            self.ctx.Unmap(&self.stage, 0);
            Ok(Some(colors))
        }
    }
}

struct WindowCapture {
    hwnd: isize,
    pool: windows::Graphics::Capture::Direct3D11CaptureFramePool,
    session: windows::Graphics::Capture::GraphicsCaptureSession,
    item: windows::Graphics::Capture::GraphicsCaptureItem,
    device: windows::Graphics::DirectX::Direct3D11::IDirect3DDevice,
    size: windows::Graphics::SizeInt32,
}
impl WindowCapture {
    fn open(device: &ID3D11Device, settings: &CaptureSettings) -> anyhow::Result<Self> {
        use windows::{
            Graphics::{Capture::*, DirectX::*},
            Win32::System::WinRT::{
                Direct3D11::CreateDirect3D11DeviceFromDXGIDevice,
                Graphics::Capture::IGraphicsCaptureItemInterop,
            },
        };
        anyhow::ensure!(
            GraphicsCaptureSession::IsSupported()?,
            "Window capture unavailable on this Windows version"
        );
        let hwnd = find_window(&settings.application, settings.application_foreground_only)
            .ok_or_else(|| anyhow::anyhow!("Application window not available"))?;
        unsafe {
            let mut pid = 0;
            windows::Win32::UI::WindowsAndMessaging::GetWindowThreadProcessId(hwnd, Some(&mut pid));
            anyhow::ensure!(
                windows::Win32::UI::WindowsAndMessaging::IsWindow(Some(hwnd)).as_bool()
                    && crate::ipc::Peer::for_pid(pid)
                        .is_ok_and(|p| p.executable.eq_ignore_ascii_case(&settings.application)),
                "Capture window changed before creation"
            );
            let factory: IGraphicsCaptureItemInterop =
                windows::core::factory::<GraphicsCaptureItem, IGraphicsCaptureItemInterop>()?;
            let item: GraphicsCaptureItem = factory.CreateForWindow(hwnd)?;
            let winrt: windows::Graphics::DirectX::Direct3D11::IDirect3DDevice =
                CreateDirect3D11DeviceFromDXGIDevice(&device.cast::<IDXGIDevice>()?)?.cast()?;
            let size = item.Size()?;
            let pool = Direct3D11CaptureFramePool::CreateFreeThreaded(
                &winrt,
                DirectXPixelFormat::B8G8R8A8UIntNormalized,
                2,
                size,
            )?;
            let session = pool.CreateCaptureSession(&item)?;
            let _ = session.SetIsCursorCaptureEnabled(false);
            session.StartCapture()?;
            Ok(Self {
                hwnd: hwnd.0 as isize,
                pool,
                session,
                item,
                device: winrt,
                size,
            })
        }
    }
    fn next(
        &mut self,
        settings: &CaptureSettings,
    ) -> anyhow::Result<
        Option<(
            ID3D11Texture2D,
            windows::Graphics::Capture::Direct3D11CaptureFrame,
        )>,
    > {
        use windows::Win32::{
            System::WinRT::Direct3D11::IDirect3DDxgiInterfaceAccess, UI::WindowsAndMessaging::*,
        };
        let hwnd = HWND(self.hwnd as *mut _);
        unsafe {
            anyhow::ensure!(
                IsWindow(Some(hwnd)).as_bool()
                    && IsWindowVisible(hwnd).as_bool()
                    && !IsIconic(hwnd).as_bool()
                    && (!settings.application_foreground_only || GetForegroundWindow() == hwnd),
                "Application not visible or not in foreground"
            );
        }
        let size = self.item.Size()?;
        anyhow::ensure!(
            size.Width > 0 && size.Height > 0,
            "Application has no capture content"
        );
        if size != self.size {
            self.pool.Recreate(
                &self.device,
                windows::Graphics::DirectX::DirectXPixelFormat::B8G8R8A8UIntNormalized,
                2,
                size,
            )?;
            self.size = size;
        }
        let Ok(frame) = self.pool.TryGetNextFrame() else {
            return Ok(None);
        };
        let surface = frame.Surface()?;
        let texture = unsafe {
            surface
                .cast::<IDirect3DDxgiInterfaceAccess>()?
                .GetInterface::<ID3D11Texture2D>()?
        };
        Ok(Some((texture, frame)))
    }
}
impl Drop for WindowCapture {
    fn drop(&mut self) {
        let _ = self.session.Close();
        let _ = self.pool.Close();
    }
}
fn find_window(path: &str, foreground_only: bool) -> Option<HWND> {
    use windows::Win32::UI::WindowsAndMessaging::*;
    fn matches(hwnd: HWND, path: &str) -> bool {
        unsafe {
            if !IsWindowVisible(hwnd).as_bool() || IsIconic(hwnd).as_bool() {
                return false;
            }
            let mut pid = 0;
            GetWindowThreadProcessId(hwnd, Some(&mut pid));
            crate::ipc::Peer::for_pid(pid).is_ok_and(|p| p.executable.eq_ignore_ascii_case(path))
        }
    }
    if foreground_only {
        let h = unsafe { GetForegroundWindow() };
        return matches(h, path).then_some(h);
    }
    struct Search<'a> {
        path: &'a str,
        hwnd: Option<HWND>,
    }
    unsafe extern "system" fn visit(hwnd: HWND, l: LPARAM) -> windows::core::BOOL {
        unsafe {
            let s = &mut *(l.0 as *mut Search<'_>);
            if matches(hwnd, s.path) {
                s.hwnd = Some(hwnd);
                false.into()
            } else {
                true.into()
            }
        }
    }
    let mut search = Search { path, hwnd: None };
    let _ = unsafe {
        EnumWindows(
            Some(visit),
            LPARAM((&mut search as *mut Search<'_>) as isize),
        )
    };
    search.hwnd
}
