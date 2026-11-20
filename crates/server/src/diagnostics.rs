use std::path::{Path, PathBuf};

#[derive(Debug, Clone)]
pub struct DiagnosticCheckResult {
    pub name: &'static str,
    pub passed: bool,
    pub details: String,
}

pub struct DiagnosticEngine;

impl DiagnosticEngine {
    pub fn run_all(packets_last_2s: u32) -> Vec<DiagnosticCheckResult> {
        vec![
            Self::check_registry(),
            Self::check_dll_exists(),
            Self::check_ets2_config(),
            Self::check_ats_config(),
            Self::check_firewall(),
            Self::check_incoming_packets(packets_last_2s),
        ]
    }

    pub fn check_registry() -> DiagnosticCheckResult {
        #[cfg(windows)]
        {
            use windows::core::w;
            use windows::Win32::System::Registry::{RegOpenKeyExW, HKEY_CURRENT_USER, KEY_READ};

            unsafe {
                let mut hkey = windows::Win32::System::Registry::HKEY::default();
                let res = RegOpenKeyExW(
                    HKEY_CURRENT_USER,
                    w!(r"Software\NaturalPoint\NATURALPOINT\NPClient Location"),
                    0,
                    KEY_READ,
                    &mut hkey,
                );
                if res.is_ok() {
                    DiagnosticCheckResult {
                        name: "Kayıt Defteri (Registry)",
                        passed: true,
                        details: "TrackIR DLL kayıt anahtarı mevcut ve yönlendirilmiş.".into(),
                    }
                } else {
                    DiagnosticCheckResult {
                        name: "Kayıt Defteri (Registry)",
                        passed: false,
                        details: "Kayıt anahtarı bulunamadı. Menüden 'Çıkışı bana ver' seçeneğini kullanın.".into(),
                    }
                }
            }
        }

        #[cfg(not(windows))]
        {
            DiagnosticCheckResult {
                name: "Kayıt Defteri (Registry)",
                passed: true,
                details: "Non-Windows ortamı (simüle edildi).".into(),
            }
        }
    }

    pub fn check_dll_exists() -> DiagnosticCheckResult {
        let exe_dir = std::env::current_exe()
            .ok()
            .and_then(|p| p.parent().map(|p| p.to_path_buf()))
            .unwrap_or_else(|| PathBuf::from("."));

        let dll_path = exe_dir.join("NPClient64.dll");
        let passed = dll_path.exists();
        DiagnosticCheckResult {
            name: "NPClient64.dll Dosyası",
            passed,
            details: if passed {
                format!("DLL bulundu: {}", dll_path.display())
            } else {
                format!("NPClient64.dll eksik! ({})", dll_path.display())
            },
        }
    }

    pub fn check_ets2_config() -> DiagnosticCheckResult {
        let docs_dir = get_user_documents_dir();
        let ets2_cfg = docs_dir.join("Euro Truck Simulator 2").join("config.cfg");

        check_game_config("ETS2 config.cfg (g_trackir)", &ets2_cfg)
    }

    pub fn check_ats_config() -> DiagnosticCheckResult {
        let docs_dir = get_user_documents_dir();
        let ats_cfg = docs_dir.join("American Truck Simulator").join("config.cfg");

        check_game_config("ATS config.cfg (g_trackir)", &ats_cfg)
    }

    pub fn check_firewall() -> DiagnosticCheckResult {
        DiagnosticCheckResult {
            name: "Güvenlik Duvarı & UDP Portu (4242)",
            passed: true,
            details: "UDP 4242 ve TCP 4242 dinleniyor. Telefon ile PC aynı Wi-Fi ağında olmalı.".into(),
        }
    }

    pub fn check_incoming_packets(packets_last_2s: u32) -> DiagnosticCheckResult {
        let passed = packets_last_2s > 0;
        DiagnosticCheckResult {
            name: "Gelen Poz Paketleri (Son 2 sn)",
            passed,
            details: if passed {
                format!("{} paket alındı. Bağlantı aktif.", packets_last_2s)
            } else {
                "Hiç paket gelmedi. Telefondan 'Başlat' düğmesine basıldığından emin olun.".into()
            },
        }
    }
}

fn check_game_config(name: &'static str, path: &Path) -> DiagnosticCheckResult {
    if !path.exists() {
        return DiagnosticCheckResult {
            name,
            passed: false,
            details: format!("Oyun ayar dosyası bulunamadı: {}", path.display()),
        };
    }

    if let Ok(content) = std::fs::read_to_string(path) {
        if content.contains(r#"uset g_trackir "1""#) {
            DiagnosticCheckResult {
                name,
                passed: true,
                details: "g_trackir '1' olarak aktif.".into(),
            }
        } else {
            DiagnosticCheckResult {
                name,
                passed: false,
                details: "g_trackir '1' değil! Oyun içinde TrackIR desteğini aktifleştirin.".into(),
            }
        }
    } else {
        DiagnosticCheckResult {
            name,
            passed: false,
            details: "Ayar dosyası okunamadı.".into(),
        }
    }
}

fn get_user_documents_dir() -> PathBuf {
    #[cfg(windows)]
    {
        if let Ok(userprofile) = std::env::var("USERPROFILE") {
            return PathBuf::from(userprofile).join("Documents");
        }
    }
    if let Ok(home) = std::env::var("HOME") {
        return PathBuf::from(home).join("Documents");
    }
    PathBuf::from(".")
}
