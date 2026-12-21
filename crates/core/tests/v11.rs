use k500_core::{
    automation::*,
    effects::{self, Signals},
    layout,
    model::{Config, Layer, Scene},
};
use std::collections::BTreeMap;
fn solid(c: [f32; 3]) -> Layer {
    let mut l = Layer::new("solid");
    l.color_mode = "single".into();
    l.palette = vec![c];
    l
}
fn draw(l: Layer, t: f32) -> Vec<[u8; 3]> {
    effects::render(
        &layout::reference(),
        &Scene {
            name: "test".into(),
            layers: vec![l],
            blackout: vec![],
        },
        t,
        1.,
        &Signals::default(),
        &BTreeMap::new(),
    )
    .colors
}
#[test]
fn full_range_breathing_exact_period_and_configurable_envelope() {
    let mut l = solid([1.; 3]);
    l.engine = "breathe".into();
    l.period_ms = 2000;
    assert!(draw(l.clone(), 0.).iter().all(|c| *c == [0; 3]));
    assert!(draw(l.clone(), 1.).iter().all(|c| *c == [255; 3]));
    assert!(draw(l.clone(), 2.).iter().all(|c| *c == [0; 3]));
    l.intensity_min = 0.2;
    l.intensity_max = 0.8;
    assert_eq!(draw(l.clone(), 0.)[0], [51; 3]);
    assert_eq!(draw(l, 1.)[0], [204; 3]);
    assert_eq!(Config::default().settings.device_brightness_limit, 255);
}
#[test]
fn cycles_can_replace_a_color_with_two_halves_and_an_effect() {
    let mut l = solid([1.; 3]);
    l.engine = "breathe".into();
    l.period_ms = 2000;
    let mut a = solid([0., 1., 0.]);
    a.mask = vec![1];
    let mut b = solid([0., 0., 1.]);
    b.mask = vec![2];
    l.cycle_steps = vec![
        CycleStep {
            name: "red".into(),
            cycles: 1,
            layers: vec![solid([1., 0., 0.])],
        },
        CycleStep {
            name: "split".into(),
            cycles: 1,
            layers: vec![a, b],
        },
        CycleStep {
            name: "wave".into(),
            cycles: 1,
            layers: vec![Layer::new("wave")],
        },
    ];
    assert_eq!(draw(l.clone(), 1.)[0], [255, 0, 0]);
    let f = draw(l.clone(), 3.);
    assert_eq!(f[0], [0, 255, 0]);
    assert_eq!(f[1], [0, 0, 255]);
    assert_eq!(f[2], [0; 3]);
    assert_eq!(draw(l.clone(), 7.), draw(l.clone(), 1.));
    assert_ne!(draw(l.clone(), 5.), draw(l.clone(), 3.));
    l.cycle_steps[0].layers[0].cycle_steps = l.cycle_steps.clone();
    assert!(k500_core::model::validate_layer(&l).is_err());
}
#[test]
fn reference_blends_preserve_hue_and_brightness_as_specified() {
    let d = [0.8, 0.2, 0.];
    let s = [0., 0., 0.5];
    assert_eq!(
        effects::blend_color(d, s, 1., "brightness_mask"),
        [0.4, 0.1, 0.]
    );
    assert_eq!(effects::blend_color(d, s, 1., "brightness_max"), d);
    assert_eq!(effects::blend_color(d, s, 1., "color"), [0., 0., 0.8]);
    assert_eq!(
        effects::blend_color(d, [1.; 3], 1., "invert"),
        [1. - d[0], 1. - d[1], 1.]
    );
    for mode in ["screen", "max"] {
        let c = effects::blend_color(d, s, 1., mode);
        assert!(c.iter().zip(d).all(|(a, b)| *a >= b));
    }
}
#[test]
fn overlay_blends_evaluate_against_the_lower_frame() {
    let layout = layout::reference();
    let signals = Signals::default();
    let scripts = BTreeMap::new();
    let base = vec![[255, 0, 0]; 95];
    let mut invert = solid([1.; 3]);
    invert.blend = "invert".into();
    invert.mask = vec![1];
    let scene = Scene {
        name: "overlay".into(),
        layers: vec![invert],
        blackout: vec![],
    };
    let frame = effects::render_over(&layout, &scene, 0., 1., &signals, &scripts, &base);
    assert_eq!(frame.colors[0], [0, 255, 255]);
    assert_eq!(frame.colors[1], [255, 0, 0]);
}
#[test]
fn plugin_schedule_covers_midnight_and_date_limits() {
    let p = PluginPolicy {
        mode: "selected".into(),
        ids: vec!["test".into()],
        windows: vec![PluginWindow {
            plugin_id: "test".into(),
            days: vec![0],
            start_minute: 23 * 60,
            end_minute: 60,
            from_date: Some(20261201),
            through_date: Some(20261231),
        }],
    };
    assert!(p.allows("test", 0, 23 * 60 + 10, 20261214));
    assert!(p.allows("test", 1, 30, 20261215));
    assert!(!p.allows("test", 0, 30, 20261214));
    assert!(!p.allows("test", 1, 90, 20261215));
    assert!(!p.allows("other", 0, 1400, 20261214));
    assert!(!p.allows("test", 0, 1400, 20270101));
}
#[test]
fn profile_limits_preserve_black_and_hue_and_validate_disabled_overrides() {
    let mut settings = ProfileSettings {
        enabled: true,
        brightness_min: 0.2,
        brightness_max: Some(0.6),
        ..Default::default()
    };
    let mut colors = vec![[0; 3], [255, 127, 0], [10, 5, 0]];
    limit_brightness(&mut colors, &settings);
    assert_eq!(colors[0], [0; 3]);
    assert_eq!(colors[1][0], 153);
    assert_eq!(colors[2][0], 51);
    settings.enabled = false;
    settings.render_fps = Some(999);
    assert!(settings.validate(&Config::default().settings).is_err());
}
#[test]
fn action_delay_and_ignore_policy_do_not_modify_idle() {
    let l = layout::reference();
    let s = Signals::default();
    let scripts = BTreeMap::new();
    let spec = ActionSpec {
        id: "test".into(),
        name: "test".into(),
        enabled: true,
        keys: vec![],
        event: "press".into(),
        shape: "all".into(),
        origin: "center".into(),
        duration_ms: 1000,
        delay_ms: 100,
        cooldown_ms: 0,
        radius: 1.,
        blend: "normal".into(),
        opacity: 1.,
        idle: "overlay".into(),
        transitions: "ignore".into(),
        color: "layers".into(),
        layers: vec![solid([1., 0., 0.])],
    };
    spec.validate().unwrap();
    let runs = vec![ActionRun {
        spec,
        keys: vec![1],
        at: 0.,
    }];
    let mut colors = vec![[0, 0, 255]; 95];
    apply_actions(&l, &mut colors, &runs, 0.05, false, &s, &scripts, 1.);
    assert_eq!(colors[0], [0, 0, 255]);
    apply_actions(&l, &mut colors, &runs, 0.2, true, &s, &scripts, 1.);
    assert_eq!(colors[0], [0, 0, 255]);
    apply_actions(&l, &mut colors, &runs, 0.2, false, &s, &scripts, 1.);
    assert!(colors[0][0] > 200);
}

#[test]
fn ambient_keyboard_level_layer_validates_and_renders() {
    let layer: k500_core::model::Layer = serde_json::from_value(serde_json::json!({
        "name": "screen", "engine": "screen_zones", "enabled": true, "opacity": 1.0,
        "blend": "normal", "speed": 0.4, "scale": 1.0, "angle": 0.0,
        "palette": [[1.0, 1.0, 1.0]], "color_mode": "rgb", "mask": [], "reverse": false,
        "seed": 1, "vivid": 0.85, "rgb_auto": true, "dark_ratio": 0.75,
        "dark_engine": "rainbow", "dark_color": [1.0, 1.0, 1.0]
    }))
    .unwrap();
    k500_core::model::validate_layer(&layer).unwrap();
    let layout = k500_core::layout::reference();
    let scene = k500_core::model::Scene {
        name: "t".into(),
        layers: vec![layer],
        blackout: vec![],
    };
    let black = vec![[0.0f32; 3]; 32 * 12];
    let stats = k500_core::screen::analyze(&black, 32, 12, &Default::default(), 0.05);
    let signals = k500_core::effects::Signals {
        screen: black,
        screen_width: 32,
        screen_height: 12,
        screen_valid: true,
        screen_stats: stats,
        ..Default::default()
    };
    let frame =
        k500_core::effects::render(&layout, &scene, 1.0, 1.0, &signals, &Default::default());
    assert!(
        frame
            .colors
            .iter()
            .filter(|c| c.iter().any(|v| *v > 40))
            .count()
            > 60
    );
}
#[test]
fn global_output_limit_survives_external_profile_overrides() {
    let mut config = k500_core::model::Config::default();
    config.settings.device_fps_limit = Some(15);
    let profile = k500_core::automation::ProfileSettings {
        enabled: true,
        device_fps: Some(30),
        ..Default::default()
    };
    assert_eq!(profile.apply(&config.settings).device_fps_limit, Some(15));
    config.validate().unwrap();
    config.settings.device_fps_limit = Some(0);
    assert!(config.validate().is_err());
    config.settings.device_fps_limit = Some(21);
    assert!(config.validate().is_err());
    let mut old = serde_json::to_value(k500_core::model::Config::default()).unwrap();
    old["settings"]
        .as_object_mut()
        .unwrap()
        .remove("device_fps_limit");
    let migrated: k500_core::model::Config = serde_json::from_value(old).unwrap();
    assert_eq!(migrated.settings.device_fps_limit, None);
}

#[test]
fn spatial_capture_options_are_opt_in_and_bounded() {
    let mut config = k500_core::model::Config::default();
    let mut old = serde_json::to_value(&config).unwrap();
    let capture = old["settings"]["capture"].as_object_mut().unwrap();
    for key in [
        "spatial_content_aspect",
        "spatial_edge_hold_ms",
        "fast_transients",
    ] {
        capture.remove(key);
    }
    let migrated: k500_core::model::Config = serde_json::from_value(old).unwrap();
    assert_eq!(migrated.settings.capture.spatial_content_aspect, None);
    assert!(!migrated.settings.capture.fast_transients);
    config.settings.capture.spatial_content_aspect = Some(1.);
    config.settings.capture.spatial_edge_hold_ms = 250;
    config.settings.capture.fast_transients = true;
    config.validate().unwrap();
    config.settings.capture.spatial_content_aspect = Some(f32::NAN);
    assert!(config.validate().is_err());
    config.settings.capture.spatial_content_aspect = Some(1.);
    config.settings.capture.spatial_edge_hold_ms = 2001;
    assert!(config.validate().is_err());
}
