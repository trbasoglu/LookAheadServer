//! The pairing key, kept between runs. A fresh key on every start broke every paired phone each
//! time the PC restarted or the server was updated: the phone's saved key was refused and only a
//! new QR scan brought it back.

use base64::engine::general_purpose::URL_SAFE_NO_PAD;
use base64::Engine;
use sha2::{Digest, Sha256};
use std::path::PathBuf;

const FILE_NAME: &str = "pairing.key";

/// `%LOCALAPPDATA%\LookAhead`, where the log lives too; the temp folder where there is none.
pub fn data_dir() -> PathBuf {
    std::env::var_os("LOCALAPPDATA")
        .map(|d| PathBuf::from(d).join("LookAhead"))
        .unwrap_or_else(std::env::temp_dir)
}

/// The saved key, or a new one that is saved for next time. A key that cannot be saved still
/// works for this run; the phone then needs the QR again after the next restart.
pub fn load_or_create() -> anyhow::Result<String> {
    let path = data_dir().join(FILE_NAME);
    match std::fs::read_to_string(&path) {
        Ok(text) if is_valid(text.trim()) => return Ok(text.trim().to_string()),
        Ok(_) => tracing::warn!("Eşleşme anahtarı bozuk, yenisi oluşturuluyor: {}", path.display()),
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => {}
        Err(error) => tracing::warn!("Eşleşme anahtarı okunamadı ({}): {error}", path.display()),
    }

    let mut bytes = [0u8; 32];
    getrandom::getrandom(&mut bytes).map_err(|e| anyhow::anyhow!("system random source failed: {e:?}"))?;
    let key = URL_SAFE_NO_PAD.encode(bytes);
    let saved = std::fs::create_dir_all(data_dir()).and_then(|()| std::fs::write(&path, &key));
    if let Err(error) = saved {
        tracing::warn!("Eşleşme anahtarı kaydedilemedi ({}): {error}", path.display());
    }
    Ok(key)
}

fn is_valid(key: &str) -> bool {
    URL_SAFE_NO_PAD.decode(key).is_ok_and(|bytes| bytes.len() == 32)
}

/// The first 8 bytes of SHA-256 over the decoded key, as hex. Advertised over mDNS as `id`, so the
/// phone can find its paired PC at a new address without the key itself going out.
pub fn fingerprint(key: &str) -> String {
    let bytes = URL_SAFE_NO_PAD.decode(key).unwrap_or_default();
    Sha256::digest(&bytes)[..8].iter().map(|b| format!("{b:02x}")).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn fingerprint_matches_the_phone() {
        // Bytes 0..31; the phone's ControlProtocolTest pins the same value.
        let key = URL_SAFE_NO_PAD.encode((0u8..32).collect::<Vec<_>>());
        assert_eq!(fingerprint(&key), "630dcd2966c43366");
    }

    #[test]
    fn only_32_byte_keys_are_valid() {
        assert!(is_valid(&URL_SAFE_NO_PAD.encode([7u8; 32])));
        assert!(!is_valid(&URL_SAFE_NO_PAD.encode([7u8; 16])));
        assert!(!is_valid("not base64!"));
    }
}
