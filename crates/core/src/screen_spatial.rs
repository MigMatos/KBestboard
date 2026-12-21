//! Optional post-processing of a full-monitor capture. Never changes the source/crop.
use crate::model::Color;

fn peak(c: Color) -> f32 {
    c[0].max(c[1]).max(c[2])
}

#[derive(Default)]
pub struct SpatialFill {
    shape: (usize, usize, u32, u32),
    bounds: (usize, usize),
    corners: [Color; 4],
    ages: [f32; 4],
}
impl SpatialFill {
    #[allow(clippy::too_many_arguments)]
    pub fn apply(
        &mut self,
        cells: &mut [Color],
        width: usize,
        height: usize,
        source_aspect: f32,
        content_aspect: f32,
        hold_ms: u32,
        dt: f32,
    ) {
        if width < 4
            || height < 2
            || cells.len() != width * height
            || !source_aspect.is_finite()
            || source_aspect <= content_aspect
            || content_aspect <= 0.
        {
            return;
        }
        let shape = (
            width,
            height,
            source_aspect.to_bits(),
            content_aspect.to_bits(),
        );
        if self.shape != shape {
            let margin =
                ((1. - content_aspect / source_aspect) * width as f32 / 2.).round() as usize;
            *self = Self {
                shape,
                bounds: (margin.min(width / 2 - 1), width - margin.min(width / 2 - 1)),
                ages: [f32::INFINITY; 4],
                ..Default::default()
            };
        }
        for age in &mut self.ages {
            *age += dt.max(0.);
        }
        // A true blackout is a frame, not a missing corner: show it immediately everywhere.
        if cells.iter().all(|c| peak(*c) <= 0.025) {
            return;
        }
        // Widen the inferred content if symmetric black bars prove it is wider than configured.
        // Never shrink it during sparse/dark scenes. Full-monitor flashes leave the bounds intact.
        let lit = |x| (0..height).any(|y| peak(cells[y * width + x]) > 0.035);
        let left = (0..width).find(|&x| lit(x)).unwrap_or(0);
        let right = (0..width)
            .rev()
            .find(|&x| lit(x))
            .map_or(width, |x| width - 1 - x);
        if left > 0 && right > 0 && left.abs_diff(right) <= 2 {
            let margin = left.min(right);
            if margin < self.bounds.0 {
                self.bounds = (margin, width - margin);
            }
        }
        let (left, right) = self.bounds;
        let band = ((right - left) / 6).clamp(1, 3);
        let rows = (height / 4).clamp(1, 3);
        for corner in 0..4 {
            let x0 = if corner % 2 == 0 { left } else { right - band };
            let y0 = if corner < 2 { 0 } else { height - rows };
            let mut best = [0.; 3];
            for y in y0..y0 + rows {
                for x in x0..x0 + band {
                    let c = cells[y * width + x];
                    if peak(c) > peak(best) {
                        best = c;
                    }
                }
            }
            if peak(best) > 0.035 {
                self.corners[corner] = best;
                self.ages[corner] = 0.;
            }
        }
        let hold = hold_ms as f32 / 1000.;
        let corner = |i: usize| {
            let gain = (1. - (self.ages[i] - hold).max(0.) / 0.1).clamp(0., 1.);
            self.corners[i].map(|c| c * gain)
        };
        let tl = corner(0);
        let tr = corner(1);
        let bl = corner(2);
        let br = corner(3);
        for y in 0..height {
            let t = y as f32 / (height - 1) as f32;
            for x in 0..left {
                if peak(cells[y * width + x]) <= 0.035 {
                    cells[y * width + x] = std::array::from_fn(|j| tl[j] + (bl[j] - tl[j]) * t);
                }
            }
            for x in right..width {
                if peak(cells[y * width + x]) <= 0.035 {
                    cells[y * width + x] = std::array::from_fn(|j| tr[j] + (br[j] - tr[j]) * t);
                }
            }
        }
    }
}

/// Smooth small changes, but deliver hard cuts and local flashes in the current frame.
pub fn follow(shown: &mut [Color], target: &[Color], dt: f32, smoothing_ms: u32, fast: bool) {
    if shown.len() != target.len() {
        return;
    }
    let black = fast && target.iter().all(|c| peak(*c) <= 0.025);
    let amount = if smoothing_ms == 0 {
        1.
    } else {
        1. - (-dt.max(0.) / (smoothing_ms as f32 / 1000.)).exp()
    };
    for (shown, target) in shown.iter_mut().zip(target) {
        let jump = fast && (black || (0..3).any(|j| (shown[j] - target[j]).abs() >= 0.25));
        for j in 0..3 {
            shown[j] += (target[j] - shown[j]) * if jump { 1. } else { amount };
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    fn scene() -> Vec<Color> {
        let mut cells = vec![[0.; 3]; 16 * 8];
        cells[4] = [1., 0., 0.];
        cells[11] = [0., 1., 0.];
        cells[7 * 16 + 4] = [0., 0., 1.];
        cells[7 * 16 + 11] = [1., 1., 0.];
        cells
    }
    #[test]
    fn fills_only_sides_from_four_corners_and_preserves_center() {
        let mut fill = SpatialFill::default();
        let mut cells = scene();
        let original = cells.clone();
        fill.apply(&mut cells, 16, 8, 2., 1., 250, 1. / 30.);
        assert_eq!(cells[0], [1., 0., 0.]);
        assert_eq!(cells[15], [0., 1., 0.]);
        assert_eq!(cells[7 * 16], [0., 0., 1.]);
        assert_eq!(cells[8 * 16 - 1], [1., 1., 0.]);
        for y in 0..8 {
            assert_eq!(
                &cells[y * 16 + 4..y * 16 + 12],
                &original[y * 16 + 4..y * 16 + 12]
            );
        }
    }
    #[test]
    fn full_black_flash_is_immediate_and_corner_memory_expires() {
        let mut fill = SpatialFill::default();
        let mut cells = scene();
        fill.apply(&mut cells, 16, 8, 2., 1., 250, 1. / 30.);
        let mut black = vec![[0.; 3]; 128];
        fill.apply(&mut black, 16, 8, 2., 1., 250, 0.033);
        assert!(black.iter().all(|c| *c == [0.; 3]));
        let mut sparse = vec![[0.; 3]; 128];
        sparse[4 * 16 + 8] = [0.4; 3];
        fill.apply(&mut sparse, 16, 8, 2., 1., 250, 0.033);
        assert_eq!(sparse[0], [1., 0., 0.]);
        sparse.fill([0.; 3]);
        sparse[4 * 16 + 8] = [0.4; 3];
        fill.apply(&mut sparse, 16, 8, 2., 1., 250, 0.5);
        assert_eq!(sparse[0], [0.; 3]);
    }
    #[test]
    fn wider_content_widens_bounds_without_resampling_the_center() {
        let mut fill = SpatialFill::default();
        let mut cells = vec![[0.; 3]; 128];
        for y in 0..8 {
            for x in 2..14 {
                cells[y * 16 + x] = [0., 1., 0.];
            }
        }
        fill.apply(&mut cells, 16, 8, 2., 1., 250, 0.033);
        assert!(cells.iter().all(|c| *c == [0., 1., 0.]));
    }
    #[test]
    fn smoothing_does_not_delay_black_white_or_local_flashes() {
        let mut shown = vec![[1.; 3]; 3];
        follow(&mut shown, &[[0.; 3]; 3], 1. / 30., 100, true);
        assert_eq!(shown, vec![[0.; 3]; 3]);
        follow(
            &mut shown,
            &[[1.; 3], [0.; 3], [0.; 3]],
            1. / 30.,
            100,
            true,
        );
        assert_eq!(shown[0], [1.; 3]);
        let mut soft = [[0.4; 3]];
        follow(&mut soft, &[[0.5; 3]], 1. / 30., 35, true);
        assert!(soft[0][0] > 0.4 && soft[0][0] < 0.5);
    }
}
