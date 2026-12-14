use crate::{
    layout::Key,
    model::{Color, Layer},
};
const DIGITS: [[&str; 5]; 10] = [
    ["111", "101", "101", "101", "111"],
    ["010", "110", "010", "010", "111"],
    ["111", "001", "111", "100", "111"],
    ["111", "001", "111", "001", "111"],
    ["101", "101", "111", "001", "001"],
    ["111", "100", "111", "001", "111"],
    ["111", "100", "111", "101", "111"],
    ["111", "001", "010", "010", "010"],
    ["111", "101", "111", "101", "111"],
    ["111", "101", "111", "001", "111"],
];
const HEART: [&str; 6] = [
    "00000110011000000",
    "00001111111100000",
    "00001111111100000",
    "00000111111000000",
    "00000011110000000",
    "00000001100000000",
];
pub fn clock_pixel(layer: &Layer, key: &Key, clock: [u8; 3], time: f32) -> f32 {
    let x = (key.led_reference / 6) as usize;
    let y = (key.led_reference % 6) as usize;
    if x >= 17 || y >= 6 {
        return 0.;
    }
    if y == 5 {
        return if layer.clock_seconds == "bar" {
            ((clock[2] as f32 / 60. * 17.) - x as f32).clamp(0., 1.)
        } else {
            0.
        };
    }
    let hour = if layer.clock_24h {
        clock[0]
    } else {
        let h = clock[0] % 12;
        if h == 0 { 12 } else { h }
    };
    let text = if layer.clock_seconds == "scroll" {
        format!("{hour:02}:{:02}:{:02}", clock[1], clock[2])
    } else {
        format!("{hour:02}:{:02}", clock[1])
    };
    let width = if layer.clock_seconds == "scroll" {
        27
    } else {
        17
    };
    let offset = if width > 17 {
        (time * 3.).rem_euclid((width + 5) as f32) as usize
    } else {
        0
    };
    let target = (x + offset) % if width > 17 { width + 5 } else { width };
    let mut pos = 0;
    for ch in text.chars() {
        let w = if ch == ':' { 1 } else { 3 };
        if (pos..pos + w).contains(&target) {
            if ch == ':' {
                return if [1, 3].contains(&y) && (!layer.clock_blink || clock[2].is_multiple_of(2))
                {
                    1.
                } else {
                    0.
                };
            }
            let d = (ch as u8 - b'0') as usize;
            return if DIGITS[d][y].as_bytes()[target - pos] == b'1' {
                1.
            } else {
                0.
            };
        }
        pos += w + 1;
    }
    0.
}
pub fn art_pixel(layer: &Layer, key: &Key, time: f32) -> Option<Color> {
    let x = (key.led_reference / 6) as usize;
    let y = (key.led_reference % 6) as usize;
    if x >= 17 || y >= 6 {
        return None;
    }
    if layer.pixel_frames.is_empty() {
        return if HEART[y].as_bytes()[x] == b'1' {
            Some([1., 0.08, 0.25])
        } else {
            None
        };
    }
    let total: u32 = layer.pixel_frames.iter().map(|f| f.duration_ms).sum();
    let mut phase = (time * 1000.).rem_euclid(total.max(1) as f32);
    let mut frame = &layer.pixel_frames[0];
    for f in &layer.pixel_frames {
        frame = f;
        if phase < f.duration_ms as f32 {
            break;
        }
        phase -= f.duration_ms as f32;
    }
    frame.pixels.get(y * 17 + x).copied().flatten()
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn clock_and_art_are_bounded_and_deterministic() {
        let l = crate::layout::reference();
        let mut c = Layer::new("clock");
        c.clock_seconds = "bar".into();
        let mut pixels = 0;
        for k in &l.keys {
            let v = clock_pixel(&c, k, [23, 59, 42], 3.);
            assert!((0.0..=1.0).contains(&v));
            pixels += usize::from(v > 0.);
        }
        assert!(pixels > 5 && pixels < 95);
        let art = Layer::new("pixel_art");
        assert!(l.keys.iter().any(|k| art_pixel(&art, k, 0.).is_some()));
    }
}
