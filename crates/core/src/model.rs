use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, BTreeSet};

pub const SCHEMA_VERSION: u32 = 1;
pub type KeyId = u16;
pub type Color = [f32; 3];

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
pub struct Layer {
    #[serde(default)]
    pub intensity_min: f32,
    #[serde(default = "yes_float")]
    pub intensity_max: f32,
    #[serde(default)]
    pub cycle_steps: Vec<crate::automation::CycleStep>,
    pub name: String,
    pub engine: String,
    pub enabled: bool,
    pub opacity: f32,
    pub blend: String,
    pub speed: f32,
    pub scale: f32,
    pub angle: f32,
    pub palette: Vec<Color>,
    #[serde(default = "default_color_mode")]
    pub color_mode: String,
    #[serde(default = "default_audio_orientation")]
    pub audio_orientation: String,
    #[serde(default = "default_audio_gain")]
    pub audio_gain: f32,
    #[serde(default)]
    pub audio_floor: f32,
    #[serde(default = "seconds_off")]
    pub clock_seconds: String,
    #[serde(default = "yes")]
    pub clock_24h: bool,
    #[serde(default = "yes")]
    pub clock_blink: bool,
    #[serde(default)]
    pub pixel_frames: Vec<PixelFrame>,
    #[serde(default)]
    pub exclude_mask: Vec<KeyId>,
    #[serde(default = "default_activity")]
    pub activity: String,
    #[serde(default = "yes_float")]
    pub brightness: f32,
    #[serde(default)]
    pub vivid: f32,
    #[serde(default)]
    pub dark_ratio: f32,
    #[serde(default)]
    pub dark_color: Option<Color>,
    #[serde(default)]
    pub dark_engine: String,
    #[serde(default)]
    pub rgb_auto: bool,
    #[serde(default)]
    pub dark_hold_ms: u32,
    #[serde(default)]
    pub dark_fade_in_ms: u32,
    #[serde(default)]
    pub dark_fade_out_ms: u32,
    #[serde(default = "yes_float")]
    pub dark_gain: f32,
    #[serde(default)]
    pub rgb_hold_ms: u32,
    #[serde(default)]
    pub rgb_fade_in_ms: u32,
    #[serde(default)]
    pub rgb_fade_out_ms: u32,
    #[serde(default)]
    pub period_ms: u32,
    #[serde(default)]
    pub audio_input_min: f32,
    #[serde(default = "yes_float")]
    pub audio_input_max: f32,
    pub mask: Vec<KeyId>,
    pub reverse: bool,
    pub seed: u32,
}
impl Layer {
    pub fn new(engine: &str) -> Self {
        Self {
            intensity_min: 0.,
            intensity_max: 1.,
            cycle_steps: vec![],
            name: engine.into(),
            engine: engine.into(),
            enabled: true,
            opacity: 1.,
            blend: "normal".into(),
            speed: 0.65,
            scale: 1.,
            angle: 0.,
            palette: vec![[0.1, 0.8, 1.], [0.55, 0.22, 1.], [1., 0.12, 0.5]],
            color_mode: default_color_mode(),
            audio_orientation: default_audio_orientation(),
            audio_gain: default_audio_gain(),
            audio_floor: 0.,
            clock_seconds: seconds_off(),
            clock_24h: true,
            clock_blink: true,
            pixel_frames: vec![],
            exclude_mask: vec![],
            activity: default_activity(),
            brightness: 1.,
            vivid: 0.,
            dark_ratio: 0.,
            dark_color: None,
            dark_engine: String::new(),
            rgb_auto: false,
            dark_hold_ms: 0,
            dark_fade_in_ms: 0,
            dark_fade_out_ms: 0,
            dark_gain: 1.,
            rgb_hold_ms: 0,
            rgb_fade_in_ms: 0,
            rgb_fade_out_ms: 0,
            period_ms: 0,
            audio_input_min: 0.,
            audio_input_max: 1.,
            mask: vec![],
            reverse: false,
            seed: 1,
        }
    }
}
fn default_color_mode() -> String {
    "palette".into()
}
fn default_audio_orientation() -> String {
    "horizontal".into()
}
fn default_audio_gain() -> f32 {
    2.5
}
fn seconds_off() -> String {
    "off".into()
}
fn default_activity() -> String {
    "all".into()
}
fn yes_float() -> f32 {
    1.
}
fn yes() -> bool {
    true
}
fn default_language() -> String {
    "en".into()
}
fn default_led_limit() -> u8 {
    255
}

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
pub struct PixelFrame {
    pub duration_ms: u32,
    pub pixels: Vec<Option<Color>>,
}
#[derive(Clone, Debug, Default, Serialize, Deserialize)]
#[serde(tag = "mode", rename_all = "snake_case")]
pub enum DisplayOffBehavior {
    Keep,
    #[default]
    Off,
    Profile {
        profile_id: String,
    },
}
fn default_audio_fps() -> u32 {
    30
}
fn default_device_fps() -> u32 {
    20
}

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
pub struct Scene {
    pub name: String,
    pub layers: Vec<Layer>,
    #[serde(default)]
    pub blackout: Vec<KeyId>,
}
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Rule {
    pub executable: String,
    pub title_contains: String,
    pub enabled: bool,
}
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Profile {
    #[serde(default)]
    pub settings: crate::automation::ProfileSettings,
    #[serde(default)]
    pub plugins: crate::automation::PluginPolicy,
    #[serde(default)]
    pub actions: Vec<crate::automation::ActionSpec>,
    pub id: String,
    pub name: String,
    pub rules: Vec<Rule>,
    pub scene: Scene,
    pub assignments: BTreeMap<KeyId, String>,
    pub remaps: BTreeMap<KeyId, KeyId>,
    #[serde(default)]
    pub entry: crate::transitions::TransitionSpec,
    #[serde(default)]
    pub exit: crate::transitions::TransitionSpec,
}
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct CaptureSettings {
    /// Post-process full-monitor sidebars; null preserves the original spatial mapping.
    #[serde(default)]
    pub spatial_content_aspect: Option<f32>,
    #[serde(default)]
    pub spatial_edge_hold_ms: u32,
    #[serde(default)]
    pub fast_transients: bool,
    #[serde(default)]
    pub application: String,
    #[serde(default)]
    pub application_foreground_only: bool,
    pub video_fps: u32,
    pub monitor: u32,
    pub follow_active_monitor: bool,
    pub region: Option<[f32; 4]>,
    pub fallback: Color,
    pub audio_device: String,
    #[serde(default)]
    pub audio_application: String,
    #[serde(default)]
    pub smoothing_ms: u32,
    #[serde(default = "default_audio_fps")]
    pub audio_fps: u32,
}
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Settings {
    #[serde(default = "default_language")]
    pub language: String,
    #[serde(default)]
    pub onboarding_completed: bool,
    #[serde(default)]
    pub keyboard_layout: String,
    #[serde(default)]
    pub light_theme: bool,
    pub brightness: f32,
    pub render_fps: u32,
    #[serde(default = "default_device_fps")]
    pub device_fps: u32,
    /// Host-wide output ceiling; external subprofiles cannot override this limit.
    #[serde(default)]
    pub device_fps_limit: Option<u32>,
    #[serde(default)]
    pub high_performance: bool,
    #[serde(default)]
    pub auto_connect_lighting: bool,
    #[serde(default)]
    pub display_off: DisplayOffBehavior,
    #[serde(default = "default_led_limit")]
    pub device_brightness_limit: u8,
    #[serde(default)]
    pub load_compensation: f32,
    pub paused: bool,
    pub reduced_motion: bool,
    pub start_with_windows: bool,
    pub capture: CaptureSettings,
}
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Config {
    #[serde(default)]
    pub external_groups: Vec<crate::automation::ExternalGroup>,
    pub schema_version: u32,
    pub profiles: Vec<Profile>,
    pub manual_profile: Option<String>,
    pub groups: BTreeMap<String, Vec<KeyId>>,
    pub macros: Vec<crate::macros::MacroSequence>,
    pub settings: Settings,
}
impl Default for Config {
    fn default() -> Self {
        Self {
            external_groups: vec![],
            schema_version: SCHEMA_VERSION,
            profiles: vec![Profile {
                settings: Default::default(),
                plugins: Default::default(),
                actions: vec![],
                id: "general".into(),
                name: "General".into(),
                rules: vec![],
                scene: Scene {
                    blackout: vec![],
                    name: "Aurora · Estudio".into(),
                    layers: vec![Layer::new("aurora")],
                },
                assignments: BTreeMap::new(),
                remaps: BTreeMap::new(),
                entry: Default::default(),
                exit: Default::default(),
            }],
            manual_profile: None,
            groups: BTreeMap::new(),
            macros: vec![],
            settings: Settings {
                language: default_language(),
                onboarding_completed: false,
                keyboard_layout: String::new(),
                light_theme: false,
                brightness: 1.,
                render_fps: 20,
                device_fps: default_device_fps(),
                device_fps_limit: None,
                high_performance: false,
                auto_connect_lighting: false,
                display_off: Default::default(),
                device_brightness_limit: default_led_limit(),
                load_compensation: 0.,
                paused: false,
                reduced_motion: false,
                start_with_windows: false,
                capture: CaptureSettings {
                    spatial_content_aspect: None,
                    spatial_edge_hold_ms: 0,
                    fast_transients: false,
                    application: String::new(),
                    application_foreground_only: false,
                    video_fps: 1,
                    monitor: 0,
                    follow_active_monitor: true,
                    region: None,
                    fallback: [0.12, 0.18, 0.3],
                    audio_device: String::new(),
                    audio_application: String::new(),
                    smoothing_ms: 0,
                    audio_fps: default_audio_fps(),
                },
            },
        }
    }
}
fn bounded(n: f32, lo: f32, hi: f32) -> bool {
    n.is_finite() && (lo..=hi).contains(&n)
}
impl Config {
    pub fn validate(&self) -> anyhow::Result<()> {
        anyhow::ensure!(
            self.schema_version == SCHEMA_VERSION,
            "Versión de configuración incompatible"
        );
        anyhow::ensure!(
            self.profiles.first().is_some_and(|p| p.id == "general"),
            "El primer perfil debe ser General"
        );
        let mut ids = BTreeSet::new();
        let mut macro_ids = BTreeSet::new();
        for m in &self.macros {
            m.validate()?;
            anyhow::ensure!(macro_ids.insert(m.id.clone()), "Macro duplicada");
        }
        anyhow::ensure!(
            self.profiles.len() <= 256 && self.external_groups.len() <= 128,
            "Demasiados perfiles o aplicaciones"
        );
        let mut group_ids = BTreeSet::new();
        for g in &self.external_groups {
            anyhow::ensure!(
                !g.id.is_empty()
                    && g.id.len() <= 128
                    && group_ids.insert(&g.id)
                    && ["application", "plugin"].contains(&g.kind.as_str())
                    && g.profiles.len() <= 64
                    && g.reserved_keys.len() <= crate::layout::MAX_KEYS
                    && g.reserved_keys
                        .iter()
                        .all(|v| (1..=crate::layout::MAX_KEYS as u16).contains(v)),
                "Grupo externo inválido"
            );
            anyhow::ensure!(
                g.active_profile
                    .as_ref()
                    .is_none_or(|id| g.profiles.iter().any(|p| &p.id == id)),
                "Subperfil activo inexistente"
            );
        }
        for p in self
            .profiles
            .iter()
            .chain(self.external_groups.iter().flat_map(|g| &g.profiles))
        {
            p.settings.validate(&self.settings)?;
            p.plugins.validate()?;
            anyhow::ensure!(p.actions.len() <= 32, "Máximo 32 acciones");
            let mut action_ids = BTreeSet::new();
            for a in &p.actions {
                a.validate()?;
                anyhow::ensure!(action_ids.insert(&a.id), "Acción duplicada");
            }
            p.entry.validate()?;
            p.exit.validate()?;
            anyhow::ensure!(
                !p.id.is_empty() && ids.insert(p.id.clone()),
                "Identificador de perfil duplicado o vacío"
            );
            anyhow::ensure!(
                !p.name.trim().is_empty() && p.name.len() <= 256,
                "Nombre de perfil inválido"
            );
            anyhow::ensure!(p.scene.layers.len() <= 32, "Máximo 32 capas por escena");
            anyhow::ensure!(
                p.scene.blackout.len() <= crate::layout::MAX_KEYS
                    && p.scene
                        .blackout
                        .iter()
                        .all(|id| (1..=crate::layout::MAX_KEYS as u16).contains(id)),
                "Teclas bloqueadas inválidas"
            );
            for l in &p.scene.layers {
                validate_layer(l)?;
            }
            for r in &p.rules {
                anyhow::ensure!(
                    r.executable.len() <= 32768 && r.title_contains.len() <= 1024,
                    "Regla demasiado larga"
                );
            }
            for (key, id) in &p.assignments {
                anyhow::ensure!(
                    (1..=crate::layout::MAX_KEYS as u16).contains(key) && macro_ids.contains(id),
                    "Asignación de macro inválida"
                );
            }
            for (src, dst) in &p.remaps {
                anyhow::ensure!(
                    (1..=crate::layout::MAX_KEYS as u16).contains(src)
                        && (1..=crate::layout::MAX_KEYS as u16).contains(dst)
                        && *src != 88
                        && *dst != 88,
                    "Remapeo inválido o Fn no disponible"
                );
            }
        }
        if let Some(id) = &self.manual_profile {
            anyhow::ensure!(
                self.profiles.iter().any(|p| &p.id == id),
                "Perfil manual inexistente"
            );
        }
        for keys in self.groups.values() {
            anyhow::ensure!(
                keys.len() <= crate::layout::MAX_KEYS
                    && keys
                        .iter()
                        .all(|k| (1..=crate::layout::MAX_KEYS as u16).contains(k)),
                "Grupo de teclas inválido"
            );
        }
        if let DisplayOffBehavior::Profile { profile_id } = &self.settings.display_off {
            anyhow::ensure!(
                self.profiles.iter().any(|p| &p.id == profile_id),
                "Perfil de pantalla apagada inexistente"
            );
        }
        validate_settings(&self.settings)
    }
}
pub fn validate_settings(s: &Settings) -> anyhow::Result<()> {
    anyhow::ensure!(
        ["en", "es", "ko", "zh-CN", "ru"].contains(&s.language.as_str()),
        "Unsupported language"
    );
    anyhow::ensure!(
        s.keyboard_layout.len() <= 128
            && s.keyboard_layout
                .bytes()
                .all(|c| c.is_ascii_alphanumeric() || b"_-".contains(&c)),
        "Invalid layout ID"
    );
    anyhow::ensure!(
        bounded(s.brightness, 0., 1.)
            && (1..=60).contains(&s.render_fps)
            && (1..=30).contains(&s.device_fps)
            && s.device_fps_limit.is_none_or(|v| (1..=20).contains(&v))
            && bounded(s.load_compensation, 0., 0.9),
        "Brillo o frecuencia fuera de rango"
    );
    anyhow::ensure!(
        (1..=60).contains(&s.capture.video_fps) && (5..=120).contains(&s.capture.audio_fps),
        "Captura de vídeo: 1 a 60 Hz; análisis de audio: 5 a 120 Hz"
    );
    anyhow::ensure!(
        s.capture.fallback.iter().all(|c| bounded(*c, 0., 1.)),
        "Color de respaldo inválido"
    );
    anyhow::ensure!(
        s.capture
            .spatial_content_aspect
            .is_none_or(|v| bounded(v, 0.25, 4.))
            && s.capture.spatial_edge_hold_ms <= 2000,
        "Geometría o retención espacial fuera de rango"
    );
    if let Some([x, y, w, h]) = s.capture.region {
        anyhow::ensure!(
            bounded(x, 0., 1.)
                && bounded(y, 0., 1.)
                && bounded(w, 0.01, 1.)
                && bounded(h, 0.01, 1.)
                && x + w <= 1.001
                && y + h <= 1.001,
            "Región normalizada fuera de pantalla"
        );
    }
    anyhow::ensure!(
        s.capture.application.len() <= 32768
            && s.capture.audio_application.len() <= 32768
            && s.capture.smoothing_ms <= 1000,
        "Ruta de captura demasiado larga"
    );
    Ok(())
}
pub fn validate_layer(l: &Layer) -> anyhow::Result<()> {
    anyhow::ensure!(
        bounded(l.intensity_min, 0., 1.)
            && bounded(l.intensity_max, 0., 1.)
            && l.intensity_min <= l.intensity_max
            && l.cycle_steps.len() <= 32,
        "Rango de intensidad o secuencia inválido"
    );
    for step in &l.cycle_steps {
        anyhow::ensure!(
            (1..=1000).contains(&step.cycles)
                && !step.layers.is_empty()
                && step.layers.len() <= 8
                && step.layers.iter().all(|l| l.cycle_steps.is_empty()),
            "Paso de ciclo inválido; no se permiten secuencias anidadas"
        );
        for child in &step.layers {
            validate_layer(child)?;
        }
    }
    anyhow::ensure!(
        l.exclude_mask.len() <= crate::layout::MAX_KEYS
            && l.exclude_mask
                .iter()
                .all(|id| (1..=crate::layout::MAX_KEYS as u16).contains(id))
            && ["all", "lit", "unlit"].contains(&l.activity.as_str()),
        "Selección dinámica inválida"
    );
    anyhow::ensure!(
        bounded(l.brightness, 0., 1.)
            && bounded(l.vivid, 0., 1.)
            && bounded(l.dark_ratio, 0., 1.)
            && l.dark_color
                .is_none_or(|c| c.iter().all(|v| v.is_finite() && (0.0..=1.).contains(v)))
            && l.dark_hold_ms <= 60000
            && l.dark_fade_in_ms <= 10000
            && l.dark_fade_out_ms <= 10000
            && bounded(l.dark_gain, 0., 4.)
            && l.rgb_hold_ms <= 60000
            && l.rgb_fade_in_ms <= 10000
            && l.rgb_fade_out_ms <= 10000
            && (l.dark_engine.is_empty()
                || l.dark_engine == "auto"
                || crate::effects::ENGINES
                    .iter()
                    .any(|(id, _)| *id == l.dark_engine && !id.starts_with("screen")))
            && (l.period_ms == 0 || (50..=600000).contains(&l.period_ms))
            && bounded(l.audio_input_min, 0., 1.)
            && bounded(l.audio_input_max, 0., 1.)
            && l.audio_input_max - l.audio_input_min >= 0.0001,
        "Rango de brillo, intervalo o audio inválido"
    );
    anyhow::ensure!(
        ["off", "bar", "scroll"].contains(&l.clock_seconds.as_str()) && l.pixel_frames.len() <= 60,
        "Parámetros de reloj o pixel art inválidos"
    );
    for frame in &l.pixel_frames {
        anyhow::ensure!(
            (20..=60000).contains(&frame.duration_ms)
                && frame.pixels.len() == 102
                && frame
                    .pixels
                    .iter()
                    .flatten()
                    .flatten()
                    .all(|v| bounded(*v, 0., 1.)),
            "Fotograma de pixel art inválido (17 × 6)"
        );
    }
    anyhow::ensure!(
        ["horizontal", "vertical"].contains(&l.audio_orientation.as_str())
            && bounded(l.audio_gain, 0.1, 32.)
            && bounded(l.audio_floor, 0., 1.),
        "Parámetros de audio inválidos"
    );
    anyhow::ensure!(
        [
            "palette",
            "rgb",
            "random",
            "single",
            "cycle_palette",
            "cycle_rgb"
        ]
        .contains(&l.color_mode.as_str()),
        "Modo de color desconocido"
    );
    anyhow::ensure!(
        bounded(l.opacity, 0., 1.)
            && bounded(l.speed, 0., 10.)
            && bounded(l.scale, 0.1, 10.)
            && bounded(l.angle, -360., 360.),
        "Parámetros de capa fuera de rango"
    );
    anyhow::ensure!(
        !l.palette.is_empty()
            && l.palette.len() <= 16
            && l.palette.iter().flatten().all(|c| bounded(*c, 0., 1.)),
        "Paleta inválida"
    );
    anyhow::ensure!(
        crate::effects::BLENDS.contains(&l.blend.as_str()),
        "Mezcla desconocida"
    );
    anyhow::ensure!(
        l.mask.len() <= crate::layout::MAX_KEYS
            && l.mask
                .iter()
                .all(|k| (1..=crate::layout::MAX_KEYS as u16).contains(k)),
        "Máscara inválida"
    );
    anyhow::ensure!(
        !l.engine.is_empty() && l.engine.len() <= 128,
        "Motor inválido"
    );
    Ok(())
}
