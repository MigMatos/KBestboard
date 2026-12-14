//! Version 1.1 profile policy, cycle programs and reactive lighting.
use crate::{
    effects::{self, Signals},
    layout::KeyboardLayout,
    model::{Color, Layer, Profile, Scene, Settings},
    script::EffectManifest,
};
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
pub struct CycleStep {
    pub name: String,
    pub cycles: u32,
    pub layers: Vec<Layer>,
}

#[derive(Clone, Debug, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct ProfileSettings {
    pub enabled: bool,
    pub brightness: Option<f32>,
    pub brightness_min: f32,
    pub brightness_max: Option<f32>,
    pub brightness_min_threshold: f32,
    pub render_fps: Option<u32>,
    pub device_fps: Option<u32>,
    pub capture: Option<crate::model::CaptureSettings>,
}
impl ProfileSettings {
    pub fn apply(&self, base: &Settings) -> Settings {
        let mut s = base.clone();
        if self.enabled {
            if let Some(v) = self.brightness {
                s.brightness = v;
            }
            if let Some(v) = self.render_fps {
                s.render_fps = v;
            }
            if let Some(v) = self.device_fps {
                s.device_fps = v;
            }
            if let Some(v) = &self.capture {
                s.capture = v.clone();
            }
        }
        s
    }
    pub fn validate(&self, base: &Settings) -> anyhow::Result<()> {
        anyhow::ensure!(
            self.brightness_min.is_finite()
                && self.brightness_min >= 0.
                && self.brightness_min <= self.brightness_max.unwrap_or(1.)
                && self.brightness_max.is_none_or(|v| v.is_finite() && v <= 1.)
                && (0. ..=1.).contains(&self.brightness_min_threshold),
            "Rango de brillo del perfil inválido"
        );
        // Validate overrides even while disabled, without recursively validating this profile.
        let mut overrides = self.clone();
        overrides.enabled = true;
        crate::model::validate_settings(&overrides.apply(base))
    }
}

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
pub struct PluginWindow {
    pub plugin_id: String,
    pub days: Vec<u8>, // Monday = 0
    pub start_minute: u16,
    pub end_minute: u16,
    #[serde(default)]
    pub from_date: Option<u32>, // YYYYMMDD, local
    #[serde(default)]
    pub through_date: Option<u32>,
}
#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(default)]
pub struct PluginPolicy {
    pub mode: String,
    pub ids: Vec<String>,
    pub windows: Vec<PluginWindow>,
}
impl Default for PluginPolicy {
    fn default() -> Self {
        Self {
            mode: "none".into(),
            ids: vec![],
            windows: vec![],
        }
    }
}
impl PluginPolicy {
    pub fn allows(&self, id: &str, day: u8, minute: u16, date: u32) -> bool {
        if self.mode == "none" || (self.mode == "selected" && !self.ids.iter().any(|v| v == id)) {
            return false;
        }
        let rules: Vec<_> = self.windows.iter().filter(|r| r.plugin_id == id).collect();
        rules.is_empty()
            || rules.iter().any(|r| {
                r.from_date.is_none_or(|v| date >= v)
                    && r.through_date.is_none_or(|v| date <= v)
                    && if r.start_minute <= r.end_minute {
                        r.days.contains(&day) && minute >= r.start_minute && minute < r.end_minute
                    } else {
                        (r.days.contains(&day) && minute >= r.start_minute)
                            || (r.days.contains(&((day + 6) % 7)) && minute < r.end_minute)
                    }
            })
    }
    pub fn validate(&self) -> anyhow::Result<()> {
        anyhow::ensure!(
            ["all", "none", "selected"].contains(&self.mode.as_str())
                && self.ids.len() <= 128
                && self.windows.len() <= 256,
            "Política de plugins inválida"
        );
        for r in &self.windows {
            anyhow::ensure!(
                !r.plugin_id.is_empty()
                    && r.plugin_id.len() <= 128
                    && !r.days.is_empty()
                    && r.days.iter().all(|v| *v <= 6)
                    && r.start_minute < 1440
                    && r.end_minute <= 1440
                    && r.from_date.zip(r.through_date).is_none_or(|(a, b)| a <= b),
                "Horario de plugin inválido"
            );
        }
        Ok(())
    }
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct ExternalGroup {
    pub id: String,
    pub name: String,
    pub kind: String,
    pub executable: String,
    pub profiles: Vec<Profile>,
    #[serde(default)]
    pub active_profile: Option<String>,
    #[serde(default)]
    pub reserved_keys: Vec<u16>,
    #[serde(default)]
    pub revision: u64,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct ActionSpec {
    pub id: String,
    pub name: String,
    pub enabled: bool,
    pub keys: Vec<u16>, // empty: any key; all chord members must be down
    pub event: String,
    pub shape: String,
    pub origin: String,
    pub duration_ms: u32,
    pub delay_ms: u32,
    pub cooldown_ms: u32,
    pub radius: f32,
    pub blend: String,
    pub opacity: f32,
    pub idle: String,
    pub transitions: String,
    #[serde(default = "default_action_color")]
    pub color: String,
    pub layers: Vec<Layer>,
}
fn default_action_color() -> String {
    "layers".into()
}
impl ActionSpec {
    pub fn validate(&self) -> anyhow::Result<()> {
        anyhow::ensure!(
            !self.id.is_empty()
                && self.id.len() <= 128
                && !self.name.is_empty()
                && self.name.len() <= 256
                && self.keys.len() <= 16
                && self
                    .keys
                    .iter()
                    .all(|v| (1..=crate::layout::MAX_KEYS as u16).contains(v)),
            "Acción o combinación de teclas inválida"
        );
        anyhow::ensure!(
            ["press", "release"].contains(&self.event.as_str())
                && [
                    "circle", "cross", "row", "column", "square", "diamond", "keys", "all"
                ]
                .contains(&self.shape.as_str())
                && ["pressed", "center"].contains(&self.origin.as_str())
                && ["layers", "spectrum"].contains(&self.color.as_str()),
            "Disparador de acción inválido"
        );
        anyhow::ensure!(
            (50..=60000).contains(&self.duration_ms)
                && self.delay_ms <= 60000
                && self.cooldown_ms <= 60000
                && self.radius.is_finite()
                && (0.01..=2.).contains(&self.radius)
                && effects::BLENDS.contains(&self.blend.as_str())
                && self.opacity.is_finite()
                && (0.0..=1.).contains(&self.opacity),
            "Tiempo, geometría o mezcla de acción inválida"
        );
        anyhow::ensure!(
            ["overlay", "replace", "ignore"].contains(&self.idle.as_str())
                && ["overlay", "replace", "ignore"].contains(&self.transitions.as_str())
                && !self.layers.is_empty()
                && self.layers.len() <= 8,
            "Composición de acción inválida"
        );
        for l in &self.layers {
            crate::model::validate_layer(l)?;
        }
        Ok(())
    }
}
pub fn limit_brightness(colors: &mut [[u8; 3]], settings: &ProfileSettings) {
    if !settings.enabled {
        return;
    }
    for c in colors {
        let peak = *c.iter().max().unwrap_or(&0) as f32 / 255.;
        if peak > settings.brightness_min_threshold {
            let v = peak.clamp(
                settings.brightness_min,
                settings.brightness_max.unwrap_or(1.),
            ) / peak;
            *c = c.map(|n| (n as f32 * v).round().clamp(0., 255.) as u8);
        } else if settings.brightness_min_threshold > 0. {
            *c = [0; 3];
        }
    }
}

/// Evens out the supply sag of the K500: a heavily lit frame dims every LED,
/// so lighter frames are scaled down to the brightness of a fully lit one.
pub fn compensate_load(colors: &mut [[u8; 3]], strength: f32, ceiling: u8) {
    if strength <= 0. || colors.is_empty() {
        return;
    }
    const WEIGHT: [f32; 3] = [0.7, 1., 1.];
    let load = colors
        .iter()
        .map(|c| c.iter().map(|v| *v as f32 / 255.).sum::<f32>() / 3.)
        .sum::<f32>()
        / colors.len() as f32
        * ceiling as f32
        / 255.;
    for c in colors {
        for (j, v) in c.iter_mut().enumerate() {
            let k = strength * WEIGHT[j];
            *v = (*v as f32 * (1. - k) / (1. - k * load))
                .round()
                .clamp(0., 255.) as u8;
        }
    }
}

#[cfg(test)]
mod load_tests {
    #[test]
    fn full_frames_untouched_and_dark_frames_dimmed() {
        let mut full = vec![[255u8; 3]; 95];
        super::compensate_load(&mut full, 0.3, 255);
        assert!(full.iter().all(|c| *c == [255; 3]));
        let mut sparse = vec![[0u8; 3]; 95];
        sparse[0] = [255, 255, 255];
        super::compensate_load(&mut sparse, 0.3, 255);
        assert!(sparse[0][1] < 185 && sparse[0][0] > sparse[0][1]);
        let mut off = sparse.clone();
        super::compensate_load(&mut off, 0., 255);
        assert_eq!(off, sparse);
    }
}

#[derive(Clone)]
pub struct ActionRun {
    pub spec: ActionSpec,
    pub keys: Vec<u16>,
    pub at: f64,
}
#[allow(clippy::too_many_arguments)]
pub fn apply_actions(
    layout: &KeyboardLayout,
    colors: &mut [[u8; 3]],
    runs: &[ActionRun],
    now: f64,
    in_transition: bool,
    signals: &Signals,
    scripts: &BTreeMap<String, EffectManifest>,
    brightness: f32,
) {
    for run in runs {
        let elapsed = (now - run.at) * 1000. - run.spec.delay_ms as f64;
        if elapsed < 0.
            || elapsed >= run.spec.duration_ms as f64
            || (in_transition && run.spec.transitions == "ignore")
            || (!in_transition && run.spec.idle == "ignore")
        {
            continue;
        }
        let s = &run.spec;
        let frame = effects::render(
            layout,
            &Scene {
                name: s.name.clone(),
                layers: s.layers.clone(),
                blackout: vec![],
            },
            elapsed as f32 / 1000.,
            brightness,
            signals,
            scripts,
        );
        let origins: Vec<_> = if s.origin == "center" {
            vec![[0.5, 0.5 * layout.height / layout.width]]
        } else {
            layout
                .keys
                .iter()
                .filter(|k| run.keys.contains(&k.id))
                .map(|k| {
                    [
                        (k.x + k.w * 0.5) / layout.width,
                        (k.y + k.h * 0.5) / layout.width,
                    ]
                })
                .collect()
        };
        if (in_transition && s.transitions == "replace") || (!in_transition && s.idle == "replace")
        {
            colors.fill([0; 3]);
        }
        let progress = elapsed as f32 / s.duration_ms as f32;
        let fade = effects::perceptual(1. - progress);
        for (i, k) in layout.keys.iter().enumerate() {
            let x = (k.x + k.w * 0.5) / layout.width;
            let y = (k.y + k.h * 0.5) / layout.width;
            let distance = origins
                .iter()
                .map(|o| {
                    let dx = (x - o[0]).abs();
                    let dy = (y - o[1]).abs();
                    match s.shape.as_str() {
                        "square" => dx.max(dy),
                        "diamond" => dx + dy,
                        "row" if dy < 0.03 => dx,
                        "column" if dx < 0.03 => dy,
                        "row" | "column" => 10.,
                        "cross" => {
                            if dx < 0.035 || dy < 0.035 {
                                dx.max(dy)
                            } else {
                                10.
                            }
                        }
                        _ => (dx * dx + dy * dy).sqrt(),
                    }
                })
                .fold(f32::INFINITY, f32::min);
            let alpha = match s.shape.as_str() {
                "all" => fade,
                "keys" => {
                    if run.keys.contains(&k.id) {
                        fade
                    } else {
                        0.
                    }
                }
                _ => (1. - ((distance - progress * s.radius) / 0.07).abs()).max(0.) * fade,
            };
            if alpha <= 0. {
                continue;
            }
            let dst: Color = colors[i].map(|v| v as f32 / 255.);
            let src: Color = if s.color == "spectrum" {
                effects::rgb(distance * 1.6 - progress * 0.6 + run.at as f32 * 0.13)
                    .map(|v| v * brightness)
            } else {
                frame.colors[i].map(|v| v as f32 / 255.)
            };
            colors[i] = effects::blend_color(dst, src, alpha * s.opacity, &s.blend)
                .map(|v| (v * 255.).round().clamp(0., 255.) as u8);
        }
    }
}
