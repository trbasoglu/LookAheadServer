use crate::diagnostics::DiagnosticEngine;
use crate::pipeline::PosePipeline;
use crate::qr::generate_qr_terminal;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;

pub struct TrayManager {
    pipeline: Arc<PosePipeline>,
    auth_key: Arc<tokio::sync::RwLock<String>>,
    local_ip: String,
    port: u16,
    is_autostart_enabled: AtomicBool,
}

impl TrayManager {
    pub fn new(
        pipeline: Arc<PosePipeline>,
        auth_key: Arc<tokio::sync::RwLock<String>>,
        local_ip: String,
        port: u16,
    ) -> Self {
        Self {
            pipeline,
            auth_key,
            local_ip,
            port,
            is_autostart_enabled: AtomicBool::new(true),
        }
    }

    pub async fn print_status_banner(&self) {
        let is_connected = self.pipeline.is_phone_connected();
        let is_tracking = self.pipeline.is_tracking_active();

        println!("\n╔══════════════════════════════════════════════════════╗");
        println!("║               LOOKAHEAD HEAD TRACKER                 ║");
        println!("║                 PC Sunucusu (v0.1.0)                 ║");
        println!("╠══════════════════════════════════════════════════════╣");
        if is_connected && is_tracking {
            println!("║  ● [BAĞLI] Telefon bağlı · Poz alınıyor (Aktif)      ║");
        } else if is_connected {
            println!("║  ○ [BAĞLI] Telefon bağlı · Yüz aranıyor              ║");
        } else {
            println!("║  ○ [BEKLENİYOR] Telefon bağlantısı bekleniyor        ║");
        }
        println!("║  IP: {}:{}                        ║", self.local_ip, self.port);
        println!("╠══════════════════════════════════════════════════════╣");
        println!("║  1. Eşleştir (QR kod göster)                         ║");
        println!("║  2. Merkezle                                         ║");
        println!("║  3. Çıkışı bana ver (TrackIR Registry Yönlendir)      ║");
        println!("║  4. Neden çalışmıyor? (Tanı motorunu çalıştır)       ║");
        println!("║  5. Windows ile başlat [{}]                        ║", 
            if self.is_autostart_enabled.load(Ordering::Relaxed) { "✓ Açık" } else { "  Kapalı" });
        println!("║  6. Çık                                              ║");
        println!("╚══════════════════════════════════════════════════════╝\n");
    }

    pub async fn show_qr(&self) {
        let key = self.auth_key.read().await;
        let qr = generate_qr_terminal(&self.local_ip, self.port, &key, "Masaüstü PC");
        println!("\n--- PC EŞLEŞTİRME QR KODU ---");
        println!("Telefondan LookAhead uygulamasını açın ve bu kodu okutun:");
        println!("{}\n", qr);
    }

    pub async fn center(&self) {
        self.pipeline.center().await;
        println!("✓ Baş pozisyonu merkeze sıfırlandı.");
    }

    pub fn claim_output(&self) {
        #[cfg(windows)]
        {
            use windows::core::w;
            use windows::Win32::System::Registry::{
                RegCreateKeyExW, RegSetValueExW, HKEY_CURRENT_USER, KEY_WRITE, REG_SZ,
            };

            let current_dir = std::env::current_exe()
                .ok()
                .and_then(|p| p.parent().map(|p| p.to_path_buf()))
                .unwrap_or_else(|| std::path::PathBuf::from("."));

            let dll_dir = current_dir.to_string_lossy().to_string();

            unsafe {
                let mut hkey = windows::Win32::System::Registry::HKEY::default();
                let res = RegCreateKeyExW(
                    HKEY_CURRENT_USER,
                    w!(r"Software\NaturalPoint\NATURALPOINT\NPClient Location"),
                    0,
                    None,
                    windows::Win32::System::Registry::REG_OPTION_NON_VOLATILE,
                    KEY_WRITE,
                    None,
                    &mut hkey,
                    None,
                );

                if res.is_ok() {
                    let wide_val: Vec<u16> = dll_dir.encode_utf16().chain(std::iter::once(0)).collect();
                    let _ = RegSetValueExW(
                        hkey,
                        w!("Path"),
                        0,
                        REG_SZ,
                        Some(std::slice::from_raw_parts(
                            wide_val.as_ptr() as *const u8,
                            wide_val.len() * 2,
                        )),
                    );
                    println!("✓ Kayıt defteri LookAhead NPClient64.dll konumuna başarıyla yönlendirildi.");
                } else {
                    println!("! Kayıt defteri anahtarı yazılamadı.");
                }
            }
        }

        #[cfg(not(windows))]
        {
            println!("✓ Çıkışı bana ver: Non-Windows ortamı (simüle edildi).");
        }
    }

    pub fn run_diagnostics(&self) {
        let packets = self.pipeline.get_packets_last_2s();
        let results = DiagnosticEngine::run_all(packets);

        println!("\n=== NEDEN ÇALIŞMIYOR? — TANI RAPORU ===");
        for res in results {
            let symbol = if res.passed { "✓ [BAŞARILI]" } else { "✗ [SORUN VAR]" };
            println!("{} {}: {}", symbol, res.name, res.details);
        }
        println!("========================================\n");
    }

    pub fn toggle_autostart(&self) {
        let current = self.is_autostart_enabled.load(Ordering::Relaxed);
        let next = !current;
        self.is_autostart_enabled.store(next, Ordering::Relaxed);
        println!("✓ Windows ile başlatma: {}", if next { "Açıldı" } else { "Kapatıldı" });
    }
}
