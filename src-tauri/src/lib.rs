// Corner Basket: live NBA scores as a line of text in the menu bar (tray) and a floating desktop widget.
// The Rust side owns everything that must keep running while no window is visible: polling ESPN,
// the tray title and menu, alerts and settings. The widget window only draws what it is sent.

mod espn;
mod settings;
mod text;

use std::collections::HashMap;
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use serde::Serialize;
use tauri::image::Image;
use tauri::menu::{CheckMenuItem, IsMenuItem, Menu, MenuItem, PredefinedMenuItem};
use tauri::tray::TrayIconBuilder;
use tauri::{AppHandle, Emitter, LogicalPosition, LogicalSize, Manager, WebviewWindow, WindowEvent};
use tauri_plugin_autostart::{MacosLauncher, ManagerExt};
use tauri_plugin_notification::NotificationExt;
use tokio::sync::Notify;

use espn::Game;
use settings::Settings;
use text::{t, Item};

const TRAY_ID: &str = "main";
const ROTATE_EVERY: Duration = Duration::from_secs(6);

#[derive(Clone, Copy, PartialEq)]
struct Seen {
    state: espn::State,
    clutch_period: i64,
}

#[derive(Default)]
struct Core {
    settings: Settings,
    games: Vec<Game>,
    updated: Option<chrono::DateTime<chrono::Local>>,
    error: Option<String>,
    seen: HashMap<String, Seen>,
    rotate: usize,
    // set when the app moves the widget, so its Moved events are not taken for a drag
    placed_at: Option<Instant>,
    drag_seq: u64,
}

struct Shared {
    core: Mutex<Core>,
    wake: Arc<Notify>,
}

/// What the widget window draws.
#[derive(Serialize, Clone)]
#[serde(rename_all = "camelCase")]
struct WidgetPayload {
    items: Vec<Item>,
    empty: String,
    settings: Settings,
}

// ---------- rendering ----------

fn render_all(app: &AppHandle) {
    render_tray(app);
    render_widget(app);
}

fn render_tray(app: &AppHandle) {
    let shared = app.state::<Shared>();
    let title = {
        let core = shared.core.lock().unwrap();
        if core.settings.tray_text {
            text::tray_title(&core.settings, &core.games, core.rotate)
        } else {
            String::new()
        }
    };
    if let Some(tray) = app.tray_by_id(TRAY_ID) {
        let _ = tray.set_title(if title.is_empty() { None } else { Some(title.as_str()) });
    }
}

fn render_widget(app: &AppHandle) {
    let Some(win) = app.get_webview_window("widget") else { return };
    let shared = app.state::<Shared>();
    let (payload, show, locked) = {
        let core = shared.core.lock().unwrap();
        let s = &core.settings;
        let items = text::widget_items(s, &core.games);
        let show = s.widget && (!items.is_empty() || !s.widget_hide_idle);
        let empty = if core.error.is_some() && core.games.is_empty() {
            t(&s.lang, "offline").to_string()
        } else {
            t(&s.lang, "noGames").to_string()
        };
        (WidgetPayload { items, empty, settings: s.clone() }, show, s.widget_locked)
    };
    let _ = win.set_ignore_cursor_events(locked);
    let _ = app.emit_to("widget", "render", payload);
    if show {
        let _ = win.show();
    } else {
        let _ = win.hide();
    }
}

/// Size the widget to its text, then put it in the chosen corner (or where it was dragged to).
fn place_widget(app: &AppHandle, win: &WebviewWindow, w: f64, h: f64) {
    let shared = app.state::<Shared>();
    let s = shared.core.lock().unwrap().settings.clone();
    shared.core.lock().unwrap().placed_at = Some(Instant::now());
    let _ = win.set_size(LogicalSize::new(w, h));

    let (x, y) = if s.widget_position == "custom" {
        (s.widget_x, s.widget_y)
    } else {
        let Some(m) = win.current_monitor().ok().flatten().or_else(|| win.primary_monitor().ok().flatten()) else {
            return;
        };
        let scale = m.scale_factor();
        let area = m.work_area();
        let (ax, ay) = (area.position.x as f64 / scale, area.position.y as f64 / scale);
        let (aw, ah) = (area.size.width as f64 / scale, area.size.height as f64 / scale);
        let gap = s.widget_margin as f64;
        let left = s.widget_position.ends_with("left");
        let top = s.widget_position.starts_with("top");
        (
            if left { ax + gap } else { ax + aw - w - gap },
            if top { ay + gap } else { ay + ah - h - gap },
        )
    };
    let _ = win.set_position(LogicalPosition::new(x, y));
}

// ---------- tray menu ----------

/// Menu text, worked out under the lock. Building the menu itself has to wait for the main thread,
/// so it must never happen while the lock is held (the main thread may be waiting for the lock).
struct MenuModel {
    lang: String,
    lines: Vec<(String, String)>, // (id, text)
    updated: Option<String>,
    widget: bool,
    locked: bool,
    tray_text: bool,
}

fn menu_model(app: &AppHandle) -> MenuModel {
    let shared = app.state::<Shared>();
    let core = shared.core.lock().unwrap();
    let s = &core.settings;
    let lang = s.lang.as_str();
    let mut lines: Vec<(String, String)> = core.games.iter().map(|g| (format!("g-{}", g.id), text::menu_line(s, g))).collect();
    if lines.is_empty() {
        let label = if core.error.is_some() { t(lang, "offline") } else { t(lang, "noGamesToday") };
        lines.push(("none".into(), label.into()));
    }
    MenuModel {
        lang: s.lang.clone(),
        lines,
        updated: core.updated.map(|u| format!("{} {}", t(lang, "updated"), text::clock_time(lang, &u))),
        widget: s.widget,
        locked: s.widget_locked,
        tray_text: s.tray_text,
    }
}

fn build_menu(app: &AppHandle, m: &MenuModel) -> tauri::Result<Menu<tauri::Wry>> {
    let lang = m.lang.as_str();
    let mut owned: Vec<Box<dyn IsMenuItem<tauri::Wry>>> = Vec::new();
    for (id, line) in &m.lines {
        owned.push(Box::new(MenuItem::with_id(app, id.as_str(), line, false, None::<&str>)?));
    }
    if let Some(u) = &m.updated {
        owned.push(Box::new(PredefinedMenuItem::separator(app)?));
        owned.push(Box::new(MenuItem::with_id(app, "updated", u, false, None::<&str>)?));
    }
    owned.push(Box::new(PredefinedMenuItem::separator(app)?));
    owned.push(Box::new(CheckMenuItem::with_id(app, "widget", t(lang, "menuWidget"), true, m.widget, None::<&str>)?));
    owned.push(Box::new(CheckMenuItem::with_id(app, "lock", t(lang, "menuLock"), m.widget, m.locked, None::<&str>)?));
    owned.push(Box::new(CheckMenuItem::with_id(app, "traytext", t(lang, "menuTrayText"), true, m.tray_text, None::<&str>)?));
    owned.push(Box::new(PredefinedMenuItem::separator(app)?));
    owned.push(Box::new(MenuItem::with_id(app, "refresh", t(lang, "menuRefresh"), true, Some("CmdOrCtrl+R"))?));
    owned.push(Box::new(MenuItem::with_id(app, "settings", t(lang, "menuSettings"), true, Some("CmdOrCtrl+,"))?));
    owned.push(Box::new(PredefinedMenuItem::separator(app)?));
    owned.push(Box::new(MenuItem::with_id(app, "quit", t(lang, "menuQuit"), true, Some("CmdOrCtrl+Q"))?));

    let refs: Vec<&dyn IsMenuItem<tauri::Wry>> = owned.iter().map(|b| b.as_ref()).collect();
    Menu::with_items(app, &refs)
}

fn refresh_menu(app: &AppHandle) {
    let model = menu_model(app);
    if let (Some(tray), Ok(menu)) = (app.tray_by_id(TRAY_ID), build_menu(app, &model)) {
        let _ = tray.set_menu(Some(menu));
    }
}

fn on_menu(app: &AppHandle, id: &str) {
    match id {
        "widget" | "lock" | "traytext" => {
            let s = {
                let shared = app.state::<Shared>();
                let mut core = shared.core.lock().unwrap();
                match id {
                    "widget" => core.settings.widget = !core.settings.widget,
                    "lock" => core.settings.widget_locked = !core.settings.widget_locked,
                    _ => core.settings.tray_text = !core.settings.tray_text,
                }
                core.settings.clone()
            };
            settings::save(app, &s);
            let _ = app.emit_to("settings", "settings-changed", s);
            render_all(app);
            refresh_menu(app);
        }
        "refresh" => app.state::<Shared>().wake.notify_one(),
        "settings" => open_settings(app),
        "quit" => app.exit(0),
        _ => {}
    }
}

fn open_settings(app: &AppHandle) {
    if let Some(w) = app.get_webview_window("settings") {
        #[cfg(target_os = "macos")]
        let _ = app.show();
        let _ = w.unminimize();
        let _ = w.show();
        let _ = w.set_focus();
    }
}

// ---------- alerts ----------

fn notify(app: &AppHandle, games: &[Game]) {
    let shared = app.state::<Shared>();
    let mut core = shared.core.lock().unwrap();
    let s = core.settings.clone();
    let mut next = HashMap::new();
    let mut out: Vec<(String, String)> = Vec::new();
    for g in games {
        let clutch = g.is_clutch();
        let prev = core.seen.get(&g.id).copied();
        let clutch_period = if clutch { g.period } else { prev.map(|p| p.clutch_period).unwrap_or(0) };
        next.insert(g.id.clone(), Seen { state: g.state, clutch_period });
        // first sighting: remember it, don't alert about what already happened
        let Some(prev) = prev else { continue };
        if !s.notify_all && !g.has_team(&s.favorite) {
            continue;
        }
        if s.notify_start && prev.state == espn::State::Pre && g.state == espn::State::In {
            out.push(text::alert_start(&s.lang, g));
        }
        if s.notify_clutch && clutch && prev.clutch_period != g.period {
            out.push(text::alert_clutch(&s.lang, g));
        }
        if s.notify_final && prev.state != espn::State::Post && g.state == espn::State::Post {
            out.push(text::alert_final(&s.lang, g));
        }
    }
    core.seen = next;
    drop(core);
    for (title, body) in out {
        let _ = app.notification().builder().title(title).body(body).show();
    }
}

// ---------- polling ----------

fn start_polling(app: AppHandle) {
    let app2 = app.clone();
    tauri::async_runtime::spawn(async move {
        let client = reqwest::Client::builder()
            .user_agent("Mozilla/5.0 (Macintosh; Intel Mac OS X 10_15_7) CornerBasket/0.1")
            .timeout(Duration::from_secs(15))
            .build()
            .expect("http client");
        loop {
            let result = espn::fetch_scoreboard(&client).await;
            let live = {
                let shared = app.state::<Shared>();
                let mut core = shared.core.lock().unwrap();
                match &result {
                    Ok(games) => {
                        core.games = games.clone();
                        core.updated = Some(chrono::Local::now());
                        core.error = None;
                    }
                    Err(e) => core.error = Some(e.to_string()),
                }
                core.games.iter().any(|g| g.state == espn::State::In)
            };
            if let Ok(games) = &result {
                notify(&app, games);
            }
            render_all(&app);
            refresh_menu(&app);

            let (secs, wake) = {
                let shared = app.state::<Shared>();
                let core = shared.core.lock().unwrap();
                let secs = if live { core.settings.refresh_secs.max(10) } else { 60 };
                (secs, shared.wake.clone())
            };
            tokio::select! {
                _ = tokio::time::sleep(Duration::from_secs(secs)) => {}
                _ = wake.notified() => {}
            }
        }
    });

    // With no favorite team and several live games, the tray line cycles through them.
    tauri::async_runtime::spawn(async move {
        loop {
            tokio::time::sleep(ROTATE_EVERY).await;
            let changed = {
                let shared = app2.state::<Shared>();
                let mut core = shared.core.lock().unwrap();
                let n = text::rotation_len(&core.settings, &core.games);
                if n > 1 {
                    core.rotate = (core.rotate + 1) % n;
                    true
                } else {
                    false
                }
            };
            if changed {
                render_tray(&app2);
            }
        }
    });
}

// ---------- commands ----------

#[tauri::command]
fn get_settings(state: tauri::State<Shared>) -> Settings {
    state.core.lock().unwrap().settings.clone()
}

#[tauri::command]
fn save_settings(app: AppHandle, state: tauri::State<Shared>, settings: Settings) {
    let prev = {
        let mut core = state.core.lock().unwrap();
        let prev = core.settings.clone();
        core.settings = settings.clone();
        prev
    };
    settings::save(&app, &settings);
    if prev.autostart != settings.autostart {
        let al = app.autolaunch();
        let _ = if settings.autostart { al.enable() } else { al.disable() };
    }
    render_all(&app);
    refresh_menu(&app);
    if prev.refresh_secs != settings.refresh_secs {
        state.wake.notify_one();
    }
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct Status {
    updated: String,
    error: Option<String>,
    games: usize,
    live: usize,
}

#[tauri::command]
fn get_status(state: tauri::State<Shared>) -> Status {
    let core = state.core.lock().unwrap();
    Status {
        updated: core.updated.map(|u| text::clock_time(&core.settings.lang, &u)).unwrap_or_default(),
        error: core.error.clone(),
        games: core.games.len(),
        live: core.games.iter().filter(|g| g.state == espn::State::In).count(),
    }
}

#[tauri::command]
fn refresh_now(state: tauri::State<Shared>) {
    state.wake.notify_one();
}

/// The widget page reports the size of its text after each render.
#[tauri::command]
fn widget_size(app: AppHandle, width: f64, height: f64) {
    if let Some(win) = app.get_webview_window("widget") {
        place_widget(&app, &win, width.ceil().max(20.0), height.ceil().max(16.0));
    }
}

#[tauri::command]
fn widget_ready(app: AppHandle) {
    render_widget(&app);
}

#[tauri::command]
fn reset_position(app: AppHandle, state: tauri::State<Shared>, corner: String) {
    let s = {
        let mut core = state.core.lock().unwrap();
        core.settings.widget_position = corner;
        core.settings.clone()
    };
    settings::save(&app, &s);
    render_widget(&app);
}

// ---------- app ----------

pub fn run() {
    tauri::Builder::default()
        .plugin(tauri_plugin_notification::init())
        .plugin(tauri_plugin_autostart::init(MacosLauncher::LaunchAgent, None))
        .invoke_handler(tauri::generate_handler![
            get_settings,
            save_settings,
            get_status,
            refresh_now,
            widget_size,
            widget_ready,
            reset_position
        ])
        .setup(|app| {
            // menu bar app: no Dock icon
            #[cfg(target_os = "macos")]
            app.set_activation_policy(tauri::ActivationPolicy::Accessory);

            let handle = app.handle().clone();
            let first_run = settings::is_first_run(&handle);
            let s = settings::load(&handle);
            if first_run {
                settings::save(&handle, &s);
            }
            app.manage(Shared {
                core: Mutex::new(Core { settings: s, ..Default::default() }),
                wake: Arc::new(Notify::new()),
            });

            let menu = build_menu(&handle, &menu_model(&handle))?;
            TrayIconBuilder::with_id(TRAY_ID)
                .icon_templated(Image::from_bytes(include_bytes!("../icons/tray.png"))?)
                .tooltip("Corner Basket")
                .menu(&menu)
                .show_menu_on_left_click(true)
                .on_menu_event(|app, event| on_menu(app, event.id().as_ref()))
                .build(app)?;

            start_polling(handle.clone());
            if first_run {
                open_settings(&handle);
            }
            Ok(())
        })
        .on_window_event(|window, event| match (window.label(), event) {
            // closing Settings only hides it; the app lives in the menu bar
            ("settings", WindowEvent::CloseRequested { api, .. }) => {
                api.prevent_close();
                let _ = window.hide();
            }
            // the user dragged the widget: remember the spot
            ("widget", WindowEvent::Moved(pos)) => {
                let app = window.app_handle().clone();
                let scale = window.scale_factor().unwrap_or(1.0);
                let seq = {
                    let shared = app.state::<Shared>();
                    let mut core = shared.core.lock().unwrap();
                    let ours = core.placed_at.map(|t| t.elapsed() < Duration::from_millis(500)).unwrap_or(false);
                    if ours || core.settings.widget_locked {
                        return;
                    }
                    core.settings.widget_position = "custom".into();
                    core.settings.widget_x = pos.x as f64 / scale;
                    core.settings.widget_y = pos.y as f64 / scale;
                    core.drag_seq += 1;
                    core.drag_seq
                };
                // save once the drag settles
                tauri::async_runtime::spawn(async move {
                    tokio::time::sleep(Duration::from_millis(600)).await;
                    let shared = app.state::<Shared>();
                    let s = {
                        let core = shared.core.lock().unwrap();
                        if core.drag_seq != seq {
                            return;
                        }
                        core.settings.clone()
                    };
                    settings::save(&app, &s);
                    let _ = app.emit_to("settings", "settings-changed", s);
                });
            }
            _ => {}
        })
        .run(tauri::generate_context!())
        .expect("error while running Corner Basket");
}
