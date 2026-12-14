use crate::{Shared, audio, platform, power, video};
use k500_core::{
    effects::{self, Signals},
    model::{Config, Scene},
    profiles::{self, Foreground},
    transitions::{TransitionRun, TransitionSpec},
};
use std::{
    collections::BTreeMap,
    sync::atomic::Ordering,
    time::{Duration, Instant},
};
use windows::Win32::System::Com::*;

#[derive(Clone, Default, serde::Serialize)]
pub struct CaptureRates {
    pub video_hz: u32,
    pub audio_analysis_hz: u32,
    pub preview_hz: u32,
    pub device_hz: u32,
}
#[derive(Clone, serde::Deserialize)]
pub struct PreviewAnimation {
    pub stage: String,
    pub progress: f32,
    pub time: f32,
    pub other_profile: Option<String>,
    pub spec: TransitionSpec,
}
impl PreviewAnimation {
    pub fn validate(&self) -> anyhow::Result<()> {
        anyhow::ensure!(
            ["entry", "idle", "exit"].contains(&self.stage.as_str())
                && self.progress.is_finite()
                && (0.0..=1.0).contains(&self.progress)
                && self.time.is_finite()
                && self.time.abs() <= 86400.,
            "Vista previa de animación inválida"
        );
        self.spec.validate()
    }
}

type CaptureJob = (k500_core::model::CaptureSettings, (bool, bool), Vec<String>);
pub fn run(state: Shared) {
    unsafe {
        let _ = CoInitializeEx(None, COINIT_MULTITHREADED);
        let _ = windows::Win32::System::WinRT::RoInitialize(
            windows::Win32::System::WinRT::RO_INIT_MULTITHREADED,
        );
    }
    let mut layout = k500_core::layout::reference();
    let start = Instant::now();
    let past = start - Duration::from_secs(10);
    let mut capture = CaptureWorker::new();
    let mut preview_capture_worker = CaptureWorker::new();
    let mut overlay_captures: BTreeMap<String, CaptureWorker> = BTreeMap::new();
    let mut config = Config::default();
    let mut revision = u64::MAX;
    let mut scripts = BTreeMap::new();
    let mut fps = 20;
    let mut requested_fps = 0;
    let mut candidate = Foreground::default();
    let mut candidate_since = start;
    let mut fg = Foreground::default();
    let mut last_poll = past;
    let mut last_preview = past;
    let mut next_physical = Instant::now();
    let mut last_meter = start;
    let mut meter = platform::Meter::new();
    let mut previous_id = String::new();
    let mut previous_scene: Option<Scene> = None;
    let mut previous_exit = TransitionSpec::default();
    let mut transition: Option<(TransitionRun, Instant)> = None;
    let mut last_output = vec![[0u8; 3]; layout.keys.len()];
    let mut was_physical = false;
    let mut preview_reactive = crate::input::Reactive::default();
    let mut reactive = crate::input::Reactive::default();
    let mut last_api_prune = past;
    let mut preview_overlay_states: BTreeMap<String, OverlayState> = BTreeMap::new();
    let mut overlay_states: BTreeMap<String, OverlayState> = BTreeMap::new();
    let mut plugin_reactive: BTreeMap<String, crate::input::Reactive> = BTreeMap::new();
    loop {
        let tick = Instant::now();
        let (
            observer,
            benchmark,
            preview,
            preview_fps,
            lighting,
            preview_animation,
            live_preview,
            preview_plugins,
            preview_settings,
            preview_actions,
            preview_profile_id,
            sessions,
        ) = {
            let mut s = state.lock().unwrap();
            if last_api_prune.elapsed() >= Duration::from_millis(500) {
                s.api.prune();
                last_api_prune = Instant::now();
            }
            if s.live_preview.as_ref().is_some_and(|p| !p.active()) {
                s.live_preview = None;
            }
            if s.revision != revision {
                config = s.config.clone();
                scripts = s.scripts.clone();
                revision = s.revision;
            }
            let chosen = crate::layouts::selected(&config.settings, &s.layouts);
            if layout.id != chosen.id {
                layout = chosen.clone();
                last_output = vec![[0; 3]; layout.keys.len()];
                previous_id.clear();
                previous_scene = None;
                transition = None;
            }
            (
                s.last_client.elapsed() < Duration::from_secs(2),
                s.benchmark,
                s.preview.clone(),
                s.preview_fps,
                s.lighting.clone(),
                s.preview_animation.clone(),
                s.live_preview.clone(),
                s.preview_plugins.clone(),
                s.preview_settings.clone(),
                s.preview_actions.clone(),
                s.preview_profile_id.clone(),
                s.api.sessions.clone(),
            )
        };
        if platform::FOREGROUND_DIRTY.swap(false, Ordering::Relaxed)
            || last_poll.elapsed() > Duration::from_secs(2)
        {
            let new = platform::foreground();
            let ours = new.executable.ends_with("KBestboard.exe")
                || new.executable.ends_with("kbestboard-host.exe");
            if !ours && new != candidate {
                candidate = new;
                candidate_since = Instant::now();
            }
            last_poll = Instant::now();
        }
        if candidate_since.elapsed() >= Duration::from_millis(250) {
            fg = candidate.clone();
        }
        let (mut active, mut rule) = profiles::resolve(&config, &fg);
        let display_off = power::is_off();
        let off_profile = k500_core::model::Profile {
            settings: Default::default(),
            plugins: Default::default(),
            actions: vec![],
            id: "display-off".into(),
            name: "Pantalla apagada".into(),
            rules: vec![],
            scene: Scene {
                blackout: vec![],
                name: "Apagado".into(),
                layers: vec![],
            },
            assignments: Default::default(),
            remaps: Default::default(),
            entry: Default::default(),
            exit: Default::default(),
        };
        let external_target = config
            .external_groups
            .iter()
            .filter(|g| g.kind == "application")
            .find_map(|g| {
                sessions
                    .values()
                    .find(|s| {
                        s.id == g.id
                            && s.peer.executable.eq_ignore_ascii_case(&g.executable)
                            && s.at.elapsed() < Duration::from_secs(5)
                    })
                    .and_then(|_| {
                        g.profiles
                            .iter()
                            .find(|p| Some(&p.id) == g.active_profile.as_ref())
                    })
            });
        let stream_group = config.external_groups.iter().find(|g| {
            g.kind == "application"
                && sessions.values().any(|s| {
                    s.id == g.id && s.frame.is_some() && s.at.elapsed() < Duration::from_secs(5)
                })
        });
        let stream_profile = stream_group.map(|g| {
            let mut p = off_profile.clone();
            p.id = format!("{}::stream", g.id);
            p.name = g.name.clone();
            p
        });
        let mut target = external_target
            .or(stream_profile.as_ref())
            .unwrap_or(&config.profiles[active]);
        if external_target.is_some() || stream_group.is_some() {
            rule = format!("API: {}", target.name);
        }
        if display_off {
            match &config.settings.display_off {
                k500_core::model::DisplayOffBehavior::Keep => {}
                k500_core::model::DisplayOffBehavior::Off => {
                    target = &off_profile;
                    rule = "Pantalla apagada".into();
                }
                k500_core::model::DisplayOffBehavior::Profile { profile_id } => {
                    if let Some(i) = config.profiles.iter().position(|p| &p.id == profile_id) {
                        active = i;
                        target = &config.profiles[i];
                        rule = "Pantalla apagada · perfil".into();
                    }
                }
            }
        }
        let live_profile = live_preview.as_ref().map(|p| k500_core::model::Profile {
            settings: p.settings.clone(),
            plugins: p.plugins.clone(),
            actions: p.actions.clone(),
            id: format!("live-preview:{}", p.profile_id),
            name: "Prueba en vivo".into(),
            scene: p.scene.clone(),
            rules: vec![],
            assignments: Default::default(),
            remaps: Default::default(),
            entry: Default::default(),
            exit: Default::default(),
        });
        if !display_off && let Some(p) = &live_profile {
            target = p;
            rule = "Prueba en vivo · sin guardar automáticamente".into();
        }
        let settings = target.settings.apply(&config.settings);
        if requested_fps != settings.render_fps {
            fps = settings.render_fps;
            requested_fps = settings.render_fps;
        }

        let preview_consumer = observer && preview.is_some();
        let scene = if preview_consumer && !benchmark {
            preview.as_ref().unwrap_or(&target.scene)
        } else {
            &target.scene
        };
        let mut preview_profile = target.clone();
        preview_profile.id = format!("preview:{preview_profile_id}");
        preview_profile.plugins = preview_plugins;
        preview_profile.scene = scene.clone();
        preview_profile.settings = preview_settings;
        preview_profile.actions = preview_actions;
        let schedule = unsafe { windows::Win32::System::SystemInformation::GetLocalTime() };
        let day = ((schedule.wDayOfWeek + 6) % 7) as u8;
        let minute = schedule.wHour * 60 + schedule.wMinute;
        let date =
            schedule.wYear as u32 * 10000 + schedule.wMonth as u32 * 100 + schedule.wDay as u32;
        let external_reactive = config
            .external_groups
            .iter()
            .filter(|g| {
                g.kind == "plugin"
                    && sessions.values().any(|s| s.id == g.id)
                    && (target.plugins.allows(&g.id, day, minute, date)
                        || (preview_consumer
                            && preview_profile.plugins.allows(&g.id, day, minute, date)))
            })
            .filter_map(|g| {
                g.profiles
                    .iter()
                    .find(|p| Some(&p.id) == g.active_profile.as_ref())
                    .map(|p| (g, p))
            })
            .collect::<Vec<_>>();
        let input_consumer = !config.settings.paused
            && (observer || benchmark || lighting.as_ref().is_some_and(|l| l.status().connected));
        crate::input::enabled(
            input_consumer
                && (external_reactive
                    .iter()
                    .any(|(_, p)| p.actions.iter().any(|a| a.enabled))
                    || target.actions.iter().any(|a| a.enabled)
                    || (preview_consumer && preview_profile.actions.iter().any(|a| a.enabled))),
        );
        if !input_consumer {
            reactive.clear();
            preview_reactive.clear();
            for state in plugin_reactive.values_mut() {
                state.clear();
            }
        }
        let events = crate::input::drain();
        let pressed = events.iter().any(|e| e.1);
        reactive.update(target, start.elapsed().as_secs_f64(), &layout, &events);
        preview_reactive.update(
            &preview_profile,
            start.elapsed().as_secs_f64(),
            &layout,
            &events,
        );
        plugin_reactive.retain(|id, _| external_reactive.iter().any(|(g, _)| &g.id == id));
        for (g, p) in &external_reactive {
            plugin_reactive.entry(g.id.clone()).or_default().update(
                p,
                start.elapsed().as_secs_f64(),
                &layout,
                &events,
            );
        }
        let capture_settings = if preview_consumer {
            preview_profile.settings.apply(&config.settings)
        } else {
            settings.clone()
        };
        if let Some(output) = &lighting {
            output.set_fps(settings.device_fps);
            output.set_brightness_limit(settings.device_brightness_limit);
        }
        let output_status = lighting.as_ref().map(|l| l.status()).unwrap_or_default();
        let physical = output_status.connected;
        let changed = previous_id != target.id || previous_scene.as_ref() != Some(&target.scene);
        if changed || (physical && !was_physical) {
            let outgoing = if previous_id.is_empty() || !was_physical {
                TransitionSpec::default()
            } else {
                previous_exit.clone()
            };
            let seed = effects::render(
                &layout,
                &target.scene,
                start.elapsed().as_secs_f32(),
                settings.brightness,
                &capture.signals,
                &scripts,
            );
            let run = TransitionRun::between(
                last_output.clone(),
                seed.colors,
                outgoing,
                target.entry.clone(),
            );
            transition = if run.duration() > 0 {
                Some((run, Instant::now()))
            } else {
                None
            };
            previous_id = target.id.clone();
            previous_scene = Some(target.scene.clone());
        }
        previous_exit = target.exit.clone();
        was_physical = physical;
        let (mut needs_audio, mut needs_video) = effects::needs(scene, &scripts);
        if preview_consumer
            && let Some(a) = &preview_animation
            && a.stage != "idle"
            && let Some(p) = config
                .profiles
                .iter()
                .find(|p| Some(&p.id) == a.other_profile.as_ref())
        {
            let (a, v) = effects::needs(&p.scene, &scripts);
            needs_audio |= a;
            needs_video |= v;
        }
        if physical {
            let (a, v) = effects::needs(&target.scene, &scripts);
            needs_audio |= a;
            needs_video |= v;
        }
        for run in reactive.runs.iter().chain(&preview_reactive.runs) {
            let (a, v) = effects::needs(
                &Scene {
                    name: String::new(),
                    layers: run.spec.layers.clone(),
                    blackout: vec![],
                },
                &scripts,
            );
            needs_audio |= a;
            needs_video |= v;
        }
        let primary_key = serde_json::to_string(&settings.capture).unwrap_or_default();
        let preview_key =
            serde_json::to_string(&preview_profile.settings.apply(&config.settings).capture)
                .unwrap_or_default();
        for (g, p) in &external_reactive {
            let key = serde_json::to_string(&p.settings.apply(&config.settings).capture)
                .unwrap_or_default();
            if key == primary_key || (preview_consumer && key == preview_key) {
                let (a, v) = effects::needs(&p.scene, &scripts);
                needs_audio |= a;
                needs_video |= v;
                if let Some(r) = plugin_reactive.get(&g.id) {
                    for run in &r.runs {
                        let (a, v) = effects::needs(
                            &Scene {
                                name: String::new(),
                                layers: run.spec.layers.clone(),
                                blackout: vec![],
                            },
                            &scripts,
                        );
                        needs_audio |= a;
                        needs_video |= v;
                    }
                }
            }
        }
        let running = !config.settings.paused && (observer || benchmark || physical);
        let video_available = video::session_available() && !display_off;
        let render_hz = if preview_consumer {
            preview_fps.clamp(1, 60)
        } else if physical {
            fps.min(settings.render_fps)
                .min(output_status.output_hz)
                .max(1)
        } else {
            fps
        };
        let preview_capture = preview_profile.settings.apply(&config.settings).capture;
        let split_capture = physical
            && preview_consumer
            && serde_json::to_string(&preview_capture).ok()
                != serde_json::to_string(&settings.capture).ok();
        let main_capture = if split_capture {
            &settings.capture
        } else {
            &capture_settings.capture
        };
        let keys = dark_keys(&config);
        capture.dark_keys.clone_from(&keys);
        preview_capture_worker.dark_keys.clone_from(&keys);
        for worker in overlay_captures.values_mut() {
            worker.dark_keys.clone_from(&keys);
        }
        let (audio_hz, video_hz) = capture.update(
            main_capture,
            render_hz,
            (needs_audio, needs_video),
            running,
            video_available,
        );
        if split_capture {
            preview_capture_worker.update(
                &preview_capture,
                preview_fps,
                (needs_audio, needs_video),
                running,
                video_available,
            );
        } else {
            preview_capture_worker.update(&preview_capture, 1, (false, false), false, false);
        }
        let mut overlay_signals = BTreeMap::new();
        let mut capture_jobs: BTreeMap<String, CaptureJob> = BTreeMap::new();
        let main_key = serde_json::to_string(main_capture).unwrap_or_default();
        for (g, p) in &external_reactive {
            let settings = p.settings.apply(&config.settings);
            let key = serde_json::to_string(&settings.capture).unwrap_or_default();
            if key == main_key {
                overlay_signals.insert(g.id.clone(), capture.signals.clone());
                continue;
            }
            if split_capture && key == preview_key {
                overlay_signals.insert(g.id.clone(), preview_capture_worker.signals.clone());
                continue;
            }
            let mut needs = effects::needs(&p.scene, &scripts);
            if let Some(r) = plugin_reactive.get(&g.id) {
                for run in &r.runs {
                    let n = effects::needs(
                        &Scene {
                            name: String::new(),
                            layers: run.spec.layers.clone(),
                            blackout: vec![],
                        },
                        &scripts,
                    );
                    needs.0 |= n.0;
                    needs.1 |= n.1;
                }
            }
            let job = capture_jobs
                .entry(key)
                .or_insert((settings.capture, (false, false), vec![]));
            job.1.0 |= needs.0;
            job.1.1 |= needs.1;
            job.2.push(g.id.clone());
        }
        overlay_captures.retain(|key, _| capture_jobs.contains_key(key));
        let mut extra_audio_hz = 0;
        let mut extra_video_hz = 0;
        for (key, (settings, needs, ids)) in capture_jobs {
            let worker = overlay_captures
                .entry(key)
                .or_insert_with(CaptureWorker::new);
            let rates = worker.update(&settings, render_hz, needs, running, video_available);
            if running && needs.0 {
                extra_audio_hz = extra_audio_hz.max(rates.0);
            }
            if running && needs.1 && video_available {
                extra_video_hz = extra_video_hz.max(rates.1);
            }
            for id in ids {
                overlay_signals.insert(id, worker.signals.clone());
            }
        }
        let signals = &capture.signals;
        let preview_signals = if split_capture {
            &preview_capture_worker.signals
        } else {
            signals
        };
        let loop_hz = if needs_audio {
            render_hz.max(audio_hz)
        } else {
            render_hz
        }
        .max(extra_audio_hz)
        .max(1);
        let render_start = Instant::now();
        let mut displayed = None;
        let time = if config.settings.reduced_motion {
            0.
        } else {
            start.elapsed().as_secs_f32()
        };
        let mut transition_status = None;
        if let Some((run, at)) = &transition {
            transition_status = run.status(at.elapsed().as_millis() as u64);
            if transition_status.is_none() {
                transition = None;
            }
        }
        if running && physical && (pressed || Instant::now() >= next_physical) {
            let period = Duration::from_secs_f64(1. / output_status.output_hz.max(1) as f64);
            let now = Instant::now();
            next_physical = if now.saturating_duration_since(next_physical) > period {
                now + period
            } else {
                next_physical + period
            };
            let mut frame = render_preview(
                &layout,
                &target.scene,
                if !display_off {
                    live_preview.as_ref().and_then(|p| p.animation.as_ref())
                } else {
                    None
                },
                time,
                signals,
                &scripts,
                &config,
                settings.brightness,
            );
            if let Some((run, at)) = &transition {
                match run.apply_with_scripts(
                    &layout,
                    &frame.colors,
                    at.elapsed().as_millis() as u64,
                    &scripts,
                ) {
                    Ok(colors) => frame.colors = colors,
                    Err(e) => frame.errors.push(e.to_string()),
                }
            }
            k500_core::automation::apply_actions(
                &layout,
                &mut frame.colors,
                &reactive.runs,
                start.elapsed().as_secs_f64(),
                transition.is_some(),
                signals,
                &scripts,
                settings.brightness,
            );
            compose_external(
                &layout,
                &mut frame,
                target,
                &config,
                &sessions,
                time,
                signals,
                &overlay_signals,
                &scripts,
                display_off,
                &plugin_reactive,
                &mut overlay_states,
                start.elapsed().as_secs_f64(),
            );
            k500_core::automation::limit_brightness(&mut frame.colors, &target.settings);
            for (i, k) in layout.keys.iter().enumerate() {
                if target.scene.blackout.contains(&k.id) {
                    frame.colors[i] = [0; 3];
                }
            }
            last_output = frame.colors.clone();
            let mut device_colors = frame.colors.clone();
            k500_core::automation::compensate_load(
                &mut device_colors,
                config.settings.load_compensation,
                config.settings.device_brightness_limit,
            );
            if let Some(output) = &lighting
                && let Err(e) = output.submit(&layout, &device_colors)
            {
                output.stop();
                state.lock().unwrap().warning = Some(e.to_string());
            }
            if !preview_consumer {
                displayed = Some(frame);
            }
        }
        if running
            && (preview_consumer || benchmark || observer && !physical)
            && last_preview.elapsed() >= Duration::from_secs_f64(1. / render_hz as f64)
        {
            last_preview = Instant::now();
            let preview_render_settings = preview_profile.settings.apply(&config.settings);
            let mut frame = render_preview(
                &layout,
                scene,
                preview_animation.as_ref(),
                time,
                preview_signals,
                &scripts,
                &config,
                preview_render_settings.brightness,
            );
            if preview_animation.as_ref().is_none_or(|a| a.stage == "idle")
                && scene == &target.scene
                && let Some((run, at)) = &transition
                && let Ok(colors) = run.apply_with_scripts(
                    &layout,
                    &frame.colors,
                    at.elapsed().as_millis() as u64,
                    &scripts,
                )
            {
                frame.colors = colors;
            }
            if scene == &target.scene && !preview_consumer {
                k500_core::automation::apply_actions(
                    &layout,
                    &mut frame.colors,
                    &reactive.runs,
                    start.elapsed().as_secs_f64(),
                    transition.is_some(),
                    preview_signals,
                    &scripts,
                    settings.brightness,
                );
            }
            if preview_consumer {
                k500_core::automation::apply_actions(
                    &layout,
                    &mut frame.colors,
                    &preview_reactive.runs,
                    start.elapsed().as_secs_f64(),
                    preview_animation
                        .as_ref()
                        .is_some_and(|a| a.stage != "idle"),
                    preview_signals,
                    &scripts,
                    preview_render_settings.brightness,
                );
            }
            compose_external(
                &layout,
                &mut frame,
                if preview_consumer {
                    &preview_profile
                } else {
                    target
                },
                &config,
                &sessions,
                time,
                preview_signals,
                &overlay_signals,
                &scripts,
                display_off,
                &plugin_reactive,
                &mut preview_overlay_states,
                start.elapsed().as_secs_f64(),
            );
            k500_core::automation::limit_brightness(&mut frame.colors, &preview_profile.settings);
            for (i, k) in layout.keys.iter().enumerate() {
                if scene.blackout.contains(&k.id) {
                    frame.colors[i] = [0; 3];
                }
            }
            displayed = Some(frame);
        }
        let rendered = displayed.is_some();
        let render_us = render_start.elapsed().as_micros() as u64;
        {
            let mut s = state.lock().unwrap();
            if let Some(frame) = displayed {
                s.frame = frame;
            }
            s.active = active;
            s.active_profile_id = target.id.clone();
            s.rule = rule;
            s.fg = fg.clone();
            s.audio_status = if split_capture {
                preview_capture_worker.audio_msg.clone()
            } else {
                capture.audio_msg.clone()
            };
            s.video_status = if split_capture {
                preview_capture_worker.video_msg.clone()
            } else {
                capture.video_msg.clone()
            };
            s.transition_status = transition_status;
            s.audio_level = signals.level;
            s.capture_rates = CaptureRates {
                video_hz: if running && needs_video && video_available {
                    video_hz.max(extra_video_hz)
                } else {
                    extra_video_hz
                },
                audio_analysis_hz: if running && needs_audio {
                    audio_hz.max(extra_audio_hz)
                } else {
                    extra_audio_hz
                },
                preview_hz: if running && preview_consumer {
                    render_hz
                } else {
                    0
                },
                device_hz: if running && physical {
                    output_status.output_hz
                } else {
                    0
                },
            };
            if rendered {
                s.metrics.render_us = render_us;
            }
            if last_meter.elapsed() >= Duration::from_secs(2) {
                let m = meter.sample();
                if !preview_consumer
                    && !config.settings.high_performance
                    && m.cpu_percent > 0.9
                    && fps > 5
                {
                    fps = (fps / 2).max(5);
                }
                s.metrics = m;
                s.original = platform::original_running();
                last_meter = Instant::now();
            }
            s.metrics.effective_fps = if running { render_hz } else { 0 };
        }
        let interval = if running {
            Duration::from_secs_f64(1. / loop_hz as f64)
        } else {
            Duration::from_millis(100)
        };
        let mut wait = interval.saturating_sub(tick.elapsed());
        if running && physical {
            wait = wait.min(next_physical.saturating_duration_since(Instant::now()));
        }
        crate::input::wait(wait);
    }
}

#[allow(clippy::too_many_arguments)]
fn render_preview(
    layout: &k500_core::layout::KeyboardLayout,
    scene: &Scene,
    animation: Option<&PreviewAnimation>,
    time: f32,
    signals: &Signals,
    scripts: &BTreeMap<String, k500_core::script::EffectManifest>,
    config: &Config,
    brightness: f32,
) -> effects::LightingFrame {
    let mut frame = effects::render(
        layout,
        scene,
        animation.map_or(time, |a| a.time),
        brightness,
        signals,
        scripts,
    );
    if let Some(a) = animation.filter(|a| a.stage != "idle") {
        let other = config
            .profiles
            .iter()
            .find(|p| Some(&p.id) == a.other_profile.as_ref());
        let other_colors = other.map_or_else(
            || vec![[0; 3]; layout.keys.len()],
            |p| {
                effects::render(
                    layout,
                    &p.scene,
                    a.time,
                    p.settings.apply(&config.settings).brightness,
                    signals,
                    scripts,
                )
                .colors
            },
        );
        let (from, to, outgoing, incoming) = if a.stage == "entry" {
            (
                other_colors,
                frame.colors.clone(),
                TransitionSpec::default(),
                a.spec.clone(),
            )
        } else {
            (
                frame.colors.clone(),
                other_colors,
                a.spec.clone(),
                TransitionSpec::default(),
            )
        };
        let run = TransitionRun::between(from, to.clone(), outgoing, incoming);
        match run.apply_with_scripts(
            layout,
            &to,
            (a.progress * run.duration() as f32) as u64,
            scripts,
        ) {
            Ok(colors) => frame.colors = colors,
            Err(e) => frame.errors.push(e.to_string()),
        }
    }
    frame
}

#[derive(Default)]
struct OverlayState {
    profile_id: String,
    scene: Option<Scene>,
    colors: Vec<[u8; 3]>,
    exit: TransitionSpec,
    run: Option<(TransitionRun, f64)>,
    last_seen: f64,
}
#[allow(clippy::too_many_arguments)]
fn compose_external(
    layout: &k500_core::layout::KeyboardLayout,
    frame: &mut effects::LightingFrame,
    target: &k500_core::model::Profile,
    config: &Config,
    sessions: &BTreeMap<String, crate::api::Session>,
    time: f32,
    signals: &Signals,
    overlay_signals: &BTreeMap<String, Signals>,
    scripts: &BTreeMap<String, k500_core::script::EffectManifest>,
    display_off: bool,
    reactive: &BTreeMap<String, crate::input::Reactive>,
    states: &mut BTreeMap<String, OverlayState>,
    now: f64,
) {
    if display_off {
        return;
    }
    let local = unsafe { windows::Win32::System::SystemInformation::GetLocalTime() };
    let day = ((local.wDayOfWeek + 6) % 7) as u8;
    let date = local.wYear as u32 * 10000 + local.wMonth as u32 * 100 + local.wDay as u32;
    let minute = local.wHour * 60 + local.wMinute;
    states.retain(|id, _| sessions.values().any(|s| &s.id == id));
    for group in &config.external_groups {
        let Some(session) = sessions.values().find(|s| {
            s.id == group.id
                && s.kind == group.kind
                && s.peer.executable.eq_ignore_ascii_case(&group.executable)
                && s.at.elapsed() < Duration::from_secs(5)
        }) else {
            continue;
        };
        if group.kind == "application"
            && !group
                .profiles
                .iter()
                .any(|p| p.id == target.id.strip_prefix("preview:").unwrap_or(&target.id))
            && target.id != format!("{}::stream", group.id)
        {
            continue;
        }
        if group.kind == "plugin" && !target.plugins.allows(&group.id, day, minute, date) {
            continue;
        }
        if group.kind == "application" && session.frame.is_none() {
            continue;
        }
        let signals = overlay_signals.get(&group.id).unwrap_or(signals);
        let active_profile = group
            .profiles
            .iter()
            .find(|p| Some(&p.id) == group.active_profile.as_ref());
        let frame_brightness = active_profile.map_or_else(
            || target.settings.apply(&config.settings).brightness,
            |p| p.settings.apply(&config.settings).brightness,
        );
        let external_frame = if let Some(colors) = session
            .frame
            .as_ref()
            .filter(|_| session.frame_at.elapsed() < Duration::from_secs(5))
        {
            Some(effects::LightingFrame {
                colors: colors
                    .iter()
                    .map(|c| c.map(|v| (v as f32 * frame_brightness).round() as u8))
                    .collect(),
                errors: vec![],
            })
        } else {
            group
                .profiles
                .iter()
                .find(|p| Some(&p.id) == group.active_profile.as_ref())
                .map(|p| {
                    let settings = p.settings.apply(&config.settings);
                    let mut f = effects::render_over(
                        layout,
                        &p.scene,
                        time,
                        settings.brightness,
                        signals,
                        scripts,
                        &frame.colors,
                    );
                    k500_core::automation::limit_brightness(&mut f.colors, &p.settings);
                    f
                })
        };
        if let Some(mut f) = external_frame {
            let mut in_transition = false;
            if group.kind == "plugin"
                && let Some(p) = active_profile
            {
                let state = states.entry(group.id.clone()).or_default();
                if state.profile_id != p.id
                    || state.scene.as_ref() != Some(&p.scene)
                    || now - state.last_seen > 0.5
                {
                    let source =
                        if now - state.last_seen > 0.5 || state.colors.len() != layout.keys.len() {
                            frame.colors.clone()
                        } else {
                            state.colors.clone()
                        };
                    let run = TransitionRun::between(
                        source,
                        f.colors.clone(),
                        state.exit.clone(),
                        p.entry.clone(),
                    );
                    state.run = if run.duration() > 0 {
                        Some((run, now))
                    } else {
                        None
                    };
                    state.profile_id = p.id.clone();
                    state.scene = Some(p.scene.clone());
                }
                state.exit = p.exit.clone();
                state.last_seen = now;
                if let Some((run, at)) = &state.run {
                    let elapsed = ((now - at) * 1000.) as u64;
                    in_transition = elapsed < run.duration();
                    if in_transition {
                        match run.apply_with_scripts(layout, &f.colors, elapsed, scripts) {
                            Ok(colors) => f.colors = colors,
                            Err(e) => f.errors.push(e.to_string()),
                        }
                    }
                }
                if !in_transition {
                    state.run = None;
                }
                state.colors = f.colors.clone();
            }
            if group.kind == "plugin"
                && let Some(actions) = reactive.get(&group.id)
            {
                k500_core::automation::apply_actions(
                    layout,
                    &mut f.colors,
                    &actions.runs,
                    now,
                    in_transition,
                    signals,
                    scripts,
                    config.settings.brightness,
                );
            }
            if let Some(p) = active_profile {
                k500_core::automation::limit_brightness(&mut f.colors, &p.settings);
                for (i, k) in layout.keys.iter().enumerate() {
                    if p.scene.blackout.contains(&k.id) {
                        f.colors[i] = [0; 3];
                    }
                }
            }
            frame.errors.extend(f.errors);
            for (i, key) in layout.keys.iter().enumerate() {
                if group.kind == "plugin"
                    && (!session.keys.contains(&key.id) || !group.reserved_keys.contains(&key.id))
                {
                    continue;
                }
                if session.frame.is_some()
                    && session.frame_mask.get(i) == Some(&false)
                    && session.frame_at.elapsed() < Duration::from_secs(5)
                {
                    continue;
                }
                frame.colors[i] = effects::blend_color(
                    frame.colors[i].map(|v| v as f32 / 255.),
                    f.colors[i].map(|v| v as f32 / 255.),
                    session.opacity,
                    session
                        .frame_blends
                        .get(i)
                        .and_then(Option::as_deref)
                        .unwrap_or(&session.blend),
                )
                .map(|v| (v * 255.).round() as u8);
            }
        }
    }
}

fn dark_keys(config: &k500_core::model::Config) -> Vec<(u32, u32, u32, u32)> {
    let mut keys = vec![];
    let profiles = config.profiles.iter().chain(
        config
            .external_groups
            .iter()
            .flat_map(|g| g.profiles.iter()),
    );
    for p in profiles {
        for l in &p.scene.layers {
            let key = k500_core::screen::dark_key(l);
            if l.dark_ratio > 0. && !keys.contains(&key) {
                keys.push(key);
            }
            let key = k500_core::screen::rgb_key(l);
            if l.rgb_auto && !keys.contains(&key) {
                keys.push(key);
            }
        }
    }
    keys
}
struct CaptureWorker {
    dark_keys: Vec<(u32, u32, u32, u32)>,
    signals: Signals,
    sound: Option<audio::Audio>,
    screen: Option<video::Video>,
    capture_key: String,
    last_audio: Instant,
    last_video: Instant,
    screen_target: Vec<[f32; 3]>,
    screen_eased_at: Instant,
    audio_retry: Instant,
    video_retry: Instant,
    audio_msg: String,
    video_msg: String,
}
impl CaptureWorker {
    fn new() -> Self {
        let now = Instant::now();
        Self {
            signals: Signals::default(),
            sound: None,
            screen: None,
            capture_key: String::new(),
            last_audio: now - Duration::from_secs(10),
            last_video: now - Duration::from_secs(10),
            screen_target: vec![],
            dark_keys: vec![],
            screen_eased_at: now,
            audio_retry: now,
            video_retry: now,
            audio_msg: String::new(),
            video_msg: String::new(),
        }
    }
    fn update(
        &mut self,
        settings: &k500_core::model::CaptureSettings,
        render_hz: u32,
        needs: (bool, bool),
        running: bool,
        video_available: bool,
    ) -> (u32, u32) {
        let (needs_audio, needs_video) = needs;
        let past = Instant::now() - Duration::from_secs(10);
        let audio_hz = settings
            .audio_fps
            .min(render_hz.saturating_mul(2))
            .clamp(1, 120);
        let video_hz = settings.video_fps.min(render_hz).max(1);
        let key = {
            let mut source = settings.clone();
            source.video_fps = 0;
            source.audio_fps = 0;
            source.smoothing_ms = 0;
            serde_json::to_string(&source).unwrap_or_default()
        };
        if key != self.capture_key {
            self.sound = None;
            self.screen = None;
            self.signals = Signals::default();
            self.capture_key = key;
            self.audio_retry = Instant::now();
            self.video_retry = Instant::now();
            self.last_audio = past;
            self.last_video = past;
        }
        self.signals.fallback = settings.fallback;
        self.signals.clock = power::clock();
        if running && needs_audio {
            if self.sound.is_none() && Instant::now() >= self.audio_retry {
                match audio::Audio::open(&settings.audio_device, &settings.audio_application) {
                    Ok(a) => {
                        self.sound = Some(a);
                        self.audio_msg = if settings.audio_application.is_empty() {
                            "WASAPI · en vivo".into()
                        } else {
                            "WASAPI · proceso".into()
                        };
                    }
                    Err(e) => {
                        self.audio_msg = format!("Audio no disponible: {e}");
                        self.audio_retry = Instant::now() + Duration::from_secs(5);
                    }
                }
            }
            if self.last_audio.elapsed() >= Duration::from_secs_f64(1. / audio_hz as f64) {
                let dt = self.last_audio.elapsed().as_secs_f32().min(1.);
                self.last_audio = Instant::now();
                if let Some(a) = self.sound.as_mut() {
                    match a.read() {
                        Ok((level, bands)) => {
                            let release = (-dt / 0.18).exp();
                            self.signals.level = level.max(self.signals.level * release);
                            for (i, v) in bands.iter().enumerate() {
                                self.signals.bands[i] = v.max(self.signals.bands[i] * release);
                            }
                        }
                        Err(e) => {
                            self.audio_msg = e.to_string();
                            self.sound = None;
                            self.signals.level = 0.;
                            self.signals.bands = [0.; 16];
                            self.audio_retry = Instant::now() + Duration::from_secs(5);
                        }
                    }
                }
            }
        } else {
            self.sound = None;
            self.signals.level = 0.;
            self.signals.bands = [0.; 16];
            self.audio_msg = "Inactivo · sin consumidor".into();
        }
        if running && needs_video && video_available {
            if self.screen.as_ref().is_some_and(|v: &video::Video| {
                settings.application.is_empty()
                    && settings.follow_active_monitor
                    && video::monitor_for_foreground() != v.monitor
            }) {
                self.screen = None;
                self.signals.screen_valid = false;
                self.video_retry = Instant::now();
            }
            if self.screen.is_none() && Instant::now() >= self.video_retry {
                match video::Video::open(settings) {
                    Ok(v) => {
                        self.screen = Some(v);
                        self.video_msg = if settings.application.is_empty() {
                            "DXGI \u{b7} en vivo".into()
                        } else {
                            "Windows Graphics Capture \u{b7} ventana".into()
                        };
                        self.last_video = past;
                    }
                    Err(e) => {
                        self.video_msg = format!("Vídeo no disponible: {e}");
                        self.video_retry = Instant::now() + Duration::from_millis(750);
                    }
                }
            }
            let eased = self.screen_eased_at.elapsed().as_secs_f32();
            self.screen_eased_at = Instant::now();
            if settings.smoothing_ms == 0 {
                if self.signals.screen.len() == self.screen_target.len() {
                    self.signals.screen.copy_from_slice(&self.screen_target);
                }
            } else if self.signals.screen.len() == self.screen_target.len() {
                let follow = 1. - (-eased / (settings.smoothing_ms as f32 / 1000.)).exp();
                for (shown, target) in self.signals.screen.iter_mut().zip(&self.screen_target) {
                    for j in 0..3 {
                        shown[j] += (target[j] - shown[j]) * follow;
                    }
                }
            }
            if self.signals.screen_valid {
                self.signals.screen_stats = k500_core::screen::analyze(
                    &self.signals.screen,
                    self.signals.screen_width,
                    self.signals.screen_height,
                    &self.signals.screen_stats,
                    eased,
                );
            }
            let keys = &self.dark_keys;
            self.signals.dark.retain(|d| keys.contains(&d.key));
            for key in keys {
                if !self.signals.dark.iter().any(|d| d.key == *key) {
                    self.signals.dark.push(k500_core::screen::DarkState {
                        key: *key,
                        ..Default::default()
                    });
                }
            }
            for d in &mut self.signals.dark {
                d.step(&self.signals.screen_stats, self.signals.screen_valid, eased);
            }
            if self.last_video.elapsed() >= Duration::from_secs_f64(1. / video_hz as f64) {
                self.last_video = Instant::now();
                if let Some(v) = self.screen.as_mut() {
                    match v.capture(settings) {
                        Ok(Some(colors)) => {
                            if self.signals.screen.len() != colors.len()
                                || !self.signals.screen_valid
                            {
                                self.signals.screen = colors.clone();
                            }
                            self.screen_target = colors;
                            self.signals.screen_width = 32;
                            self.signals.screen_height = 12;
                            self.signals.screen_valid = true;
                        }
                        Ok(None) => {}
                        Err(e) => {
                            self.video_msg = e.to_string();
                            self.screen = None;
                            self.signals.screen_valid = false;
                            self.video_retry = Instant::now() + Duration::from_millis(750);
                        }
                    }
                }
            }
        } else {
            self.screen = None;
            self.signals.screen_valid = false;
            self.signals.screen.clear();
            self.video_msg = "Inactivo · sin consumidor".into();
        }
        (audio_hz, video_hz)
    }
}
