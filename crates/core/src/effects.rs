use crate::{
    layout::KeyboardLayout,
    model::{Color, Scene},
    script::{Context, EffectManifest},
};
use serde::Serialize;
use std::{collections::BTreeMap, f32::consts::TAU};
pub const BLENDS: &[&str] = &[
    "normal",
    "add",
    "multiply",
    "screen",
    "max",
    "difference",
    "invert",
    "brightness_mask",
    "brightness_max",
    "color",
];
pub fn blend_color(d: Color, s: Color, opacity: f32, mode: &str) -> Color {
    let a = opacity.clamp(0., 1.);
    let dp = d.into_iter().fold(0f32, f32::max);
    let sp = s.into_iter().fold(0f32, f32::max);
    std::array::from_fn(|j| {
        let value = match mode {
            "add" => d[j] + s[j] * a,
            "screen" => (1. - (1. - d[j]) * (1. - s[j] * a)).max(d[j]),
            "multiply" => d[j] * (1. - a + s[j] * a),
            "brightness_mask" => d[j] * (1. - a + sp * a),
            "brightness_max" => {
                if dp > 0. {
                    d[j] * (1. - a + a * dp.max(sp) / dp)
                } else {
                    s[j] * a
                }
            }
            "color" => {
                d[j] * (1. - a)
                    + if sp > 0. {
                        s[j] / sp * dp * a
                    } else {
                        d[j] * a
                    }
            }
            "max" => d[j].max(s[j] * a),
            "difference" => d[j] * (1. - a) + (d[j] - s[j]).abs() * a,
            "invert" => d[j] * (1. - sp * a) + (1. - d[j]) * sp * a,
            _ => d[j] * (1. - a) + s[j] * a,
        };
        value.clamp(0., 1.)
    })
}

/// A configured interval is one complete envelope cycle, independent of output limits.
pub fn cycle_phase(l: &crate::model::Layer, time: f32) -> f32 {
    time * if l.period_ms > 0 {
        1000. / l.period_ms as f32
    } else {
        l.speed / std::f32::consts::PI
    }
}
pub const ENGINES: [(&str, &str); 36] = [
    ("solid", "Lienzo"),
    ("breathe", "Respiración"),
    ("rainbow_breathe", "Respiración arcoíris"),
    ("wave", "Onda"),
    ("radial", "Anillos"),
    ("spiral", "Espiral"),
    ("rainbow", "Prisma"),
    ("comet", "Cometa"),
    ("rain", "Lluvia"),
    ("fire", "Fuego"),
    ("aurora", "Aurora"),
    ("stars", "Constelación"),
    ("ripple", "Gotas"),
    ("plasma", "Plasma"),
    ("checker", "Mosaico"),
    ("scan", "Radar"),
    ("snake", "Serpiente"),
    ("orbit", "Órbita"),
    ("confetti", "Confeti"),
    ("lightning", "Tormenta"),
    ("ocean", "Océano"),
    ("lava", "Lava"),
    ("snow", "Nieve"),
    ("vortex", "Vórtice"),
    ("fireworks", "Fuegos artificiales"),
    ("heartbeat", "Latido"),
    ("equalizer", "Ecualizador"),
    ("spectrum", "Espectro"),
    ("audio_pulse", "Pulso musical"),
    ("audio_mood", "Color tonal"),
    ("screen", "Pantalla espacial"),
    ("screen_dominant", "Ambiente de pantalla"),
    ("screen_zones", "Ambiente por zonas"),
    ("clock", "Reloj matricial"),
    ("pixel_art", "Pixel art"),
    ("blink", "Parpadeo"),
];
#[derive(Clone, Debug)]
pub struct Signals {
    pub clock: [u8; 3],
    pub level: f32,
    pub bands: [f32; 16],
    pub screen: Vec<Color>,
    pub screen_width: usize,
    pub screen_height: usize,
    pub screen_valid: bool,
    pub fallback: Color,
    pub screen_stats: crate::screen::ScreenStats,
    pub dark: Vec<crate::screen::DarkState>,
}
fn state_mix(key: crate::screen::DarkKey, s: &Signals, instant: bool) -> f32 {
    match s.dark.iter().find(|d| d.key == key) {
        Some(d) => d.mix * d.mix * (3. - 2. * d.mix),
        None => instant as u8 as f32,
    }
}
fn dark_mix(l: &crate::model::Layer, s: &Signals) -> f32 {
    if l.dark_ratio <= 0. || !s.screen_valid {
        return 0.;
    }
    state_mix(
        crate::screen::dark_key(l),
        s,
        s.screen_stats.dark_ratio >= l.dark_ratio,
    )
}
fn rgb_mix(l: &crate::model::Layer, s: &Signals) -> f32 {
    if !l.rgb_auto || !s.screen_valid {
        return 0.;
    }
    state_mix(crate::screen::rgb_key(l), s, s.screen_stats.colorful_now())
}
impl Default for Signals {
    fn default() -> Self {
        Self {
            clock: [12, 0, 0],
            level: 0.,
            bands: [0.; 16],
            screen: vec![],
            screen_width: 0,
            screen_height: 0,
            screen_valid: false,
            fallback: [0.12, 0.18, 0.3],
            screen_stats: Default::default(),
            dark: vec![],
        }
    }
}
#[derive(Clone, Debug, Serialize)]
pub struct LightingFrame {
    pub colors: Vec<[u8; 3]>,
    pub errors: Vec<String>,
}
fn wave(v: f32) -> f32 {
    (v.sin() + 1.) * 0.5
}
fn hash(x: f32, y: f32, s: f32) -> f32 {
    ((x * 127.1 + y * 311.7 + s * 74.7).sin() * 43758.547).rem_euclid(1.)
}
pub(crate) fn rgb(hue: f32) -> Color {
    let h = hue.rem_euclid(1.) * 6.;
    let x = 1. - (h.rem_euclid(2.) - 1.).abs();
    match h as u32 {
        0 => [1., x, 0.],
        1 => [x, 1., 0.],
        2 => [0., 1., x],
        3 => [0., x, 1.],
        4 => [x, 0., 1.],
        _ => [1., 0., x],
    }
}
pub fn vivid(c: Color, amount: f32) -> Color {
    let peak = c[0].max(c[1]).max(c[2]);
    let low = c[0].min(c[1]).min(c[2]);
    if amount <= 0. || peak <= 0.02 {
        return c;
    }
    let saturation = (peak - low) / peak;
    if saturation < 0.12 {
        return c;
    }
    let purity = saturation.powf(1. - amount * 0.75);
    let level = peak.powf(1. - amount * 0.45);
    let floor = 1. - purity;
    c.map(|v| (floor + (v - low) / (peak - low) * purity) * level)
}
pub fn perceptual(v: f32) -> f32 {
    v * v
}
pub fn palette(p: &[Color], v: f32) -> Color {
    let v = v.rem_euclid(1.) * p.len() as f32;
    let i = v.floor() as usize % p.len();
    let f = v.fract();
    let a = p[i];
    let b = p[(i + 1) % p.len()];
    std::array::from_fn(|k| a[k] + (b[k] - a[k]) * f)
}
fn builtin(id: &str, x: f32, y: f32, t: f32, seed: f32, _signals: &Signals) -> (f32, f32) {
    let dx = (x - 0.5) * 2.;
    let dy = (y - 0.5) * 1.2;
    let r = (dx * dx + dy * dy).sqrt();
    let a = dy.atan2(dx);
    let cell = hash((x * 19.).floor(), (y * 6.).floor(), seed);
    match id {
        "solid" => (x * 0.1, 1.),
        "breathe" => (0.15, perceptual((1. - (t * 2.).cos()) * 0.5)),
        "rainbow_breathe" => (
            x * 0.75 + y * 0.2 + (t * 0.5).floor() * 0.23,
            perceptual((1. - (t * std::f32::consts::PI).cos()) * 0.5),
        ),
        "wave" => (x - t * 0.2, wave(x * TAU - t * 3.)),
        "radial" => (r - t * 0.15, wave(r * 14. - t * 3.)),
        "spiral" => (a / TAU + r - t * 0.15, wave(a * 3. + r * 10. - t * 2.)),
        "rainbow" => (x + y * 0.2 + t * 0.1, 1.),
        "comet" => {
            let d = (t * 0.25 - x).rem_euclid(1.3);
            (x + t * 0.1, (-d * 9.).exp())
        }
        "rain" => {
            let drop = (y - t * (0.4 + hash((x * 19.).floor(), 0., seed))
                + hash((x * 19.).floor(), 1., seed))
            .rem_euclid(1.);
            (x * 0.3, (1. - drop * 5.).max(0.))
        }
        "fire" => {
            let h = hash((x * 18.).floor(), (t * 8.).floor(), seed);
            (0.02 + y * 0.2, (y * 1.5 + h * 0.6 - 0.4).clamp(0., 1.))
        }
        "aurora" => (
            x * 0.5 + wave(t * 0.5 + y) * 0.3,
            wave(y * 5. + (x * 6. + t).sin() * 2. - t * 0.3),
        ),
        "stars" => (cell, wave(t * (0.4 + cell) + cell * TAU).powi(10)),
        "ripple" => (
            r + t * 0.1,
            (-((r - (t * 0.35).rem_euclid(1.5)) * 10.).powi(2)).exp(),
        ),
        "plasma" => (
            (wave(x * 8. + t) + wave(y * 7. - t) + wave(r * 10. + t)) / 3.,
            1.,
        ),
        "checker" => {
            let c = ((x * 12. + t).floor() + (y * 5.).floor()).rem_euclid(2.);
            (c * 0.5 + t * 0.03, c)
        }
        "scan" => (x, (-(x - wave(t)).abs() * 18.).exp()),
        "snake" => {
            let row = (y * 6.).floor();
            let u = if (row as i32) % 2 == 0 { x } else { 1. - x };
            let pos = (row + u) / 6.;
            (pos, (1. - (t * 0.12 - pos).rem_euclid(1.) * 9.).max(0.))
        }
        "orbit" => {
            let ox = 0.5 + 0.4 * t.cos();
            let oy = 0.5 + 0.4 * t.sin();
            let d = ((x - ox).powi(2) + (y - oy).powi(2)).sqrt();
            (t * 0.1, (-d * 12.).exp())
        }
        "confetti" => {
            let h = hash((x * 19.).floor(), (y * 6.).floor(), seed + (t * 2.).floor());
            (h, if h > 0.8 { 1. } else { 0. })
        }
        "lightning" => {
            let strike = hash((t * 3.).floor(), 0., seed);
            let path = wave(y * 8. + (t * 3.).floor());
            (
                0.1,
                if strike > 0.85 {
                    (1. - (x - path).abs() * 8.).max(0.)
                } else {
                    0.
                },
            )
        }
        "ocean" => (
            0.2 + wave(x * 8. - t + y * 4.) * 0.35,
            wave(y * 9. + (x * 5. + t).sin() - t * 1.5),
        ),
        "lava" => {
            let v = wave(x * 7. + t * 0.4) * wave(y * 6. - t * 0.6);
            (v * 0.5, v.powf(0.7))
        }
        "snow" => {
            let col = (x * 19. + (y * 2. + t).sin()).floor();
            let p = (y - t * 0.2 + hash(col, 0., seed)).rem_euclid(1.);
            (0.1, if p < 0.12 { 1. } else { 0. })
        }
        "vortex" => (
            a / TAU - r * 2. + t * 0.2,
            wave(a * 5. - r * 16. + t * 4.) * (1. - r * 0.4).max(0.),
        ),
        "fireworks" => {
            let phase = t.rem_euclid(3.);
            let cx = hash((t / 3.).floor(), 1., seed);
            let cy = hash((t / 3.).floor(), 2., seed);
            let d = ((x - cx).powi(2) + (y - cy).powi(2)).sqrt();
            (
                a / TAU + t,
                (-(d - phase * 0.3).abs() * 30.).exp() * (1. - phase / 3.),
            )
        }
        "heartbeat" => {
            let p = t.rem_euclid(1.);
            let b =
                (-((p - 0.15) * 20.).powi(2)).exp() + 0.65 * (-((p - 0.35) * 22.).powi(2)).exp();
            (x * 0.2, b.min(1.))
        }
        "blink" => (t * 0.2, if t.rem_euclid(1.) < 0.5 { 1. } else { 0. }),
        _ => (0., 0.),
    }
}
pub fn is_audio(engine: &str) -> bool {
    ["equalizer", "spectrum", "audio_pulse", "audio_mood"].contains(&engine)
}
fn audio_sample(
    l: &crate::model::Layer,
    x: f32,
    y: f32,
    t: f32,
    s: &Signals,
    rows: usize,
    cols: usize,
) -> (f32, f32) {
    let gain = l.audio_gain * (1. + (l.dark_gain - 1.) * dark_mix(l, s));
    let normalize = |v: f32| {
        ((v * gain - l.audio_input_min) / (l.audio_input_max - l.audio_input_min)).clamp(0., 1.)
    };
    let level = normalize(s.level);
    let floor = l.audio_floor;
    match l.engine.as_str() {
        "audio_pulse" => (t * 0.08, (level.sqrt() * 1.5).clamp(floor, 1.)),
        "audio_mood" => {
            let bass = s.bands[..5].iter().sum::<f32>();
            let treble = s.bands[10..].iter().sum::<f32>();
            let ratio = treble / (bass + treble + 0.001);
            (0.02 + ratio * 0.6, (level.sqrt() * 1.5).clamp(floor, 1.))
        }
        _ => {
            let horizontal = l.audio_orientation == "horizontal";
            let count = if horizontal { rows } else { cols }.max(1);
            let frequency = if horizontal { 1. - y } else { x }.clamp(0., 0.9999);
            let index = (frequency * count as f32) as usize;
            let lo = (index * 16 / count).min(15);
            let hi = (((index + 1) * 16 / count).max(lo + 1)).min(16);
            let amplitude = normalize(s.bands[lo..hi].iter().copied().fold(0f32, f32::max));
            let intensity = if l.engine == "spectrum" {
                amplitude
            } else if amplitude < 0.001 {
                0.
            } else if amplitude >= 0.999 {
                1.
            } else {
                let position = if horizontal { x } else { 1. - y };
                let cells = if horizontal { cols } else { rows }.max(1) as f32;
                ((amplitude - position) * cells + 0.5).clamp(0., 1.)
            };
            (
                index as f32 / count as f32,
                floor + (1. - floor) * intensity,
            )
        }
    }
}
pub fn needs(scene: &Scene, scripts: &BTreeMap<String, EffectManifest>) -> (bool, bool) {
    let nested =
        scene
            .layers
            .iter()
            .flat_map(|l| &l.cycle_steps)
            .fold((false, false), |(a, v), step| {
                let (aa, vv) = needs(
                    &Scene {
                        name: step.name.clone(),
                        layers: step.layers.clone(),
                        blackout: vec![],
                    },
                    scripts,
                );
                (a || aa, v || vv)
            });
    let audio = nested.0
        || scene.layers.iter().any(|l| {
            l.enabled
                && (is_audio(&l.engine)
                    || l.engine
                        .strip_prefix("script:")
                        .and_then(|id| scripts.get(id))
                        .is_some_and(|m| {
                            m.hue.iter().chain(&m.intensity).any(
                                |i| matches!(i,crate::script::Instruction::Op(op) if op=="audio"),
                            )
                        }))
        });
    let video = nested.1
        || scene
            .layers
            .iter()
            .any(|l| l.enabled && l.engine.starts_with("screen"));
    (audio, video)
}
pub fn render(
    layout: &KeyboardLayout,
    scene: &Scene,
    time: f32,
    brightness: f32,
    signals: &Signals,
    scripts: &BTreeMap<String, EffectManifest>,
) -> LightingFrame {
    render_with_base(layout, scene, time, brightness, signals, scripts, None)
}
/// Compose an overlay against existing colors so multiply, inversion and activity see the real lower layers.
#[allow(clippy::too_many_arguments)]
pub fn render_over(
    layout: &KeyboardLayout,
    scene: &Scene,
    time: f32,
    brightness: f32,
    signals: &Signals,
    scripts: &BTreeMap<String, EffectManifest>,
    base: &[[u8; 3]],
) -> LightingFrame {
    render_with_base(
        layout,
        scene,
        time,
        brightness,
        signals,
        scripts,
        Some(base),
    )
}
#[allow(clippy::too_many_arguments)]
fn render_with_base(
    layout: &KeyboardLayout,
    scene: &Scene,
    time: f32,
    brightness: f32,
    signals: &Signals,
    scripts: &BTreeMap<String, EffectManifest>,
    base: Option<&[[u8; 3]]>,
) -> LightingFrame {
    let mut colors = layout
        .keys
        .iter()
        .enumerate()
        .map(|(i, _)| {
            base.and_then(|b| b.get(i))
                .copied()
                .unwrap_or([0; 3])
                .map(|v| v as f32 / 255.)
        })
        .collect::<Vec<_>>();
    let mut errors = vec![];
    for l in &scene.layers {
        if !l.enabled {
            continue;
        }
        if let Err(e) = crate::model::validate_layer(l) {
            errors.push(e.to_string());
            continue;
        }
        let phase = cycle_phase(l, time);
        let cycle = phase.floor().rem_euclid(1_000_000.) as usize;
        let total: usize = l.cycle_steps.iter().map(|s| s.cycles as usize).sum();
        let cycle_frame = if total > 0 {
            let mut at = cycle % total;
            let step = l
                .cycle_steps
                .iter()
                .find(|s| {
                    if at < s.cycles as usize {
                        true
                    } else {
                        at -= s.cycles as usize;
                        false
                    }
                })
                .expect("validated cycle steps");
            let frame = render(
                layout,
                &Scene {
                    name: step.name.clone(),
                    layers: step.layers.clone(),
                    blackout: vec![],
                },
                phase.rem_euclid(1.)
                    * if l.period_ms > 0 {
                        l.period_ms as f32 / 1000.
                    } else {
                        std::f32::consts::PI / l.speed.max(0.001)
                    },
                1.,
                signals,
                scripts,
            );
            errors.extend(frame.errors);
            Some(frame.colors)
        } else {
            None
        };
        let script = l
            .engine
            .strip_prefix("script:")
            .and_then(|id| scripts.get(id));
        if !ENGINES.iter().any(|e| e.0 == l.engine) && script.is_none() {
            errors.push(format!("Motor no disponible: {}", l.engine));
            continue;
        }
        let mut layer_error = None;
        let mut staged = vec![[0f32; 3]; layout.keys.len()];
        // Membership is evaluated against the layers below, before this layer writes.
        let applies: Vec<bool> = layout
            .keys
            .iter()
            .enumerate()
            .map(|(i, k)| {
                let lit = colors[i].iter().any(|v| *v > 0.0001);
                (l.mask.is_empty() || l.mask.contains(&k.id))
                    && !l.exclude_mask.contains(&k.id)
                    && match l.activity.as_str() {
                        "lit" => lit,
                        "unlit" => !lit,
                        _ => true,
                    }
            })
            .collect();
        let selected: Vec<_> = layout
            .keys
            .iter()
            .enumerate()
            .filter(|(i, _)| applies[*i])
            .map(|(_, k)| k)
            .collect();
        let mut row_set = std::collections::BTreeSet::new();
        let mut col_set = std::collections::BTreeSet::new();
        let mut bounds = [1f32, 1f32, 0f32, 0f32];
        for k in &selected {
            row_set.insert(k.row);
            col_set.insert(k.led_reference / 6);
            bounds[0] = bounds[0].min(k.x / layout.width);
            bounds[1] = bounds[1].min(k.y / layout.height);
            bounds[2] = bounds[2].max((k.x + k.w) / layout.width);
            bounds[3] = bounds[3].max((k.y + k.h) / layout.height);
        }
        for (i, key) in layout.keys.iter().enumerate() {
            if !applies[i] {
                continue;
            }
            let nx = (key.x + key.w * 0.5) / layout.width;
            let ny = (key.y + key.h * 0.5) / layout.height;
            let ang = l.angle.to_radians();
            let (local_x, local_y) = if is_audio(&l.engine) && !l.mask.is_empty() {
                (
                    (nx - bounds[0]) / (bounds[2] - bounds[0]).max(0.001),
                    (ny - bounds[1]) / (bounds[3] - bounds[1]).max(0.001),
                )
            } else {
                (nx, ny)
            };
            let x = 0.5 + ((local_x - 0.5) * ang.cos() - (local_y - 0.5) * ang.sin()) * l.scale;
            let y = 0.5 + ((local_x - 0.5) * ang.sin() + (local_y - 0.5) * ang.cos()) * l.scale;
            let t =
                time * if l.period_ms > 0 {
                    1000. / l.period_ms as f32
                } else {
                    l.speed
                } * if l.reverse { -1. } else { 1. };
            let c = if let Some(frame) = &cycle_frame {
                let envelope = if l.engine == "breathe" {
                    perceptual((1. - (phase * TAU).cos()) * 0.5)
                } else {
                    1.
                };
                let v = l.intensity_min + (l.intensity_max - l.intensity_min) * envelope;
                frame[i].map(|n| n as f32 / 255. * v)
            } else if l.engine == "pixel_art" && l.color_mode == "palette" {
                crate::matrix::art_pixel(l, key, t).unwrap_or([0.; 3])
            } else if l.engine.starts_with("screen") {
                let raw = {
                    if !signals.screen_valid || signals.screen.is_empty() {
                        signals.fallback
                    } else if l.engine == "screen_zones" {
                        let zone = if ny < 0.2 {
                            0
                        } else if nx > 0.78 {
                            2
                        } else {
                            1
                        };
                        signals.screen_stats.zones[zone]
                    } else if l.engine == "screen_dominant" {
                        let mut sum = [0.; 3];
                        for p in &signals.screen {
                            for j in 0..3 {
                                sum[j] += p[j];
                            }
                        }
                        sum.map(|v| v / signals.screen.len() as f32)
                    } else {
                        let ix = (nx * signals.screen_width as f32) as usize;
                        let iy = (ny * signals.screen_height as f32) as usize;
                        *signals
                            .screen
                            .get(
                                iy.min(signals.screen_height.saturating_sub(1))
                                    * signals.screen_width
                                    + ix.min(signals.screen_width.saturating_sub(1)),
                            )
                            .unwrap_or(&signals.fallback)
                    }
                };
                let stats = &signals.screen_stats;
                let rainbow = rgb_mix(l, signals);
                let mix = dark_mix(l, signals);
                let base = if mix > 0. {
                    let alternative = if l.dark_engine == "auto" {
                        vivid(stats.auto_color, l.vivid)
                    } else if l.dark_engine.is_empty() {
                        l.dark_color.unwrap_or([1.; 3])
                    } else {
                        let (h, v) = builtin(&l.dark_engine, x, y, t, l.seed as f32, signals);
                        rgb(h + t * 0.05).map(|c| c * v)
                    };
                    let shown = vivid(raw, l.vivid);
                    std::array::from_fn(|j| shown[j] + (alternative[j] - shown[j]) * mix)
                } else {
                    vivid(raw, l.vivid)
                };
                if rainbow > 0. {
                    let r = rgb((nx + ny * 0.2) * 0.9 + stats.hue_phase);
                    std::array::from_fn(|j| base[j] + (r[j] - base[j]) * rainbow)
                } else {
                    base
                }
            } else {
                let sampled = if let Some(s) = script {
                    s.sample(Context {
                        x,
                        y,
                        t,
                        audio: (signals.level * l.audio_gain).clamp(0., 1.),
                        seed: l.seed as f32,
                    })
                } else if l.engine == "clock" {
                    Ok((
                        nx + t * 0.05,
                        crate::matrix::clock_pixel(l, key, signals.clock, t),
                    ))
                } else if l.engine == "pixel_art" {
                    Ok((
                        nx + t * 0.05,
                        if crate::matrix::art_pixel(l, key, t).is_some() {
                            1.
                        } else {
                            0.
                        },
                    ))
                } else if is_audio(&l.engine) {
                    Ok(audio_sample(
                        l,
                        x,
                        y,
                        t,
                        signals,
                        row_set.len(),
                        col_set.len(),
                    ))
                } else {
                    Ok(builtin(
                        &l.engine,
                        x,
                        y,
                        if l.engine == "breathe" {
                            phase * std::f32::consts::PI
                        } else {
                            t
                        },
                        l.seed as f32,
                        signals,
                    ))
                };
                match sampled {
                    Ok((h, v)) => {
                        let color = match l.color_mode.as_str() {
                            "single" => l.palette[0],
                            "cycle_palette" => l.palette[cycle % l.palette.len()],
                            "cycle_rgb" => rgb(hash(cycle as f32, 0., l.seed as f32)),
                            "rgb" => rgb(h + if l.engine == "audio_mood" {
                                0.
                            } else {
                                t * 0.05
                            }),
                            "random" => {
                                let phase = t.abs() * 0.4;
                                let step = phase.floor();
                                let cell = key.id as f32;
                                let a = hash(cell, step, l.seed as f32);
                                let b = hash(cell, step + 1., l.seed as f32);
                                let f = phase.fract();
                                let smooth = f * f * (3. - 2. * f);
                                rgb(a + ((b - a + 0.5).rem_euclid(1.) - 0.5) * smooth)
                            }
                            _ => palette(&l.palette, h),
                        };
                        color.map(|n| {
                            n * (l.intensity_min
                                + (l.intensity_max - l.intensity_min) * v.clamp(0., 1.))
                        })
                    }
                    Err(e) => {
                        layer_error = Some(format!("{}: {e}", l.name));
                        break;
                    }
                }
            };
            staged[i] = if l.engine.starts_with("screen")
                || (l.engine == "pixel_art" && l.color_mode == "palette")
            {
                let peak = c.into_iter().fold(0f32, f32::max);
                if peak > 0. {
                    c.map(|v| {
                        v / peak * (l.intensity_min + (l.intensity_max - l.intensity_min) * peak)
                    })
                } else {
                    c
                }
            } else {
                c
            };
        }
        if let Some(e) = layer_error {
            errors.push(e);
            continue;
        }
        for (i, key) in layout.keys.iter().enumerate() {
            if !applies[i] {
                continue;
            }
            if l.engine == "pixel_art"
                && crate::matrix::art_pixel(
                    l,
                    key,
                    time * if l.period_ms > 0 {
                        1000. / l.period_ms as f32
                    } else {
                        l.speed
                    } * if l.reverse { -1. } else { 1. },
                )
                .is_none()
            {
                continue;
            }
            colors[i] = blend_color(
                colors[i],
                staged[i].map(|v| {
                    v * l.brightness
                        * if base.is_some() {
                            brightness.clamp(0., 1.)
                        } else {
                            1.
                        }
                }),
                l.opacity,
                &l.blend,
            );
        }
    }
    for (i, k) in layout.keys.iter().enumerate() {
        if scene.blackout.contains(&k.id) {
            colors[i] = [0.; 3];
        }
    }
    LightingFrame {
        colors: colors
            .iter()
            .map(|c| {
                c.map(|v| {
                    (v * if base.is_some() {
                        1.
                    } else {
                        brightness.clamp(0., 1.)
                    } * 255.)
                        .clamp(0., 255.) as u8
                })
            })
            .collect(),
        errors,
    }
}

#[cfg(test)]
mod vivid_tests {
    #[test]
    fn keeps_hue_whites_and_blacks() {
        let orange = super::vivid([1., 0.5, 0.25], 0.8);
        assert!(orange[0] > 0.99 && orange[1] > 0.2 && orange[1] < 0.5 && orange[2] < orange[1]);
        assert_eq!(super::vivid([0.8, 0.8, 0.8], 1.), [0.8, 0.8, 0.8]);
        assert_eq!(super::vivid([0.01, 0., 0.], 1.), [0.01, 0., 0.]);
        let dull = super::vivid([0.4, 0.3, 0.3], 0.8);
        assert!(dull[0] > 0.5 && dull[1] < 0.3);
    }
}
