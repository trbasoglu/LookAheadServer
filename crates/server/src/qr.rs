use qrcode::render::unicode;
use qrcode::QrCode;

pub fn generate_qr_terminal(ip: &str, port: u16, key: &str, device_name: &str) -> String {
    let url = format!(
        "lookahead://connect?ip={}&port={}&key={}&name={}",
        ip, port, key, urlencoding_simple(device_name)
    );

    match QrCode::new(url.as_bytes()) {
        Ok(code) => {
            let image = code
                .render::<unicode::Dense1x2>()
                .dark_color(unicode::Dense1x2::Dark)
                .light_color(unicode::Dense1x2::Light)
                .build();
            format!("{}\nEşleşme Linki: {}", image, url)
        }
        Err(e) => format!("QR Kod oluşturulamadı: {}\nLink: {}", e, url),
    }
}

fn urlencoding_simple(s: &str) -> String {
    s.replace(' ', "%20")
}
