use std::f64::consts::PI;

/// One Euro Filter implementation in Rust
/// Smooths pose data at low speeds without adding latency during fast head turns.
#[derive(Debug, Clone)]
pub struct OneEuroFilter {
    min_cutoff: f64,
    beta: f64,
    d_cutoff: f64,
    x_prev: f64,
    dx_prev: f64,
    t_prev: f64,
}

impl OneEuroFilter {
    pub fn new(min_cutoff: f64, beta: f64, d_cutoff: f64) -> Self {
        Self {
            min_cutoff,
            beta,
            d_cutoff,
            x_prev: 0.0,
            dx_prev: 0.0,
            t_prev: -1.0,
        }
    }

    pub fn filter(&mut self, x: f64, timestamp_sec: f64) -> f64 {
        if self.t_prev < 0.0 {
            self.t_prev = timestamp_sec;
            self.x_prev = x;
            self.dx_prev = 0.0;
            return x;
        }

        let dt = (timestamp_sec - self.t_prev).max(1e-5);
        self.t_prev = timestamp_sec;

        let dx = (x - self.x_prev) / dt;
        let edx = exponential_smoothing(dx, self.dx_prev, alpha(dt, self.d_cutoff));
        self.dx_prev = edx;

        let cutoff = self.min_cutoff + self.beta * edx.abs();
        let filtered_x = exponential_smoothing(x, self.x_prev, alpha(dt, cutoff));
        self.x_prev = filtered_x;

        filtered_x
    }

    pub fn reset(&mut self) {
        self.t_prev = -1.0;
        self.x_prev = 0.0;
        self.dx_prev = 0.0;
    }
}

fn alpha(dt: f64, cutoff: f64) -> f64 {
    let tau = 1.0 / (2.0 * PI * cutoff);
    1.0 / (1.0 + tau / dt)
}

fn exponential_smoothing(a: f64, b: f64, alpha: f64) -> f64 {
    alpha * a + (1.0 - alpha) * b
}
