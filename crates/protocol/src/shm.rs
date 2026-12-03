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
    /// Incremented by NPClient64.dll each time the game requests NP_GetData.
    pub npclient_poll_count: u32,
    /// Written by NPClient64.dll: status returned to the game on the last NP_GetData
    /// (0 = active, 1 = disabled) in the low byte; bit 8 set once NP_StartDataTransmission was called.
    pub npclient_last_status: u32,
    /// Written by NPClient64.dll when a game loads it: that game's program name without `.exe`,
    /// UTF-8, zero-padded. Lets the server name any TrackIR game, not only ETS2/ATS.
    pub game_exe: [u8; GAME_EXE_LEN],
}

pub const GAME_EXE_LEN: usize = 32;

impl TrackIrSharedData {
    /// The program name the DLL wrote, if any.
    pub fn game_name(&self) -> Option<String> {
        let bytes = self.game_exe;
        let end = bytes.iter().position(|&b| b == 0).unwrap_or(bytes.len());
        let name = String::from_utf8_lossy(&bytes[..end]).trim().to_string();
        (!name.is_empty()).then_some(name)
    }
}

/// `C:\Games\Bus Simulator 21.exe` -> `Bus Simulator 21`, cut to fit [GAME_EXE_LEN] with its zero
/// at the end, on a character boundary.
pub fn encode_game_exe(path: &str) -> [u8; GAME_EXE_LEN] {
    let file = path.rsplit(['\\', '/']).next().unwrap_or("");
    let name = match file.len().checked_sub(4) {
        Some(cut) if file.is_char_boundary(cut) && file[cut..].eq_ignore_ascii_case(".exe") => &file[..cut],
        _ => file,
    };
    let mut end = name.len().min(GAME_EXE_LEN - 1);
    while !name.is_char_boundary(end) {
        end -= 1;
    }
    let mut out = [0u8; GAME_EXE_LEN];
    out[..end].copy_from_slice(&name.as_bytes()[..end]);
    out
}

#[cfg(test)]
mod game_exe_tests {
    use super::*;

    #[test]
    fn names_the_game_from_its_path() {
        let data = TrackIrSharedData { game_exe: encode_game_exe(r"C:\Games\Bus Simulator 21.EXE"), ..Default::default() };
        assert_eq!(data.game_name().as_deref(), Some("Bus Simulator 21"));
        assert_eq!(TrackIrSharedData::default().game_name(), None);
    }

    #[test]
    fn long_names_are_cut_on_a_character_boundary() {
        let encoded = encode_game_exe(&format!("{}.exe", "ğ".repeat(40)));
        assert_eq!(encoded[GAME_EXE_LEN - 1], 0);
        let data = TrackIrSharedData { game_exe: encoded, ..Default::default() };
        assert_eq!(data.game_name().unwrap(), "ğ".repeat(15));
    }
}

impl TrackIrSharedData {
    pub fn new() -> Self {
        Self::default()
    }
}
