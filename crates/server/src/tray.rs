//! Windows notification-area icon. It runs on its own thread with its own message loop so it keeps
//! working (status dot, menu) while the window is hidden and egui is not painting.

use crate::i18n::{fill, s};
use crate::state::{Status, Update};

/// Requests from the tray that need the window.
#[cfg_attr(not(windows), allow(dead_code))]
#[derive(Clone, Copy, Debug)]
pub enum UiRequest {
    ShowPairing,
    ShowDiagnostics,
    ShowGames,
}

#[cfg_attr(not(windows), allow(dead_code))]
pub fn status_text(status: &Status, update: Option<Update>) -> (&'static str, String) {
    // The window is usually hidden in the tray, so the notice has to be here too.
    match update.filter(|_| matches!(status, Status::NoFace | Status::Tracking)) {
        Some(Update::Phone) => return (s().update_needed, s().update_phone_short.into()),
        Some(Update::Pc) => return (s().update_needed, s().update_pc_short.into()),
        None => {}
    }
    match status {
        Status::Tracking => (s().phone_connected, s().receiving_pose.into()),
        Status::NoFace => (s().phone_connected, s().searching_face.into()),
        Status::WaitingForPhone => {
            let hint = match update {
                Some(Update::Phone) => format!("{} · {}", s().press_start, s().update_phone_short),
                Some(Update::Pc) => format!("{} · {}", s().press_start, s().update_pc_short),
                None => s().press_start.into(),
            };
            (s().status_waiting, hint)
        }
        Status::OutputTaken(name) => (s().game_on_other, fill(s().hop_taken, &[name])),
    }
}

pub fn status_rgb(status: &Status, update: Option<Update>) -> [u8; 3] {
    if update.is_some() && matches!(status, Status::NoFace | Status::Tracking) {
        return [0xFF, 0xB0, 0x20];
    }
    match status {
        Status::Tracking => [0x10, 0xB9, 0x81],
        Status::NoFace | Status::OutputTaken(_) => [0xF9, 0x73, 0x16],
        Status::WaitingForPhone => [0x57, 0x60, 0x6A],
    }
}

#[cfg(windows)]
mod imp {
    use super::*;
    use crate::autostart;
    use crate::state::ServerHandle;
    use std::sync::mpsc::Sender;
    use crate::Cleanup;
    use std::sync::Arc;
    use std::time::{Duration, Instant};
    use tray_icon::menu::{CheckMenuItem, Menu, MenuEvent, MenuItem, PredefinedMenuItem};
    use tray_icon::{Icon, MouseButton, MouseButtonState, TrayIconBuilder, TrayIconEvent};
    use windows::core::w;
    use windows::Win32::Foundation::{GetLastError, BOOL, ERROR_ALREADY_EXISTS, HWND, LPARAM};
    use windows::Win32::System::Threading::CreateMutexW;
    use windows::Win32::UI::WindowsAndMessaging::{
        DispatchMessageW, EnumWindows, GetWindowTextW, PeekMessageW, SetForegroundWindow, ShowWindow,
        TranslateMessage, MSG, PM_REMOVE, SW_RESTORE, SW_SHOW,
    };

    pub struct TrayContext {
        pub handle: Arc<ServerHandle>,
        pub egui_ctx: eframe::egui::Context,
        pub hwnd: isize,
        pub requests: Sender<UiRequest>,
        pub cleanup: Arc<Cleanup>,
    }

    /// Second launch (e.g. double-clicking while autostarted): bring the running window forward.
    pub fn already_running() -> bool {
        unsafe {
            let _mutex = CreateMutexW(None, true, w!("Local\\LookAheadServer"));
            if GetLastError() != ERROR_ALREADY_EXISTS {
                // Leak the handle on purpose: it must live as long as the process.
                std::mem::forget(_mutex);
                return false;
            }
            match running_window() {
                Some(hwnd) => {
                    let _ = ShowWindow(hwnd, SW_SHOW);
                    let _ = ShowWindow(hwnd, SW_RESTORE);
                    let _ = SetForegroundWindow(hwnd);
                }
                None => tracing::warn!("Another copy is running, but its window was not found"),
            }
            true
        }
    }

    /// The running copy's main window, whatever its version: the title carries the version.
    fn running_window() -> Option<HWND> {
        unsafe extern "system" fn visit(hwnd: HWND, found: LPARAM) -> BOOL {
            let mut buf = [0u16; 64];
            let len = unsafe { GetWindowTextW(hwnd, &mut buf) }.max(0) as usize;
            if crate::ui::is_main_window_title(&String::from_utf16_lossy(&buf[..len])) {
                unsafe { *(found.0 as *mut Option<HWND>) = Some(hwnd) };
                return BOOL(0);
            }
            BOOL(1)
        }
        let mut found: Option<HWND> = None;
        // Stopping at the match makes EnumWindows report an error; `found` is what counts.
        let _ = unsafe { EnumWindows(Some(visit), LPARAM(&mut found as *mut Option<HWND> as isize)) };
        found
    }

    pub fn spawn(tc: TrayContext) {
        std::thread::Builder::new()
            .name("tray".into())
            .spawn(move || {
                if let Err(error) = run(tc) {
                    tracing::error!("Tepsi simgesi oluşturulamadı: {error}");
                }
            })
            .expect("spawn tray thread");
    }

    pub fn show_window(tc: &TrayContext) {
        let hwnd = HWND(tc.hwnd as *mut core::ffi::c_void);
        unsafe {
            let _ = ShowWindow(hwnd, SW_SHOW);
            let _ = ShowWindow(hwnd, SW_RESTORE);
            let _ = SetForegroundWindow(hwnd);
        }
        // Keep winit's own visibility state in sync and paint right away.
        tc.egui_ctx.send_viewport_cmd(eframe::egui::ViewportCommand::Visible(true));
        tc.egui_ctx.request_repaint();
    }

    fn icon_for(status: &Status, update: Option<Update>) -> anyhow::Result<Icon> {
        const SIZE: u32 = 32;
        Ok(Icon::from_rgba(crate::icon::rgba(SIZE, Some(status_rgb(status, update))), SIZE, SIZE)?)
    }

    fn run(tc: TrayContext) -> anyhow::Result<()> {
        let status_item = MenuItem::new("", false, None);
        let open = MenuItem::new(s().tray_open, true, None);
        let pair = MenuItem::new(s().tray_pair, true, None);
        let center = MenuItem::new(s().center, true, None);
        let games = MenuItem::new(s().games, true, None);
        let diagnose = MenuItem::new(s().why_not_working, true, None);
        let autostart_item = CheckMenuItem::new(s().autostart, true, autostart::is_enabled(), None);
        let quit = MenuItem::new(s().tray_quit, true, None);
        let mut lang = crate::i18n::current();
        let menu = Menu::new();
        menu.append_items(&[
            &status_item,
            &PredefinedMenuItem::separator(),
            &open,
            &pair,
            &center,
            &games,
            &diagnose,
            &autostart_item,
            &PredefinedMenuItem::separator(),
            &quit,
        ])?;

        let mut status = tc.handle.status();
        let mut update = tc.handle.update_needed();
        let tray = TrayIconBuilder::new()
            .with_menu(Box::new(menu))
            .with_menu_on_left_click(false)
            .with_icon(icon_for(&status, update)?)
            .with_tooltip(tooltip(&tc, &status, update))
            .build()?;
        let (title, sub) = status_text(&status, update);
        status_item.set_text(format!("{title} · {sub}"));

        let mut last_refresh = Instant::now();
        let mut force_refresh = false;
        loop {
            unsafe {
                let mut msg = MSG::default();
                while PeekMessageW(&mut msg, HWND::default(), 0, 0, PM_REMOVE).as_bool() {
                    let _ = TranslateMessage(&msg);
                    DispatchMessageW(&msg);
                }
            }

            while let Ok(event) = TrayIconEvent::receiver().try_recv() {
                if let TrayIconEvent::Click { button: MouseButton::Left, button_state: MouseButtonState::Up, .. } = event {
                    show_window(&tc);
                }
            }

            while let Ok(event) = MenuEvent::receiver().try_recv() {
                let id = event.id;
                if id == *open.id() {
                    show_window(&tc);
                } else if id == *pair.id() {
                    show_window(&tc);
                    let _ = tc.requests.send(UiRequest::ShowPairing);
                } else if id == *center.id() {
                    tc.handle.center();
                } else if id == *games.id() {
                    show_window(&tc);
                    let _ = tc.requests.send(UiRequest::ShowGames);
                } else if id == *diagnose.id() {
                    show_window(&tc);
                    let _ = tc.requests.send(UiRequest::ShowDiagnostics);
                } else if id == *autostart_item.id() {
                    if let Err(error) = autostart::set(autostart_item.is_checked()) {
                        tracing::warn!("Windows ile başlat değiştirilemedi: {error}");
                    }
                    autostart_item.set_checked(autostart::is_enabled());
                } else if id == *quit.id() {
                    tc.cleanup.shutdown();
                    std::process::exit(0);
                }
            }

            if crate::i18n::current() != lang {
                lang = crate::i18n::current();
                open.set_text(s().tray_open);
                pair.set_text(s().tray_pair);
                center.set_text(s().center);
                games.set_text(s().games);
                diagnose.set_text(s().why_not_working);
                autostart_item.set_text(s().autostart);
                quit.set_text(s().tray_quit);
                force_refresh = true;
            }

            if force_refresh || last_refresh.elapsed() >= Duration::from_millis(500) {
                last_refresh = Instant::now();
                let now = tc.handle.status();
                let now_update = tc.handle.update_needed();
                if force_refresh || now != status || now_update != update {
                    force_refresh = false;
                    status = now;
                    update = now_update;
                    let _ = tray.set_icon(Some(icon_for(&status, update)?));
                    let (title, sub) = status_text(&status, update);
                    status_item.set_text(format!("{title} · {sub}"));
                }
                let _ = tray.set_tooltip(Some(tooltip(&tc, &status, update)));
                // The window's switch may have changed it.
                autostart_item.set_checked(autostart::is_enabled());
            }

            std::thread::sleep(Duration::from_millis(16));
        }
    }

    fn tooltip(tc: &TrayContext, status: &Status, update: Option<Update>) -> String {
        let (title, sub) = status_text(status, update);
        match status {
            Status::Tracking if update.is_none() => format!(
                "LookAhead · {title}, {}",
                fill(s().per_second, &[&tc.handle.pipeline.get_packets_last_2s()])
            ),
            _ => format!("LookAhead · {title}, {sub}"),
        }
    }
}

#[cfg(windows)]
pub use imp::{already_running, spawn, TrayContext};
