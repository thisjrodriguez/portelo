//! System tray icon: unread count and quick access to the workspaces.
//!
//! While the tray icon exists, closing the main window only hides it; the
//! tray menu (or launching Portelo again) brings it back.

use std::sync::{
    atomic::{AtomicBool, AtomicU32, Ordering},
    Mutex,
};

use serde::Serialize;
use tauri::{
    menu::{CheckMenuItem, IsMenuItem, Menu, MenuItem, PredefinedMenuItem},
    tray::{MouseButton, MouseButtonState, TrayIcon, TrayIconBuilder, TrayIconEvent},
    AppHandle, Emitter, EventTarget, Manager, Runtime, Wry,
};

use crate::{
    config::{AppConfig, ConfigStore},
    i18n::{texts, unread_messages, Language},
    views::{MAIN_WEBVIEW, MAIN_WINDOW},
};

pub const TRAY_ID: &str = "portelo";
pub const SELECT_WORKSPACE_EVENT: &str = "tray-select-workspace";
pub const DO_NOT_DISTURB_EVENT: &str = "do-not-disturb-changed";
const DO_NOT_DISTURB_ID: &str = "dnd";
const SHOW_ID: &str = "show";
const QUIT_ID: &str = "quit";
const WORKSPACE_PREFIX: &str = "ws:";
/// Workspaces listed in the tray menu; the rest are reachable from the window.
const MAX_MENU_WORKSPACES: usize = 20;

#[derive(Default)]
pub struct TrayState {
    unread: AtomicU32,
    /// The desktop shows tray icons, so closing the window may only hide it.
    hide_on_close: AtomicBool,
    /// Serializes menu rebuilds.
    rebuild: Mutex<()>,
}

#[cfg(test)]
impl TrayState {
    pub fn unread(&self) -> u32 {
        self.unread.load(Ordering::Relaxed)
    }
}

#[derive(Debug, PartialEq, Eq)]
pub enum MenuAction {
    SelectWorkspace(String),
    ToggleDoNotDisturb,
    Show,
    Quit,
}

pub fn parse_menu_id(id: &str) -> Option<MenuAction> {
    match id {
        DO_NOT_DISTURB_ID => Some(MenuAction::ToggleDoNotDisturb),
        SHOW_ID => Some(MenuAction::Show),
        QUIT_ID => Some(MenuAction::Quit),
        _ => id
            .strip_prefix(WORKSPACE_PREFIX)
            .filter(|ws| !ws.is_empty())
            .map(|ws| MenuAction::SelectWorkspace(ws.to_string())),
    }
}

/// One entry of the workspace list of the tray menu.
#[derive(Debug, PartialEq)]
pub struct WorkspaceEntry {
    pub id: String,
    pub label: String,
    pub selected: bool,
    pub accelerator: Option<String>,
}

pub fn workspace_entries(config: &AppConfig) -> Vec<WorkspaceEntry> {
    config
        .workspaces
        .iter()
        .take(MAX_MENU_WORKSPACES)
        .enumerate()
        .map(|(i, ws)| WorkspaceEntry {
            id: format!("{WORKSPACE_PREFIX}{}", ws.id),
            // `&` marks a mnemonic in menu labels; `&&` is a literal one.
            label: ws.name.replace('&', "&&"),
            selected: config.selected_workspace_id.as_deref() == Some(ws.id.as_str()),
            accelerator: (i < 9).then(|| format!("CmdOrCtrl+{}", i + 1)),
        })
        .collect()
}

/// Tooltip of the tray icon.
pub fn tooltip(unread: u32, language: Language) -> String {
    match unread {
        0 => "Portelo".to_string(),
        n => format!("Portelo: {}", unread_messages(language, n)),
    }
}

/// Window title: the unread count goes first so it shows in task bars.
pub fn window_title(unread: u32) -> String {
    match unread {
        0 => "Portelo".to_string(),
        n => format!("({n}) Portelo"),
    }
}

#[derive(Clone, Serialize)]
struct SelectWorkspacePayload {
    id: String,
}

/// Creates the tray icon. Fails (without panicking) when the desktop has no
/// tray support library; Portelo then behaves as a plain window.
pub fn install(app: &AppHandle<Wry>) -> Result<(), String> {
    let menu = build_menu(app).map_err(|e| e.to_string())?;
    let mut builder = TrayIconBuilder::with_id(TRAY_ID)
        .menu(&menu)
        .tooltip(tooltip(0, Language::En))
        .show_menu_on_left_click(false)
        .on_menu_event(|app, event| handle_menu(app, event.id().as_ref()))
        .on_tray_icon_event(|tray: &TrayIcon<Wry>, event| {
            if let TrayIconEvent::Click {
                button: MouseButton::Left,
                button_state: MouseButtonState::Up,
                ..
            } = event
            {
                show_main(tray.app_handle());
            }
        });
    if let Some(icon) = app.default_window_icon() {
        builder = builder.icon(icon.clone());
    }
    // The Linux backend loads libayatana-appindicator at runtime and panics
    // when it is missing.
    let handle = app.clone();
    std::panic::catch_unwind(std::panic::AssertUnwindSafe(move || builder.build(&handle)))
        .map_err(|_| "no system tray support library".to_string())?
        .map_err(|e| e.to_string())?;
    let visible = desktop_shows_tray();
    if !visible {
        log::info!("the desktop shows no tray icons; closing the window will quit");
    }
    if let Some(state) = app.try_state::<TrayState>() {
        state.hide_on_close.store(visible, Ordering::Relaxed);
    }
    Ok(())
}

/// Whether closing the main window should hide it instead of quitting: only
/// when the user can bring it back from a visible tray icon.
pub fn hides_window_on_close<R: Runtime>(app: &AppHandle<R>) -> bool {
    app.tray_by_id(TRAY_ID).is_some()
        && app
            .try_state::<TrayState>()
            .is_some_and(|s| s.hide_on_close.load(Ordering::Relaxed))
}

/// Linux desktops show tray icons through a StatusNotifier host; GNOME has
/// none unless the AppIndicator extension is enabled.
#[cfg(target_os = "linux")]
fn desktop_shows_tray() -> bool {
    use gtk::{gio, glib, prelude::*};
    let Ok(bus) = gio::bus_get_sync(gio::BusType::Session, gio::Cancellable::NONE) else {
        return false;
    };
    bus.call_sync(
        Some("org.freedesktop.DBus"),
        "/org/freedesktop/DBus",
        "org.freedesktop.DBus",
        "NameHasOwner",
        Some(&("org.kde.StatusNotifierWatcher",).to_variant()),
        Some(glib::VariantTy::new("(b)").expect("valid type")),
        gio::DBusCallFlags::NONE,
        1000,
        gio::Cancellable::NONE,
    )
    .ok()
    .and_then(|reply| reply.get::<(bool,)>())
    .is_some_and(|(owned,)| owned)
}

#[cfg(not(target_os = "linux"))]
fn desktop_shows_tray() -> bool {
    true
}

/// Rebuilds the tray menu after the workspaces or the unread count change.
pub fn refresh<R: Runtime>(app: &AppHandle<R>) {
    let Some(tray) = app.tray_by_id(TRAY_ID) else {
        return;
    };
    let Some(state) = app.try_state::<TrayState>() else {
        return;
    };
    let _guard = state.rebuild.lock().expect("tray lock");
    let unread = state.unread.load(Ordering::Relaxed);
    match build_menu(app) {
        Ok(menu) => {
            if let Err(e) = tray.set_menu(Some(menu)) {
                log::warn!("cannot update tray menu: {e}");
            }
        }
        Err(e) => log::warn!("cannot build tray menu: {e}"),
    }
    let language = app.state::<ConfigStore>().snapshot().language();
    let _ = tray.set_tooltip(Some(tooltip(unread, language)));
    // Shown next to the icon on Linux; ignored elsewhere.
    let _ = tray.set_title((unread > 0).then(|| unread.to_string()));
}

/// Stores the total unread count and shows it in the tray and window title.
pub fn set_unread<R: Runtime>(app: &AppHandle<R>, count: u32) {
    let Some(state) = app.try_state::<TrayState>() else {
        return;
    };
    if state.unread.swap(count, Ordering::Relaxed) == count {
        return;
    }
    if let Some(window) = app.get_window(MAIN_WINDOW) {
        let _ = window.set_title(&window_title(count));
        #[cfg(target_os = "windows")]
        {
            let language = app.state::<ConfigStore>().snapshot().language();
            crate::badge::apply(&window, count, &tooltip(count, language));
        }
    }
    refresh(app);
}

fn build_menu<R: Runtime>(app: &AppHandle<R>) -> tauri::Result<Menu<R>> {
    let config = app.state::<ConfigStore>().snapshot();
    let language = config.language();
    let text = texts(language);
    let unread = app
        .try_state::<TrayState>()
        .map(|s| s.unread.load(Ordering::Relaxed))
        .unwrap_or(0);

    let mut items: Vec<Box<dyn IsMenuItem<R>>> = Vec::new();
    if unread > 0 {
        let label = unread_messages(language, unread);
        items.push(Box::new(MenuItem::with_id(
            app,
            "unread",
            label,
            false,
            None::<&str>,
        )?));
        items.push(Box::new(PredefinedMenuItem::separator(app)?));
    }
    for entry in workspace_entries(&config) {
        items.push(Box::new(CheckMenuItem::with_id(
            app,
            entry.id,
            entry.label,
            true,
            entry.selected,
            entry.accelerator,
        )?));
    }
    if !config.workspaces.is_empty() {
        items.push(Box::new(PredefinedMenuItem::separator(app)?));
    }
    items.push(Box::new(CheckMenuItem::with_id(
        app,
        DO_NOT_DISTURB_ID,
        text.do_not_disturb,
        true,
        config.do_not_disturb,
        None::<&str>,
    )?));
    items.push(Box::new(MenuItem::with_id(
        app,
        SHOW_ID,
        text.show,
        true,
        None::<&str>,
    )?));
    items.push(Box::new(MenuItem::with_id(
        app,
        QUIT_ID,
        text.quit,
        true,
        Some("CmdOrCtrl+Q"),
    )?));
    let refs: Vec<&dyn IsMenuItem<R>> = items.iter().map(|i| i.as_ref()).collect();
    Menu::with_items(app, &refs)
}

fn handle_menu<R: Runtime>(app: &AppHandle<R>, id: &str) {
    match parse_menu_id(id) {
        Some(MenuAction::SelectWorkspace(id)) => {
            show_main(app);
            let payload = SelectWorkspacePayload { id };
            if let Err(e) = app.emit_to(
                EventTarget::webview(MAIN_WEBVIEW),
                SELECT_WORKSPACE_EVENT,
                payload,
            ) {
                log::warn!("cannot emit workspace selection: {e}");
            }
            // A check item toggles itself when clicked; restore the real state.
            refresh(app);
        }
        Some(MenuAction::ToggleDoNotDisturb) => {
            let enabled = !app.state::<ConfigStore>().snapshot().do_not_disturb;
            set_do_not_disturb(app, enabled);
        }
        Some(MenuAction::Show) => show_main(app),
        Some(MenuAction::Quit) => app.exit(0),
        None => {}
    }
}

/// Turns "do not disturb" on or off from the tray, and tells the UI.
fn set_do_not_disturb<R: Runtime>(app: &AppHandle<R>, enabled: bool) {
    let store = app.state::<ConfigStore>();
    if let Err(e) = store.update(|c| {
        c.do_not_disturb = enabled;
        Ok(())
    }) {
        log::warn!("cannot store do not disturb: {e}");
    }
    let payload = serde_json::json!({ "enabled": store.snapshot().do_not_disturb });
    let _ = app.emit_to(
        EventTarget::webview(MAIN_WEBVIEW),
        DO_NOT_DISTURB_EVENT,
        payload,
    );
    refresh(app);
}

/// Brings the main window back from the tray, minimized or hidden state.
pub fn show_main<R: Runtime>(app: &AppHandle<R>) {
    if let Some(window) = app.get_window(MAIN_WINDOW) {
        let _ = window.unminimize();
        let _ = window.show();
        let _ = window.set_focus();
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::config::Workspace;

    #[test]
    fn parses_menu_ids() {
        assert_eq!(parse_menu_id("show"), Some(MenuAction::Show));
        assert_eq!(parse_menu_id("quit"), Some(MenuAction::Quit));
        assert_eq!(parse_menu_id("dnd"), Some(MenuAction::ToggleDoNotDisturb));
        assert_eq!(
            parse_menu_id("ws:abc"),
            Some(MenuAction::SelectWorkspace("abc".into()))
        );
        assert_eq!(parse_menu_id("ws:"), None);
        assert_eq!(parse_menu_id("unread"), None);
    }

    #[test]
    fn lists_workspaces_with_shortcuts_for_the_first_nine() {
        let mut config = AppConfig {
            workspaces: (0..12)
                .map(|i| Workspace {
                    id: format!("w{i}"),
                    name: format!("Espacio {i}"),
                })
                .collect(),
            ..AppConfig::default()
        };
        config.workspaces[0].name = "I+D & ventas".into();
        config.selected_workspace_id = Some("w1".into());
        let entries = workspace_entries(&config);
        assert_eq!(entries.len(), 12);
        assert_eq!(entries[0].id, "ws:w0");
        assert_eq!(entries[0].label, "I+D && ventas");
        assert!(!entries[0].selected);
        assert!(entries[1].selected);
        assert_eq!(entries[0].accelerator.as_deref(), Some("CmdOrCtrl+1"));
        assert_eq!(entries[8].accelerator.as_deref(), Some("CmdOrCtrl+9"));
        assert_eq!(entries[9].accelerator, None);
        // Every id round-trips through the menu handler.
        for entry in &entries {
            assert!(matches!(
                parse_menu_id(&entry.id),
                Some(MenuAction::SelectWorkspace(_))
            ));
        }
    }

    #[test]
    fn caps_the_number_of_menu_workspaces() {
        let config = AppConfig {
            workspaces: (0..40)
                .map(|i| Workspace {
                    id: format!("w{i}"),
                    name: format!("{i}"),
                })
                .collect(),
            ..AppConfig::default()
        };
        assert_eq!(workspace_entries(&config).len(), MAX_MENU_WORKSPACES);
    }

    #[test]
    fn shows_the_unread_count() {
        assert_eq!(tooltip(0, Language::Es), "Portelo");
        assert_eq!(tooltip(1, Language::Es), "Portelo: 1 mensaje sin leer");
        assert_eq!(tooltip(7, Language::Es), "Portelo: 7 mensajes sin leer");
        assert_eq!(tooltip(2, Language::En), "Portelo: 2 unread messages");
        assert_eq!(window_title(0), "Portelo");
        assert_eq!(window_title(3), "(3) Portelo");
    }
}
