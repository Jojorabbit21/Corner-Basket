// Corner Basket: live NBA scores as a line of text in the menu bar (tray) and a floating desktop widget.
// The Rust side owns everything that must keep running while no window is visible: polling ESPN,
// the tray title and menu, alerts and settings. The widget window only draws what it is sent.

mod espn;
mod logos;
mod settings;
mod text;
mod track;
#[cfg(target_os = "macos")]
mod tray_rich;
mod update;

use std::collections::HashMap;
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use serde::Serialize;
use tauri::image::Image;
use tauri::menu::{CheckMenuItem, IconMenuItem, IsMenuItem, Menu, MenuItem, PredefinedMenuItem};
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

/// How long the widget lights up the score of the team that just scored.
const FLASH_SECS: u64 = 10;

#[derive(Default)]
struct Core {
    settings: Settings,
    games: Vec<Game>,
    updated: Option<chrono::DateTime<chrono::Local>>,
    error: Option<String>,
    // per game: the last scores and what has happened, to tell what changed (see track.rs)
    tracks: HashMap<String, track::Track>,
    // the game picked in the widget (or the menu): its detail replaces the list
    selected: Option<String>,
    rotate: usize,
    // set when the app moves the widget, so its Moved events are not taken for a drag
    placed_at: Option<Instant>,
    drag_seq: u64,
    // the user is dragging the widget: leave the window alone until it settles
    dragging: bool,
    // where the widget box sits inside its window (moves when the box score bubble opens), and its size
    widget_offset: (f64, f64),
    widget_box: (f64, f64),
    // which logos the tray icon shows now ("" = the app icon), to skip redundant updates
    tray_icon: Option<String>,
    update: update::State,
}

struct Shared {
    core: Mutex<Core>,
    wake: Arc<Notify>,
    logos: logos::Logos,
    http: reqwest::Client,
    // the tray menu's items, to update them in place (see refresh_menu)
    menu: Mutex<Option<MenuHandles>>,
}

/// What the widget window draws.
#[derive(Serialize, Clone)]
#[serde(rename_all = "camelCase")]
struct WidgetPayload {
    items: Vec<Item>,
    /// the picked game, shown instead of the list
    detail: Option<text::Detail>,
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
    let view = {
        let core = shared.core.lock().unwrap();
        if core.settings.tray_text {
            let now = Instant::now();
            let tracks = &core.tracks;
            text::tray_view(&core.settings, &core.games, core.rotate, &|a| shared.logos.has(a), &|g| {
                tracks.get(&g.id).and_then(|t| t.scored_within(now, FLASH_SECS))
            })
        } else {
            text::TrayView { title: String::new(), segs: vec![] }
        }
    };
    let Some(tray) = app.tray_by_id(TRAY_ID) else { return };

    // logos inside the line ("[logo] 104 - 98 [logo] · 4Q") replace the app icon; otherwise the
    // basketball icon with plain text
    let rich = cfg!(target_os = "macos") && view.rich();
    // a scored pill comes off on its own once it has been up for FLASH_SECS
    if view.segs.iter().any(|x| matches!(x, text::Seg::Pill(_))) {
        let app = app.clone();
        tauri::async_runtime::spawn(async move {
            tokio::time::sleep(Duration::from_millis(FLASH_SECS * 1000 + 300)).await;
            render_tray(&app);
        });
    }
    let key = if rich { "rich" } else { "plain" };
    let changed = {
        let mut core = shared.core.lock().unwrap();
        let changed = core.tray_icon.as_deref() != Some(key);
        core.tray_icon = Some(key.to_string());
        changed
    };
    if changed {
        if rich {
            let _ = tray.set_icon(None);
        } else if let Ok(img) = Image::from_bytes(include_bytes!("../icons/tray.png")) {
            let _ = tray.set_icon_templated(Some(img));
        }
    }

    #[cfg(target_os = "macos")]
    if rich {
        let pieces: Vec<tray_rich::Piece> = view
            .segs
            .iter()
            .enumerate()
            .flat_map(|(i, seg)| {
                let mut v = Vec::new();
                if i > 0 {
                    v.push(tray_rich::Piece::Text(" ".into()));
                }
                match seg {
                    text::Seg::Text(t) => v.push(tray_rich::Piece::Text(t.clone())),
                    text::Seg::Pill(t) => v.push(tray_rich::Piece::Pill(t.clone())),
                    text::Seg::Logo(a) => {
                        if let Some(png) = shared.logos.png(a) {
                            v.push(tray_rich::Piece::Image(png));
                        }
                    }
                }
                v
            })
            .collect();
        let _ = tray.with_inner_tray_icon(move |inner| tray_rich::apply(inner, &pieces));
        return;
    }
    let _ = tray.set_title(if view.title.is_empty() { None } else { Some(view.title.as_str()) });
}

fn render_widget(app: &AppHandle) {
    let Some(win) = app.get_webview_window("widget") else { return };
    let shared = app.state::<Shared>();
    let (payload, show, through) = {
        let core = shared.core.lock().unwrap();
        let s = &core.settings;
        let now = Instant::now();
        let tracks = &core.tracks;
        let items = text::widget_items(s, &core.games, &|g| tracks.get(&g.id).and_then(|t| t.scored_within(now, FLASH_SECS)));
        let detail = core.selected.as_ref().and_then(|id| core.games.iter().find(|g| &g.id == id)).map(|g| {
            text::detail(s, g, core.tracks.get(&g.id).and_then(|t| t.gain_within(Instant::now(), FLASH_SECS)))
        });
        let show = s.widget && (detail.is_some() || !items.is_empty() || !s.widget_hide_idle);
        let empty = if core.error.is_some() && core.games.is_empty() {
            t(&s.lang, "offline").to_string()
        } else {
            t(&s.lang, "noGames").to_string()
        };
        // the basketball takes clicks even with click-through on, or there would be no way back
        let through = s.widget_click_through && !s.widget_minimized;
        (WidgetPayload { items, detail, empty, settings: s.clone() }, show, through)
    };
    let _ = win.set_ignore_cursor_events(through);
    let _ = app.emit_to("widget", "render", payload);
    if show {
        let _ = win.show();
    } else {
        let _ = win.hide();
    }
}

/// Size the widget to its text, then put it in the chosen corner (or where it was dragged to).
/// `w`×`h` is the whole window; the widget itself is the `bw`×`bh` box at (`bx`, `by`) inside it.
/// Anything else in the window (the box score bubble) hangs off the widget, which stays put.
#[allow(clippy::too_many_arguments)]
fn place_widget(app: &AppHandle, win: &WebviewWindow, w: f64, h: f64, bx: f64, by: f64, bw: f64, bh: f64) {
    let shared = app.state::<Shared>();
    let s = {
        let mut core = shared.core.lock().unwrap();
        if core.dragging {
            return; // drawn again once the drag settles
        }
        core.placed_at = Some(Instant::now());
        core.widget_offset = (bx, by);
        core.widget_box = (bw, bh);
        core.settings.clone()
    };
    let _ = win.set_size(LogicalSize::new(w, h));
    let (w, h) = (bw, bh);

    let (x, y) = if s.widget_position == "custom" {
        // the anchored corner stays put, so the widget grows and shrinks toward the middle of the screen
        let x = if s.widget_anchor.ends_with("right") { s.widget_x - w } else { s.widget_x };
        let y = if s.widget_anchor.starts_with("bottom") { s.widget_y - h } else { s.widget_y };
        keep_on_screen(win, x, y, w, h)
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
    let _ = win.set_position(LogicalPosition::new(x - bx, y - by));
}

/// A monitor's bounds: x, y, width, height.
fn bounds(m: &tauri::Monitor) -> (f64, f64, f64, f64) {
    let k = m.scale_factor();
    (m.position().x as f64 / k, m.position().y as f64 / k, m.size().width as f64 / k, m.size().height as f64 / k)
}

/// The monitor the middle of a box is on.
fn monitor_at(win: &WebviewWindow, x: f64, y: f64, w: f64, h: f64) -> Option<(f64, f64, f64, f64)> {
    let (cx, cy) = (x + w / 2.0, y + h / 2.0);
    let all = win.available_monitors().ok()?;
    all.iter().map(bounds).find(|(mx, my, mw, mh)| cx >= *mx && cx < mx + mw && cy >= *my && cy < my + mh)
}

/// Pull a dragged widget back into view: it may have grown past an edge, or its monitor may be gone.
fn keep_on_screen(win: &WebviewWindow, x: f64, y: f64, w: f64, h: f64) -> (f64, f64) {
    let m = monitor_at(win, x, y, w, h).or_else(|| win.primary_monitor().ok().flatten().map(|m| bounds(&m)));
    m.map_or((x, y), |m| clamp_to(m, x, y, w, h))
}

fn clamp_to((mx, my, mw, mh): (f64, f64, f64, f64), x: f64, y: f64, w: f64, h: f64) -> (f64, f64) {
    (x.min(mx + mw - w).max(mx), y.min(my + mh - h).max(my))
}

/// The corner of a dragged widget nearest to a corner of its monitor, as (anchor, x, y).
fn anchor_for((mx, my, mw, mh): (f64, f64, f64, f64), x: f64, y: f64, w: f64, h: f64) -> (String, f64, f64) {
    let right = x + w / 2.0 > mx + mw / 2.0;
    let bottom = y + h / 2.0 > my + mh / 2.0;
    let name = format!("{}-{}", if bottom { "bottom" } else { "top" }, if right { "right" } else { "left" });
    (name, if right { x + w } else { x }, if bottom { y + h } else { y })
}

/// Save where the widget was dropped once it has not moved for a moment, then draw it again
/// (nothing was placed during the drag).
fn settle_drag(app: &AppHandle, seq: u64) {
    let app = app.clone();
    tauri::async_runtime::spawn(async move {
        tokio::time::sleep(Duration::from_millis(600)).await;
        let shared = app.state::<Shared>();
        let s = {
            let mut core = shared.core.lock().unwrap();
            if core.drag_seq != seq {
                return;
            }
            core.dragging = false;
            core.settings.clone()
        };
        settings::save(&app, &s);
        let _ = app.emit_to("settings", "settings-changed", s);
        render_widget(&app);
    });
}

// ---------- tray menu ----------

/// Menu text, worked out under the lock. Building the menu itself has to wait for the main thread,
/// so it must never happen while the lock is held (the main thread may be waiting for the lock).
struct MenuModel {
    lang: String,
    lines: Vec<(String, String, Option<Image<'static>>)>, // (id, text, logos)
    // which teams' logos each line shows ("" = none): part of the menu's shape
    logo_keys: Vec<String>,
    updated: Option<String>,
    widget: bool,
    locked: bool,
    tray_text: bool,
    update: update::State,
}

fn menu_model(app: &AppHandle) -> MenuModel {
    let shared = app.state::<Shared>();
    let (s, games, error, updated, update) = {
        let core = shared.core.lock().unwrap();
        (core.settings.clone(), core.games.clone(), core.error.is_some(), core.updated, core.update.clone())
    };
    let lang = s.lang.as_str();
    let mut logo_keys = Vec::new();
    let mut lines: Vec<(String, String, Option<Image<'static>>)> = games
        .iter()
        .map(|g| {
            let abbrs = text::game_abbrs(&s, g);
            let logos = if s.tray_teams == "name" { None } else { shared.logos.strip(&abbrs) };
            let names = !(s.tray_teams == "logo" && logos.is_some());
            logo_keys.push(if logos.is_some() { abbrs.join(",") } else { String::new() });
            (format!("g-{}", g.id), text::menu_line(&s, g, names), logos)
        })
        .collect();
    if lines.is_empty() {
        let label = if error { t(lang, "offline") } else { t(lang, "noGamesToday") };
        lines.push(("none".into(), label.into(), None));
        logo_keys.push(String::new());
    }
    MenuModel {
        lang: s.lang.clone(),
        lines,
        logo_keys,
        updated: updated.map(|u| format!("{} {}", t(lang, "updated"), text::clock_time(lang, &u))),
        widget: s.widget,
        locked: s.widget_pinned,
        tray_text: s.tray_text,
        update,
    }
}

impl MenuModel {
    /// Everything that needs a new menu when it changes: which items there are, in which order.
    /// Anything else (text, check marks) is updated in place, so an open menu stays open.
    fn shape(&self) -> String {
        let lines: Vec<String> = self.lines.iter().zip(&self.logo_keys).map(|((id, _, _), k)| format!("{id}:{k}")).collect();
        format!("{}|{}|{}", self.lang, self.updated.is_some(), lines.join(";"))
    }
}

/// The menu's changing items, kept so a refresh can update them in place.
#[derive(Clone)]
enum GameLine {
    Plain(MenuItem<tauri::Wry>),
    Icon(IconMenuItem<tauri::Wry>),
}

#[derive(Clone)]
struct MenuHandles {
    shape: String,
    lines: Vec<GameLine>,
    updated: Option<MenuItem<tauri::Wry>>,
    widget: CheckMenuItem<tauri::Wry>,
    lock: CheckMenuItem<tauri::Wry>,
    traytext: CheckMenuItem<tauri::Wry>,
    update: MenuItem<tauri::Wry>,
}

fn build_menu(app: &AppHandle, m: &MenuModel) -> tauri::Result<(Menu<tauri::Wry>, MenuHandles)> {
    let lang = m.lang.as_str();
    let mut owned: Vec<Box<dyn IsMenuItem<tauri::Wry>>> = Vec::new();
    let mut lines = Vec::new();
    for (id, line, logos) in &m.lines {
        match logos {
            // enabled, so the logos draw in full color
            Some(img) => {
                let item = IconMenuItem::with_id(app, id.as_str(), line, true, Some(img.clone()), None::<&str>)?;
                lines.push(GameLine::Icon(item.clone()));
                owned.push(Box::new(item));
            }
            // a game opens its detail in the widget; "none" is just a label
            None => {
                let item = MenuItem::with_id(app, id.as_str(), line, id != "none", None::<&str>)?;
                lines.push(GameLine::Plain(item.clone()));
                owned.push(Box::new(item));
            }
        }
    }
    let mut updated = None;
    if let Some(u) = &m.updated {
        owned.push(Box::new(PredefinedMenuItem::separator(app)?));
        let item = MenuItem::with_id(app, "updated", u, false, None::<&str>)?;
        updated = Some(item.clone());
        owned.push(Box::new(item));
    }
    let widget = CheckMenuItem::with_id(app, "widget", t(lang, "menuWidget"), true, m.widget, None::<&str>)?;
    let lock = CheckMenuItem::with_id(app, "lock", t(lang, "menuLock"), m.widget, m.locked, None::<&str>)?;
    let traytext = CheckMenuItem::with_id(app, "traytext", t(lang, "menuTrayText"), true, m.tray_text, None::<&str>)?;
    let update = MenuItem::with_id(app, "update", m.update.label(lang), !m.update.busy(), None::<&str>)?;
    let handles = MenuHandles { shape: m.shape(), lines, updated, widget: widget.clone(), lock: lock.clone(), traytext: traytext.clone(), update: update.clone() };
    owned.push(Box::new(PredefinedMenuItem::separator(app)?));
    owned.push(Box::new(widget));
    owned.push(Box::new(lock));
    owned.push(Box::new(traytext));
    owned.push(Box::new(PredefinedMenuItem::separator(app)?));
    owned.push(Box::new(MenuItem::with_id(app, "refresh", t(lang, "menuRefresh"), true, Some("CmdOrCtrl+R"))?));
    owned.push(Box::new(MenuItem::with_id(app, "settings", t(lang, "menuSettings"), true, Some("CmdOrCtrl+,"))?));
    owned.push(Box::new(update));
    owned.push(Box::new(PredefinedMenuItem::separator(app)?));
    owned.push(Box::new(MenuItem::with_id(app, "quit", t(lang, "menuQuit"), true, Some("CmdOrCtrl+Q"))?));

    let refs: Vec<&dyn IsMenuItem<tauri::Wry>> = owned.iter().map(|b| b.as_ref()).collect();
    Ok((Menu::with_items(app, &refs)?, handles))
}

/// Bring the tray menu up to date. When only text or check marks changed, the items are updated in
/// place: replacing the menu would close it if it is open. A new menu is built only when games
/// come or go (or the language, logos or "updated" line change).
fn refresh_menu(app: &AppHandle) {
    let model = menu_model(app);
    let shared = app.state::<Shared>();
    // take a copy of the handles: menu calls wait for the main thread, so no lock may be held
    let current = shared.menu.lock().unwrap().clone();
    if let Some(h) = current.filter(|h| h.shape == model.shape()) {
        for (line, (_, text, _)) in h.lines.iter().zip(&model.lines) {
            let _ = match line {
                GameLine::Plain(i) => i.set_text(text),
                GameLine::Icon(i) => i.set_text(text),
            };
        }
        if let (Some(item), Some(text)) = (&h.updated, &model.updated) {
            let _ = item.set_text(text);
        }
        let _ = h.widget.set_checked(model.widget);
        let _ = h.lock.set_checked(model.locked);
        let _ = h.lock.set_enabled(model.widget);
        let _ = h.traytext.set_checked(model.tray_text);
        let _ = h.update.set_text(model.update.label(&model.lang));
        let _ = h.update.set_enabled(!model.update.busy());
        return;
    }
    if let (Some(tray), Ok((menu, handles))) = (app.tray_by_id(TRAY_ID), build_menu(app, &model)) {
        let _ = tray.set_menu(Some(menu));
        *shared.menu.lock().unwrap() = Some(handles);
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
                    "lock" => core.settings.widget_pinned = !core.settings.widget_pinned,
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
        "update" => update::clicked(app),
        "quit" => app.exit(0),
        // a game in the menu: show it in the widget (again to go back to the list)
        id if id.starts_with("g-") => {
            let id = id.trim_start_matches("g-").to_string();
            {
                let shared = app.state::<Shared>();
                let mut core = shared.core.lock().unwrap();
                let same = core.selected.as_deref() == Some(id.as_str());
                core.selected = if same && !core.settings.widget_minimized { None } else { Some(id) };
            }
            set_minimized(app, false);
        }
        _ => {}
    }
}

/// Shrink the widget to a basketball, or bring it back.
fn set_minimized(app: &AppHandle, minimized: bool) {
    let changed = {
        let shared = app.state::<Shared>();
        let mut core = shared.core.lock().unwrap();
        let changed = core.settings.widget_minimized != minimized;
        core.settings.widget_minimized = minimized;
        changed.then(|| core.settings.clone())
    };
    if let Some(s) = changed {
        settings::save(app, &s);
        let _ = app.emit_to("settings", "settings-changed", s);
    }
    render_widget(app);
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

/// Compare this poll with the last one and send the alerts that are turned on.
fn notify(app: &AppHandle, games: &[Game]) {
    use track::Event;
    let shared = app.state::<Shared>();
    let mut core = shared.core.lock().unwrap();
    let s = core.settings.clone();
    let now = Instant::now();
    let mut next = HashMap::new();
    let mut out: Vec<(String, String)> = Vec::new();
    for g in games {
        // first sighting: remember it, don't alert about what already happened
        let Some(prev) = core.tracks.get(&g.id) else {
            next.insert(g.id.clone(), track::Track::first(g));
            continue;
        };
        let (t, events) = track::diff(prev, g, now);
        let mine = s.notify_all || g.has_team(&s.favorite);
        if mine {
            for e in &events {
                match e {
                    Event::Tipoff if s.notify_start => out.push(text::alert_start(&s.lang, g)),
                    Event::Clutch if s.notify_clutch => out.push(text::alert_clutch(&s.lang, g)),
                    Event::Final if s.notify_final => out.push(text::alert_final(&s.lang, g)),
                    Event::LeadChange { to } if s.notify_lead => out.push(text::alert_lead(&s.lang, g, *to, t.lead_changes)),
                    Event::Run { side, points } if s.notify_run && g.state == espn::State::In => {
                        out.push(text::alert_run(&s.lang, g, *side, *points))
                    }
                    _ => {}
                }
            }
        }
        next.insert(g.id.clone(), t);
    }
    // games gone from the scoreboard (yesterday's) are dropped
    core.tracks = next;
    drop(core);
    for (title, body) in out {
        let _ = app.notification().builder().title(title).body(body).show();
    }
}

// ---------- polling ----------

fn start_polling(app: AppHandle) {
    let app2 = app.clone();
    tauri::async_runtime::spawn(async move {
        let client = app.state::<Shared>().http.clone();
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
                let teams: Vec<(String, String)> =
                    games.iter().flat_map(|g| [&g.away, &g.home]).map(|t| (t.abbr.clone(), t.logo.clone())).collect();
                app.state::<Shared>().logos.fetch_missing(&client, teams).await;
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

/// The widget page reports the window's content size, and where the widget box sits in it.
#[tauri::command]
#[allow(clippy::too_many_arguments)]
fn widget_size(
    app: AppHandle,
    width: f64,
    height: f64,
    box_x: Option<f64>,
    box_y: Option<f64>,
    box_w: Option<f64>,
    box_h: Option<f64>,
) {
    if let Some(win) = app.get_webview_window("widget") {
        let (w, h) = (width.ceil().max(20.0), height.ceil().max(16.0));
        let (bx, by) = (box_x.unwrap_or(0.0).round(), box_y.unwrap_or(0.0).round());
        let (bw, bh) = (box_w.map(f64::ceil).unwrap_or(w), box_h.map(f64::ceil).unwrap_or(h));
        place_widget(&app, &win, w, h, bx, by, bw, bh);
    }
}

/// One game's box score from ESPN.
#[tauri::command]
async fn get_boxscore(state: tauri::State<'_, Shared>, id: String) -> Result<espn::BoxScore, String> {
    let client = state.http.clone();
    espn::fetch_box(&client, &id).await
}

/// The widget's list was clicked (Some = open that game's detail, None = back to the list).
#[tauri::command]
fn select_game(app: AppHandle, state: tauri::State<Shared>, id: Option<String>) {
    state.core.lock().unwrap().selected = id;
    render_widget(&app);
}

#[tauri::command]
fn minimize_widget(app: AppHandle, minimized: bool) {
    set_minimized(&app, minimized);
}

/// The page is about to start dragging the window.
#[tauri::command]
fn drag_started(app: AppHandle, state: tauri::State<Shared>) {
    let seq = {
        let mut core = state.core.lock().unwrap();
        if core.settings.widget_pinned {
            return;
        }
        core.dragging = true;
        core.drag_seq += 1;
        core.drag_seq
    };
    settle_drag(&app, seq);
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
        .plugin(tauri_plugin_updater::Builder::new().build())
        .plugin(tauri_plugin_autostart::init(MacosLauncher::LaunchAgent, None))
        .invoke_handler(tauri::generate_handler![
            get_settings,
            save_settings,
            get_status,
            refresh_now,
            widget_size,
            widget_ready,
            minimize_widget,
            drag_started,
            select_game,
            get_boxscore,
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
                logos: logos::Logos::default(),
                http: reqwest::Client::builder()
                    .user_agent("Mozilla/5.0 (Macintosh; Intel Mac OS X 10_15_7) CornerBasket/0.1")
                    .timeout(Duration::from_secs(15))
                    .build()
                    .expect("http client"),
                menu: Mutex::new(None),
            });

            let (menu, handles) = build_menu(&handle, &menu_model(&handle))?;
            *handle.state::<Shared>().menu.lock().unwrap() = Some(handles);
            TrayIconBuilder::with_id(TRAY_ID)
                .icon_templated(Image::from_bytes(include_bytes!("../icons/tray.png"))?)
                .tooltip("Corner Basket")
                .menu(&menu)
                .show_menu_on_left_click(true)
                .on_menu_event(|app, event| on_menu(app, event.id().as_ref()))
                .build(app)?;

            start_polling(handle.clone());
            update::start(handle.clone());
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
                let Some(win) = app.get_webview_window("widget") else { return };
                let seq = {
                    let shared = app.state::<Shared>();
                    let mut core = shared.core.lock().unwrap();
                    let ours = core.placed_at.map(|t| t.elapsed() < Duration::from_millis(500)).unwrap_or(false);
                    if core.settings.widget_pinned || (ours && !core.dragging) {
                        return;
                    }
                    let (x, y) = (pos.x as f64 / scale + core.widget_offset.0, pos.y as f64 / scale + core.widget_offset.1);
                    let (w, h) = core.widget_box;
                    let (anchor, x, y) = match monitor_at(&win, x, y, w, h) {
                        Some(m) => anchor_for(m, x, y, w, h),
                        None => ("top-left".into(), x, y),
                    };
                    core.settings.widget_position = "custom".into();
                    core.settings.widget_anchor = anchor;
                    core.settings.widget_x = x;
                    core.settings.widget_y = y;
                    core.drag_seq += 1;
                    core.drag_seq
                };
                settle_drag(&app, seq);
            }
            _ => {}
        })
        .run(tauri::generate_context!())
        .expect("error while running Corner Basket");
}

#[cfg(test)]
mod tests {
    use super::*;

    const SCREEN: (f64, f64, f64, f64) = (0.0, 0.0, 1800.0, 1100.0);

    #[test]
    fn a_dragged_widget_is_anchored_to_the_nearest_corner() {
        assert_eq!(anchor_for(SCREEN, 100.0, 50.0, 200.0, 50.0), ("top-left".into(), 100.0, 50.0));
        assert_eq!(anchor_for(SCREEN, 1500.0, 1000.0, 200.0, 50.0), ("bottom-right".into(), 1700.0, 1050.0));
        // a second monitor to the left
        assert_eq!(anchor_for((-1000.0, 0.0, 1000.0, 800.0), -300.0, 10.0, 200.0, 50.0), ("top-right".into(), -100.0, 10.0));
    }

    #[test]
    fn a_widget_past_an_edge_is_pulled_back() {
        assert_eq!(clamp_to(SCREEN, 1750.0, 1090.0, 300.0, 100.0), (1500.0, 1000.0));
        assert_eq!(clamp_to(SCREEN, -50.0, -20.0, 300.0, 100.0), (0.0, 0.0));
        assert_eq!(clamp_to(SCREEN, 400.0, 300.0, 300.0, 100.0), (400.0, 300.0));
    }
}
