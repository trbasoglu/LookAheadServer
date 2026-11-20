pub const TRACKIR_SHM_NAME: &str = "NPClient_SharedMemory";
pub const FREETRACK_SHM_NAME: &str = "FT_SharedMem";

/// Shared memory structure matching standard TrackIR / FreeTrack client specifications
#[repr(C, packed)]
#[derive(Debug, Clone, Copy, Default)]
pub struct TrackIrSharedData {
    pub data_id: u32,
    pub cam_views: u32,
    // Rotation in degrees / normalized units
    pub yaw: f32,
    pub pitch: f32,
    pub roll: f32,
    // Position in mm / cm
    pub x: f32,
    pub y: f32,
    pub z: f32,
    // Raw tracking points (optional for FreeTrack/TrackIR)
    pub raw_x: f32,
    pub raw_y: f32,
    pub raw_z: f32,
    pub status: u32,
}

impl TrackIrSharedData {
    pub fn new() -> Self {
        Self::default()
    }
}
