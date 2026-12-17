//! UI languages. The first start follows the Windows display language (English when unsupported);
//! a choice made in the window is saved and wins afterwards.

use std::sync::atomic::{AtomicU8, Ordering};

mod cs;
mod da;
mod es_419;
mod fi;
mod hu;
mod id;
mod it;
mod ja;
mod ko;
mod nb;
mod nl;
mod pl;
mod pt_br;
mod ro;
mod ru;
mod sk;
mod sv;
mod uk;
mod vi;
mod zh_hans;

/// The phone app's languages, in the order of its list. Arabic, Hebrew, Hindi and Thai are left
/// out: egui neither joins letters nor lays text out right to left, so the window would show them
/// garbled. Those systems get English.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Lang {
    Id,
    Cs,
    Da,
    De,
    En,
    Es,
    EsLa,
    Fr,
    It,
    Hu,
    Nl,
    Nb,
    Pl,
    PtBr,
    Ro,
    Sk,
    Fi,
    Sv,
    Vi,
    Tr,
    Ru,
    Uk,
    Ja,
    ZhHans,
    Ko,
}

impl Lang {
    /// In the order of the enum: [current] finds a language by its number.
    pub const ALL: [Lang; 25] = [
        Lang::Id,
        Lang::Cs,
        Lang::Da,
        Lang::De,
        Lang::En,
        Lang::Es,
        Lang::EsLa,
        Lang::Fr,
        Lang::It,
        Lang::Hu,
        Lang::Nl,
        Lang::Nb,
        Lang::Pl,
        Lang::PtBr,
        Lang::Ro,
        Lang::Sk,
        Lang::Fi,
        Lang::Sv,
        Lang::Vi,
        Lang::Tr,
        Lang::Ru,
        Lang::Uk,
        Lang::Ja,
        Lang::ZhHans,
        Lang::Ko,
    ];

    pub fn code(self) -> &'static str {
        match self {
            Lang::Id => "id",
            Lang::Cs => "cs",
            Lang::Da => "da",
            Lang::De => "de",
            Lang::En => "en",
            Lang::Es => "es",
            Lang::EsLa => "es-419",
            Lang::Fr => "fr",
            Lang::It => "it",
            Lang::Hu => "hu",
            Lang::Nl => "nl",
            Lang::Nb => "nb",
            Lang::Pl => "pl",
            Lang::PtBr => "pt-BR",
            Lang::Ro => "ro",
            Lang::Sk => "sk",
            Lang::Fi => "fi",
            Lang::Sv => "sv",
            Lang::Vi => "vi",
            Lang::Tr => "tr",
            Lang::Ru => "ru",
            Lang::Uk => "uk",
            Lang::Ja => "ja",
            Lang::ZhHans => "zh-Hans",
            Lang::Ko => "ko",
        }
    }

    /// Shown in the language picker in the language itself.
    pub fn native_name(self) -> &'static str {
        match self {
            Lang::Id => "Bahasa Indonesia",
            Lang::Cs => "Čeština",
            Lang::Da => "Dansk",
            Lang::De => "Deutsch",
            Lang::En => "English",
            Lang::Es => "Español",
            Lang::EsLa => "Español (Latinoamérica)",
            Lang::Fr => "Français",
            Lang::It => "Italiano",
            Lang::Hu => "Magyar",
            Lang::Nl => "Nederlands",
            Lang::Nb => "Norsk bokmål",
            Lang::Pl => "Polski",
            Lang::PtBr => "Português (Brasil)",
            Lang::Ro => "Română",
            Lang::Sk => "Slovenčina",
            Lang::Fi => "Suomi",
            Lang::Sv => "Svenska",
            Lang::Vi => "Tiếng Việt",
            Lang::Tr => "Türkçe",
            Lang::Ru => "Русский",
            Lang::Uk => "Українська",
            Lang::Ja => "日本語",
            Lang::ZhHans => "简体中文",
            Lang::Ko => "한국어",
        }
    }

    /// The language for a locale name such as `tr-TR` or `es_MX.UTF-8`, or a saved [Self::code].
    pub fn from_code(code: &str) -> Option<Lang> {
        let code = code.to_ascii_lowercase();
        let mut parts = code.split(['-', '_', '.']);
        let primary = parts.next()?;
        let rest: Vec<&str> = parts.collect();
        match primary {
            // Any country but Spain.
            "es" if rest.iter().any(|part| *part == "419" || (part.len() == 2 && *part != "es")) => Some(Lang::EsLa),
            // Traditional Chinese is a different script.
            "zh" if rest.iter().any(|part| ["hant", "tw", "hk", "mo"].contains(part)) => None,
            "zh" => Some(Lang::ZhHans),
            "pt" => Some(Lang::PtBr),
            "no" | "nn" => Some(Lang::Nb),
            "in" => Some(Lang::Id),
            _ => Lang::ALL.into_iter().find(|lang| lang.code() == primary),
        }
    }

    fn strings(self) -> &'static Strings {
        match self {
            Lang::Id => &id::STRINGS,
            Lang::Cs => &cs::STRINGS,
            Lang::Da => &da::STRINGS,
            Lang::De => &DE,
            Lang::En => &EN,
            Lang::Es => &ES,
            Lang::EsLa => &es_419::STRINGS,
            Lang::Fr => &FR,
            Lang::It => &it::STRINGS,
            Lang::Hu => &hu::STRINGS,
            Lang::Nl => &nl::STRINGS,
            Lang::Nb => &nb::STRINGS,
            Lang::Pl => &pl::STRINGS,
            Lang::PtBr => &pt_br::STRINGS,
            Lang::Ro => &ro::STRINGS,
            Lang::Sk => &sk::STRINGS,
            Lang::Fi => &fi::STRINGS,
            Lang::Sv => &sv::STRINGS,
            Lang::Vi => &vi::STRINGS,
            Lang::Tr => &TR,
            Lang::Ru => &ru::STRINGS,
            Lang::Uk => &uk::STRINGS,
            Lang::Ja => &ja::STRINGS,
            Lang::ZhHans => &zh_hans::STRINGS,
            Lang::Ko => &ko::STRINGS,
        }
    }
}

static CURRENT: AtomicU8 = AtomicU8::new(Lang::En as u8);

pub fn current() -> Lang {
    Lang::ALL[CURRENT.load(Ordering::Relaxed) as usize]
}

/// Strings for the current language.
pub fn s() -> &'static Strings {
    current().strings()
}

pub fn init() {
    let lang = platform::saved()
        .and_then(|c| Lang::from_code(&c))
        .or_else(|| platform::system().and_then(|c| Lang::from_code(&c)))
        .unwrap_or(Lang::En);
    apply(lang);
}

pub fn set(lang: Lang) {
    apply(lang);
    platform::save(lang.code());
}

fn apply(lang: Lang) {
    CURRENT.store(lang as u8, Ordering::Relaxed);
}

/// Replaces each `{}` in `template` with the next argument.
pub fn fill(template: &str, args: &[&dyn std::fmt::Display]) -> String {
    let mut out = String::with_capacity(template.len() + 16);
    let mut args = args.iter();
    let mut rest = template;
    while let Some(i) = rest.find("{}") {
        out.push_str(&rest[..i]);
        match args.next() {
            Some(arg) => out.push_str(&arg.to_string()),
            None => out.push_str("{}"),
        }
        rest = &rest[i + 2..];
    }
    out.push_str(rest);
    out
}

#[cfg(windows)]
mod platform {
    use windows::core::w;
    use windows::Win32::Globalization::{GetUserDefaultUILanguage, LCIDToLocaleName, LOCALE_ALLOW_NEUTRAL_NAMES};
    use windows::Win32::System::Registry::{RegGetValueW, RegSetKeyValueW, HKEY_CURRENT_USER, REG_SZ, RRF_RT_REG_SZ};

    pub fn saved() -> Option<String> {
        let mut buffer = [0u16; 16];
        let mut size = (buffer.len() * 2) as u32;
        unsafe {
            RegGetValueW(
                HKEY_CURRENT_USER,
                w!(r"Software\LookAhead"),
                w!("Language"),
                RRF_RT_REG_SZ,
                None,
                Some(buffer.as_mut_ptr().cast()),
                Some(&mut size),
            )
            .ok()
            .ok()?;
        }
        let len = buffer.iter().position(|&c| c == 0).unwrap_or(buffer.len());
        Some(String::from_utf16_lossy(&buffer[..len]))
    }

    pub fn save(code: &str) {
        let wide: Vec<u16> = code.encode_utf16().chain(std::iter::once(0)).collect();
        unsafe {
            let _ = RegSetKeyValueW(
                HKEY_CURRENT_USER,
                w!(r"Software\LookAhead"),
                w!("Language"),
                REG_SZ.0,
                Some(wide.as_ptr().cast()),
                (wide.len() * 2) as u32,
            );
        }
    }

    /// Windows display language as a locale name, e.g. "tr-TR".
    pub fn system() -> Option<String> {
        let mut buffer = [0u16; 85];
        let len = unsafe {
            LCIDToLocaleName(GetUserDefaultUILanguage() as u32, Some(&mut buffer), LOCALE_ALLOW_NEUTRAL_NAMES)
        };
        (len > 1).then(|| String::from_utf16_lossy(&buffer[..len as usize - 1]))
    }
}

#[cfg(not(windows))]
mod platform {
    use std::sync::Mutex;

    static SAVED: Mutex<Option<String>> = Mutex::new(None);

    pub fn saved() -> Option<String> {
        SAVED.lock().unwrap().clone()
    }

    pub fn save(code: &str) {
        *SAVED.lock().unwrap() = Some(code.to_string());
    }

    pub fn system() -> Option<String> {
        std::env::var("LC_ALL").or_else(|_| std::env::var("LANG")).ok()
    }
}

/// Every user-visible text. `{}` marks are filled in order with [`fill`].
#[cfg_attr(not(windows), allow(dead_code))]
#[cfg_attr(test, derive(serde::Serialize))]
pub struct Strings {
    pub pc_name: &'static str,
    pub other_program: &'static str,
    pub language: &'static str,
    // Main window
    pub live_pose: &'static str,
    pub source_phone: &'static str,
    pub source_game: &'static str,
    pub flow: &'static str,
    pub per_second: &'static str,
    pub jitter: &'static str,
    pub link_unstable: &'static str,
    pub data_flow: &'static str,
    pub hud_telemetry: &'static str,
    pub phone: &'static str,
    pub autostart: &'static str,
    pub autostart_desc: &'static str,
    pub log_file: &'static str,
    pub clear: &'static str,
    pub cleared: &'static str,
    pub checking_updates: &'static str,
    pub server_current: &'static str,
    pub new_version: &'static str,
    pub check_failed: &'static str,
    pub check_updates: &'static str,
    pub download_mobile: &'static str,
    pub pair_phone: &'static str,
    pub why_not_working: &'static str,
    pub hide_to_tray: &'static str,
    pub status_tracking: &'static str,
    pub status_no_face: &'static str,
    pub status_waiting: &'static str,
    pub status_taken: &'static str,
    pub this_pc: &'static str,
    pub press_start_at: &'static str,
    pub taken_sub: &'static str,
    pub center: &'static str,
    pub centered: &'static str,
    pub phone_not_connected: &'static str,
    pub connected: &'static str,
    pub not_connected: &'static str,
    pub never_connected: &'static str,
    pub last_connection_now: &'static str,
    pub last_connection_minutes: &'static str,
    pub game_data: &'static str,
    pub no_game_data: &'static str,
    pub no_game_data_sub: &'static str,
    pub no_game_data_trackir: &'static str,
    pub kmh: &'static str,
    pub limit: &'static str,
    pub no_limit: &'static str,
    pub hop_no_face: &'static str,
    pub hop_waiting: &'static str,
    pub hop_game: &'static str,
    pub hop_server: &'static str,
    pub hop_running: &'static str,
    pub hop_reading: &'static str,
    pub hop_closed: &'static str,
    pub hop_taken: &'static str,
    // Version mismatch
    pub update_needed: &'static str,
    pub update_phone_short: &'static str,
    pub update_pc_short: &'static str,
    pub update_phone_sub: &'static str,
    pub update_pc_sub: &'static str,
    pub download: &'static str,
    // Pairing window
    pub pairing_title: &'static str,
    pub scan_title: &'static str,
    pub scan_body: &'static str,
    pub waiting_for_phone: &'static str,
    pub pairing_auto_close: &'static str,
    pub qr_failed: &'static str,
    // Diagnostics window
    pub recheck: &'static str,
    // Games window
    pub games: &'static str,
    pub games_title: &'static str,
    pub games_desc: &'static str,
    pub games_empty: &'static str,
    pub playing_now: &'static str,
    pub seen_today: &'static str,
    pub seen_yesterday: &'static str,
    pub seen_days: &'static str,
    pub sessions: &'static str,
    pub forget: &'static str,
    pub games_count: &'static str,
    pub show: &'static str,
    pub fix: &'static str,
    pub fix_failed: &'static str,
    pub problems_found: &'static str,
    pub no_problems: &'static str,
    // Tray
    pub tray_open: &'static str,
    pub tray_pair: &'static str,
    pub tray_quit: &'static str,
    pub phone_connected: &'static str,
    pub receiving_pose: &'static str,
    pub searching_face: &'static str,
    pub press_start: &'static str,
    pub game_on_other: &'static str,
    // Diagnostic checks
    pub d_redirect: &'static str,
    pub d_redirect_missing: &'static str,
    pub d_redirect_no_slash: &'static str,
    pub d_redirect_other: &'static str,
    pub d_redirect_no_file: &'static str,
    pub d_redirect_ok: &'static str,
    pub d_dll_ok: &'static str,
    pub d_dll_missing: &'static str,
    pub d_ets2: &'static str,
    pub d_ats: &'static str,
    pub d_cfg_missing: &'static str,
    pub d_cfg_off: &'static str,
    pub d_cfg_unreadable: &'static str,
    pub d_firewall: &'static str,
    pub d_firewall_ok: &'static str,
    pub d_packets: &'static str,
    pub d_packets_ok: &'static str,
    pub d_packets_none: &'static str,
    pub d_link: &'static str,
    pub d_link_bad: &'static str,
    pub d_link_unknown: &'static str,
    pub d_hud: &'static str,
    pub d_hud_ok: &'static str,
    pub d_hud_none: &'static str,
}

pub static TR: Strings = Strings {
    pc_name: "Masaüstü PC",
    other_program: "başka bir program",
    language: "Dil",
    live_pose: "Canlı poz",
    source_phone: "Telefondan gelen",
    source_game: "Oyuna giden",
    flow: "Akış",
    per_second: "{} p/sn",
    jitter: "dalgalanma {} ms",
    link_unstable: "Bağlantı dalgalı · 5 GHz Wi-Fi veya kablo kullanın",
    data_flow: "Veri akışı",
    hud_telemetry: "HUD telemetrisi",
    phone: "Telefon",
    autostart: "Windows ile başlat",
    autostart_desc: "Oturum açılınca tepside sessizce başlar",
    log_file: "Günlük dosyası",
    clear: "Temizle",
    cleared: "Temizlendi",
    checking_updates: "Kontrol ediliyor…",
    server_current: "Sunucu güncel.",
    new_version: "Yeni sürüm: {}",
    check_failed: "Sürüm kontrol edilemedi.",
    check_updates: "Güncellemeleri kontrol et",
    download_mobile: "Mobil uygulamayı indir",
    pair_phone: "Telefon eşleştir",
    why_not_working: "Neden çalışmıyor?",
    hide_to_tray: "Tepsiye küçült",
    status_tracking: "Telefon bağlı · Poz alınıyor",
    status_no_face: "Telefon bağlı · Yüz aranıyor",
    status_waiting: "Telefon bekleniyor",
    status_taken: "Oyun şu an {} kullanıyor",
    this_pc: "bu PC {}",
    press_start_at: "Telefonda Başlat'a basın · {}",
    taken_sub: "{} kapatılınca LookAhead çıkışı kendiliğinden geri alır",
    center: "Merkezle",
    centered: "Merkezlendi",
    phone_not_connected: "Telefon bağlı değil",
    connected: "Bağlı",
    not_connected: "Bağlı değil",
    never_connected: "Henüz bağlanmadı",
    last_connection_now: "Son bağlantı: şimdi",
    last_connection_minutes: "Son bağlantı: {} dk önce",
    game_data: "Oyun verisi geliyor",
    no_game_data: "Oyun verisi yok",
    no_game_data_sub: "Oyun kapalı veya eklenti kurulu değil",
    no_game_data_trackir: "HUD verisi yalnızca ETS2 ve ATS'den gelir",
    kmh: "km/saat",
    limit: "limit {}",
    no_limit: "limitsiz yol",
    hop_no_face: "yüz yok",
    hop_waiting: "bekleniyor",
    hop_game: "Oyun",
    hop_server: "Sunucu",
    hop_running: "çalışıyor",
    hop_reading: "TrackIR okunuyor",
    hop_closed: "kapalı",
    hop_taken: "{} kullanıyor",
    update_needed: "Güncelleme gerekli",
    update_phone_short: "Telefon uygulaması eski",
    update_pc_short: "PC programı eski",
    update_phone_sub: "Telefon uygulaması eski · Google Play'den güncelleyin",
    update_pc_sub: "PC programı eski · Son sürümü indirip kurun",
    download: "İndir",
    pairing_title: "Telefonu eşleştir",
    scan_title: "Telefonla bu kodu okut",
    scan_body: "LookAhead uygulamasında \"Bağla\"ya dokun ve kamerayı bu koda tut.",
    waiting_for_phone: "Telefon bekleniyor…",
    pairing_auto_close: "Telefon bağlanınca bu pencere kendiliğinden kapanır.",
    qr_failed: "QR oluşturulamadı",
    recheck: "Yeniden kontrol et",
    games: "Oyunlar",
    games_title: "TrackIR destekleyen oyunlar",
    games_desc: "LookAhead'den baş pozu isteyen her oyun buraya eklenir, telefon bağlı olmasa da.",
    games_empty: "Henüz oyun yok. LookAhead açıkken TrackIR destekli bir oyun başlatın.",
    playing_now: "Şu an açık",
    seen_today: "Son: bugün",
    seen_yesterday: "Son: dün",
    seen_days: "Son: {} gün önce",
    sessions: "{} kez oynandı",
    forget: "Kaldır",
    games_count: "{} oyun kayıtlı",
    show: "Göster",
    fix: "Düzelt",
    fix_failed: "Düzeltilemedi: {}",
    problems_found: "{} sorun bulundu",
    no_problems: "Sorun bulunmadı",
    tray_open: "Pencereyi aç",
    tray_pair: "Eşleştir (QR göster)",
    tray_quit: "Çık",
    phone_connected: "Telefon bağlı",
    receiving_pose: "Poz alınıyor",
    searching_face: "Yüz aranıyor",
    press_start: "Telefonda Başlat'a basın",
    game_on_other: "Oyun başka programda",
    d_redirect: "TrackIR yönlendirmesi",
    d_redirect_missing: "Kayıt defterinde yönlendirme yok.",
    d_redirect_no_slash: "Yol '\\' ile bitmiyor, oyun '{}' dosyasını arıyor.",
    d_redirect_other: "Oyun şu an {} kullanıyor: {}",
    d_redirect_no_file: "Oyunun yükleyeceği dosya yok: {}",
    d_redirect_ok: "Kayıt defteri LookAhead klasörünü gösteriyor",
    d_dll_ok: "Dosya sunucunun yanında",
    d_dll_missing: "Eksik: {}. Kurulumu yeniden çalıştırın.",
    d_ets2: "ETS2 TrackIR ayarı",
    d_ats: "ATS TrackIR ayarı",
    d_cfg_missing: "Ayar dosyası yok; oyun kurulu değilse sorun değil",
    d_cfg_off: "config.cfg içinde g_trackir açık değil. Oyun kapalıyken düzeltin.",
    d_cfg_unreadable: "Ayar dosyası okunamadı.",
    d_firewall: "Güvenlik duvarı",
    d_firewall_ok: "UDP/TCP 4242 dinleniyor. Telefon ve PC aynı Wi-Fi ağında olmalı.",
    d_packets: "Telefondan paket",
    d_packets_ok: "Son saniyede {} paket",
    d_packets_none: "Paket gelmiyor. Telefonda Başlat'a basıldığından emin olun.",
    d_link: "Bağlantı kararlılığı",
    d_link_bad: "Paketlerin yaklaşık %{} kadarı 50 ms'den fazla gecikti. Telefonu 5 GHz Wi-Fi'a alın, PC'yi kabloyla veya 5 GHz ile bağlayın.",
    d_link_unknown: "Ölçmek için henüz yeterli paket yok",
    d_hud: "HUD telemetri eklentisi",
    d_hud_ok: "Oyun verisi geliyor",
    d_hud_none: "Oyun verisi yok. Oyun açıksa eklenti kurulu değildir: kurulumu oyun kapalıyken yeniden çalıştırıp HUD eklentisini seçin.",
};

pub static EN: Strings = Strings {
    pc_name: "Desktop PC",
    other_program: "another program",
    language: "Language",
    live_pose: "Live pose",
    source_phone: "From phone",
    source_game: "To game",
    flow: "Stream",
    per_second: "{} pkt/s",
    jitter: "jitter {} ms",
    link_unstable: "Unstable connection · Use 5 GHz Wi-Fi or a cable",
    data_flow: "Data flow",
    hud_telemetry: "HUD telemetry",
    phone: "Phone",
    autostart: "Start with Windows",
    autostart_desc: "Starts quietly in the tray when you sign in",
    log_file: "Log file",
    clear: "Clear",
    cleared: "Cleared",
    checking_updates: "Checking…",
    server_current: "Server is up to date.",
    new_version: "New version: {}",
    check_failed: "Could not check for updates.",
    check_updates: "Check for updates",
    download_mobile: "Download mobile app",
    pair_phone: "Pair phone",
    why_not_working: "Why isn't it working?",
    hide_to_tray: "Hide to tray",
    status_tracking: "Phone connected · Receiving pose",
    status_no_face: "Phone connected · Looking for face",
    status_waiting: "Waiting for phone",
    status_taken: "The game is using {} right now",
    this_pc: "this PC {}",
    press_start_at: "Press Start on the phone · {}",
    taken_sub: "LookAhead takes the output back automatically when {} is closed",
    center: "Center",
    centered: "Centered",
    phone_not_connected: "Phone not connected",
    connected: "Connected",
    not_connected: "Not connected",
    never_connected: "Not connected yet",
    last_connection_now: "Last connection: just now",
    last_connection_minutes: "Last connection: {} min ago",
    game_data: "Receiving game data",
    no_game_data: "No game data",
    no_game_data_sub: "Game closed or plugin not installed",
    no_game_data_trackir: "HUD data comes only from ETS2 and ATS",
    kmh: "km/h",
    limit: "limit {}",
    no_limit: "no speed limit",
    hop_no_face: "no face",
    hop_waiting: "waiting",
    hop_game: "Game",
    hop_server: "Server",
    hop_running: "running",
    hop_reading: "reading TrackIR",
    hop_closed: "closed",
    hop_taken: "using {}",
    update_needed: "Update needed",
    update_phone_short: "Phone app is out of date",
    update_pc_short: "PC program is out of date",
    update_phone_sub: "Phone app is out of date · Update it from Google Play",
    update_pc_sub: "PC program is out of date · Download and install the latest",
    download: "Download",
    pairing_title: "Pair phone",
    scan_title: "Scan this code with your phone",
    scan_body: "In the LookAhead app, tap \"Connect\" and point the camera at this code.",
    waiting_for_phone: "Waiting for phone…",
    pairing_auto_close: "This window closes by itself once the phone connects.",
    qr_failed: "Could not create QR code",
    recheck: "Check again",
    games: "Games",
    games_title: "Games that support TrackIR",
    games_desc: "Every game that asks LookAhead for the head pose is added here, even without a phone connected.",
    games_empty: "No games yet. Start a TrackIR game while LookAhead is running.",
    playing_now: "Running now",
    seen_today: "Last: today",
    seen_yesterday: "Last: yesterday",
    seen_days: "Last: {} days ago",
    sessions: "Played {} times",
    forget: "Remove",
    games_count: "{} games saved",
    show: "Show",
    fix: "Fix",
    fix_failed: "Could not fix: {}",
    problems_found: "{} problem(s) found",
    no_problems: "No problems found",
    tray_open: "Open window",
    tray_pair: "Pair (show QR)",
    tray_quit: "Quit",
    phone_connected: "Phone connected",
    receiving_pose: "Receiving pose",
    searching_face: "Looking for face",
    press_start: "Press Start on the phone",
    game_on_other: "Game uses another program",
    d_redirect: "TrackIR redirect",
    d_redirect_missing: "No redirect in the registry.",
    d_redirect_no_slash: "Path does not end with '\\', the game looks for '{}'.",
    d_redirect_other: "The game is using {} right now: {}",
    d_redirect_no_file: "The file the game would load does not exist: {}",
    d_redirect_ok: "The registry points to the LookAhead folder",
    d_dll_ok: "File is next to the server",
    d_dll_missing: "Missing: {}. Run the installer again.",
    d_ets2: "ETS2 TrackIR setting",
    d_ats: "ATS TrackIR setting",
    d_cfg_missing: "No config file; fine if the game is not installed",
    d_cfg_off: "g_trackir is not enabled in config.cfg. Fix it while the game is closed.",
    d_cfg_unreadable: "Could not read the config file.",
    d_firewall: "Firewall",
    d_firewall_ok: "Listening on UDP/TCP 4242. Phone and PC must be on the same Wi-Fi.",
    d_packets: "Packets from phone",
    d_packets_ok: "{} packets in the last second",
    d_packets_none: "No packets. Make sure Start was pressed on the phone.",
    d_link: "Connection stability",
    d_link_bad: "About {}% of packets came more than 50 ms late. Put the phone on 5 GHz Wi-Fi and connect the PC by cable or 5 GHz.",
    d_link_unknown: "Not enough packets to measure yet",
    d_hud: "HUD telemetry plugin",
    d_hud_ok: "Receiving game data",
    d_hud_none: "No game data. If the game is running, the plugin is not installed: close the game, run the installer again and select the HUD plugin.",
};

pub static FR: Strings = Strings {
    pc_name: "PC de bureau",
    other_program: "un autre programme",
    language: "Langue",
    live_pose: "Pose en direct",
    source_phone: "Du téléphone",
    source_game: "Vers le jeu",
    flow: "Flux",
    per_second: "{} paq/s",
    jitter: "gigue {} ms",
    link_unstable: "Connexion instable · Utilisez le Wi-Fi 5 GHz ou un câble",
    data_flow: "Flux de données",
    hud_telemetry: "Télémétrie HUD",
    phone: "Téléphone",
    autostart: "Lancer avec Windows",
    autostart_desc: "Démarre discrètement dans la zone de notification à l'ouverture de session",
    log_file: "Fichier journal",
    clear: "Vider",
    cleared: "Vidé",
    checking_updates: "Vérification…",
    server_current: "Le serveur est à jour.",
    new_version: "Nouvelle version : {}",
    check_failed: "Échec de la vérification.",
    check_updates: "Rechercher des mises à jour",
    download_mobile: "Télécharger l’application mobile",
    pair_phone: "Associer le téléphone",
    why_not_working: "Pourquoi ça ne marche pas ?",
    hide_to_tray: "Masquer",
    status_tracking: "Téléphone connecté · Pose reçue",
    status_no_face: "Téléphone connecté · Recherche du visage",
    status_waiting: "En attente du téléphone",
    status_taken: "Le jeu utilise actuellement {}",
    this_pc: "ce PC {}",
    press_start_at: "Appuyez sur Démarrer sur le téléphone · {}",
    taken_sub: "LookAhead reprend la sortie automatiquement à la fermeture de {}",
    center: "Centrer",
    centered: "Centré",
    phone_not_connected: "Téléphone non connecté",
    connected: "Connecté",
    not_connected: "Non connecté",
    never_connected: "Pas encore connecté",
    last_connection_now: "Dernière connexion : à l'instant",
    last_connection_minutes: "Dernière connexion : il y a {} min",
    game_data: "Données du jeu reçues",
    no_game_data: "Aucune donnée du jeu",
    no_game_data_sub: "Jeu fermé ou plugin non installé",
    no_game_data_trackir: "Les données HUD viennent seulement d'ETS2 et ATS",
    kmh: "km/h",
    limit: "limite {}",
    no_limit: "pas de limite",
    hop_no_face: "pas de visage",
    hop_waiting: "en attente",
    hop_game: "Jeu",
    hop_server: "Serveur",
    hop_running: "actif",
    hop_reading: "lit TrackIR",
    hop_closed: "fermé",
    hop_taken: "utilise {}",
    update_needed: "Mise à jour requise",
    update_phone_short: "Application mobile obsolète",
    update_pc_short: "Programme PC obsolète",
    update_phone_sub: "Application mobile obsolète · Mettez-la à jour sur Google Play",
    update_pc_sub: "Programme PC obsolète · Installez la dernière version",
    download: "Télécharger",
    pairing_title: "Associer le téléphone",
    scan_title: "Scannez ce code avec votre téléphone",
    scan_body: "Dans l'application LookAhead, touchez « Connecter » et visez ce code avec l'appareil photo.",
    waiting_for_phone: "En attente du téléphone…",
    pairing_auto_close: "Cette fenêtre se ferme d'elle-même une fois le téléphone connecté.",
    qr_failed: "Impossible de créer le code QR",
    recheck: "Vérifier à nouveau",
    games: "Jeux",
    games_title: "Jeux compatibles TrackIR",
    games_desc: "Chaque jeu qui demande la position de la tête à LookAhead est ajouté ici, même sans téléphone connecté.",
    games_empty: "Aucun jeu pour l'instant. Lancez un jeu TrackIR pendant que LookAhead tourne.",
    playing_now: "En cours",
    seen_today: "Dernier : aujourd'hui",
    seen_yesterday: "Dernier : hier",
    seen_days: "Dernier : il y a {} jours",
    sessions: "Joué {} fois",
    forget: "Retirer",
    games_count: "{} jeux enregistrés",
    show: "Afficher",
    fix: "Corriger",
    fix_failed: "Correction impossible : {}",
    problems_found: "{} problème(s) trouvé(s)",
    no_problems: "Aucun problème trouvé",
    tray_open: "Ouvrir la fenêtre",
    tray_pair: "Associer (afficher le QR)",
    tray_quit: "Quitter",
    phone_connected: "Téléphone connecté",
    receiving_pose: "Pose reçue",
    searching_face: "Recherche du visage",
    press_start: "Appuyez sur Démarrer sur le téléphone",
    game_on_other: "Le jeu utilise un autre programme",
    d_redirect: "Redirection TrackIR",
    d_redirect_missing: "Aucune redirection dans le registre.",
    d_redirect_no_slash: "Le chemin ne se termine pas par '\\', le jeu cherche '{}'.",
    d_redirect_other: "Le jeu utilise actuellement {} : {}",
    d_redirect_no_file: "Le fichier que le jeu chargerait n'existe pas : {}",
    d_redirect_ok: "Le registre pointe vers le dossier LookAhead",
    d_dll_ok: "Le fichier est à côté du serveur",
    d_dll_missing: "Manquant : {}. Relancez l'installation.",
    d_ets2: "Réglage TrackIR d'ETS2",
    d_ats: "Réglage TrackIR d'ATS",
    d_cfg_missing: "Pas de fichier de configuration ; normal si le jeu n'est pas installé",
    d_cfg_off: "g_trackir n'est pas activé dans config.cfg. Corrigez-le jeu fermé.",
    d_cfg_unreadable: "Impossible de lire le fichier de configuration.",
    d_firewall: "Pare-feu",
    d_firewall_ok: "Écoute sur UDP/TCP 4242. Le téléphone et le PC doivent être sur le même Wi-Fi.",
    d_packets: "Paquets du téléphone",
    d_packets_ok: "{} paquets dans la dernière seconde",
    d_packets_none: "Aucun paquet. Vérifiez que Démarrer a été touché sur le téléphone.",
    d_link: "Stabilité de la connexion",
    d_link_bad: "Environ {} % des paquets ont eu plus de 50 ms de retard. Mettez le téléphone en Wi-Fi 5 GHz et reliez le PC par câble ou en 5 GHz.",
    d_link_unknown: "Pas encore assez de paquets pour mesurer",
    d_hud: "Plugin de télémétrie HUD",
    d_hud_ok: "Données du jeu reçues",
    d_hud_none: "Aucune donnée du jeu. Si le jeu est lancé, le plugin n'est pas installé : fermez le jeu, relancez l'installation et cochez le plugin HUD.",
};

pub static DE: Strings = Strings {
    pc_name: "Desktop-PC",
    other_program: "ein anderes Programm",
    language: "Sprache",
    live_pose: "Live-Pose",
    source_phone: "Vom Handy",
    source_game: "An das Spiel",
    flow: "Datenstrom",
    per_second: "{} Pak./s",
    jitter: "Schwankung {} ms",
    link_unstable: "Instabile Verbindung · 5-GHz-WLAN oder Kabel nutzen",
    data_flow: "Datenfluss",
    hud_telemetry: "HUD-Telemetrie",
    phone: "Handy",
    autostart: "Mit Windows starten",
    autostart_desc: "Startet bei der Anmeldung unauffällig im Infobereich",
    log_file: "Protokolldatei",
    clear: "Leeren",
    cleared: "Geleert",
    checking_updates: "Suche läuft…",
    server_current: "Der Server ist aktuell.",
    new_version: "Neue Version: {}",
    check_failed: "Prüfung fehlgeschlagen.",
    check_updates: "Nach Updates suchen",
    download_mobile: "Mobile App herunterladen",
    pair_phone: "Handy koppeln",
    why_not_working: "Warum funktioniert es nicht?",
    hide_to_tray: "In den Infobereich",
    status_tracking: "Handy verbunden · Pose wird empfangen",
    status_no_face: "Handy verbunden · Gesicht wird gesucht",
    status_waiting: "Warte auf Handy",
    status_taken: "Das Spiel nutzt gerade {}",
    this_pc: "dieser PC {}",
    press_start_at: "Auf dem Handy Start drücken · {}",
    taken_sub: "LookAhead übernimmt die Ausgabe automatisch, sobald {} geschlossen wird",
    center: "Zentrieren",
    centered: "Zentriert",
    phone_not_connected: "Handy nicht verbunden",
    connected: "Verbunden",
    not_connected: "Nicht verbunden",
    never_connected: "Noch nicht verbunden",
    last_connection_now: "Letzte Verbindung: gerade eben",
    last_connection_minutes: "Letzte Verbindung: vor {} Min.",
    game_data: "Spieldaten kommen an",
    no_game_data: "Keine Spieldaten",
    no_game_data_sub: "Spiel geschlossen oder Plugin nicht installiert",
    no_game_data_trackir: "HUD-Daten kommen nur von ETS2 und ATS",
    kmh: "km/h",
    limit: "Limit {}",
    no_limit: "kein Tempolimit",
    hop_no_face: "kein Gesicht",
    hop_waiting: "wartet",
    hop_game: "Spiel",
    hop_server: "Server",
    hop_running: "läuft",
    hop_reading: "liest TrackIR",
    hop_closed: "geschlossen",
    hop_taken: "nutzt {}",
    update_needed: "Update erforderlich",
    update_phone_short: "Handy-App ist veraltet",
    update_pc_short: "PC-Programm ist veraltet",
    update_phone_sub: "Handy-App ist veraltet · Über Google Play aktualisieren",
    update_pc_sub: "PC-Programm ist veraltet · Neueste Version installieren",
    download: "Herunterladen",
    pairing_title: "Handy koppeln",
    scan_title: "Diesen Code mit dem Handy scannen",
    scan_body: "Tippe in der LookAhead-App auf „Verbinden“ und richte die Kamera auf diesen Code.",
    waiting_for_phone: "Warte auf Handy…",
    pairing_auto_close: "Dieses Fenster schließt sich, sobald das Handy verbunden ist.",
    qr_failed: "QR-Code konnte nicht erstellt werden",
    recheck: "Erneut prüfen",
    games: "Spiele",
    games_title: "Spiele mit TrackIR-Unterstützung",
    games_desc: "Jedes Spiel, das LookAhead nach der Kopfposition fragt, wird hier eingetragen – auch ohne verbundenes Telefon.",
    games_empty: "Noch keine Spiele. Starte ein TrackIR-Spiel, während LookAhead läuft.",
    playing_now: "Läuft gerade",
    seen_today: "Zuletzt: heute",
    seen_yesterday: "Zuletzt: gestern",
    seen_days: "Zuletzt: vor {} Tagen",
    sessions: "{}-mal gespielt",
    forget: "Entfernen",
    games_count: "{} Spiele gespeichert",
    show: "Anzeigen",
    fix: "Beheben",
    fix_failed: "Konnte nicht behoben werden: {}",
    problems_found: "{} Problem(e) gefunden",
    no_problems: "Keine Probleme gefunden",
    tray_open: "Fenster öffnen",
    tray_pair: "Koppeln (QR anzeigen)",
    tray_quit: "Beenden",
    phone_connected: "Handy verbunden",
    receiving_pose: "Pose wird empfangen",
    searching_face: "Gesicht wird gesucht",
    press_start: "Auf dem Handy Start drücken",
    game_on_other: "Spiel nutzt ein anderes Programm",
    d_redirect: "TrackIR-Umleitung",
    d_redirect_missing: "Keine Umleitung in der Registrierung.",
    d_redirect_no_slash: "Der Pfad endet nicht mit '\\', das Spiel sucht '{}'.",
    d_redirect_other: "Das Spiel nutzt gerade {}: {}",
    d_redirect_no_file: "Die Datei, die das Spiel laden würde, fehlt: {}",
    d_redirect_ok: "Die Registrierung zeigt auf den LookAhead-Ordner",
    d_dll_ok: "Datei liegt neben dem Server",
    d_dll_missing: "Fehlt: {}. Installation erneut ausführen.",
    d_ets2: "ETS2-TrackIR-Einstellung",
    d_ats: "ATS-TrackIR-Einstellung",
    d_cfg_missing: "Keine Konfigurationsdatei; kein Problem, wenn das Spiel nicht installiert ist",
    d_cfg_off: "g_trackir ist in config.cfg nicht aktiviert. Bei geschlossenem Spiel beheben.",
    d_cfg_unreadable: "Konfigurationsdatei konnte nicht gelesen werden.",
    d_firewall: "Firewall",
    d_firewall_ok: "Lauscht auf UDP/TCP 4242. Handy und PC müssen im selben WLAN sein.",
    d_packets: "Pakete vom Handy",
    d_packets_ok: "{} Pakete in der letzten Sekunde",
    d_packets_none: "Keine Pakete. Prüfe, ob auf dem Handy Start gedrückt wurde.",
    d_link: "Verbindungsstabilität",
    d_link_bad: "Etwa {} % der Pakete kamen über 50 ms zu spät. Verbinde das Handy mit 5-GHz-WLAN und den PC per Kabel oder 5 GHz.",
    d_link_unknown: "Noch nicht genug Pakete zum Messen",
    d_hud: "HUD-Telemetrie-Plugin",
    d_hud_ok: "Spieldaten kommen an",
    d_hud_none: "Keine Spieldaten. Läuft das Spiel, ist das Plugin nicht installiert: Spiel schließen, Installation erneut ausführen und das HUD-Plugin auswählen.",
};

pub static ES: Strings = Strings {
    pc_name: "PC de escritorio",
    other_program: "otro programa",
    language: "Idioma",
    live_pose: "Pose en directo",
    source_phone: "Del teléfono",
    source_game: "Al juego",
    flow: "Flujo",
    per_second: "{} paq/s",
    jitter: "fluctuación {} ms",
    link_unstable: "Conexión inestable · Usa Wi-Fi de 5 GHz o cable",
    data_flow: "Flujo de datos",
    hud_telemetry: "Telemetría HUD",
    phone: "Teléfono",
    autostart: "Iniciar con Windows",
    autostart_desc: "Se inicia en silencio en la bandeja al iniciar sesión",
    log_file: "Archivo de registro",
    clear: "Vaciar",
    cleared: "Vaciado",
    checking_updates: "Buscando…",
    server_current: "El servidor está actualizado.",
    new_version: "Nueva versión: {}",
    check_failed: "No se pudo comprobar la versión.",
    check_updates: "Buscar actualizaciones",
    download_mobile: "Descargar la aplicación móvil",
    pair_phone: "Vincular teléfono",
    why_not_working: "¿Por qué no funciona?",
    hide_to_tray: "Ocultar en la bandeja",
    status_tracking: "Teléfono conectado · Recibiendo pose",
    status_no_face: "Teléfono conectado · Buscando la cara",
    status_waiting: "Esperando el teléfono",
    status_taken: "El juego está usando {} ahora",
    this_pc: "este PC {}",
    press_start_at: "Pulsa Iniciar en el teléfono · {}",
    taken_sub: "LookAhead recupera la salida automáticamente al cerrar {}",
    center: "Centrar",
    centered: "Centrado",
    phone_not_connected: "Teléfono no conectado",
    connected: "Conectado",
    not_connected: "No conectado",
    never_connected: "Aún no conectado",
    last_connection_now: "Última conexión: ahora mismo",
    last_connection_minutes: "Última conexión: hace {} min",
    game_data: "Llegan datos del juego",
    no_game_data: "Sin datos del juego",
    no_game_data_sub: "Juego cerrado o plugin no instalado",
    no_game_data_trackir: "Los datos del HUD solo vienen de ETS2 y ATS",
    kmh: "km/h",
    limit: "límite {}",
    no_limit: "sin límite",
    hop_no_face: "sin cara",
    hop_waiting: "esperando",
    hop_game: "Juego",
    hop_server: "Servidor",
    hop_running: "en marcha",
    hop_reading: "leyendo TrackIR",
    hop_closed: "cerrado",
    hop_taken: "usa {}",
    update_needed: "Actualización necesaria",
    update_phone_short: "La app del teléfono está anticuada",
    update_pc_short: "El programa del PC está anticuado",
    update_phone_sub: "App del teléfono anticuada · Actualízala en Google Play",
    update_pc_sub: "Programa del PC anticuado · Instala la última versión",
    download: "Descargar",
    pairing_title: "Vincular teléfono",
    scan_title: "Escanea este código con el teléfono",
    scan_body: "En la app LookAhead, toca «Conectar» y apunta la cámara a este código.",
    waiting_for_phone: "Esperando el teléfono…",
    pairing_auto_close: "Esta ventana se cierra sola cuando el teléfono se conecta.",
    qr_failed: "No se pudo crear el código QR",
    recheck: "Comprobar de nuevo",
    games: "Juegos",
    games_title: "Juegos compatibles con TrackIR",
    games_desc: "Cada juego que pide a LookAhead la posición de la cabeza se añade aquí, aunque no haya un teléfono conectado.",
    games_empty: "Aún no hay juegos. Inicia un juego con TrackIR mientras LookAhead está abierto.",
    playing_now: "Abierto ahora",
    seen_today: "Último: hoy",
    seen_yesterday: "Último: ayer",
    seen_days: "Último: hace {} días",
    sessions: "Jugado {} veces",
    forget: "Quitar",
    games_count: "{} juegos guardados",
    show: "Mostrar",
    fix: "Corregir",
    fix_failed: "No se pudo corregir: {}",
    problems_found: "{} problema(s) encontrado(s)",
    no_problems: "No se encontraron problemas",
    tray_open: "Abrir ventana",
    tray_pair: "Vincular (mostrar QR)",
    tray_quit: "Salir",
    phone_connected: "Teléfono conectado",
    receiving_pose: "Recibiendo pose",
    searching_face: "Buscando la cara",
    press_start: "Pulsa Iniciar en el teléfono",
    game_on_other: "El juego usa otro programa",
    d_redirect: "Redirección de TrackIR",
    d_redirect_missing: "No hay redirección en el registro.",
    d_redirect_no_slash: "La ruta no termina en '\\', el juego busca '{}'.",
    d_redirect_other: "El juego está usando {} ahora: {}",
    d_redirect_no_file: "No existe el archivo que cargaría el juego: {}",
    d_redirect_ok: "El registro apunta a la carpeta de LookAhead",
    d_dll_ok: "El archivo está junto al servidor",
    d_dll_missing: "Falta: {}. Vuelve a ejecutar el instalador.",
    d_ets2: "Ajuste TrackIR de ETS2",
    d_ats: "Ajuste TrackIR de ATS",
    d_cfg_missing: "No hay archivo de configuración; normal si el juego no está instalado",
    d_cfg_off: "g_trackir no está activado en config.cfg. Corrígelo con el juego cerrado.",
    d_cfg_unreadable: "No se pudo leer el archivo de configuración.",
    d_firewall: "Cortafuegos",
    d_firewall_ok: "Escuchando en UDP/TCP 4242. El teléfono y el PC deben estar en la misma Wi-Fi.",
    d_packets: "Paquetes del teléfono",
    d_packets_ok: "{} paquetes en el último segundo",
    d_packets_none: "No llegan paquetes. Comprueba que se pulsó Iniciar en el teléfono.",
    d_link: "Estabilidad de la conexión",
    d_link_bad: "Cerca del {} % de los paquetes llegó con más de 50 ms de retraso. Conecta el teléfono a Wi-Fi de 5 GHz y el PC por cable o 5 GHz.",
    d_link_unknown: "Aún no hay suficientes paquetes para medir",
    d_hud: "Plugin de telemetría HUD",
    d_hud_ok: "Llegan datos del juego",
    d_hud_none: "Sin datos del juego. Si el juego está abierto, el plugin no está instalado: cierra el juego, vuelve a ejecutar el instalador y marca el plugin HUD.",
};

/// Every text of `lang` by its field name.
#[cfg(test)]
pub(crate) fn all_strings(lang: Lang) -> std::collections::BTreeMap<String, String> {
    serde_json::from_value(serde_json::to_value(lang.strings()).unwrap()).unwrap()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn fills_placeholders_in_order() {
        assert_eq!(fill("{} / {}", &[&1, &"a"]), "1 / a");
        assert_eq!(fill("no args {}", &[]), "no args {}");
    }

    #[test]
    fn parses_locale_codes() {
        assert_eq!(Lang::from_code("tr-TR"), Some(Lang::Tr));
        assert_eq!(Lang::from_code("de_DE.UTF-8"), Some(Lang::De));
        assert_eq!(Lang::from_code("es-ES"), Some(Lang::Es));
        assert_eq!(Lang::from_code("es"), Some(Lang::Es));
        assert_eq!(Lang::from_code("es_MX.UTF-8"), Some(Lang::EsLa));
        assert_eq!(Lang::from_code("pt-PT"), Some(Lang::PtBr));
        assert_eq!(Lang::from_code("nn-NO"), Some(Lang::Nb));
        assert_eq!(Lang::from_code("zh-CN"), Some(Lang::ZhHans));
        assert_eq!(Lang::from_code("zh-Hant-TW"), None);
        assert_eq!(Lang::from_code("ar-SA"), None);
    }

    #[test]
    fn every_language_is_found_by_its_number_and_saved_code() {
        for (number, lang) in Lang::ALL.into_iter().enumerate() {
            assert_eq!(lang as usize, number);
            assert_eq!(Lang::from_code(lang.code()), Some(lang));
        }
    }

    #[test]
    fn every_language_keeps_the_same_placeholders() {
        let count = |s: &str| s.matches("{}").count();
        let english = all_strings(Lang::En);
        for lang in Lang::ALL {
            for (key, text) in all_strings(lang) {
                assert!(!text.trim().is_empty(), "{lang:?} {key} is empty");
                assert_eq!(count(&text), count(&english[&key]), "{lang:?} {key}: {text}");
            }
        }
    }
}
