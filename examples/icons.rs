//! Writes the program's icon and the store icon: `cargo run --example icons`.
#![allow(dead_code)]
#[path = "../src/icon.rs"]
mod icon;

fn png(size: u32, px: &[u32]) -> Vec<u8> {
    let mut out = Vec::new();
    let mut e = png::Encoder::new(&mut out, size, size);
    e.set_color(png::ColorType::Rgba);
    e.set_depth(png::BitDepth::Eight);
    let data: Vec<u8> = px.iter().flat_map(|p| [(p >> 16) as u8, (p >> 8) as u8, *p as u8, (p >> 24) as u8]).collect();
    e.write_header().unwrap().write_image_data(&data).unwrap();
    out
}

/// The cat, white on a round blue-green tile.
fn tile(size: i32) -> Vec<u32> {
    let cat_size = (size as f32 * 0.68).round() as i32;
    let (cat, off) = (icon::render(cat_size, 0xFFFFFF, None), (size - cat_size) / 2);
    let (half, radius) = (size as f32 / 2.0, size as f32 * 0.22);
    (0..size * size).map(|i| {
        let (x, y) = (i % size, i / size);
        let d = |v: i32| (v as f32 + 0.5 - half).abs() - half + radius;
        let out = d(x).max(0.0).hypot(d(y).max(0.0)) + d(x).max(d(y)).min(0.0) - radius;
        let alpha = ((0.5 - out).clamp(0.0, 1.0) * 255.0) as u32;
        let (cx, cy) = (x - off, y - off);
        let a = if (0..cat_size).contains(&cx) && (0..cat_size).contains(&cy) { cat[(cy * cat_size + cx) as usize] >> 24 } else { 0 };
        let t = y as f32 / size as f32;
        let ground = |from: f32, to: f32| (from + (to - from) * t) as u32;
        let mix = |g: u32| (g * (255 - a) + 255 * a) / 255;
        alpha << 24 | mix(ground(20.0, 10.0)) << 16 | mix(ground(158.0, 98.0)) << 8 | mix(ground(166.0, 150.0))
    }).collect()
}

fn main() {
    std::fs::write("media/icon.png", png(256, &tile(256))).unwrap();
    let pictures: Vec<(i32, Vec<u8>)> = [16, 20, 24, 32, 48, 64, 256].map(|s| (s, png(s as u32, &tile(s)))).into();
    let mut ico = vec![0, 0, 1, 0, pictures.len() as u8, 0];
    let mut at = 6 + 16 * pictures.len() as u32;
    for (s, p) in &pictures {
        ico.extend([*s as u8, *s as u8, 0, 0, 1, 0, 32, 0]);
        ico.extend((p.len() as u32).to_le_bytes());
        ico.extend(at.to_le_bytes());
        at += p.len() as u32;
    }
    pictures.iter().for_each(|(_, p)| ico.extend(p));
    std::fs::write("res/app.ico", ico).unwrap();
}
