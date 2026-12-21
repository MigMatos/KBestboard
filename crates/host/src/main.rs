#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]
mod api;
mod audio;
mod capture;
mod devlog;
mod engine;
mod input;
mod ipc;
mod layouts;
mod live;
mod locale;
mod music;
mod platform;
mod power;
mod reliability;
mod tray;
mod video;
use k500_core::{
    effects::LightingFrame, model::Config, profiles::Foreground, script::EffectManifest,
};
use serde_json::{Value, json};
use std::{
    collections::BTreeMap,
    io::Write,
    path::PathBuf,
    sync::{Arc, Mutex},
    time::{Duration, Instant},
};
use windows::Win32::System::Com::*;
struct Runtime {
    layouts: BTreeMap<String, k500_core::layout::KeyboardLayout>,
    api: api::Registry,
    config: Config,
    revision: u64,
    frame: LightingFrame,
    active: usize,
    active_profile_id: String,
    test_signals: bool,
    lighting_disabled: bool,
    rule: String,
    fg: Foreground,
    metrics: platform::Metrics,
    original: bool,
    audio_status: String,
    video_status: String,
    warning: Option<String>,
    scripts: BTreeMap<String, EffectManifest>,
    last_client: Instant,
    started: Instant,
    benchmark: bool,
    preview_plugins: k500_core::automation::PluginPolicy,
    preview_settings: k500_core::automation::ProfileSettings,
    preview_actions: Vec<k500_core::automation::ActionSpec>,
    preview_profile_id: String,
    preview: Option<k500_core::model::Scene>,
    preview_animation: Option<engine::PreviewAnimation>,
    live_preview: Option<live::Lease>,
    lighting: Option<Arc<music::Stream>>,
    lighting_epoch: u64,
    preview_fps: u32,
    capture_rates: engine::CaptureRates,
    transition_status: Option<k500_core::transitions::TransitionStatus>,
    audio_level: f32,
    dev: devlog::DevLog,
}
type Shared = Arc<Mutex<Runtime>>;
fn main() {
    if let Err(e) = run() {
        eprintln!("{e:#}");
        let base = std::env::current_exe()
            .ok()
            .and_then(|p| p.parent().map(|p| p.to_path_buf()))
            .unwrap_or_default();
        let _ = std::fs::write(base.join("startup-error.log"), format!("{e:#}"));
        std::process::exit(1);
    }
}
fn run() -> anyhow::Result<()> {
    let args: Vec<String> = std::env::args().collect();
    if args.iter().any(|a| a == "--capture-worker") {
        anyhow::ensure!(
            args.iter().any(|a| a == "--no-lighting"),
            "Capture worker requires --no-lighting"
        );
        return capture::worker();
    }
    let option = |name: &str| {
        args.iter()
            .position(|a| a == name)
            .and_then(|i| args.get(i + 1))
            .cloned()
    };
    if args.iter().any(|a| a == "--version") {
        println!("KBestboard {}", env!("CARGO_PKG_VERSION"));
        return Ok(());
    }
    if args.iter().any(|a| a == "--diagnose-devices") {
        anyhow::ensure!(
            args.iter().any(|a| a == "--no-lighting"),
            "Device diagnostics require --no-lighting"
        );
        let report = serde_json::to_string_pretty(&music::diagnose()?)?;
        if let Some(path) = option("--out") {
            std::fs::write(path, report)?;
        } else {
            println!("{report}");
        }
        return Ok(());
    }
    let base = std::env::current_exe()?.parent().unwrap().to_path_buf();
    let data = option("--data")
        .map(PathBuf::from)
        .unwrap_or_else(|| base.join("data"));
    let sid = ipc::user_sid()?;
    if args.iter().any(|a| a == "--calibrate-lighting") {
        anyhow::ensure!(
            !args.iter().any(|a| a == "--no-lighting"),
            "Calibración deshabilitada en una sesión sin salida física"
        );
        let report = music::calibrate()?;
        let output = option("--out")
            .map(PathBuf::from)
            .unwrap_or_else(|| PathBuf::from("device-calibration.json"));
        std::fs::write(output, serde_json::to_vec_pretty(&report)?)?;
        return Ok(());
    }
    let pipe = option("--pipe").unwrap_or_else(|| format!("K500Studio-{sid}"));
    let request = option("--request").or_else(|| {
        option("--request-file").map(|path| std::fs::read_to_string(path).unwrap_or_default())
    });
    if let Some(request) = request {
        let response = match serde_json::from_str(&request) {
            Ok(v) => ipc::request(&pipe, &v)?,
            Err(e) => {
                eprintln!("--request necesita JSON válido: {e}");
                std::process::exit(2);
            }
        };
        let output = serde_json::to_string_pretty(&response)?;
        if let Some(path) = option("--out") {
            std::fs::write(path, output)?;
        } else {
            println!("{output}");
        }
        return Ok(());
    }
    let mutex_name = platform::wide(&format!(r"Local\{pipe}"));
    let mutex = unsafe {
        windows::Win32::System::Threading::CreateMutexW(
            None,
            false,
            windows::core::PCWSTR(mutex_name.as_ptr()),
        )?
    };
    let _mutex = platform::Handle(mutex);
    if unsafe { windows::Win32::Foundation::GetLastError() }
        == windows::Win32::Foundation::ERROR_ALREADY_EXISTS
    {
        return Ok(());
    }
    std::fs::create_dir_all(&data)?;
    std::fs::create_dir_all(data.join("effects"))?;
    let config_path = data.join("config.json");
    devlog::install_panic_log(data.join("logs"));
    let capture_fault = option("--capture-test-fault");
    anyhow::ensure!(
        capture_fault.is_none()
            || (args.iter().any(|a| a == "--no-lighting")
                && args.iter().any(|a| a == "--test-signals")),
        "Capture fault injection requires isolated software test mode"
    );
    capture::init(data.join("logs"), capture_fault);
    let (config, warning) = k500_core::storage::load(&config_path)?;
    if !config_path.exists() {
        k500_core::storage::save(&config_path, &config)?;
    }
    let (scripts, script_errors) = load_scripts(&data.join("effects"));
    let available_layouts = layouts::load(&data.join("layouts"));
    let initial_key_count = layouts::selected(&config.settings, &available_layouts)
        .keys
        .len();
    let state = Arc::new(Mutex::new(Runtime {
        layouts: available_layouts,
        api: api::Registry::load(&data.join("permissions.json")),
        config,
        revision: 0,
        frame: LightingFrame {
            colors: vec![[0; 3]; initial_key_count],
            errors: script_errors,
        },
        active: 0,
        active_profile_id: "general".into(),
        test_signals: args.iter().any(|a| a == "--test-signals"),
        lighting_disabled: args.iter().any(|a| a == "--no-lighting"),
        rule: "General".into(),
        fg: Foreground::default(),
        metrics: Default::default(),
        original: platform::original_running(),
        audio_status: "Inactivo".into(),
        video_status: "Inactivo".into(),
        warning,
        scripts,
        last_client: Instant::now() - Duration::from_secs(10),
        started: Instant::now(),
        benchmark: args.iter().any(|a| a == "--benchmark"),
        preview_plugins: Default::default(),
        preview_settings: Default::default(),
        preview_actions: vec![],
        preview_profile_id: String::new(),
        preview: None,
        preview_animation: None,
        live_preview: None,
        lighting: None,
        lighting_epoch: 0,
        preview_fps: 60,
        capture_rates: Default::default(),
        transition_status: None,
        audio_level: 0.,
        dev: devlog::DevLog::new(data.join("logs")),
    }));
    let explicit_connect = args.iter().any(|a| a == "--connect-lighting");
    if !state.lock().unwrap().lighting_disabled
        && {
            let s = state.lock().unwrap();
            layouts::can_send(&s.config.settings, &s.layouts)
        }
        && (explicit_connect || state.lock().unwrap().config.settings.auto_connect_lighting)
    {
        match music::Stream::open() {
            Ok(stream) => state.lock().unwrap().lighting = Some(stream),
            Err(e) => {
                if explicit_connect {
                    return Err(e);
                }
                state.lock().unwrap().warning = Some(format!("Iluminación sin conectar: {e}"));
            }
        }
    }
    input::start();
    platform::start_foreground_listener();
    power::start_listener();
    let worker_state = state.clone();
    state.lock().unwrap().dev.write_line("host started");
    let worker = std::thread::Builder::new()
        .name("effects".into())
        .spawn(move || {
            if std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
                engine::run(worker_state.clone())
            }))
            .is_err()
            {
                let mut s = worker_state.lock().unwrap_or_else(|e| e.into_inner());
                if let Some(l) = s.lighting.take() {
                    l.stop();
                }
                s.warning = Some("Effect worker failed; restart the engine".into());
                worker_state.clear_poison();
                s.dev.write_line("effect worker failed; lighting stopped");
            }
        })?;
    let shared = state.clone();
    let path = config_path.clone();
    let effects_path = data.join("effects");
    let exe = std::env::current_exe()?;
    let handler_pipe = pipe.clone();
    let grants_path = data.join("permissions.json");
    let handler = Arc::new(move |req: Value, peer: ipc::Peer| {
        let started = Instant::now();
        let result = (|| {
            let internal = peer.internal(&exe) || {
                let s = shared.lock().unwrap();
                s.lighting_disabled && s.test_signals
            };
            if req["op"].as_str().is_some_and(|op| op.starts_with("api.")) {
                return api::dispatch(
                    &shared,
                    &path,
                    &grants_path,
                    &req,
                    &peer,
                    internal,
                    &handler_pipe,
                );
            }
            anyhow::ensure!(
                internal,
                "Usa api.authorize para solicitar acceso al teclado"
            );
            dispatch(&shared, &path, &effects_path, &exe, req.clone())
        })();
        let op = req["op"].as_str().unwrap_or("");
        if op.starts_with("api.") {
            let mut s = shared.lock().unwrap();
            let client = req["session"]
                .as_str()
                .and_then(|t| s.api.sessions.get(t))
                .map(|v| v.id.clone())
                .or_else(|| req["id"].as_str().map(String::from))
                .unwrap_or_else(|| devlog::short_exe(&peer.executable));
            let error = result.as_ref().err().map(|e| e.to_string());
            s.dev
                .record(&client, op, error.as_deref(), started.elapsed());
        } else if let Err(e) = &result {
            shared.lock().unwrap().dev.record(
                "editor",
                op,
                Some(&e.to_string()),
                started.elapsed(),
            );
        }
        match result {
            Ok(v) => json!({"ok":true,"result":v}),
            Err(e) => json!({"ok":false,"error":e.to_string()}),
        }
    });
    let ipc_state = state.clone();
    std::thread::spawn(move || {
        if let Err(e) = ipc::serve(pipe, sid, handler) {
            ipc_state
                .lock()
                .unwrap()
                .dev
                .write_line(&format!("IPC: {e}"));
        }
    });
    if let Some(seconds) = option("--duration").and_then(|s| s.parse::<u64>().ok()) {
        let output = option("--metrics")
            .map(PathBuf::from)
            .unwrap_or_else(|| data.join("metrics.jsonl"));
        let mut file = std::fs::File::create(output)?;
        for _ in 0..seconds {
            std::thread::sleep(Duration::from_secs(1));
            let s = state.lock().unwrap();
            writeln!(
                file,
                "{}",
                json!({"elapsed":s.started.elapsed().as_secs(),"metrics":s.metrics,"audio":s.audio_status,"video":s.video_status,"errors":s.frame.errors,"lighting":s.lighting.as_ref().map(|l|l.status()),"capture_rates":s.capture_rates,"capture_worker":capture::status(),"active_profile":s.active_profile_id,"transition":s.transition_status})
            )?;
        }
        return Ok(());
    }
    if args.iter().any(|a| a == "--headless") {
        let _ = worker.join();
    } else {
        let s = state.clone();
        let editor = base.join("KBestboard.exe");
        let labels_state = state.clone();
        tray::run(
            Arc::new(move |source| {
                locale::text(
                    &labels_state.lock().unwrap().config.settings.language,
                    source,
                )
            }),
            Arc::new(move |action| match action {
                1 => {
                    let _ = std::process::Command::new(&editor).spawn();
                }
                2 => {
                    let mut s = s.lock().unwrap();
                    s.config.settings.paused = !s.config.settings.paused;
                    s.revision += 1;
                }
                3 => {
                    let unsaved = s
                        .lock()
                        .unwrap()
                        .live_preview
                        .as_ref()
                        .is_some_and(|p| p.active() && p.unsaved);
                    if unsaved {
                        use windows::{Win32::UI::WindowsAndMessaging::*, core::w};
                        if unsafe {
                            MessageBoxW(
                                None,
                                w!(
                                    "Hay una prueba en vivo sin guardar. Los cambios están en el editor. ¿Salir del motor de todos modos?"
                                ),
                                w!("KBestboard · cambios sin guardar"),
                                MB_YESNO | MB_ICONWARNING,
                            )
                        } != IDYES
                        {
                            return;
                        }
                    }
                    std::process::exit(0)
                }
                _ => {}
            }),
        )?;
    }
    Ok(())
}
fn load_scripts(path: &std::path::Path) -> (BTreeMap<String, EffectManifest>, Vec<String>) {
    let mut scripts = BTreeMap::new();
    let mut errors = vec![];
    if let Ok(dir) = std::fs::read_dir(path) {
        for entry in dir.flatten().take(512) {
            let p = entry.path();
            if p.extension().is_none_or(|x| x != "json") {
                continue;
            }
            let result = (|| -> anyhow::Result<EffectManifest> {
                anyhow::ensure!(
                    entry.metadata()?.len() <= 128 * 1024,
                    "Paquete demasiado grande"
                );
                let m: EffectManifest = serde_json::from_slice(&std::fs::read(&p)?)?;
                m.validate()?;
                Ok(m)
            })();
            match result {
                Ok(m) => {
                    if scripts.contains_key(&m.id) {
                        errors.push(format!("ID de paquete duplicado: {}", m.id));
                    } else {
                        scripts.insert(m.id.clone(), m);
                    }
                }
                Err(e) => errors.push(format!(
                    "{}: {e}",
                    p.file_name().unwrap_or_default().to_string_lossy()
                )),
            }
        }
    }
    (scripts, errors)
}
fn validate_engines(c: &Config, scripts: &BTreeMap<String, EffectManifest>) -> anyhow::Result<()> {
    for p in c
        .profiles
        .iter()
        .chain(c.external_groups.iter().flat_map(|g| &g.profiles))
    {
        for t in [&p.entry, &p.exit] {
            if let Some(id) = t.effect.strip_prefix("script:") {
                anyhow::ensure!(
                    scripts.contains_key(id),
                    "Script de transición no disponible: {id}"
                );
            }
        }
        for l in p
            .scene
            .layers
            .iter()
            .chain(
                p.scene
                    .layers
                    .iter()
                    .flat_map(|l| &l.cycle_steps)
                    .flat_map(|s| &s.layers),
            )
            .chain(p.actions.iter().flat_map(|a| &a.layers))
        {
            anyhow::ensure!(
                k500_core::effects::ENGINES.iter().any(|e| e.0 == l.engine)
                    || l.engine
                        .strip_prefix("script:")
                        .is_some_and(|id| scripts.contains_key(id)),
                "Motor no disponible: {}",
                l.engine
            );
        }
    }
    Ok(())
}
fn dispatch(
    state: &Shared,
    path: &std::path::Path,
    effects_path: &std::path::Path,
    exe: &std::path::Path,
    req: Value,
) -> anyhow::Result<Value> {
    let op = req["op"].as_str().unwrap_or("");
    match op {
        "hello" => {
            let mut s = state.lock().unwrap();
            s.last_client = Instant::now();
            let capabilities = k500_core::transport::DeviceCapabilities {
                physical_output_enabled: s.lighting.as_ref().is_some_and(|l| l.status().connected),
                ..Default::default()
            };
            Ok(
                json!({"version":env!("CARGO_PKG_VERSION"),"config":s.config,"revision":s.revision,"layout":layouts::selected(&s.config.settings,&s.layouts),"layouts":s.layouts.values().collect::<Vec<_>>(),"catalog":k500_core::catalog::library(),"engines":k500_core::effects::ENGINES.as_slice(),"scripts":s.scripts.values().collect::<Vec<_>>(),"capabilities":capabilities,"features":{"live_preview":true,"automation_v11":true,"software_only":s.lighting_disabled},"verified_max_device_hz":music::VERIFIED_MAX_HZ}),
            )
        }
        "status" => {
            let preview_fps = req["preview_fps"].as_u64().unwrap_or(60);
            anyhow::ensure!(
                (1..=60).contains(&preview_fps),
                "Previsualización: 1 a 60 fps"
            );
            let preview = if req["preview_scene"].is_object() {
                let scene: k500_core::model::Scene =
                    serde_json::from_value(req["preview_scene"].clone())?;
                anyhow::ensure!(
                    scene.layers.len() <= 32
                        && scene.blackout.len() <= k500_core::layout::MAX_KEYS
                        && scene
                            .blackout
                            .iter()
                            .all(|id| (1..=k500_core::layout::MAX_KEYS as u16).contains(id)),
                    "Escena de vista previa inválida"
                );
                for l in &scene.layers {
                    k500_core::model::validate_layer(l)?;
                }
                Some(scene)
            } else {
                None
            };
            let mut s = state.lock().unwrap();
            let animation = if req["preview_animation"].is_object() {
                let a: engine::PreviewAnimation =
                    serde_json::from_value(req["preview_animation"].clone())?;
                a.validate()?;
                Some(a)
            } else {
                None
            };
            let preview_plugins: k500_core::automation::PluginPolicy = req
                .get("preview_plugins")
                .filter(|v| !v.is_null())
                .map(|v| serde_json::from_value(v.clone()))
                .transpose()?
                .unwrap_or_default();
            preview_plugins.validate()?;
            let preview_settings: k500_core::automation::ProfileSettings = req
                .get("preview_settings")
                .filter(|v| !v.is_null())
                .map(|v| serde_json::from_value(v.clone()))
                .transpose()?
                .unwrap_or_default();
            preview_settings.validate(&s.config.settings)?;
            let preview_actions: Vec<k500_core::automation::ActionSpec> = req
                .get("preview_actions")
                .filter(|v| !v.is_null())
                .map(|v| serde_json::from_value(v.clone()))
                .transpose()?
                .unwrap_or_default();
            anyhow::ensure!(preview_actions.len() <= 32, "Too many actions");
            for a in &preview_actions {
                a.validate()?;
            }
            let preview_profile_id = req["preview_profile_id"]
                .as_str()
                .unwrap_or("preview")
                .to_string();
            if req["live_preview"].as_bool() == Some(true) {
                let owner = req["editor_id"].as_str().unwrap_or("");
                live::validate_owner(owner)?;
                let scene = preview
                    .as_ref()
                    .ok_or_else(|| anyhow::anyhow!("La prueba en vivo necesita una escena"))?;
                anyhow::ensure!(
                    !s.live_preview
                        .as_ref()
                        .is_some_and(|p| p.active() && p.owner != owner),
                    "Otra ventana tiene activa la prueba en vivo; desactívala allí primero"
                );
                s.live_preview = Some(live::Lease {
                    owner: owner.into(),
                    plugins: preview_plugins.clone(),
                    settings: preview_settings.clone(),
                    actions: preview_actions.clone(),
                    profile_id: preview_profile_id.clone(),
                    scene: scene.clone(),
                    animation: animation.clone(),
                    unsaved: req["unsaved"].as_bool().unwrap_or(true),
                    refreshed: Instant::now(),
                });
            }
            s.preview_plugins = preview_plugins;
            s.preview_settings = preview_settings;
            s.preview_actions = preview_actions;
            s.preview_profile_id = preview_profile_id;
            s.preview_animation = animation;
            s.preview = preview;
            s.preview_fps = preview_fps as u32;
            s.last_client = Instant::now();
            let lighting = s.lighting.as_ref().map(|l| l.status()).unwrap_or_default();
            Ok(
                json!({"paused":s.config.settings.paused,"input_observer":input::ready(),"live_preview":live::Lease::status(s.live_preview.as_ref()),"frame":s.frame,"active_profile":s.active_profile_id,"rule":s.rule,"foreground":s.fg,"metrics":s.metrics,"original_running":s.original,"audio":s.audio_status,"video":s.video_status,"display":power::status(),"audio_level":s.audio_level,"capture_rates":s.capture_rates,"capture_worker":capture::status(),"transition":s.transition_status,"warning":s.warning,"revision":s.revision,"mode":if lighting.connected{"physical"}else{"simulated"},"lighting":lighting,"uptime":s.started.elapsed().as_secs()}),
            )
        }
        "end_live_preview" => {
            let mut s = state.lock().unwrap();
            let owner = req["editor_id"].as_str().unwrap_or("");
            live::validate_owner(owner)?;
            anyhow::ensure!(
                !s.live_preview
                    .as_ref()
                    .is_some_and(|p| p.active() && p.owner != owner),
                "La prueba en vivo pertenece a otra ventana"
            );
            s.live_preview = None;
            Ok(json!({"active":false}))
        }
        "test_key_event" => {
            let s = state.lock().unwrap();
            anyhow::ensure!(s.test_signals && s.lighting_disabled, "Test mode required");
            let vk = req["vk"].as_u64().unwrap_or(0);
            anyhow::ensure!((1..=255).contains(&vk), "Invalid VK");
            input::test_event(vk as u16, req["down"].as_bool().unwrap_or(true));
            Ok(json!({"queued":true}))
        }
        "test_display_state" => {
            anyhow::ensure!(
                state.lock().unwrap().test_signals,
                "Se requiere --test-signals"
            );
            anyhow::ensure!(
                req["off"].is_boolean() || req["off"].is_null(),
                "off debe ser boolean o null"
            );
            power::test_override(req["off"].as_bool());
            Ok(power::status())
        }
        "validate_config" => {
            let c: Config = serde_json::from_value(req["config"].clone())?;
            c.validate()?;
            let s = state.lock().unwrap();
            validate_engines(&c, &s.scripts)?;
            Ok(json!({"valid":true,"config":c}))
        }
        "save" => {
            let mut c: Config = serde_json::from_value(req["config"].clone())?;
            c.validate()?;
            let mut s = state.lock().unwrap();
            anyhow::ensure!(
                req["revision"].as_u64() == Some(s.revision),
                "La configuración cambió en otra ventana; vuelve a cargarla antes de guardar"
            );
            for group in &mut c.external_groups {
                if let Some(old) = s.config.external_groups.iter().find(|g| g.id == group.id) {
                    group.revision = old.revision + 1;
                }
            }
            anyhow::ensure!(
                c.settings.keyboard_layout.is_empty()
                    || s.layouts.contains_key(&c.settings.keyboard_layout),
                "Unknown keyboard layout"
            );
            if !layouts::can_send(&c.settings, &s.layouts)
                && let Some(output) = s.lighting.take()
            {
                output.stop();
            }
            validate_engines(&c, &s.scripts)?;
            if c.settings.start_with_windows != s.config.settings.start_with_windows {
                platform::set_autostart(c.settings.start_with_windows, exe)?;
            }
            if let Err(e) = k500_core::storage::save(path, &c) {
                if c.settings.start_with_windows != s.config.settings.start_with_windows {
                    let _ = platform::set_autostart(s.config.settings.start_with_windows, exe);
                }
                return Err(e);
            }
            let removed: Vec<_> = s
                .config
                .external_groups
                .iter()
                .filter(|g| !c.external_groups.iter().any(|v| v.id == g.id))
                .map(|g| g.id.clone())
                .collect();
            s.api
                .sessions
                .retain(|_, session| !removed.contains(&session.id));
            s.api.grants.retain(|g| !removed.contains(&g.id));
            if !removed.is_empty() {
                s.api.save(&path.with_file_name("permissions.json"))?;
            }
            s.config = c;
            s.revision += 1;
            Ok(json!({"revision":s.revision,"external_groups":s.config.external_groups}))
        }
        "simulate_macro" => {
            let m: k500_core::macros::MacroSequence = serde_json::from_value(req["macro"].clone())?;
            Ok(json!(m.simulate()?))
        }
        "execute_macro" | "enable_input" | "write_hid" => {
            anyhow::bail!("Operación bloqueada: no autorizada o protocolo sin verificar")
        }
        "connect_lighting" => {
            anyhow::ensure!(
                !state.lock().unwrap().lighting_disabled,
                "Salida física deshabilitada en esta sesión de pruebas de software"
            );
            anyhow::ensure!(
                req["prepared_music_mode"].as_bool() == Some(true),
                "Prepara el modo música desde el original y sal de él antes de conectar"
            );
            let epoch = {
                let mut s = state.lock().unwrap();
                anyhow::ensure!(
                    !s.lighting.as_ref().is_some_and(|l| matches!(
                        l.status().phase.as_str(),
                        "streaming" | "recovering" | "blocked"
                    )),
                    "El teclado ya está conectado o recuperándose"
                );
                anyhow::ensure!(
                    layouts::can_send(&s.config.settings, &s.layouts),
                    "This layout has no confirmed physical transport"
                );
                s.lighting_epoch += 1;
                s.lighting_epoch
            };
            let output = music::Stream::open()?;
            let mut s = state.lock().unwrap();
            anyhow::ensure!(
                s.lighting_epoch == epoch && layouts::can_send(&s.config.settings, &s.layouts),
                "Connection cancelled or layout changed"
            );
            s.lighting = Some(output);
            Ok(json!(s.lighting.as_ref().unwrap().status()))
        }
        "refresh_autostart" => {
            let enabled = state.lock().unwrap().config.settings.start_with_windows;
            platform::set_autostart(enabled, exe)?;
            Ok(json!({"enabled":enabled}))
        }
        "disconnect_lighting" => {
            let mut s = state.lock().unwrap();
            s.lighting_epoch += 1;
            if let Some(l) = s.lighting.take() {
                l.stop();
            }
            Ok(json!({"connected":false}))
        }
        "install_effect" => {
            let m: EffectManifest = serde_json::from_value(req["manifest"].clone())?;
            m.validate()?;
            let mut s = state.lock().unwrap();
            anyhow::ensure!(
                !s.scripts.contains_key(&m.id),
                "Ya existe un efecto con ese ID"
            );
            let p = effects_path.join(format!("{}.json", m.id));
            anyhow::ensure!(!p.exists(), "El paquete ya existe");
            let bytes = serde_json::to_vec_pretty(&m)?;
            std::fs::write(p, bytes)?;
            s.scripts.insert(m.id.clone(), m);
            s.revision += 1;
            Ok(json!({"revision":s.revision}))
        }
        "retry_capture" => {
            capture::retry();
            Ok(json!({"retrying":true}))
        }
        "dev.status" => {
            let s = state.lock().unwrap();
            let sessions: Vec<Value> = s
                .api
                .sessions
                .values()
                .map(|v| {
                    json!({"id":v.id,"kind":v.kind,"keys":v.keys,"pid":v.peer.pid,"executable":v.peer.executable,
                        "heartbeat_ms":v.at.elapsed().as_millis() as u64,
                        "frame_ms":v.frame.as_ref().map(|_| v.frame_at.elapsed().as_millis() as u64),
                        "frame_keys":if v.frame_mask.is_empty() { v.frame.as_ref().map_or(0, Vec::len) } else { v.frame_mask.iter().filter(|m| **m).count() },
                        "blend":v.blend,"opacity":v.opacity})
                })
                .collect();
            let groups: Vec<Value> = s
                .config
                .external_groups
                .iter()
                .map(|g| json!({"id":g.id,"name":g.name,"kind":g.kind,"active_profile":g.active_profile,"reserved_keys":g.reserved_keys,"profiles":g.profiles.iter().map(|p| &p.id).collect::<Vec<_>>(),"revision":g.revision}))
                .collect();
            Ok(
                json!({"version":env!("CARGO_PKG_VERSION"),"sessions":sessions,"groups":groups,"pending":s.api.pending,"log":s.dev.entries(),"counters":s.dev.counters(),"frame":s.frame,"rule":s.rule,"active_profile":s.active_profile_id,"metrics":s.metrics,"capture_rates":s.capture_rates,"capture_worker":capture::status(),"audio":s.audio_status,"video":s.video_status,"audio_level":s.audio_level,"lighting":s.lighting.as_ref().map(|l| l.status()),"warning":s.warning,"log_path":s.dev.path(),"layout":req["layout"].as_bool().unwrap_or(false).then(k500_core::layout::reference),"usb_packet":s.lighting.as_ref().map(|l| l.status().last_packet).filter(|p| !p.is_empty())}),
            )
        }
        "sources" => {
            unsafe {
                CoInitializeEx(None, COINIT_MULTITHREADED).ok()?;
            }
            let result = json!({"audio":audio::devices().unwrap_or_default(),"monitors":video::monitors().unwrap_or_default()});
            unsafe {
                CoUninitialize();
            }
            Ok(result)
        }
        _ => anyhow::bail!("Operación desconocida"),
    }
}
