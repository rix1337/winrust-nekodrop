//! The tray icon: a cat's head, drawn at the exact size the tray asks for. A dot says that somebody wants to send something.

const GRID: f32 = 16.0;
const SAMPLES: i32 = 8;

fn triangle(x: f32, y: f32, p: [(f32, f32); 3]) -> bool {
    let side = |a: (f32, f32), b: (f32, f32)| (x - b.0) * (a.1 - b.1) - (a.0 - b.0) * (y - b.1);
    let (a, b, c) = (side(p[0], p[1]), side(p[1], p[2]), side(p[2], p[0]));
    (a >= 0.0 && b >= 0.0 && c >= 0.0) || (a <= 0.0 && b <= 0.0 && c <= 0.0)
}

fn ellipse(x: f32, y: f32, cx: f32, cy: f32, rx: f32, ry: f32) -> bool {
    ((x - cx) / rx).powi(2) + ((y - cy) / ry).powi(2) <= 1.0
}

fn head(x: f32, y: f32) -> bool {
    let m = if x > 8.0 { 16.0 - x } else { x }; // the right half mirrors the left one
    let ear = triangle(m, y, [(1.4, 1.2), (1.5, 8.6), (7.0, 4.6)]);
    let face = ellipse(x, y, 8.0, 9.2, 6.9, 5.7);
    // the drop: an arrow down, cut out of the face
    let arrow = (m > 7.2 && (5.6..9.6).contains(&y)) || triangle(m, y, [(4.9, 9.2), (8.1, 9.2), (8.1, 12.6)]);
    (ear || face) && !arrow
}

fn dot(x: f32, y: f32) -> Option<bool> {
    if ellipse(x, y, 12.6, 3.4, 2.9, 2.9) { Some(true) } else if ellipse(x, y, 12.6, 3.4, 4.1, 4.1) { Some(false) } else { None }
}

/// `size` x `size` pixels, top row first, each 0xAARRGGBB with straight alpha. `badge`: the colour of the dot.
pub fn render(size: i32, ink: u32, badge: Option<u32>) -> Vec<u32> {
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
                None => a += head(x, y) as i32,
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
    fn the_head_is_symmetric() {
        let p = render(32, 0xFFFFFF, None);
        assert!((0..32).all(|y| (0..16).all(|x| p[y * 32 + x] == p[y * 32 + 31 - x])));
    }
}
