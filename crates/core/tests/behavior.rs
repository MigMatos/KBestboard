use k500_core::{
    effects::{self, Signals},
    layout,
    model::{Config, Layer, Scene},
    script::{EffectManifest, Instruction},
};
use std::collections::BTreeMap;

#[test]
fn idle_activity_and_blackout_keep_dark_keys_dark() {
    let layout = layout::reference();
    let signals = Signals::default();
    let scripts = BTreeMap::new();
    let mut base = Layer::new("solid");
    base.mask = vec![1, 2];
    base.color_mode = "single".into();
    base.palette = vec![[1., 0., 0.]];
    let mut idle = Layer::new("solid");
    idle.activity = "lit".into();
    idle.color_mode = "single".into();
    idle.palette = vec![[0., 1., 0.]];
    idle.exclude_mask = vec![2];
    let mut scene = Scene {
        name: "Idle".into(),
        layers: vec![base, idle],
        blackout: vec![],
    };
    let a = effects::render(&layout, &scene, 0., 1., &signals, &scripts);
    assert_eq!(a.colors[0], [0, 255, 0]);
    assert_eq!(a.colors[1], [255, 0, 0]);
    assert!(a.colors[2..].iter().all(|c| *c == [0; 3]));
    scene.layers[1].activity = "unlit".into();
    scene.blackout = vec![3];
    let b = effects::render(&layout, &scene, 0., 1., &signals, &scripts);
    assert_eq!(b.colors[0], [255, 0, 0]);
    assert_eq!(b.colors[2], [0; 3]);
    assert_eq!(b.colors[3], [0, 255, 0]);
}
#[test]
fn audio_range_rescales_quiet_input_and_rejects_empty_range() {
    let layout = layout::reference();
    let scripts = BTreeMap::new();
    let mut l = Layer::new("spectrum");
    l.color_mode = "single".into();
    l.palette = vec![[1.; 3]];
    l.audio_gain = 1.;
    l.audio_input_max = 0.2;
    let mut scene = Scene {
        name: "Audio".into(),
        layers: vec![l],
        blackout: vec![],
    };
    let low = effects::render(
        &layout,
        &scene,
        0.,
        1.,
        &Signals {
            bands: [0.1; 16],
            ..Default::default()
        },
        &scripts,
    );
    scene.layers[0].audio_input_max = 1.;
    let normal = effects::render(
        &layout,
        &scene,
        0.,
        1.,
        &Signals {
            bands: [0.5; 16],
            ..Default::default()
        },
        &scripts,
    );
    assert_eq!(low.colors, normal.colors);
    scene.layers[0].audio_input_min = 1.;
    assert!(k500_core::model::validate_layer(&scene.layers[0]).is_err());
}
#[test]
fn explicit_idle_interval_and_individual_brightness_are_independent() {
    let layout = layout::reference();
    let mut l = Layer::new("blink");
    l.period_ms = 2000;
    l.color_mode = "single".into();
    l.palette = vec![[1., 0., 0.]];
    l.brightness = 0.25;
    l.mask = vec![1];
    let scene = Scene {
        name: "Blink".into(),
        layers: vec![l],
        blackout: vec![],
    };
    let frame = |t| {
        effects::render(
            &layout,
            &scene,
            t,
            1.,
            &Signals::default(),
            &BTreeMap::new(),
        )
    };
    assert_eq!(frame(0.2).colors[0], [63, 0, 0]);
    assert_eq!(frame(1.2).colors[0], [0; 3]);
    assert_eq!(frame(2.2).colors[0], [63, 0, 0]);
}

#[test]
fn masks_and_multiply_compose_exactly() {
    let layout = layout::reference();
    let mut base = Layer::new("solid");
    base.palette = vec![[1., 0.5, 0.]];
    let mut top = Layer::new("solid");
    top.palette = vec![[0.5, 1., 0.5]];
    top.blend = "multiply".into();
    top.mask = vec![1];
    let frame = effects::render(
        &layout,
        &Scene {
            blackout: vec![],
            name: "test".into(),
            layers: vec![base, top],
        },
        0.,
        1.,
        &Signals::default(),
        &BTreeMap::new(),
    );
    assert_eq!(frame.colors[0], [127, 127, 0]);
    assert_eq!(frame.colors[1], [255, 127, 0]);
    assert!(frame.errors.is_empty());
}

#[test]
fn failing_extension_discards_only_its_layer() {
    let mut base = Layer::new("solid");
    base.palette = vec![[0., 0.5, 1.]];
    let package = EffectManifest {
        api_version: 1,
        id: "bad-runtime".into(),
        name: "Bad".into(),
        description: String::new(),
        hue: vec![Instruction::Number(0.)],
        intensity: vec![
            Instruction::Number(1.),
            Instruction::Number(0.),
            Instruction::Op("/".into()),
        ],
    };
    package.validate().unwrap();
    let scripts = BTreeMap::from([(package.id.clone(), package)]);
    let frame = effects::render(
        &layout::reference(),
        &Scene {
            blackout: vec![],
            name: "test".into(),
            layers: vec![base, Layer::new("script:bad-runtime")],
        },
        0.,
        1.,
        &Signals::default(),
        &scripts,
    );
    assert_eq!(frame.colors[0], [0, 127, 255]);
    assert_eq!(frame.errors.len(), 1);
}

#[test]
fn capture_starts_only_for_enabled_consumers() {
    let mut layer = Layer::new("screen");
    let mut scene = Scene {
        blackout: vec![],
        name: "test".into(),
        layers: vec![layer.clone()],
    };
    let mut scripts = BTreeMap::new();
    assert_eq!(effects::needs(&scene, &scripts), (false, true));
    layer.enabled = false;
    scene.layers = vec![layer];
    assert_eq!(effects::needs(&scene, &scripts), (false, false));
    let package = EffectManifest {
        api_version: 1,
        id: "quiet".into(),
        name: "Quiet".into(),
        description: String::new(),
        hue: vec![Instruction::Number(0.)],
        intensity: vec![Instruction::Number(1.)],
    };
    scripts.insert(package.id.clone(), package);
    scene.layers = vec![Layer::new("script:quiet")];
    assert_eq!(effects::needs(&scene, &scripts), (false, false));
    scripts.get_mut("quiet").unwrap().intensity = vec![Instruction::Op("audio".into())];
    assert_eq!(effects::needs(&scene, &scripts), (true, false));
}

#[test]
fn invalid_references_cannot_be_saved() {
    let mut c = Config {
        manual_profile: Some("absent".into()),
        ..Config::default()
    };
    assert!(c.validate().is_err());
    c.manual_profile = None;
    c.profiles[0].assignments.insert(1, "absent".into());
    assert!(c.validate().is_err());
    c.profiles[0].assignments.clear();
    c.profiles[0].remaps.insert(88, 55);
    assert!(c.validate().is_err());
    c.profiles[0].remaps.clear();
    c.settings.capture.region = Some([0.5, 0., 0.75, 1.]);
    assert!(c.validate().is_err());
}

#[test]
fn color_modes_are_distinct_and_single_is_uniform() {
    let layout = layout::reference();
    let mut layer = Layer::new("solid");
    layer.palette = vec![[0.2, 0.6, 1.], [1., 0., 0.]];
    layer.color_mode = "single".into();
    let mut scene = Scene {
        blackout: vec![],
        name: "colors".into(),
        layers: vec![layer],
    };
    let scripts = BTreeMap::new();
    let signals = Signals::default();
    let single = effects::render(&layout, &scene, 3., 1., &signals, &scripts);
    assert!(single.colors.iter().all(|c| *c == [51, 153, 255]));
    scene.layers[0].color_mode = "rgb".into();
    let rgb = effects::render(&layout, &scene, 3., 1., &signals, &scripts);
    assert_ne!(rgb.colors, single.colors);
    scene.layers[0].color_mode = "random".into();
    let random = effects::render(&layout, &scene, 3., 1., &signals, &scripts);
    assert_ne!(random.colors, rgb.colors);
    assert_ne!(random.colors[0], random.colors[1]);
    assert_eq!(
        random.colors,
        effects::render(&layout, &scene, 3., 1., &signals, &scripts).colors
    );
}

#[test]
fn audio_bars_support_both_axes_and_fractional_brightness() {
    let layout = layout::reference();
    let mut layer = Layer::new("equalizer");
    layer.audio_gain = 1.;
    layer.palette = vec![[1.; 3]];
    layer.color_mode = "single".into();
    let mut scene = Scene {
        blackout: vec![],
        name: "bars".into(),
        layers: vec![layer],
    };
    let scripts = BTreeMap::new();
    let signals = Signals {
        bands: [0.35; 16],
        ..Default::default()
    };
    let h = effects::render(&layout, &scene, 0., 1., &signals, &scripts);
    assert!(h.colors.iter().any(|c| c[0] > 0 && c[0] < 255));
    scene.layers[0].audio_orientation = "vertical".into();
    let v = effects::render(&layout, &scene, 0., 1., &signals, &scripts);
    assert_ne!(h.colors, v.colors);
    let silence = effects::render(&layout, &scene, 0., 1., &Signals::default(), &scripts);
    assert!(silence.colors.iter().all(|c| *c == [0; 3]));
    scene.layers[0].mask = vec![36, 55, 56, 57];
    let full = effects::render(
        &layout,
        &scene,
        0.,
        1.,
        &Signals {
            bands: [1.; 16],
            ..Default::default()
        },
        &scripts,
    );
    for (k, c) in layout.keys.iter().zip(full.colors) {
        assert_eq!(
            c,
            if scene.layers[0].mask.contains(&k.id) {
                [255; 3]
            } else {
                [0; 3]
            }
        );
    }
}

#[test]
fn screen_color_can_be_modulated_by_full_keyboard_audio() {
    let layout = layout::reference();
    let video = Layer::new("screen");
    let mut pulse = Layer::new("audio_pulse");
    pulse.audio_gain = 1.;
    pulse.palette = vec![[1.; 3]];
    pulse.color_mode = "single".into();
    pulse.blend = "multiply".into();
    let scene = Scene {
        blackout: vec![],
        name: "av".into(),
        layers: vec![video, pulse],
    };
    let signals = Signals {
        level: 0.01,
        screen: vec![[1., 0., 0.]],
        screen_width: 1,
        screen_height: 1,
        screen_valid: true,
        ..Default::default()
    };
    let frame = effects::render(&layout, &scene, 0., 1., &signals, &BTreeMap::new());
    assert!(
        frame
            .colors
            .iter()
            .all(|c| c[0] > 0 && c[0] < 255 && c[1] == 0 && c[2] == 0)
    );
}
