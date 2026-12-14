use crate::state::{Activity, Snapshot, Window};

pub const KEYS: [u16; 6] = [16, 33, 50, 53, 92, 93];
const CLAUDE: [f32; 3] = [255., 72., 0.];
const WHITE: [f32; 3] = [255., 255., 255.];
const GREEN: [f32; 3] = [0., 255., 0.];
const YELLOW: [f32; 3] = [255., 150., 0.];
const RED: [f32; 3] = [255., 0., 0.];
const DIM: [f32; 3] = [40., 40., 40.];

pub struct Pulse {
    phase: f32,
    period: f32,
}

impl Default for Pulse {
    fn default() -> Self {
        Self {
            phase: 0.,
            period: 3.6,
        }
    }
}

fn mix(a: [f32; 3], b: [f32; 3], t: f32) -> [f32; 3] {
    let t = t.clamp(0., 1.);
    let c: [f32; 3] = std::array::from_fn(|i| a[i] + (b[i] - a[i]) * t);
    let peak = c.iter().copied().fold(1f32, f32::max);
    c.map(|v| v * 255. / peak)
}

fn scale(c: [f32; 3], brightness: f32) -> [u8; 3] {
    let gain = brightness.clamp(0., 1.).powf(1.6);
    c.map(|v| (v * gain).round().clamp(0., 255.) as u8)
}

pub fn ramp(start: [f32; 3], remaining: f32) -> [f32; 3] {
    if remaining >= 50. {
        mix(YELLOW, start, ((remaining - 50.) / 50.).powi(3))
    } else if remaining > 15. {
        mix(RED, YELLOW, (remaining - 15.) / 35.)
    } else {
        RED
    }
}

pub fn period_for(tool_rate: usize) -> f32 {
    match tool_rate {
        0..=1 => 3.6,
        2..=5 => 2.2,
        6..=11 => 1.5,
        _ => 1.0,
    }
}

impl Pulse {
    pub fn key(&mut self, snapshot: &Snapshot, dt: f32, time: f32) -> [u8; 3] {
        match snapshot.activity {
            Activity::Idle => {
                self.phase = 0.;
                [0; 3]
            }
            Activity::Attention => {
                let on = (time * 4.).fract() < 0.55;
                if on { [255, 0, 0] } else { [0; 3] }
            }
            Activity::Working => {
                let target = period_for(snapshot.tool_rate);
                self.period += (target - self.period) * (dt * 1.5).min(1.);
                self.phase = (self.phase + dt / self.period).fract();
                let wave = 0.5 - 0.5 * (std::f32::consts::TAU * self.phase).cos();
                scale(CLAUDE, 0.18 + 0.82 * wave)
            }
        }
    }
}

pub fn bar(window: Option<Window>) -> [[u8; 3]; 4] {
    let Some(w) = window else {
        return [scale(DIM, 1.); 4];
    };
    let remaining = (100. - w.used).clamp(0., 100.);
    let color = ramp(WHITE, remaining);
    std::array::from_fn(|i| {
        let low = 75. - 25. * i as f32;
        scale(color, (remaining - low) / 25.)
    })
}

pub fn reset_key(window: Option<Window>, now_ms: u64) -> [u8; 3] {
    let Some(w) = window else {
        return [0; 3];
    };
    let remaining = (100. - w.used).clamp(0., 100.);
    if remaining <= 0. {
        return [255, 0, 0];
    }
    let left = if w.resets_at == 0 {
        w.length as f32
    } else {
        (w.resets_at as f32 - now_ms as f32 / 1000.).max(0.)
    };
    let brightness = if left < 600. {
        0.12 * left / 600.
    } else {
        0.12 + 0.88 * ((left - 600.) / (w.length as f32 - 600.)).clamp(0., 1.)
    };
    let gain = brightness.clamp(0., 1.).powf(1.6).max(0.05);
    ramp(GREEN, remaining).map(|v| (v * gain).round() as u8)
}

#[cfg(test)]
mod tests {
    use super::*;
    fn window(used: f32) -> Option<Window> {
        Some(Window {
            used,
            resets_at: 0,
            length: 18000,
        })
    }
    #[test]
    fn bar_drains_top_first() {
        let full = bar(window(0.));
        assert!(full.iter().all(|c| *c == [255, 255, 255]));
        let half = bar(window(50.));
        assert_eq!(half[0], [0; 3]);
        assert_eq!(half[1], [0; 3]);
        assert_eq!(half[2], [255, 150, 0]);
        assert!(bar(window(100.)).iter().all(|c| *c == [0; 3]));
        let low = bar(window(90.));
        assert_eq!(low[3][1], 0);
    }
    #[test]
    fn reset_key_fades_and_turns_red() {
        assert_eq!(reset_key(window(100.), 0), [255, 0, 0]);
        let near = Some(Window {
            used: 0.,
            resets_at: 300,
            length: 18000,
        });
        let far = Some(Window {
            used: 0.,
            resets_at: 17000,
            length: 18000,
        });
        let a = reset_key(near, 0);
        let b = reset_key(far, 0);
        assert!(a[1] < b[1] && a[1] < 30 && a[1] > 0);
    }
}
