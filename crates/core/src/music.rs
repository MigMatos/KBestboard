//! The one confirmed volatile lighting packet. No configuration command encoder.
use crate::layout::KeyboardLayout;
pub const REPORT_LEN: usize = 382;
pub const LED_COUNT: usize = 126;
pub const HEADER: [u8; 4] = [0x08, 0x0a, 0x7a, 0x01];
/// Full RGB range; user output limits are applied explicitly.
pub const OUTPUT_CEILING: u16 = 255;
pub type MusicFrame = [u8; REPORT_LEN];
pub fn encode(layout: &KeyboardLayout, colors: &[[u8; 3]]) -> anyhow::Result<MusicFrame> {
    encode_with_ceiling(layout, colors, OUTPUT_CEILING as u8)
}
pub fn encode_with_ceiling(
    layout: &KeyboardLayout,
    colors: &[[u8; 3]],
    ceiling: u8,
) -> anyhow::Result<MusicFrame> {
    anyhow::ensure!(
        colors.len() == layout.keys.len(),
        "Número de colores incompatible con el mapa"
    );
    let mut used = [false; LED_COUNT];
    let mut frame = [0u8; REPORT_LEN];
    frame[..4].copy_from_slice(&HEADER);
    for (key, color) in layout.keys.iter().zip(colors) {
        let index = key.led_reference as usize;
        anyhow::ensure!(
            index < LED_COUNT && !used[index],
            "Índice LED inválido o duplicado"
        );
        used[index] = true;
        for j in 0..3 {
            frame[4 + index * 3 + j] = (color[j] as u16 * ceiling as u16 / 255) as u8;
        }
    }
    Ok(frame)
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn packet_can_only_encode_colors() {
        let l = crate::layout::reference();
        let c = vec![[255, 127, 0]; l.keys.len()];
        let f = encode(&l, &c).unwrap();
        assert_eq!(f.len(), 382);
        assert_eq!(&f[..4], &HEADER);
        assert_eq!(&f[4 + 2 * 3..4 + 2 * 3 + 3], &[255, 127, 0]);
        assert!(encode(&l, &c[..10]).is_err());
    }
    #[test]
    fn brightness_range_preserves_exact_color_bytes() {
        let l = crate::layout::reference();
        let c = vec![[255, 127, 1]; l.keys.len()];
        for ceiling in [0, 1, 64, 128, 255] {
            let f = encode_with_ceiling(&l, &c, ceiling).unwrap();
            assert_eq!(&f[..4], &HEADER);
            assert!(f[4..].iter().all(|v| *v <= ceiling));
            assert_eq!(f[4 + l.keys[0].led_reference as usize * 3], ceiling);
        }
    }
    #[test]
    fn rejects_invalid_or_duplicate_map() {
        let mut l = crate::layout::reference();
        let c = vec![[255; 3]; l.keys.len()];
        l.keys[1].led_reference = l.keys[0].led_reference;
        assert!(encode(&l, &c).is_err());
        l.keys[1].led_reference = 126;
        assert!(encode(&l, &c).is_err());
    }
}
