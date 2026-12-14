use k500_core::{
    devices::{self, ColorCapability, FrameSink, PreviewSink},
    effects,
    layout::{self, Key, KeyboardLayout},
    model::{Layer, Scene},
};
#[test]
fn engine_accepts_other_geometries_without_granting_usb_access() {
    for count in [61, 87, 94, 104, 108, 128] {
        let layout = KeyboardLayout {
            id: format!("fixture-{count}"),
            verified: false,
            width: 20.,
            height: 8.,
            keys: (0..count)
                .map(|n| Key {
                    id: n + 1,
                    label: (n + 1).to_string(),
                    x: (n % 20) as f32,
                    y: (n / 20) as f32,
                    w: 1.,
                    h: 1.,
                    vk: 0,
                    led_reference: n,
                    row: (n / 20) as u8,
                })
                .collect(),
        };
        layout.validate().unwrap();
        assert!(!layout.supports_confirmed_transport());
        for (engine, _) in effects::ENGINES {
            let scene = Scene {
                name: "portable".into(),
                layers: vec![Layer::new(engine)],
                blackout: vec![],
            };
            let frame = effects::render(
                &layout,
                &scene,
                1.,
                1.,
                &Default::default(),
                &Default::default(),
            );
            assert_eq!(frame.colors.len(), count as usize);
            let mut sink = PreviewSink { colors: vec![] };
            sink.send(&layout, &frame.colors).unwrap();
            assert_eq!(sink.colors, frame.colors);
        }
    }
}
#[test]
fn fixed_emitters_cannot_be_recolored_by_an_effect() {
    let layout = layout::reference();
    let fixed = vec![[0, 255, 32]; layout.keys.len()];
    let output = devices::project_colors(
        &layout,
        &vec![[128, 0, 0]; layout.keys.len()],
        &ColorCapability::FixedPerKey { colors: fixed },
    )
    .unwrap();
    assert!(output.iter().all(|c| *c == [0, 128, 16]));
    assert!(
        devices::project_colors(
            &layout,
            &vec![[0; 3]; layout.keys.len()],
            &ColorCapability::FixedPerKey { colors: vec![] }
        )
        .is_err()
    );
}
#[test]
fn legend_variants_do_not_change_transport_or_geometry() {
    for layout in layout::catalog() {
        layout.validate().unwrap();
        assert_eq!(
            layout.supports_confirmed_transport(),
            !layout.id.ends_with("-preview")
        );
    }
}
