use qrcode::{Color, QrCode};

pub fn pairing_url(ip: &str, port: u16, key: &str, device_name: &str) -> String {
    format!(
        "lookahead://connect?ip={}&port={}&key={}&name={}",
        ip, port, key, urlencoding_simple(device_name)
    )
}

/// Module grid for drawing the code in the window: `(width, dark modules row by row)`.
pub fn qr_modules(payload: &str) -> anyhow::Result<(usize, Vec<bool>)> {
    let code = QrCode::new(payload.as_bytes())?;
    let width = code.width();
    let dark = code.to_colors().into_iter().map(|c| c == Color::Dark).collect();
    Ok((width, dark))
}

fn urlencoding_simple(s: &str) -> String {
    s.replace(' ', "%20")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn modules_form_a_square() {
        let (width, dark) = qr_modules(&pairing_url("192.168.1.10", 4242, "k", "Masaüstü PC")).unwrap();
        assert_eq!(dark.len(), width * width);
        // Finder pattern corner is dark.
        assert!(dark[0]);
    }
}
