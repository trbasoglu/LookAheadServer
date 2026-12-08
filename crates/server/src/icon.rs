//! App/tray icon drawn in code: the phone app's amber dot sending two waves that fade towards it,
//! plus an optional status dot. `assets/lookahead.ico` is this same drawing.

const AMBER: [u8; 3] = [0xFF, 0xB0, 0x20];
const DARK: [u8; 3] = [0x0C, 0x0F, 0x12];

/// Centre of the dot, which both waves rise from.
const CENTER_Y: f32 = 0.69;
const DOT_RADIUS: f32 = 0.15;

/// The tray's status dot in the bottom-right corner, with a dark ring that keeps it clear of the
/// logo's dot: both can be amber, and at 32 px touching dots read as one.
const STATUS_CENTER: f32 = 0.82;
const STATUS_RADIUS: f32 = 0.13;
const STATUS_RING: f32 = 0.18;

/// An arc that is thickest in its middle. Angles are in degrees, clockwise from the x axis.
struct Wave {
    cx: f32,
    radius: f32,
    start: f32,
    end: f32,
    width: f32,
}

const WAVES: [Wave; 2] = [
    Wave { cx: 0.5, radius: 0.27, start: 213.0, end: 309.0, width: 0.0525 },
    Wave { cx: 0.4525, radius: 0.45, start: 235.0, end: 323.0, width: 0.0475 },
];

impl Wave {
    fn contains(&self, x: f32, y: f32) -> bool {
        let (dx, dy) = (x - self.cx, y - CENTER_Y);
        let angle = dy.atan2(dx).to_degrees().rem_euclid(360.0);
        // Clamping to the ends rounds them off.
        let t = ((angle - self.start) / (self.end - self.start)).clamp(0.0, 1.0);
        let (sin, cos) = (self.start + t * (self.end - self.start)).to_radians().sin_cos();
        let half = self.width * (0.22 + 0.78 * (std::f32::consts::PI * t).sin()) / 2.0;
        (dx - self.radius * cos).hypot(dy - self.radius * sin) <= half
    }
}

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
        let d = (x - STATUS_CENTER).hypot(y - STATUS_CENTER);
        if d < STATUS_RADIUS {
            return Some(color);
        }
        if d < STATUS_RING {
            return Some(DARK);
        }
    }
    if !in_rounded_square(x, y, 0.04, 0.26) {
        return None;
    }
    let from_center = (x - 0.5).hypot(y - CENTER_Y);
    if from_center < DOT_RADIUS {
        return Some(AMBER);
    }
    if WAVES.iter().any(|w| w.contains(x, y)) {
        // Fades into the background towards the dot.
        let strength = 0.15 + 0.85 * ((from_center - 0.17) / (0.48 - 0.17)).clamp(0.0, 1.0);
        return Some(std::array::from_fn(|i| {
            (DARK[i] as f32 + (AMBER[i] as f32 - DARK[i] as f32) * strength) as u8
        }));
    }
    Some(DARK)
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

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_status_ring_stays_clear_of_the_logo_dot() {
        let between = (STATUS_CENTER - 0.5).hypot(STATUS_CENTER - CENTER_Y);
        assert!(between > STATUS_RING + DOT_RADIUS);
    }
}
