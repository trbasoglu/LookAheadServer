//! Server window (egui). Styled like the phone app: dark surfaces, amber accent.

use crate::diagnostics::{apply_fix, DiagnosticCheckResult, DiagnosticEngine};
use crate::pipeline::LivePoseSnapshot;
use crate::state::{ServerHandle, Status, Update};
use crate::trackir_game::TrackIrGame;
use crate::tray::{status_rgb, UiRequest};
use crate::i18n::{self, fill, s, Lang};
use crate::{autostart, fonts, icon, logfile, qr, Cleanup};
use eframe::egui::{
    self, pos2, vec2, Align, Align2, Color32, CornerRadius, FontFamily, FontId, Frame, Layout, Margin, Painter,
    Rect, RichText, Sense, Stroke, TextStyle, Ui, ViewportBuilder, ViewportCommand, ViewportId,
};
use lookahead_protocol::telemetry::{TelemetrySharedData, GAME_ATS, GAME_ETS2};
use std::sync::{mpsc, Arc};
use std::time::{Duration, Instant};

const BG: Color32 = Color32::from_rgb(0x0C, 0x0F, 0x12);
const CARD: Color32 = Color32::from_rgb(0x16, 0x1B, 0x22);
const ELEV: Color32 = Color32::from_rgb(0x1C, 0x22, 0x2B);
const BORDER: Color32 = Color32::from_rgb(0x26, 0x2F, 0x3D);
const DIVIDER: Color32 = Color32::from_rgb(0x1E, 0x26, 0x32);
// The phone app's accent and warning colours (Accent.kt, Color.kt there).
const AMBER: Color32 = Color32::from_rgb(0xFF, 0xB0, 0x20);
const WARNING: Color32 = Color32::from_rgb(0xF9, 0x73, 0x16);
const GREEN: Color32 = Color32::from_rgb(0x10, 0xB9, 0x81);
const TEXT: Color32 = Color32::from_rgb(0xF0, 0xF6, 0xFC);
const TEXT2: Color32 = Color32::from_rgb(0x8B, 0x94, 0x9E);
const TEXT3: Color32 = Color32::from_rgb(0x57, 0x60, 0x6A);
const RADAR: Color32 = Color32::from_rgb(0x26, 0x32, 0x42);
const CROSS: Color32 = Color32::from_rgb(0x1F, 0x29, 0x37);

pub(crate) const WINDOW_TITLE: &str = concat!("LookAhead Server v", env!("CARGO_PKG_VERSION"));

/// Whether a window is the main window of any copy of the server: the one running may be another
/// version (an older install, a dev build), and builds before the version was shown used "LookAhead".
#[cfg_attr(not(windows), allow(dead_code))]
pub(crate) fn is_main_window_title(title: &str) -> bool {
    title == "LookAhead" || title.strip_prefix("LookAhead Server v").is_some_and(|version| !version.is_empty())
}
const RELEASES_URL: &str = "https://github.com/lookahead-app/server-app/releases";
const MOBILE_URL: &str = "https://lookahead.noqda.net";
const ACTION_ROW_HEIGHT: f32 = 44.0;

pub fn run(handle: Arc<ServerHandle>, cleanup: Arc<Cleanup>, start_hidden: bool) -> anyhow::Result<()> {
    let options = eframe::NativeOptions {
        viewport: ViewportBuilder::default()
            .with_title(WINDOW_TITLE)
            .with_inner_size([940.0, 740.0])
            .with_min_inner_size([900.0, 720.0])
            .with_visible(!start_hidden)
            .with_icon(app_icon()),
        ..Default::default()
    };
    eframe::run_native(
        WINDOW_TITLE,
        options,
        Box::new(move |cc| Ok(Box::new(App::new(cc, handle, cleanup)))),
    )
    .map_err(|e| anyhow::anyhow!("pencere açılamadı: {e}"))
}

fn app_icon() -> egui::IconData {
    egui::IconData { rgba: icon::rgba(64, None), width: 64, height: 64 }
}

#[derive(Clone, Copy, PartialEq)]
enum PoseSource {
    Game,
    Phone,
}

enum ReleaseCheck {
    Idle,
    Pending(mpsc::Receiver<anyhow::Result<Option<semver::Version>>>),
    Current,
    Available(semver::Version),
    Failed,
}

fn check_release() -> anyhow::Result<Option<semver::Version>> {
    #[derive(serde::Deserialize)]
    struct Release {
        assets: Vec<Asset>,
    }
    #[derive(serde::Deserialize)]
    struct Asset {
        name: String,
    }

    #[cfg(windows)]
    let mut curl = {
        use std::os::windows::process::CommandExt;
        let system_curl = std::env::var_os("SystemRoot")
            .map(|root| std::path::PathBuf::from(root).join("System32/curl.exe"));
        let curl_path = system_curl.into_iter()
            .chain(std::env::split_paths(&std::env::var_os("PATH").unwrap_or_default())
                .filter(|dir| dir.is_absolute()).map(|dir| dir.join("curl.exe")))
            .find(|path| path.is_file())
            .ok_or_else(|| anyhow::anyhow!("curl.exe missing from System32 and PATH"))?;
        let mut cmd = std::process::Command::new(curl_path);
        cmd.creation_flags(0x08000000); // CREATE_NO_WINDOW
        cmd
    };
    #[cfg(not(windows))]
    let mut curl = std::process::Command::new("curl");

    let output = curl.args([
        "-q", "--fail", "--silent", "--show-error", "--max-time", "12",
        "--user-agent", WINDOW_TITLE,
        "https://api.github.com/repos/lookahead-app/server-app/releases/latest",
    ]).output()?;
    anyhow::ensure!(output.status.success(), "{}", String::from_utf8_lossy(&output.stderr));
    let release: Release = serde_json::from_slice(&output.stdout)?;
    // The installer uses the Cargo package version; release tags can use a different number.
    let installer_version = release.assets.iter().find_map(|asset| {
        asset.name.strip_prefix("LookAhead-Setup-")?.strip_suffix(".exe")
    }).ok_or_else(|| anyhow::anyhow!("release has no LookAhead-Setup-<version>.exe installer"))?;
    let latest = semver::Version::parse(installer_version)?;
    let installed = semver::Version::parse(env!("CARGO_PKG_VERSION"))?;
    Ok(latest.cmp_precedence(&installed).is_gt().then_some(latest))
}

struct App {
    handle: Arc<ServerHandle>,
    requests: mpsc::Receiver<UiRequest>,
    source: PoseSource,
    /// Open while Some; holds the connect counter at opening so a new connection closes it.
    pairing: Option<u64>,
    /// The QR modules and the payload they encode, rebuilt when the address changes.
    qr: Option<(String, (usize, Vec<bool>))>,
    release_check: ReleaseCheck,
    mobile_open: bool,
    mobile_qr: Option<(usize, Vec<bool>)>,
    diagnostics: Option<Vec<DiagnosticCheckResult>>,
    /// The window of games that support TrackIR is open.
    games: bool,
    fix_error: Option<String>,
    autostart: (bool, Instant),
    centered_at: Option<Instant>,
    log_cleared_at: Option<Instant>,
}

impl App {
    fn new(cc: &eframe::CreationContext<'_>, handle: Arc<ServerHandle>, cleanup: Arc<Cleanup>) -> Self {
        setup_style(&cc.egui_ctx);
        let (tx, rx) = mpsc::channel();

        #[cfg(windows)]
        {
            use raw_window_handle::{HasWindowHandle, RawWindowHandle};
            let hwnd = cc.window_handle().ok().and_then(|h| match h.as_raw() {
                RawWindowHandle::Win32(w) => Some(w.hwnd.get()),
                _ => None,
            });
            match hwnd {
                Some(hwnd) => crate::tray::spawn(crate::tray::TrayContext {
                    handle: Arc::clone(&handle),
                    egui_ctx: cc.egui_ctx.clone(),
                    hwnd,
                    requests: tx,
                    cleanup,
                }),
                None => tracing::error!("Pencere tanıtıcısı alınamadı; tepsi simgesi yok"),
            }
        }
        #[cfg(not(windows))]
        drop((tx, cleanup));

        Self {
            handle,
            requests: rx,
            source: PoseSource::Game,
            pairing: None,
            qr: None,
            release_check: ReleaseCheck::Idle,
            mobile_open: false,
            mobile_qr: qr::qr_modules(MOBILE_URL).ok(),
            diagnostics: None,
            games: false,
            fix_error: None,
            autostart: (autostart::is_enabled(), Instant::now()),
            centered_at: None,
            log_cleared_at: None,
        }
    }

    fn open_pairing(&mut self) {
        self.refresh_qr();
        self.pairing = Some(self.handle.connect_events());
    }

    /// Rebuilds the code if the address in it is no longer the PC's.
    fn refresh_qr(&mut self) {
        let url = self.handle.pairing_url();
        if self.qr.as_ref().map_or(true, |(encoded, _)| *encoded != url) {
            self.qr = qr::qr_modules(&url).ok().map(|modules| (url, modules));
        }
    }

    fn run_diagnostics(&mut self) {
        let pps = self.handle.pipeline.get_packets_last_2s();
        let live = self.handle.telemetry_now().is_some();
        self.diagnostics = Some(DiagnosticEngine::run_all(pps, self.handle.pipeline.link(), live));
    }

}

impl eframe::App for App {
    fn update(&mut self, ctx: &egui::Context, _frame: &mut eframe::Frame) {
        while let Ok(request) = self.requests.try_recv() {
            match request {
                UiRequest::ShowPairing => self.open_pairing(),
                UiRequest::ShowDiagnostics => self.run_diagnostics(),
                UiRequest::ShowGames => self.games = true,
            }
        }

        // On Windows the ✕ hides to the tray; quitting is in the tray menu.
        if cfg!(windows) && ctx.input(|i| i.viewport().close_requested()) {
            ctx.send_viewport_cmd(ViewportCommand::CancelClose);
            ctx.send_viewport_cmd(ViewportCommand::Visible(false));
        }

        if self.autostart.1.elapsed() > Duration::from_secs(1) {
            self.autostart = (autostart::is_enabled(), Instant::now());
        }

        let snap = self.handle.pipeline.live_snapshot();
        let status = self.handle.status();
        let trackir_game = self.handle.trackir_game_now();

        egui::SidePanel::left("pose")
            .exact_width(340.0)
            .resizable(false)
            .frame(Frame::new().fill(BG).inner_margin(Margin::same(20)))
            .show(ctx, |ui| self.pose_panel(ui, &snap, &status));

        egui::CentralPanel::default()
            .frame(Frame::new().fill(BG).inner_margin(Margin::symmetric(22, 20)))
            .show(ctx, |ui| self.main_panel(ui, &snap, &status, trackir_game.as_ref()));

        egui::Window::new(s().download_mobile)
            .id(egui::Id::new("mobile_download"))
            .open(&mut self.mobile_open)
            .collapsible(false)
            .resizable(false)
            .show(ctx, |ui| {
                ui.vertical_centered(|ui| {
                    let (rect, _) = ui.allocate_exact_size(vec2(240.0, 240.0), Sense::hover());
                    draw_qr(ui.painter(), rect, self.mobile_qr.as_ref());
                    ui.add_space(8.0);
                    ui.hyperlink(MOBILE_URL);
                });
            });
        self.pairing_window(ctx);
        self.diagnostics_window(ctx);
        self.games_window(ctx, trackir_game.as_ref());

        // At 30 a second the live pose looked like it lagged behind the phone.
        let live = matches!(status, Status::Tracking | Status::NoFace);
        ctx.request_repaint_after(Duration::from_millis(if live { 16 } else { 33 }));
    }
}

// ───────────────────────────── Live pose ─────────────────────────────

impl App {
    fn release_controls(&mut self, ui: &mut Ui) {
        if let ReleaseCheck::Pending(rx) = &self.release_check {
            match rx.try_recv() {
                Ok(Ok(Some(version))) => self.release_check = ReleaseCheck::Available(version),
                Ok(Ok(None)) => self.release_check = ReleaseCheck::Current,
                Ok(Err(error)) => {
                    tracing::warn!("Release check failed: {error}");
                    self.release_check = ReleaseCheck::Failed;
                }
                Err(mpsc::TryRecvError::Disconnected) => self.release_check = ReleaseCheck::Failed,
                Err(mpsc::TryRecvError::Empty) => {}
            }
        }
        let pending = matches!(self.release_check, ReleaseCheck::Pending(_));
        let label = if pending { s().checking_updates } else { s().check_updates };
        if button(ui, label, false, !pending).clicked() {
            let (tx, rx) = mpsc::channel();
            self.release_check = ReleaseCheck::Pending(rx);
            std::thread::spawn(move || { let _ = tx.send(check_release()); });
        }
        match &self.release_check {
            ReleaseCheck::Available(version) => {
                ui.label(fill(s().new_version, &[version]));
                ui.hyperlink_to(s().download, RELEASES_URL);
            }
            ReleaseCheck::Current => { ui.label(s().server_current); }
            ReleaseCheck::Failed => { ui.colored_label(WARNING, s().check_failed); }
            _ => {}
        }
    }

    fn pose_panel(&mut self, ui: &mut Ui, snap: &LivePoseSnapshot, status: &Status) {
        ui.horizontal(|ui| {
            section_label(ui, s().live_pose);
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                segmented(ui, &mut self.source, &[(PoseSource::Phone, s().source_phone), (PoseSource::Game, s().source_game)]);
            });
        });
        ui.add_space(14.0);

        let out = snap.output;
        let (yaw, pitch, roll, yaw_range, pitch_range) = match self.source {
            PoseSource::Game => (out.yaw, out.pitch, out.roll, 90.0, 45.0),
            PoseSource::Phone => (snap.input_yaw, snap.input_pitch, snap.input_roll, 45.0, 22.5),
        };
        let live = matches!(status, Status::Tracking | Status::NoFace);

        ui.vertical_centered(|ui| {
            let (response, painter) = ui.allocate_painter(vec2(260.0, 260.0), Sense::hover());
            draw_radar(&painter, response.rect, yaw / yaw_range, pitch / pitch_range, live);
        });
        ui.add_space(18.0);

        axis_row(ui, "Yaw", yaw, yaw_range);
        axis_row(ui, "Pitch", pitch, pitch_range);
        axis_row(ui, "Roll", roll, 45.0);
        ui.add_space(16.0);
        self.release_controls(ui);
        if button(ui, s().download_mobile, false, true).clicked() {
            self.mobile_open = true;
        }

        ui.with_layout(Layout::bottom_up(Align::Min), |ui| {
            ui.horizontal(|ui| {
                ui.label(RichText::new(s().flow).size(12.0).color(TEXT3));
                ui.label(
                    RichText::new(fill(s().per_second, &[&snap.packets_per_second]))
                        .size(12.0)
                        .family(FontFamily::Monospace)
                        .color(TEXT2),
                );
                if let Some(link) = snap.link {
                    ui.label(
                        RichText::new(format!("· {}", fill(s().jitter, &[&link.jitter_ms])))
                            .size(12.0)
                            .family(FontFamily::Monospace)
                            .color(if link.unstable { WARNING } else { TEXT2 }),
                    );
                }
            });
        });
    }
}

fn draw_radar(painter: &Painter, rect: Rect, nx: f32, ny: f32, live: bool) {
    let c = rect.center();
    let r = rect.width() / 2.0 - 4.0;
    for k in [1.0, 0.66, 0.33] {
        painter.circle_stroke(c, r * k, Stroke::new(1.5_f32, RADAR));
    }
    painter.line_segment([pos2(c.x - r, c.y), pos2(c.x + r, c.y)], Stroke::new(1.0_f32, CROSS));
    painter.line_segment([pos2(c.x, c.y - r), pos2(c.x, c.y + r)], Stroke::new(1.0_f32, CROSS));
    let p = pos2(c.x + nx.clamp(-1.0, 1.0) * r, c.y - ny.clamp(-1.0, 1.0) * r);
    let color = if live { AMBER } else { TEXT3 };
    painter.circle_filled(p, 20.0, color.gamma_multiply(0.18));
    painter.circle_filled(p, 9.0, color);
}

fn axis_row(ui: &mut Ui, name: &str, value: f32, range: f32) {
    ui.horizontal(|ui| {
        let (name_rect, _) = ui.allocate_exact_size(vec2(48.0, 20.0), Sense::hover());
        ui.painter().text(
            name_rect.left_center(),
            Align2::LEFT_CENTER,
            name,
            FontId::proportional(13.0),
            TEXT2,
        );
        let (bar, _) = ui.allocate_exact_size(vec2(ui.available_width() - 72.0, 8.0), Sense::hover());
        let painter = ui.painter();
        painter.rect_filled(bar, CornerRadius::same(4), CARD);
        let k = (value / range).clamp(-1.0, 1.0);
        let mid = bar.center().x;
        let end = mid + k * bar.width() / 2.0;
        let fill = Rect::from_min_max(pos2(mid.min(end), bar.top()), pos2(mid.max(end), bar.bottom()));
        painter.rect_filled(fill, CornerRadius::same(4), AMBER);
        painter.line_segment([pos2(mid, bar.top() - 2.0), pos2(mid, bar.bottom() + 2.0)], Stroke::new(1.0_f32, BORDER));
        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
            ui.label(RichText::new(format!("{value:+.1}°")).size(13.0).family(FontFamily::Monospace).color(TEXT));
        });
    });
    ui.add_space(4.0);
}

// ───────────────────────────── Status & controls ─────────────────────────────

impl App {
    fn main_panel(&mut self, ui: &mut Ui, snap: &LivePoseSnapshot, status: &Status, trackir_game: Option<&TrackIrGame>) {
        self.status_card(ui, status);
        ui.add_space(16.0);

        section_label(ui, s().data_flow);
        ui.add_space(8.0);
        let telemetry = self.handle.telemetry_now();
        card(ui, |ui| draw_chain(ui, snap, status, trackir_game, telemetry.as_ref()));
        ui.add_space(16.0);

        ui.columns(2, |cols| {
            let (value, sub) = telemetry_text(telemetry.as_ref(), trackir_game);
            mini_card(&mut cols[0], s().hud_telemetry, &value, &sub);
            let (value, sub) = self.phone_text();
            mini_card(&mut cols[1], s().phone, &value, &sub);
        });
        ui.add_space(16.0);

        card(ui, |ui| {
            ui.horizontal(|ui| {
                ui.vertical(|ui| {
                    ui.label(RichText::new(s().autostart).size(14.0).color(TEXT));
                    ui.label(RichText::new(s().autostart_desc).size(12.0).color(TEXT2));
                });
                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                    let mut on = self.autostart.0;
                    if switch(ui, &mut on).clicked() {
                        if let Err(error) = autostart::set(on) {
                            tracing::warn!("Windows ile başlat değiştirilemedi: {error}");
                        }
                        self.autostart = (autostart::is_enabled(), Instant::now());
                    }
                });
            });
            ui.add_space(10.0);
            ui.painter().hline(ui.max_rect().x_range(), ui.cursor().top(), Stroke::new(1.0_f32, DIVIDER));
            ui.add_space(10.0);
            language_row(ui);
            ui.add_space(10.0);
            ui.painter().hline(ui.max_rect().x_range(), ui.cursor().top(), Stroke::new(1.0_f32, DIVIDER));
            ui.add_space(10.0);
            self.games_row(ui);
            if let Some(size) = logfile::size() {
                ui.add_space(10.0);
                ui.painter().hline(ui.max_rect().x_range(), ui.cursor().top(), Stroke::new(1.0_f32, DIVIDER));
                ui.add_space(10.0);
                self.log_row(ui, size);
            }
        });

        // Push the action row to the bottom of the panel.
        ui.add_space((ui.available_height() - ACTION_ROW_HEIGHT).max(0.0));
        ui.horizontal(|ui| {
            if button(ui, s().pair_phone, false, true).clicked() {
                self.open_pairing();
            }
            if button(ui, s().why_not_working, false, true).clicked() {
                self.run_diagnostics();
            }
            if cfg!(windows) && button(ui, s().hide_to_tray, false, true).clicked() {
                ui.ctx().send_viewport_cmd(ViewportCommand::Visible(false));
            }
        });
    }

    fn games_row(&mut self, ui: &mut Ui) {
        let count = self.handle.known_games.list().len();
        ui.horizontal(|ui| {
            ui.vertical(|ui| {
                ui.label(RichText::new(s().games).size(14.0).color(TEXT));
                ui.label(RichText::new(fill(s().games_count, &[&count])).size(12.0).color(TEXT2));
            });
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                if button(ui, s().show, false, true).clicked() {
                    self.games = true;
                }
            });
        });
    }

    fn log_row(&mut self, ui: &mut Ui, size: u64) {
        let just_cleared = self.log_cleared_at.is_some_and(|t| t.elapsed() < Duration::from_secs(2));
        ui.horizontal(|ui| {
            ui.vertical(|ui| {
                ui.label(RichText::new(s().log_file).size(14.0).color(TEXT));
                ui.label(RichText::new(format!("server.log · {}", logfile::human_size(size))).size(12.0).color(TEXT2));
            });
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                let label = if just_cleared { s().cleared } else { s().clear };
                if button(ui, label, false, size > 0).clicked() {
                    match logfile::clear() {
                        Ok(()) => {
                            self.log_cleared_at = Some(Instant::now());
                            tracing::info!("Günlük dosyası temizlendi");
                        }
                        Err(error) => tracing::warn!("Günlük dosyası temizlenemedi: {error}"),
                    }
                }
            });
        });
    }

    fn status_card(&mut self, ui: &mut Ui, status: &Status) {
        let title = match status {
            Status::Tracking => s().status_tracking.to_string(),
            Status::NoFace => s().status_no_face.to_string(),
            Status::WaitingForPhone => s().status_waiting.to_string(),
            Status::OutputTaken(name) => fill(s().status_taken, &[name]),
        };
        let here = fill(s().this_pc, &[&format!("{}:{}", self.handle.local_ip(), self.handle.port)]);
        let update = self.handle.update_needed();
        let sub = match (status, self.handle.last_phone()) {
            (Status::OutputTaken(name), _) => fill(s().taken_sub, &[name]),
            (Status::WaitingForPhone, _) => fill(s().press_start_at, &[&here]),
            (_, Some((ip, _))) => format!("{ip} → {here}"),
            (_, None) => here,
        };
        let notice = update.map(|u| match u {
            Update::Phone => s().update_phone_sub,
            Update::Pc => s().update_pc_sub,
        });
        let unstable = matches!(status, Status::Tracking | Status::NoFace)
            && self.handle.pipeline.link().is_some_and(|link| link.unstable);
        let notice = notice.or(unstable.then_some(s().link_unstable));
        let dot = rgb(status_rgb(status, update));
        let connected = self.handle.phone_sessions() > 0;
        let just_centered = self.centered_at.is_some_and(|t| t.elapsed() < Duration::from_millis(1500));

        card(ui, |ui| {
            ui.horizontal(|ui| {
                status_dot(ui, dot);
                ui.add_space(4.0);
                ui.vertical(|ui| {
                    ui.label(RichText::new(title).size(16.0).strong().color(TEXT));
                    ui.label(RichText::new(sub).size(13.0).color(TEXT2));
                    if let Some(text) = notice { ui.colored_label(WARNING, text); }
                });
                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                    let label = if just_centered { s().centered } else { s().center };
                    let response = button(ui, label, true, connected);
                    if response.clicked() {
                        self.handle.center();
                        self.centered_at = Some(Instant::now());
                    }
                    response.on_disabled_hover_text(s().phone_not_connected);
                    if update == Some(Update::Pc) && button(ui, s().download, false, true).clicked() {
                        ui.ctx().open_url(egui::OpenUrl::new_tab(RELEASES_URL));
                    }
                });
            });
        });
    }

    fn phone_text(&self) -> (String, String) {
        let value = if self.handle.phone_sessions() > 0 { s().connected } else { s().not_connected };
        let sub = match self.handle.last_phone() {
            None => s().never_connected.to_string(),
            Some((_, at)) => {
                let minutes = at.elapsed().as_secs() / 60;
                if minutes == 0 { s().last_connection_now.into() } else { fill(s().last_connection_minutes, &[&minutes]) }
            }
        };
        (value.into(), sub)
    }
}

fn telemetry_text(t: Option<&TelemetrySharedData>, trackir_game: Option<&TrackIrGame>) -> (String, String) {
    let Some(t) = t else {
        // A TrackIR game without the telemetry plugin is fine: only ETS2/ATS feed the HUD.
        let sub = if trackir_game.is_some() { s().no_game_data_trackir } else { s().no_game_data_sub };
        return (s().no_game_data.into(), sub.into());
    };
    let (factor, unit) = if t.game == GAME_ATS { (2.236_936, "mph") } else { (3.6, s().kmh) };
    let speed = (t.speed_mps.abs() * factor).round() as i32;
    let limit = (t.speed_limit_mps * factor).round() as i32;
    let limit = if limit > 0 { fill(s().limit, &[&limit]) } else { s().no_limit.into() };
    (s().game_data.into(), format!("{speed} {unit} · {limit}"))
}

/// At most `max` characters, with an ellipsis when cut.
fn shorten(text: &str, max: usize) -> String {
    if text.chars().count() <= max {
        text.to_string()
    } else {
        text.chars().take(max - 1).chain(std::iter::once('…')).collect()
    }
}

fn draw_chain(ui: &mut Ui, snap: &LivePoseSnapshot, status: &Status, trackir_game: Option<&TrackIrGame>, t: Option<&TelemetrySharedData>) {
    let (phone_color, phone_sub) = match status {
        Status::Tracking | Status::OutputTaken(_) if snap.packets_per_second > 0 => {
            (GREEN, fill(s().per_second, &[&snap.packets_per_second]))
        }
        Status::NoFace => (WARNING, s().hop_no_face.into()),
        _ => (TEXT3, s().hop_waiting.into()),
    };
    let detected = trackir_game.and_then(|g| g.name.clone());
    let game_name: String = match t.map(|t| t.game) {
        Some(GAME_ETS2) => "ETS2".into(),
        Some(GAME_ATS) => "ATS".into(),
        // Any other TrackIR game, by its program name, cut to fit under its icon.
        _ => detected.map(|name| shorten(&name, 18)).unwrap_or_else(|| s().hop_game.into()),
    };
    let (game_color, game_sub) = match status {
        Status::OutputTaken(name) => (WARNING, fill(s().hop_taken, &[name])),
        _ if trackir_game.is_some() => (GREEN, s().hop_reading.into()),
        _ => (TEXT3, s().hop_closed.into()),
    };
    let hops = [
        ("📱", s().phone.to_string(), phone_color, phone_sub),
        ("🖥", s().hop_server.to_string(), GREEN, s().hop_running.to_string()),
        ("🚚", game_name, game_color, game_sub),
    ];

    let (rect, _) = ui.allocate_exact_size(vec2(ui.available_width(), 82.0), Sense::hover());
    let painter = ui.painter();
    let step = rect.width() / hops.len() as f32;
    let centers: Vec<f32> = (0..hops.len()).map(|i| rect.left() + step * (i as f32 + 0.5)).collect();
    let icon_y = rect.top() + 18.0;

    for i in 1..hops.len() {
        let color = if hops[i].2 == GREEN && hops[i - 1].2 == GREEN { GREEN } else { TEXT3 };
        painter.line_segment(
            [pos2(centers[i - 1] + 26.0, icon_y), pos2(centers[i] - 26.0, icon_y)],
            Stroke::new(2.0_f32, color.gamma_multiply(0.6)),
        );
    }
    for (i, (glyph, name, color, sub)) in hops.iter().enumerate() {
        let box_rect = Rect::from_center_size(pos2(centers[i], icon_y), vec2(36.0, 36.0));
        painter.rect_filled(box_rect, CornerRadius::same(10), ELEV);
        painter.text(box_rect.center(), Align2::CENTER_CENTER, *glyph, FontId::proportional(17.0), TEXT);
        let dot = box_rect.right_top() + vec2(-2.0, 2.0);
        painter.circle_filled(dot, 6.0, CARD);
        painter.circle_filled(dot, 4.5, *color);
        painter.text(pos2(centers[i], icon_y + 30.0), Align2::CENTER_CENTER, name.as_str(), FontId::proportional(14.0), TEXT);
        painter.text(
            pos2(centers[i], icon_y + 50.0),
            Align2::CENTER_CENTER,
            sub,
            FontId::monospace(12.0),
            TEXT2,
        );
    }
}

// ───────────────────────────── Pairing & diagnostics windows ─────────────────────────────

impl App {
    fn pairing_window(&mut self, ctx: &egui::Context) {
        let Some(opened_at) = self.pairing else { return };
        if self.handle.connect_events() > opened_at {
            self.pairing = None;
            return;
        }
        self.refresh_qr();
        let address = format!("{} · {}:{}", s().pc_name, self.handle.local_ip(), self.handle.port);
        let qr = self.qr.as_ref().map(|(_, modules)| modules.clone());
        let mut close = false;
        ctx.show_viewport_immediate(
            ViewportId::from_hash_of("pairing"),
            ViewportBuilder::default()
                .with_title(s().pairing_title)
                .with_inner_size([400.0, 600.0])
                .with_resizable(false)
                .with_icon(app_icon()),
            |ctx, _class| {
                egui::CentralPanel::default()
                    .frame(Frame::new().fill(BG).inner_margin(Margin::same(24)))
                    .show(ctx, |ui| {
                        if let Some(update) = self.handle.update_needed() {
                            ui.colored_label(WARNING, match update { Update::Phone => s().update_phone_sub, Update::Pc => s().update_pc_sub });
                        }
                        pairing_contents(ui, &address, qr.as_ref());
                    });
                if ctx.input(|i| i.viewport().close_requested()) {
                    close = true;
                }
            },
        );
        if close {
            self.pairing = None;
        }
    }

    fn diagnostics_window(&mut self, ctx: &egui::Context) {
        let Some(results) = self.diagnostics.clone() else { return };
        let mut close = false;
        let mut rerun = false;
        let mut fix_clicked = None;
        let fix_error = self.fix_error.clone();
        ctx.show_viewport_immediate(
            ViewportId::from_hash_of("diagnostics"),
            ViewportBuilder::default()
                .with_title(s().why_not_working)
                .with_inner_size([540.0, 640.0])
                .with_icon(app_icon()),
            |ctx, _class| {
                egui::CentralPanel::default()
                    .frame(Frame::new().fill(BG).inner_margin(Margin::same(20)))
                    .show(ctx, |ui| {
                        let problems = results.iter().filter(|r| !r.passed).count();
                        let heading = if problems == 0 { s().no_problems.to_string() } else { fill(s().problems_found, &[&problems]) };
                        ui.label(RichText::new(heading).size(18.0).strong().color(TEXT));
                        if let Some(error) = &fix_error {
                            ui.label(RichText::new(error).size(12.0).color(WARNING));
                        }
                        ui.add_space(10.0);
                        egui::ScrollArea::vertical().max_height(ui.available_height() - 52.0).show(ui, |ui| {
                            for (i, result) in results.iter().enumerate() {
                                if check_row(ui, result) {
                                    fix_clicked = Some(i);
                                }
                                ui.add_space(8.0);
                            }
                        });
                        ui.with_layout(Layout::bottom_up(Align::Min), |ui| {
                            if button(ui, s().recheck, false, true).clicked() {
                                rerun = true;
                            }
                        });
                    });
                if ctx.input(|i| i.viewport().close_requested()) {
                    close = true;
                }
            },
        );
        if let Some(i) = fix_clicked {
            if let Some(fix) = &results[i].fix {
                self.fix_error = apply_fix(fix).err().map(|e| fill(s().fix_failed, &[&e]));
            }
            rerun = true;
        }
        if close {
            self.diagnostics = None;
            self.fix_error = None;
        } else if rerun {
            self.run_diagnostics();
        }
    }
}

impl App {
    fn games_window(&mut self, ctx: &egui::Context, running: Option<&TrackIrGame>) {
        if !self.games {
            return;
        }
        let games = self.handle.known_games.list();
        let running_exe = running.and_then(|g| g.exe.clone());
        let now = crate::known_games::now();
        let mut close = false;
        let mut forget = None;
        ctx.show_viewport_immediate(
            ViewportId::from_hash_of("games"),
            ViewportBuilder::default()
                .with_title(s().games)
                .with_inner_size([480.0, 560.0])
                .with_icon(app_icon()),
            |ctx, _class| {
                egui::CentralPanel::default()
                    .frame(Frame::new().fill(BG).inner_margin(Margin::same(20)))
                    .show(ctx, |ui| {
                        ui.label(RichText::new(s().games_title).size(18.0).strong().color(TEXT));
                        ui.label(RichText::new(s().games_desc).size(12.0).color(TEXT2));
                        ui.add_space(12.0);
                        if games.is_empty() {
                            card(ui, |ui| {
                                ui.label(RichText::new(s().games_empty).size(13.0).color(TEXT2));
                            });
                        }
                        egui::ScrollArea::vertical().show(ui, |ui| {
                            for game in &games {
                                let is_running = running_exe.as_deref().is_some_and(|exe| exe.eq_ignore_ascii_case(&game.exe));
                                if game_row(ui, game, is_running, now) {
                                    forget = Some(game.exe.clone());
                                }
                                ui.add_space(8.0);
                            }
                        });
                    });
                if ctx.input(|i| i.viewport().close_requested()) {
                    close = true;
                }
            },
        );
        if let Some(exe) = forget {
            self.handle.known_games.forget(&exe);
        }
        if close {
            self.games = false;
        }
    }
}

/// One saved game; true when its Remove button was clicked.
fn game_row(ui: &mut Ui, game: &crate::known_games::KnownGame, running: bool, now: u64) -> bool {
    let mut clicked = false;
    card(ui, |ui| {
        ui.horizontal(|ui| {
            status_dot(ui, if running { GREEN } else { TEXT3 });
            ui.vertical(|ui| {
                ui.label(RichText::new(&game.name).size(14.0).strong().color(TEXT));
                let seen = if running { s().playing_now.to_string() } else { seen_text(now, game.last_seen) };
                let sub = format!("{} · {} · {}", game.exe, seen, fill(s().sessions, &[&game.sessions.max(1)]));
                ui.label(RichText::new(sub).size(12.0).color(if running { GREEN } else { TEXT2 }));
            });
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                clicked = button(ui, s().forget, false, !running).clicked();
            });
        });
    });
    clicked
}

/// `Last: today` / `yesterday` / `N days ago`, counted in whole days since `seen`.
fn seen_text(now: u64, seen: u64) -> String {
    match now.saturating_sub(seen) / 86_400 {
        0 => s().seen_today.into(),
        1 => s().seen_yesterday.into(),
        days => fill(s().seen_days, &[&days]),
    }
}

fn pairing_contents(ui: &mut Ui, address: &str, qr: Option<&(usize, Vec<bool>)>) {
    ui.vertical_centered(|ui| {
        ui.label(RichText::new(s().scan_title).size(19.0).strong().color(TEXT));
        ui.add_space(6.0);
        ui.label(
            RichText::new(s().scan_body)
                .size(13.0)
                .color(TEXT2),
        );
        ui.add_space(16.0);
        let (rect, _) = ui.allocate_exact_size(vec2(240.0, 240.0), Sense::hover());
        draw_qr(ui.painter(), rect, qr);
        ui.add_space(14.0);
        ui.label(RichText::new(address).size(12.0).family(FontFamily::Monospace).color(TEXT2));
        ui.add_space(16.0);
        ui.add(egui::Spinner::new().size(16.0).color(AMBER));
        ui.label(RichText::new(s().waiting_for_phone).size(13.0).color(AMBER));
        ui.add_space(8.0);
        ui.label(RichText::new(s().pairing_auto_close).size(12.0).color(TEXT3));
    });
}

/// Returns true when "Düzelt" was clicked.
fn check_row(ui: &mut Ui, result: &DiagnosticCheckResult) -> bool {
    let mut clicked = false;
    Frame::new()
        .fill(CARD)
        .corner_radius(CornerRadius::same(12))
        .inner_margin(Margin::symmetric(14, 11))
        .show(ui, |ui| {
            ui.set_width(ui.available_width());
            ui.horizontal(|ui| {
                let (rect, _) = ui.allocate_exact_size(vec2(22.0, 22.0), Sense::hover());
                let (color, glyph) = if result.passed { (GREEN, "✔") } else { (WARNING, "!") };
                ui.painter().circle_filled(rect.center(), 11.0, color.gamma_multiply(0.15));
                ui.painter().text(rect.center(), Align2::CENTER_CENTER, glyph, FontId::proportional(13.0), color);
                ui.add_space(6.0);
                let text_width = ui.available_width() - if result.fix.is_some() { 84.0 } else { 0.0 };
                ui.vertical(|ui| {
                    ui.set_width(text_width);
                    ui.label(RichText::new(result.name).size(14.0).color(TEXT));
                    ui.add(egui::Label::new(RichText::new(&result.details).size(12.0).color(TEXT2)).wrap());
                });
                if result.fix.is_some() && button(ui, s().fix, false, true).clicked() {
                    clicked = true;
                }
            });
        });
    clicked
}

fn language_row(ui: &mut Ui) {
    ui.horizontal(|ui| {
        ui.allocate_ui_with_layout(vec2(160.0, 30.0), Layout::left_to_right(Align::Center), |ui| {
            ui.label(RichText::new(s().language).size(14.0).color(TEXT));
        });
        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
            let mut selected = i18n::current();
            let list = egui::ComboBox::from_id_salt("language")
                .selected_text(selected.native_name())
                .width(180.0)
                .show_ui(ui, |ui| {
                    fonts::load_for_picker(ui.ctx());
                    for lang in Lang::ALL {
                        ui.selectable_value(&mut selected, lang, lang.native_name());
                    }
                });
            if selected != i18n::current() {
                i18n::set(selected);
                fonts::use_current(ui.ctx());
            } else if list.inner.is_none() {
                fonts::unload_after_picker(ui.ctx());
            }
        });
    });
}

fn draw_qr(painter: &Painter, rect: Rect, qr: Option<&(usize, Vec<bool>)>) {
    painter.rect_filled(rect, CornerRadius::same(14), Color32::WHITE);
    let Some((width, dark)) = qr else {
        painter.text(rect.center(), Align2::CENTER_CENTER, s().qr_failed, FontId::proportional(13.0), BG);
        return;
    };
    let inner = rect.shrink(14.0);
    let module = inner.width() / *width as f32;
    for y in 0..*width {
        for x in 0..*width {
            if dark[y * width + x] {
                let min = inner.min + vec2(x as f32 * module, y as f32 * module);
                painter.rect_filled(Rect::from_min_size(min, vec2(module + 0.5, module + 0.5)), CornerRadius::ZERO, BG);
            }
        }
    }
}

// ───────────────────────────── Widgets & style ─────────────────────────────

fn setup_style(ctx: &egui::Context) {
    let mut visuals = egui::Visuals::dark();
    visuals.panel_fill = BG;
    visuals.window_fill = BG;
    visuals.extreme_bg_color = CARD;
    visuals.faint_bg_color = CARD;
    visuals.override_text_color = Some(TEXT);
    visuals.widgets.noninteractive.bg_stroke = Stroke::new(1.0_f32, DIVIDER);
    visuals.widgets.inactive.weak_bg_fill = ELEV;
    visuals.widgets.inactive.bg_fill = ELEV;
    visuals.widgets.hovered.weak_bg_fill = Color32::from_rgb(0x24, 0x2B, 0x36);
    visuals.widgets.hovered.bg_fill = Color32::from_rgb(0x24, 0x2B, 0x36);
    visuals.widgets.active.weak_bg_fill = BORDER;
    visuals.selection.bg_fill = AMBER;
    ctx.set_visuals(visuals);
    fonts::use_current(ctx);
    ctx.style_mut(|style| {
        style.text_styles = [
            (TextStyle::Heading, FontId::proportional(19.0)),
            (TextStyle::Body, FontId::proportional(14.0)),
            (TextStyle::Button, FontId::proportional(14.0)),
            (TextStyle::Small, FontId::proportional(12.0)),
            (TextStyle::Monospace, FontId::monospace(13.0)),
        ]
        .into();
        style.spacing.item_spacing = vec2(10.0, 6.0);
        style.spacing.button_padding = vec2(16.0, 8.0);
    });
}

fn rgb(c: [u8; 3]) -> Color32 {
    Color32::from_rgb(c[0], c[1], c[2])
}

fn card<R>(ui: &mut Ui, add: impl FnOnce(&mut Ui) -> R) -> R {
    Frame::new()
        .fill(CARD)
        .corner_radius(CornerRadius::same(16))
        .inner_margin(Margin::symmetric(18, 14))
        .show(ui, |ui| {
            ui.set_width(ui.available_width());
            add(ui)
        })
        .inner
}

fn mini_card(ui: &mut Ui, label: &str, value: &str, sub: &str) {
    card(ui, |ui| {
        section_label(ui, label);
        ui.label(RichText::new(value).size(14.0).strong().color(TEXT));
        ui.label(RichText::new(sub).size(12.0).color(TEXT2));
    });
}

fn section_label(ui: &mut Ui, text: &str) {
    ui.label(RichText::new(text.to_uppercase()).size(11.0).strong().color(TEXT2));
}

fn status_dot(ui: &mut Ui, color: Color32) {
    let (rect, _) = ui.allocate_exact_size(vec2(18.0, 18.0), Sense::hover());
    ui.painter().circle_filled(rect.center(), 9.0, color.gamma_multiply(0.18));
    ui.painter().circle_filled(rect.center(), 5.0, color);
}

fn button(ui: &mut Ui, text: &str, primary: bool, enabled: bool) -> egui::Response {
    let (fill, fg, stroke) = if primary { (AMBER, BG, AMBER) } else { (ELEV, TEXT, BORDER) };
    ui.add_enabled(
        enabled,
        egui::Button::new(RichText::new(text).size(14.0).strong().color(fg))
            .fill(fill)
            .stroke(Stroke::new(1.0_f32, stroke))
            .corner_radius(CornerRadius::same(12))
            .min_size(vec2(0.0, 40.0)),
    )
}

fn switch(ui: &mut Ui, on: &mut bool) -> egui::Response {
    let (rect, mut response) = ui.allocate_exact_size(vec2(40.0, 22.0), Sense::click());
    if response.clicked() {
        *on = !*on;
        response.mark_changed();
    }
    let t = ui.ctx().animate_bool(response.id, *on);
    let painter = ui.painter();
    painter.rect_filled(rect, CornerRadius::same(11), if *on { AMBER } else { BORDER });
    let x = egui::lerp((rect.left() + 11.0)..=(rect.right() - 11.0), t);
    painter.circle_filled(pos2(x, rect.center().y), 8.0, if *on { BG } else { TEXT2 });
    response
}

fn segmented<T: PartialEq + Copy>(ui: &mut Ui, value: &mut T, options: &[(T, &str)]) {
    Frame::new()
        .fill(CARD)
        .corner_radius(CornerRadius::same(10))
        .inner_margin(Margin::same(3))
        .show(ui, |ui| {
            ui.spacing_mut().item_spacing.x = 2.0;
            for (option, label) in options {
                let selected = *value == *option;
                let text = RichText::new(*label).size(12.0).strong().color(if selected { TEXT } else { TEXT2 });
                let button = egui::Button::new(text)
                    .fill(if selected { ELEV } else { Color32::TRANSPARENT })
                    .stroke(Stroke::NONE)
                    .corner_radius(CornerRadius::same(8));
                if ui.add(button).clicked() {
                    *value = *option;
                }
            }
        });
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn finds_the_main_window_of_any_version() {
        assert!(is_main_window_title(WINDOW_TITLE));
        assert!(is_main_window_title("LookAhead Server v0.1.0"));
        assert!(is_main_window_title("LookAhead"));
        assert!(!is_main_window_title("LookAhead Server v"));
        assert!(!is_main_window_title("Telefonu eşleştir"));
    }
}
