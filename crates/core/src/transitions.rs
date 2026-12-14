//! Target-aware transitions: retained keys never pass through a black frame.
use crate::{
    layout::KeyboardLayout,
    model::Color,
    script::{Context, EffectManifest},
};
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;
fn enabled_default() -> bool {
    true
}
fn preserve() -> String {
    "preserve".into()
}
fn default_origin() -> String {
    "retained".into()
}

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
pub struct TransitionSpec {
    #[serde(default = "enabled_default")]
    pub enabled: bool,
    pub effect: String,
    pub duration_ms: u32,
    pub reverse: bool,
    pub palette: Vec<Color>,
    #[serde(default)]
    pub tint: bool,
    #[serde(default = "preserve")]
    pub color_style: String,
    #[serde(default = "default_origin")]
    pub origin: String,
    #[serde(default)]
    pub origin_keys: Vec<u16>,
}
impl Default for TransitionSpec {
    fn default() -> Self {
        Self {
            enabled: true,
            effect: "none".into(),
            duration_ms: 900,
            reverse: false,
            palette: vec![[1., 0., 0.], [0., 1., 0.], [0., 0., 1.]],
            tint: false,
            color_style: preserve(),
            origin: default_origin(),
            origin_keys: vec![],
        }
    }
}
impl TransitionSpec {
    pub fn validate(&self) -> anyhow::Result<()> {
        anyhow::ensure!(
            [
                "center",
                "retained",
                "target_lit",
                "target_unlit",
                "source_lit",
                "source_unlit",
                "selection"
            ]
            .contains(&self.origin.as_str())
                && self.origin_keys.len() <= crate::layout::MAX_KEYS
                && self
                    .origin_keys
                    .iter()
                    .all(|id| (1..=crate::layout::MAX_KEYS as u16).contains(id)),
            "Origen de transición inválido"
        );
        let script = self.effect.strip_prefix("script:").is_some_and(|id| {
            !id.is_empty()
                && id.len() <= 64
                && id
                    .bytes()
                    .all(|b| b.is_ascii_alphanumeric() || b == b'_' || b == b'-')
        });
        anyhow::ensure!(
            ([
                "none", "fade", "radial", "square", "diamond", "random", "wipe", "rgb"
            ]
            .contains(&self.effect.as_str())
                || script)
                && self.duration_ms <= 60000,
            "Transición no válida"
        );
        anyhow::ensure!(
            ["preserve", "single", "rainbow", "wave", "random"]
                .contains(&self.color_style.as_str()),
            "Color de transición no válido"
        );
        anyhow::ensure!(
            !self.palette.is_empty()
                && self.palette.len() <= 16
                && self
                    .palette
                    .iter()
                    .flatten()
                    .all(|x| x.is_finite() && (0.0..=1.0).contains(x)),
            "Paleta de transición inválida"
        );
        Ok(())
    }
    pub fn duration(&self) -> u64 {
        if !self.enabled || self.effect == "none" {
            0
        } else {
            self.duration_ms as u64
        }
    }
}
#[derive(Clone, Debug)]
enum Plan {
    Instant,
    Differential { spec: TransitionSpec, phase: String },
    Sequential,
}
#[derive(Clone, Debug)]
pub struct TransitionRun {
    source: Vec<[u8; 3]>,
    seed_target: Vec<[u8; 3]>,
    outgoing: TransitionSpec,
    incoming: TransitionSpec,
    plan: Plan,
    retained: usize,
    departing: usize,
    arriving: usize,
}
#[derive(Clone, Debug, Serialize)]
pub struct TransitionStatus {
    pub phase: String,
    pub effect: String,
    pub progress: f32,
    pub retained_keys: usize,
    pub departing_keys: usize,
    pub arriving_keys: usize,
}
fn on(c: &[u8; 3]) -> bool {
    c.iter().any(|v| *v > 0)
}
fn random_rank(key: u16) -> f32 {
    let mut v = (key as u32).wrapping_mul(0x9e3779b9);
    v ^= v >> 16;
    v = v.wrapping_mul(0x85ebca6b);
    (v & 0xffff) as f32 / 65535.
}
impl TransitionRun {
    pub fn between(
        source: Vec<[u8; 3]>,
        target: Vec<[u8; 3]>,
        outgoing: TransitionSpec,
        incoming: TransitionSpec,
    ) -> Self {
        let mut retained = 0;
        let mut departing = 0;
        let mut arriving = 0;
        for (a, b) in source.iter().zip(&target) {
            match (on(a), on(b)) {
                (true, true) => retained += 1,
                (true, false) => departing += 1,
                (false, true) => arriving += 1,
                _ => {}
            }
        }
        let plan = if outgoing.duration() == 0 && incoming.duration() == 0 {
            Plan::Instant
        } else if departing > 0
            && arriving > 0
            && outgoing.duration() > 0
            && incoming.duration() > 0
        {
            Plan::Sequential
        } else if incoming.duration() > 0 {
            Plan::Differential {
                spec: incoming.clone(),
                phase: "entry".into(),
            }
        } else {
            Plan::Differential {
                spec: outgoing.clone(),
                phase: "exit".into(),
            }
        };
        Self {
            source,
            seed_target: target,
            outgoing,
            incoming,
            plan,
            retained,
            departing,
            arriving,
        }
    }
    pub fn duration(&self) -> u64 {
        match &self.plan {
            Plan::Instant => 0,
            Plan::Differential { spec, .. } => spec.duration(),
            Plan::Sequential => self.outgoing.duration() + self.incoming.duration(),
        }
    }
    fn stage(&self, elapsed: u64) -> Option<(&TransitionSpec, f32, String)> {
        if elapsed >= self.duration() {
            return None;
        }
        match &self.plan {
            Plan::Instant => None,
            Plan::Differential { spec, phase } => Some((
                spec,
                elapsed as f32 / spec.duration().max(1) as f32,
                phase.clone(),
            )),
            Plan::Sequential => {
                let out = self.outgoing.duration();
                if elapsed < out {
                    Some((&self.outgoing, elapsed as f32 / out as f32, "exit".into()))
                } else {
                    Some((
                        &self.incoming,
                        (elapsed - out) as f32 / self.incoming.duration().max(1) as f32,
                        "entry".into(),
                    ))
                }
            }
        }
    }
    pub fn status(&self, elapsed: u64) -> Option<TransitionStatus> {
        self.stage(elapsed)
            .map(|(spec, p, phase)| TransitionStatus {
                phase,
                effect: spec.effect.clone(),
                progress: p,
                retained_keys: self.retained,
                departing_keys: self.departing,
                arriving_keys: self.arriving,
            })
    }
    pub fn apply(
        &self,
        layout: &KeyboardLayout,
        target: &[[u8; 3]],
        elapsed: u64,
    ) -> anyhow::Result<Vec<[u8; 3]>> {
        self.apply_with_scripts(layout, target, elapsed, &BTreeMap::new())
    }
    pub fn apply_with_scripts(
        &self,
        layout: &KeyboardLayout,
        target: &[[u8; 3]],
        elapsed: u64,
        scripts: &BTreeMap<String, EffectManifest>,
    ) -> anyhow::Result<Vec<[u8; 3]>> {
        anyhow::ensure!(
            self.source.len() == layout.keys.len()
                && target.len() == self.source.len()
                && self.seed_target.len() == target.len(),
            "Mapa y transición incompatibles"
        );
        let Some((spec, p, phase)) = self.stage(elapsed) else {
            return Ok(target.to_vec());
        };
        let overall = (elapsed as f32 / self.duration().max(1) as f32).clamp(0., 1.);
        let mut anchors: Vec<[f32; 2]> = layout
            .keys
            .iter()
            .enumerate()
            .filter(|(i, k)| match spec.origin.as_str() {
                "retained" => on(&self.source[*i]) && on(&self.seed_target[*i]),
                "target_lit" => on(&self.seed_target[*i]),
                "target_unlit" => !on(&self.seed_target[*i]),
                "source_lit" => on(&self.source[*i]),
                "source_unlit" => !on(&self.source[*i]),
                "selection" => spec.origin_keys.contains(&k.id),
                _ => false,
            })
            .map(|(_, k)| {
                [
                    (k.x + k.w * 0.5) / layout.width,
                    (k.y + k.h * 0.5) / layout.width,
                ]
            })
            .collect();
        if anchors.is_empty() {
            anchors.push([0.5, layout.height / layout.width * 0.5]);
        }
        let distance = |x: f32, y: f32| {
            anchors
                .iter()
                .map(|a| {
                    let dx = (x - a[0]).abs();
                    let dy = (y - a[1]).abs();
                    match spec.effect.as_str() {
                        "square" => dx.max(dy),
                        "diamond" => dx + dy,
                        "wipe" => dx,
                        _ => (dx * dx + dy * dy).sqrt(),
                    }
                })
                .fold(f32::MAX, f32::min)
        };
        let distances: Vec<f32> = layout
            .keys
            .iter()
            .map(|k| {
                distance(
                    (k.x + k.w * 0.5) / layout.width,
                    (k.y + k.h * 0.5) / layout.width,
                )
            })
            .collect();
        let max_distance = distances.iter().copied().fold(0f32, f32::max).max(0.0001);
        let total_peak = self
            .source
            .iter()
            .chain(target)
            .flatten()
            .copied()
            .max()
            .unwrap_or(0) as f32;
        layout
            .keys
            .iter()
            .enumerate()
            .map(|(i, key)| {
                let nx = (key.x + key.w * 0.5) / layout.width;
                let ny = (key.y + key.h * 0.5) / layout.height;
                let mut rank = match spec.effect.as_str() {
                    "random" => random_rank(key.id),
                    _ => distances[i] / max_distance,
                };
                if spec.reverse {
                    rank = 1. - rank;
                }
                let custom = if let Some(id) = spec.effect.strip_prefix("script:") {
                    Some(
                        scripts
                            .get(id)
                            .ok_or_else(|| anyhow::anyhow!("Script de transición ausente: {id}"))?
                            .sample(Context {
                                x: if spec.reverse { 1. - nx } else { nx },
                                y: ny,
                                t: p,
                                audio: 0.,
                                seed: key.id as f32,
                            })?,
                    )
                } else {
                    None
                };
                let reveal = if p <= 0. {
                    0.
                } else if p >= 1. {
                    1.
                } else if let Some((_, v)) = custom {
                    v
                } else if spec.effect == "fade" {
                    p * p * (3. - 2. * p)
                } else {
                    ((p - rank) * 8. + 0.5).clamp(0., 1.)
                };
                let a = self.source[i];
                let b = target[i];
                let from_on = on(&a);
                let to_on = on(&self.seed_target[i]) || on(&b);
                let sequential = matches!(self.plan, Plan::Sequential);
                let retained_progress = if sequential {
                    overall * overall * (3. - 2. * overall)
                } else {
                    reveal
                };
                let (mut color, alpha, keep) = match (from_on, to_on) {
                    (true, true) => (
                        std::array::from_fn(|j| {
                            a[j] as f32 + (b[j] as f32 - a[j] as f32) * retained_progress
                        }),
                        1.,
                        true,
                    ),
                    (true, false) => (
                        a.map(|v| v as f32),
                        if sequential && phase == "entry" {
                            0.
                        } else {
                            1. - reveal
                        },
                        false,
                    ),
                    (false, true) => (
                        b.map(|v| v as f32),
                        if sequential && phase == "exit" {
                            0.
                        } else {
                            reveal
                        },
                        false,
                    ),
                    _ => ([0.; 3], 0., false),
                };
                let style = if spec.effect == "rgb" && spec.color_style == "preserve" {
                    "rainbow"
                } else if spec.tint && spec.color_style == "preserve" {
                    "single"
                } else {
                    &spec.color_style
                };
                if style != "preserve" {
                    let hue = custom.map_or_else(
                        || match style {
                            "wave" => nx * 1.5 - p * 1.5,
                            "random" => random_rank(key.id),
                            _ => nx + p,
                        },
                        |c| c.0,
                    );
                    let tint = if style == "single" {
                        spec.palette[0]
                    } else {
                        crate::effects::rgb(hue)
                    };
                    let amount =
                        (std::f32::consts::PI * p).sin().max(0.) * if keep { 0.85 } else { 1. };
                    for j in 0..3 {
                        color[j] = color[j] * (1. - amount) + tint[j] * total_peak * amount;
                    }
                }
                let mut result = color.map(|v| (v * alpha).clamp(0., 255.) as u8);
                if keep && on(&b) && !on(&result) {
                    let j = b
                        .iter()
                        .enumerate()
                        .max_by_key(|(_, v)| *v)
                        .map_or(0, |(j, _)| j);
                    result[j] = 1;
                }
                Ok(result)
            })
            .collect()
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn expansion_starts_near_selected_keys_instead_of_keyboard_center() {
        let l = crate::layout::reference();
        let source = vec![[0, 0, 200]; l.keys.len()];
        let mut target = vec![[0; 3]; l.keys.len()];
        let w = l.keys.iter().position(|k| k.label == "W").unwrap();
        let a = l.keys.iter().position(|k| k.label == "A").unwrap();
        let num = l
            .keys
            .iter()
            .position(|k| k.label == "0" && k.led_reference == 95)
            .unwrap();
        target[w] = [200, 0, 0];
        let spec = TransitionSpec {
            effect: "radial".into(),
            duration_ms: 1000,
            origin: "selection".into(),
            origin_keys: vec![l.keys[w].id],
            ..Default::default()
        };
        let run = TransitionRun::between(source, target.clone(), Default::default(), spec);
        let frame = run.apply(&l, &target, 300).unwrap();
        assert!(frame[a][2] < frame[num][2]);
        assert!(on(&frame[w]));
    }
    #[test]
    fn retained_keys_never_black_out() {
        let l = crate::layout::reference();
        let a = vec![[0, 0, 200]; l.keys.len()];
        let mut b = vec![[0; 3]; l.keys.len()];
        for id in [36, 55, 56, 57] {
            b[id - 1] = [200, 0, 0];
        }
        for effect in [
            "fade", "radial", "square", "diamond", "random", "wipe", "rgb",
        ] {
            let spec = TransitionSpec {
                effect: effect.into(),
                duration_ms: 1000,
                ..Default::default()
            };
            let run = TransitionRun::between(a.clone(), b.clone(), spec.clone(), spec);
            assert_eq!(run.duration(), 1000);
            for t in (0..1000).step_by(25) {
                let colors = run.apply(&l, &b, t).unwrap();
                for id in [36, 55, 56, 57] {
                    assert!(on(&colors[id - 1]), "{effect} retained key {id} at {t}");
                }
            }
            assert_eq!(run.apply(&l, &b, 1000).unwrap(), b);
            assert_eq!(run.status(500).unwrap().retained_keys, 4);
        }
    }
    #[test]
    fn inverse_reveals_missing_keys_and_preserves_existing() {
        let l = crate::layout::reference();
        let mut a = vec![[0; 3]; l.keys.len()];
        a[54] = [200, 0, 0];
        let b = vec![[0, 0, 200]; l.keys.len()];
        let spec = TransitionSpec {
            effect: "radial".into(),
            duration_ms: 1000,
            ..Default::default()
        };
        let run = TransitionRun::between(a, b.clone(), spec.clone(), spec);
        assert_eq!(run.status(1).unwrap().arriving_keys, 94);
        for t in [0, 50, 500, 999] {
            assert!(on(&run.apply(&l, &b, t).unwrap()[54]));
        }
        assert_eq!(run.apply(&l, &b, 1000).unwrap(), b);
    }
    #[test]
    fn none_is_instant_and_invalid_effect_rejected() {
        let l = crate::layout::reference();
        let b = vec![[1, 2, 3]; l.keys.len()];
        let run =
            TransitionRun::between(b.clone(), b.clone(), Default::default(), Default::default());
        assert_eq!(run.duration(), 0);
        assert_eq!(run.apply(&l, &b, 0).unwrap(), b);
        assert!(
            TransitionSpec {
                effect: "firmware".into(),
                ..Default::default()
            }
            .validate()
            .is_err()
        );
    }
}
