use crate::{
    effects::ENGINES,
    model::{Layer, Scene},
};
use serde::Serialize;
#[derive(Clone, Serialize)]
pub struct Composition {
    pub id: String,
    pub category: String,
    pub scene: Scene,
}
pub fn library() -> Vec<Composition> {
    let mut result = Vec::with_capacity(120);
    for (i, (engine, name)) in ENGINES.iter().enumerate() {
        for variant in 0..4 {
            let mut base = Layer::new(engine);
            base.name = name.to_string();
            base.seed = i as u32 + 7;
            if ["fire", "lava", "heartbeat"].contains(engine) {
                base.palette = vec![[1., 0.02, 0.01], [1., 0.3, 0.01], [1., 0.8, 0.1]];
            }
            if ["ocean", "snow", "rain"].contains(engine) {
                base.palette = vec![[0.02, 0.1, 0.4], [0.05, 0.65, 0.95], [0.7, 0.95, 1.]];
            }
            let mut layers = vec![base.clone()];
            let subtitle = match variant {
                0 => "Continuo",
                1 => {
                    layers[0].angle = 35.;
                    layers[0].mask = (1..=95).filter(|k| k % 2 == 0).collect();
                    let mut cross = base.clone();
                    cross.angle = -35.;
                    cross.reverse = true;
                    cross.mask = (1..=95).filter(|k| k % 2 == 1).collect();
                    layers.push(cross);
                    "Contrapunto"
                }
                2 => {
                    let mut pulse = Layer::new("heartbeat");
                    pulse.blend = "multiply".into();
                    pulse.opacity = 0.8;
                    pulse.speed = 1.3;
                    layers.push(pulse);
                    "Latente"
                }
                _ => {
                    layers[0].scale = 1.7;
                    layers[0].speed = 0.3;
                    let mut orbit = Layer::new("orbit");
                    orbit.blend = "add".into();
                    orbit.opacity = 0.75;
                    orbit.speed = 1.1;
                    layers.push(orbit);
                    "Satélite"
                }
            };
            result.push(Composition {
                id: format!("{engine}-{variant}"),
                category: if ["clock", "pixel_art"].contains(engine) {
                    "Matriz"
                } else if engine.starts_with("screen") {
                    "Pantalla"
                } else if crate::effects::is_audio(engine) {
                    "Audio"
                } else if i >= 18 {
                    "Naturaleza"
                } else if i >= 9 {
                    "Atmósferas"
                } else {
                    "Geometría"
                }
                .into(),
                scene: Scene {
                    blackout: vec![],
                    name: format!("{name} · {subtitle}"),
                    layers,
                },
            });
        }
    }
    for (id, name, capture, audio, orientation) in [
        (
            "av-horizontal",
            "Pantalla + barras horizontales",
            "screen",
            "equalizer",
            "horizontal",
        ),
        (
            "av-vertical",
            "Pantalla + barras verticales",
            "screen",
            "equalizer",
            "vertical",
        ),
        (
            "av-pulse",
            "Pantalla + pulso completo",
            "screen",
            "audio_pulse",
            "horizontal",
        ),
        (
            "av-dominant",
            "Color dominante + barras",
            "screen_dominant",
            "equalizer",
            "horizontal",
        ),
    ] {
        let mut video = Layer::new(capture);
        video.name = "Colores de pantalla".into();
        let mut modulation = Layer::new(audio);
        modulation.name = "Brillo por audio".into();
        modulation.color_mode = "single".into();
        modulation.palette = vec![[1.; 3]];
        modulation.blend = "multiply".into();
        modulation.audio_orientation = orientation.into();
        result.push(Composition {
            id: id.into(),
            category: "Audio + pantalla".into(),
            scene: Scene {
                blackout: vec![],
                name: name.into(),
                layers: vec![video, modulation],
            },
        });
    }
    let mut music = Layer::new("audio_pulse");
    music.name = "Música · azul".into();
    music.color_mode = "single".into();
    music.palette = vec![[0.05, 0.3, 1.]];
    music.audio_floor = 0.04;
    music.audio_input_max = 0.25;
    let mut wasd = Layer::new("blink");
    wasd.name = "WASD · parpadeo RGB".into();
    wasd.color_mode = "rgb".into();
    wasd.period_ms = 2000;
    wasd.mask = crate::layout::reference()
        .keys
        .iter()
        .filter(|k| ["W", "A", "S", "D"].contains(&k.label.as_str()))
        .map(|k| k.id)
        .collect();
    result.push(Composition {
        id: "wasd-music".into(),
        category: "Audio".into(),
        scene: Scene {
            name: "WASD RGB + música · Esc apagado".into(),
            layers: vec![music, wasd],
            blackout: vec![1],
        },
    });
    result
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn all_120_render_deterministically() {
        let lib = library();
        assert!(lib.len() >= 120);
        let layout = crate::layout::reference();
        let scripts = std::collections::BTreeMap::new();
        let signals = crate::effects::Signals {
            level: 0.5,
            bands: [0.5; 16],
            ..Default::default()
        };
        let mut ids = std::collections::BTreeSet::new();
        for item in &lib {
            assert!(ids.insert(item.id.clone()));
            for t in [0., 1.3, 31.7] {
                let a = crate::effects::render(&layout, &item.scene, t, 0.7, &signals, &scripts);
                let b = crate::effects::render(&layout, &item.scene, t, 0.7, &signals, &scripts);
                assert_eq!(a.colors, b.colors);
                assert!(a.errors.is_empty());
                assert_eq!(a.colors.len(), 95);
            }
        }
    }
}
