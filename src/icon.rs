//! The tray icon: waves around a point, open at the bottom, as people know them from AirDrop. Drawn at the exact size the
//! tray asks for. A dot says that somebody wants to send something.

const GRID: f32 = 16.0;
const SAMPLES: i32 = 8;

fn ellipse(x: f32, y: f32, cx: f32, cy: f32, rx: f32, ry: f32) -> bool {
    ((x - cx) / rx).powi(2) + ((y - cy) / ry).powi(2) <= 1.0
}

/// (from, to) the middle. Three thin rings blur into each other in a small icon, so that gets two.
const FEW: &[(f32, f32)] = &[(3.5, 4.9), (6.4, 7.9)];
const MANY: &[(f32, f32)] = &[(2.8, 3.7), (4.8, 5.7), (6.9, 7.8)];

fn waves(x: f32, y: f32, rings: &[(f32, f32)]) -> bool {
    let (dx, dy) = ((x - 8.0).abs(), y - 8.0);
    let far = dx.hypot(dy);
    let open = dy > 0.0 && dx < dy * 0.75; // the wedge below the point
    far <= 1.7 || (!open && rings.iter().any(|r| (r.0..=r.1).contains(&far)))
}

fn dot(x: f32, y: f32) -> Option<bool> {
    if ellipse(x, y, 12.6, 3.4, 2.9, 2.9) { Some(true) } else if ellipse(x, y, 12.6, 3.4, 4.1, 4.1) { Some(false) } else { None }
}

/// `size` x `size` pixels, top row first, each 0xAARRGGBB with straight alpha. `badge`: the colour of the dot.
pub fn render(size: i32, ink: u32, badge: Option<u32>) -> Vec<u32> {
    let rings = if size < 28 { FEW } else { MANY };
    let step = GRID / (size * SAMPLES) as f32;
    let mut out = Vec::with_capacity((size * size) as usize);
    for i in 0..size * size {
        let (px, py) = (i % size, i / size);
        let (mut a, mut b) = (0, 0);
        for s in 0..SAMPLES * SAMPLES {
            let x = ((px * SAMPLES + s % SAMPLES) as f32 + 0.5) * step;
            let y = ((py * SAMPLES + s / SAMPLES) as f32 + 0.5) * step;
            match badge.and(dot(x, y)) {
                Some(true) => b += 1,
                Some(false) => {} // a gap around the dot
                None => a += waves(x, y, rings) as i32,
            }
        }
        let n = a + b;
        let mix = |s: u32| if n == 0 { 0 } else { (((ink >> s & 255) as i32 * a + (badge.unwrap_or(0) >> s & 255) as i32 * b) / n) as u32 };
        out.push(((n * 255 / (SAMPLES * SAMPLES)) as u32) << 24 | mix(16) << 16 | mix(8) << 8 | mix(0));
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_dot_shows_at_every_size() {
        for size in [16, 20, 24, 32, 48] {
            let red = |b| render(size, 0xFFFFFF, b).iter().filter(|p| **p == 0xFFFF0000).count();
            assert_eq!(red(None), 0);
            assert!(red(Some(0xFF0000)) >= 6, "{size}");
        }
    }

    #[test]
    fn it_is_symmetric_and_open_at_the_bottom() {
        let p = render(32, 0xFFFFFF, None);
        assert!((0..32).all(|y| (0..16).all(|x| p[y * 32 + x] == p[y * 32 + 31 - x])));
        let row = |y: usize| p[y * 32 + 16] >> 24;
        assert!(row(1) > 200 && row(16) > 200 && row(30) == 0);
    }
}
