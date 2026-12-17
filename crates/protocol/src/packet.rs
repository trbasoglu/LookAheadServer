use byteorder::{ByteOrder, LittleEndian};
use hmac::{Hmac, Mac};
use sha2::Sha256;
use thiserror::Error;

pub const PROTOCOL_VERSION: u8 = 2;

/// Raise together with `COMPAT_LEVEL` in the phone app when a release needs the other side updated
/// too. The two release numbers are independent, so they cannot be compared. Releases from before
/// this existed send nothing and count as 0.
///
/// 2: the PC names the vehicle class (`bus`, `freight_truck`, `unknown`) and the phone no longer
/// guesses a coach from the axle span, so neither side works right with a level-1 partner.
///
/// 3: the phone smooths the pose and sends the steps between camera frames, and the PC writes poses
/// to the game as they are. A level-2 PC would smooth them again, add a deadzone and drop the roll.
pub const COMPAT_LEVEL: u32 = 3;

/// The oldest phone level this PC still works fully with. Raise it when a phone must be updated.
/// Level 3: older phones send one pose per camera frame and count on the PC to smooth it, so the
/// view moves in visible steps.
pub const MIN_PHONE_LEVEL: u32 = 3;
pub const PACKET_HEADER_SIZE: usize = 1 + 1 + 4 + 8; // 14
pub const PACKET_PAYLOAD_SIZE: usize = (6 * 4) + 1;  // 25
pub const HMAC_SIZE: usize = 8;
pub const TOTAL_PACKET_SIZE: usize = PACKET_HEADER_SIZE + PACKET_PAYLOAD_SIZE + HMAC_SIZE; // 47

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct PosePacket {
    pub version: u8,
    pub is_face_detected: bool,
    pub is_calibrated: bool,
    pub sequence: u32,
    pub timestamp_us: u64,
    pub yaw: f32,
    pub pitch: f32,
    pub roll: f32,
    pub x: f32,
    pub y: f32,
    pub z: f32,
    pub confidence: u8,
    pub hmac: [u8; HMAC_SIZE],
}

impl Default for PosePacket {
    fn default() -> Self {
        Self {
            version: PROTOCOL_VERSION,
            is_face_detected: false,
            is_calibrated: false,
            sequence: 0,
            timestamp_us: 0,
            yaw: 0.0,
            pitch: 0.0,
            roll: 0.0,
            x: 0.0,
            y: 0.0,
            z: 0.0,
            confidence: 0,
            hmac: [0u8; HMAC_SIZE],
        }
    }
}

#[derive(Debug, Error)]
pub enum PacketError {
    #[error("Packet size too small: expected {0}, got {1}")]
    TooSmall(usize, usize),
    #[error("Unsupported protocol version: {0}")]
    UnsupportedVersion(u8),
    #[error("Invalid HMAC signature")]
    InvalidSignature,
}

impl PosePacket {
    pub fn parse(bytes: &[u8], expected_auth_key: Option<&str>) -> Result<Self, PacketError> {
        if bytes.len() < TOTAL_PACKET_SIZE {
            return Err(PacketError::TooSmall(TOTAL_PACKET_SIZE, bytes.len()));
        }

        let version = bytes[0];
        if version != PROTOCOL_VERSION {
            return Err(PacketError::UnsupportedVersion(version));
        }

        let flags = bytes[1];
        let is_face_detected = (flags & 0x01) != 0;
        let is_calibrated = (flags & 0x02) != 0;

        let sequence = LittleEndian::read_u32(&bytes[2..6]);
        let timestamp_us = LittleEndian::read_u64(&bytes[6..14]);

        let yaw = LittleEndian::read_f32(&bytes[14..18]);
        let pitch = LittleEndian::read_f32(&bytes[18..22]);
        let roll = LittleEndian::read_f32(&bytes[22..26]);
        let x = LittleEndian::read_f32(&bytes[26..30]);
        let y = LittleEndian::read_f32(&bytes[30..34]);
        let z = LittleEndian::read_f32(&bytes[34..38]);

        let confidence = bytes[38];

        let mut hmac = [0u8; HMAC_SIZE];
        hmac.copy_from_slice(&bytes[39..47]);

        if let Some(key) = expected_auth_key {
            if !key.is_empty() {
                let mut mac = Hmac::<Sha256>::new_from_slice(key.as_bytes()).expect("HMAC accepts any key length");
                mac.update(&bytes[..39]);
                if mac.verify_truncated_left(&hmac).is_err() {
                    return Err(PacketError::InvalidSignature);
                }
            }
        }

        Ok(Self {
            version,
            is_face_detected,
            is_calibrated,
            sequence,
            timestamp_us,
            yaw,
            pitch,
            roll,
            x,
            y,
            z,
            confidence,
            hmac,
        })
    }

    pub fn serialize(&self, auth_key: &str) -> [u8; TOTAL_PACKET_SIZE] {
        let mut buf = [0u8; TOTAL_PACKET_SIZE];
        buf[0] = self.version;
        let mut flags = 0u8;
        if self.is_face_detected {
            flags |= 0x01;
        }
        if self.is_calibrated {
            flags |= 0x02;
        }
        buf[1] = flags;

        LittleEndian::write_u32(&mut buf[2..6], self.sequence);
        LittleEndian::write_u64(&mut buf[6..14], self.timestamp_us);

        LittleEndian::write_f32(&mut buf[14..18], self.yaw);
        LittleEndian::write_f32(&mut buf[18..22], self.pitch);
        LittleEndian::write_f32(&mut buf[22..26], self.roll);
        LittleEndian::write_f32(&mut buf[26..30], self.x);
        LittleEndian::write_f32(&mut buf[30..34], self.y);
        LittleEndian::write_f32(&mut buf[34..38], self.z);

        buf[38] = self.confidence;

        let hmac = calculate_hmac(&buf[0..39], auth_key);
        buf[39..47].copy_from_slice(&hmac);

        buf
    }
}

pub fn calculate_hmac(data: &[u8], key: &str) -> [u8; HMAC_SIZE] {
    if key.is_empty() {
        return [0u8; HMAC_SIZE];
    }
    type HmacSha256 = Hmac<Sha256>;
    if let Ok(mut mac) = HmacSha256::new_from_slice(key.as_bytes()) {
        mac.update(data);
        let result = mac.finalize().into_bytes();
        let mut out = [0u8; HMAC_SIZE];
        out.copy_from_slice(&result[0..HMAC_SIZE]);
        out
    } else {
        [0u8; HMAC_SIZE]
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_packet_serialization_roundtrip() {
        let original = PosePacket {
            version: PROTOCOL_VERSION,
            is_face_detected: true,
            is_calibrated: true,
            sequence: 142,
            timestamp_us: 1_234_567_890,
            yaw: 15.5,
            pitch: -8.2,
            roll: 0.0,
            x: 1.2,
            y: -0.5,
            z: 45.0,
            confidence: 95,
            hmac: [0u8; 8],
        };

        let key = "secret123";
        let bytes = original.serialize(key);
        let parsed = PosePacket::parse(&bytes, Some(key)).expect("Failed to parse packet");

        assert_eq!(parsed.version, original.version);
        assert_eq!(parsed.sequence, original.sequence);
        assert_eq!(parsed.yaw, original.yaw);
        assert_eq!(parsed.pitch, original.pitch);
        assert_eq!(parsed.confidence, original.confidence);
        assert_eq!(parsed.is_face_detected, true);
    }
}
