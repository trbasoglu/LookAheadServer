use std::time::Instant;

#[derive(Debug, Clone)]
pub struct MappingConfig {
    pub yaw_deadzone_deg: f32,
    pub pitch_deadzone_deg: f32,
    pub yaw_scale: f32,
    pub pitch_scale: f32,
    pub roll_scale: f32,
}

impl Default for MappingConfig {
    fn default() -> Self {
        Self {
            yaw_deadzone_deg: 1.5,
            pitch_deadzone_deg: 1.5,
            yaw_scale: 1.0,
            pitch_scale: 1.0,
            roll_scale: 0.0, // Roll off by default for ETS2/ATS
        }
    }
}

#[derive(Debug, Clone)]
pub struct PoseMapper {
    config: MappingConfig,
    last_pose_time: Option<Instant>,
    last_yaw: f32,
    last_pitch: f32,
    last_roll: f32,
}

impl PoseMapper {
    pub fn new(config: MappingConfig) -> Self {
        Self {
            config,
            last_pose_time: None,
            last_yaw: 0.0,
            last_pitch: 0.0,
            last_roll: 0.0,
        }
    }

    pub fn update_config(&mut self, config: MappingConfig) {
        self.config = config;
    }

    pub fn map_pose(&mut self, raw_yaw: f32, raw_pitch: f32, raw_roll: f32) -> (f32, f32, f32) {
        let yaw = apply_deadzone(raw_yaw, self.config.yaw_deadzone_deg) * self.config.yaw_scale;
        let pitch = apply_deadzone(raw_pitch, self.config.pitch_deadzone_deg) * self.config.pitch_scale;
        let roll = raw_roll * self.config.roll_scale;

        self.last_pose_time = Some(Instant::now());
        self.last_yaw = yaw;
        self.last_pitch = pitch;
        self.last_roll = roll;

        (yaw, pitch, roll)
    }

    /// Handles timeout behavior:
    /// < 500ms: None — live packets own the output, keep it untouched
    /// 500ms - 2000ms: smoothly lerps back to 0 (center)
    /// > 2000ms: 0 (center)
    pub fn get_interpolated_pose(&mut self) -> Option<(f32, f32, f32)> {
        let last_time = match self.last_pose_time {
            Some(t) => t,
            None => return Some((0.0, 0.0, 0.0)),
        };

        let elapsed_ms = last_time.elapsed().as_millis();
        Some(if elapsed_ms < 500 {
            return None;
        } else if elapsed_ms < 2000 {
            // Smooth lerp factor 1.0 -> 0.0
            let t = 1.0 - ((elapsed_ms - 500) as f32 / 1500.0).clamp(0.0, 1.0);
            (self.last_yaw * t, self.last_pitch * t, self.last_roll * t)
        } else {
            (0.0, 0.0, 0.0)
        })
    }

    pub fn reset_center(&mut self) {
        self.last_yaw = 0.0;
        self.last_pitch = 0.0;
        self.last_roll = 0.0;
    }
}

fn apply_deadzone(value: f32, deadzone: f32) -> f32 {
    let mag = value.abs();
    if mag <= deadzone {
        0.0
    } else {
        let sign = if value >= 0.0 { 1.0 } else { -1.0 };
        sign * (mag - deadzone)
    }
}
