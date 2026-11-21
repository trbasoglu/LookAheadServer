//! App/tray icon drawn in code: amber rounded square with a dark head, plus an optional status dot.

pub const AMBER: [u8; 3] = [0xF5, 0x9E, 0x0B];
const DARK: [u8; 3] = [0x0C, 0x0F, 0x12];

/// RGBA pixels, `size` x `size`.
pub fn rgba(size: u32, dot: Option<[u8; 3]>) -> Vec<u8> {
    const SAMPLES: u32 = 4;
    let s = size as f32;
    let mut out = Vec::with_capacity((size * size * 4) as usize);
    for py in 0..size {
        for px in 0..size {
            let mut acc = [0f32; 4];
            for sy in 0..SAMPLES {
                for sx in 0..SAMPLES {
                    let x = (px as f32 + (sx as f32 + 0.5) / SAMPLES as f32) / s;
                    let y = (py as f32 + (sy as f32 + 0.5) / SAMPLES as f32) / s;
                    if let Some(c) = sample(x, y, dot) {
                        acc[0] += c[0] as f32;
                        acc[1] += c[1] as f32;
                        acc[2] += c[2] as f32;
                        acc[3] += 255.0;
                    }
                }
            }
            let n = (SAMPLES * SAMPLES) as f32;
            let alpha = acc[3] / n;
            if alpha > 0.0 {
                let covered = acc[3] / 255.0;
                out.extend_from_slice(&[
                    (acc[0] / covered) as u8,
                    (acc[1] / covered) as u8,
                    (acc[2] / covered) as u8,
                    alpha as u8,
                ]);
            } else {
                out.extend_from_slice(&[0, 0, 0, 0]);
            }
        }
    }
    out
}

/// Color at normalized point (0..1), or None when transparent.
fn sample(x: f32, y: f32, dot: Option<[u8; 3]>) -> Option<[u8; 3]> {
    if let Some(color) = dot {
        let d = ((x - 0.80).powi(2) + (y - 0.80).powi(2)).sqrt();
        if d < 0.17 {
            return Some(color);
        }
        if d < 0.23 {
            return Some(DARK);
        }
    }
    if !in_rounded_square(x, y, 0.04, 0.22) {
        return None;
    }
    let head = ((x - 0.5).powi(2) + (y - 0.40).powi(2)).sqrt() < 0.17;
    let shoulders = y > 0.66 && ((x - 0.5) / 0.30).powi(2) + ((y - 0.92) / 0.26).powi(2) < 1.0;
    Some(if head || shoulders { DARK } else { AMBER })
}

fn in_rounded_square(x: f32, y: f32, inset: f32, radius: f32) -> bool {
    let (lo, hi) = (inset, 1.0 - inset);
    if x < lo || x > hi || y < lo || y > hi {
        return false;
    }
    let cx = x.clamp(lo + radius, hi - radius);
    let cy = y.clamp(lo + radius, hi - radius);
    (x - cx).powi(2) + (y - cy).powi(2) <= radius * radius
}
