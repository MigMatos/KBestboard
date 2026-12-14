//! Whole-capture statistics, computed once per capture and shared by every screen layer.
use crate::model::Color;

const BINS: usize = 12;

#[derive(Clone, Debug, Default)]
pub struct ScreenStats {
    /// Fraction of capture cells that are black or near-black.
    pub dark_ratio: f32,
    /// Dominant color of the top band, the center and the right side of the screen.
    pub zones: [Color; 3],
    /// Dominant color of the whole capture.
    pub dominant: Color,
    /// Number of hue bins with a significant share of saturated cells.
    pub hue_spread: u8,
    /// Share of cells that are saturated and lit.
    pub colorful: f32,
    /// Smoothed hue drift in cycles per second (sign gives direction).
    pub hue_speed: f32,
    /// Integrated hue drift, for effects that follow the measured speed without jumps.
    pub hue_phase: f32,
    /// Sum of the intense, non-white colors, weighted toward the center; white if none.
    pub auto_color: Color,
    previous: Vec<Option<f32>>,
    travel: f32,
    history: std::collections::VecDeque<(f32, f32)>,
    clock: f32,
}

/// Window over which the colour animation speed is averaged (matches the default rainbow delay).
const SPEED_WINDOW: f32 = 1.5;

fn hsv(c: Color) -> (f32, f32, f32) {
    let peak = c[0].max(c[1]).max(c[2]);
    let low = c[0].min(c[1]).min(c[2]);
    let delta = peak - low;
    if delta <= 1e-4 {
        return (0., 0., peak);
    }
    let h = if peak == c[0] {
        ((c[1] - c[2]) / delta).rem_euclid(6.)
    } else if peak == c[1] {
        (c[2] - c[0]) / delta + 2.
    } else {
        (c[0] - c[1]) / delta + 4.
    };
    (h / 6., delta / peak, peak)
}

/// Picks the color family with the most visual weight (saturation × value), not the average.
fn dominant(cells: impl Iterator<Item = Color>) -> Color {
    let mut weight = [0f32; BINS + 1];
    let mut sum = [[0f32; 3]; BINS + 1];
    for c in cells {
        let (h, s, v) = hsv(c);
        if v < 0.06 {
            continue;
        }
        let bin = if s < 0.22 {
            BINS
        } else {
            ((h * BINS as f32) as usize).min(BINS - 1)
        };
        let w = v * if bin == BINS { 0.6 } else { 0.4 + s };
        weight[bin] += w;
        for j in 0..3 {
            sum[bin][j] += c[j] * w;
        }
    }
    let (best, total) =
        weight.iter().enumerate().fold(
            (0, 0.),
            |acc, (i, w)| if *w > acc.1 { (i, *w) } else { acc },
        );
    if total <= 0. {
        return [0.; 3];
    }
    sum[best].map(|v| v / total)
}

pub fn analyze(
    screen: &[Color],
    width: usize,
    height: usize,
    previous: &ScreenStats,
    dt: f32,
) -> ScreenStats {
    if screen.is_empty() || width == 0 || height == 0 || screen.len() < width * height {
        return ScreenStats::default();
    }
    let cell = |x: usize, y: usize| screen[y * width + x];
    let dark = screen
        .iter()
        .filter(|c| c[0].max(c[1]).max(c[2]) < 0.07)
        .count();
    let top = (height as f32 * 0.3).ceil() as usize;
    let right = width - (width as f32 * 0.3).ceil() as usize;
    let zones = [
        dominant(
            (0..top)
                .flat_map(|y| (0..width).map(move |x| (x, y)))
                .map(|(x, y)| cell(x, y)),
        ),
        dominant(
            (top..height)
                .flat_map(|y| (0..right).map(move |x| (x, y)))
                .map(|(x, y)| cell(x, y)),
        ),
        dominant(
            (top..height)
                .flat_map(|y| (right..width).map(move |x| (x, y)))
                .map(|(x, y)| cell(x, y)),
        ),
    ];
    let mut auto = [0f32; 3];
    let mut auto_weight = 0.;
    for y in 0..height {
        for x in 0..width {
            let c = cell(x, y);
            let (_, s, v) = hsv(c);
            if s < 0.25 || v < 0.1 {
                continue;
            }
            let dx = (x as f32 + 0.5) / width as f32 - 0.5;
            let dy = (y as f32 + 0.5) / height as f32 - 0.5;
            let center = 1. - (dx * dx + dy * dy).sqrt() * 1.2;
            let w = (s * v).powi(2) * center.max(0.1);
            auto_weight += w;
            for j in 0..3 {
                auto[j] += c[j] * w;
            }
        }
    }
    let auto_color = if auto_weight > 0. {
        let mean = auto.map(|v| v / auto_weight);
        let peak = mean[0].max(mean[1]).max(mean[2]).max(1e-4);
        mean.map(|v| v / peak)
    } else {
        [1.; 3]
    };
    let mut bins = [0usize; BINS];
    let mut colorful = 0;
    let mut hues = Vec::with_capacity(screen.len());
    let mut drift = 0.;
    let mut drift_count = 0;
    for (i, c) in screen.iter().enumerate() {
        let (h, s, v) = hsv(*c);
        if s > 0.45 && v > 0.25 {
            colorful += 1;
            bins[((h * BINS as f32) as usize).min(BINS - 1)] += 1;
            if let Some(Some(old)) = previous.previous.get(i) {
                drift += (h - old + 0.5).rem_euclid(1.) - 0.5;
                drift_count += 1;
            }
            hues.push(Some(h));
        } else {
            hues.push(None);
        }
    }
    let share = (colorful as f32 / 24.).max(1.);
    let hue_spread = bins.iter().filter(|b| **b as f32 >= share).count() as u8;
    let measured = if drift_count > 0 && dt > 0. {
        drift / drift_count as f32 / dt
    } else {
        0.
    };
    let travel = previous.travel + measured.clamp(-3., 3.) * dt;
    let clock = previous.clock + dt;
    let mut history = previous.history.clone();
    history.push_back((clock, travel));
    while history.len() > 2 && clock - history[1].0 >= SPEED_WINDOW {
        history.pop_front();
    }
    let (since, start) = history.front().copied().unwrap_or((clock, travel));
    let hue_speed = if clock - since > 0.05 {
        (travel - start) / (clock - since)
    } else {
        previous.hue_speed
    };
    ScreenStats {
        dark_ratio: dark as f32 / screen.len() as f32,
        zones,
        dominant: dominant(screen.iter().copied()),
        hue_spread,
        colorful: colorful as f32 / screen.len() as f32,
        hue_speed,
        auto_color,
        hue_phase: (previous.hue_phase + previous.hue_speed * dt).rem_euclid(1.),
        previous: hues,
        travel,
        history,
        clock,
    }
}

/// Hold-and-fade state of one dark-screen setup (threshold, hold, fade in, fade out).
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct DarkState {
    pub key: DarkKey,
    pub above_for: f32,
    pub mix: f32,
}

/// (threshold in thousandths, hold ms, fade in ms, fade out ms); threshold `RGB` marks the auto rainbow.
pub type DarkKey = (u32, u32, u32, u32);
pub const RGB: u32 = u32::MAX;

pub fn dark_key(l: &crate::model::Layer) -> DarkKey {
    (
        (l.dark_ratio * 1000.).round() as u32,
        l.dark_hold_ms,
        l.dark_fade_in_ms,
        l.dark_fade_out_ms,
    )
}

pub fn rgb_key(l: &crate::model::Layer) -> DarkKey {
    (RGB, l.rgb_hold_ms, l.rgb_fade_in_ms, l.rgb_fade_out_ms)
}

impl ScreenStats {
    /// Many saturated hues at once, as in rainbow backgrounds.
    pub fn colorful_now(&self) -> bool {
        self.hue_spread >= 7 && self.colorful >= 0.35
    }
}

impl DarkState {
    pub fn step(&mut self, stats: &ScreenStats, valid: bool, dt: f32) {
        let (threshold, hold, fade_in, fade_out) = self.key;
        let active = valid
            && if threshold == RGB {
                stats.colorful_now()
            } else {
                stats.dark_ratio * 1000. >= threshold as f32
            };
        if active {
            self.above_for += dt;
        } else {
            self.above_for = 0.;
        }
        let on = self.above_for * 1000. >= hold as f32;
        let span = if on { fade_in } else { fade_out } as f32 / 1000.;
        let target = if on { 1. } else { 0. };
        self.mix = if span <= 0. {
            target
        } else {
            self.mix + (target - self.mix).clamp(-dt / span, dt / span)
        };
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn black_rainbow_and_zones() {
        let black = vec![[0.; 3]; 32 * 12];
        let s = analyze(&black, 32, 12, &ScreenStats::default(), 0.1);
        assert!(s.dark_ratio > 0.99 && s.hue_spread == 0);
        let rainbow: Vec<Color> = (0..32 * 12)
            .map(|i| crate::effects::rgb((i % 32) as f32 / 32.))
            .collect();
        let r = analyze(&rainbow, 32, 12, &ScreenStats::default(), 0.1);
        assert!(r.hue_spread >= 10 && r.colorful > 0.9);
        let mut split = vec![[0.1, 0.1, 0.9]; 32 * 12];
        for c in split.iter_mut().take(32 * 4) {
            *c = [0.9, 0.1, 0.1];
        }
        let z = analyze(&split, 32, 12, &ScreenStats::default(), 0.1);
        assert!(z.zones[0][0] > 0.8 && z.zones[1][2] > 0.8 && z.zones[2][2] > 0.8);
        assert_eq!(s.auto_color, [1.; 3]);
        let mut stats = ScreenStats::default();
        for step in 0..40 {
            let shifted: Vec<Color> = (0..32 * 12)
                .map(|i| crate::effects::rgb((i % 32) as f32 / 32. + step as f32 * 0.02))
                .collect();
            stats = analyze(&shifted, 32, 12, &stats, 0.05);
        }
        assert!((stats.hue_speed - 0.4).abs() < 0.03, "{}", stats.hue_speed);
        let mut green = vec![[0.9, 0.9, 0.9]; 32 * 12];
        green[6 * 32 + 16] = [0.1, 0.8, 0.2];
        let g = analyze(&green, 32, 12, &ScreenStats::default(), 0.1);
        assert!(g.auto_color[1] > 0.99 && g.auto_color[0] < 0.3);
    }
    #[test]
    fn dark_hold_and_fades() {
        let dark = ScreenStats {
            dark_ratio: 0.9,
            ..Default::default()
        };
        let light = ScreenStats {
            dark_ratio: 0.2,
            ..Default::default()
        };
        let mut d = DarkState {
            key: (750, 1750, 500, 250),
            ..Default::default()
        };
        for _ in 0..17 {
            d.step(&dark, true, 0.1);
        }
        assert_eq!(d.mix, 0.);
        for _ in 0..4 {
            d.step(&dark, true, 0.1);
        }
        assert!(d.mix > 0.5 && d.mix < 1.);
        for _ in 0..3 {
            d.step(&dark, true, 0.1);
        }
        assert_eq!(d.mix, 1.);
        d.step(&light, true, 0.1);
        assert!(d.mix < 0.65 && d.above_for == 0.);
        d.step(&light, true, 0.2);
        assert_eq!(d.mix, 0.);
    }
}
