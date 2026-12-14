// User settings, saved as JSON in the app's config folder.

use serde::{Deserialize, Serialize};
use tauri::{AppHandle, Manager};

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct Settings {
    // general
    pub lang: String,     // "ko" | "en"
    pub favorite: String, // team abbreviation, "" = none
    pub refresh_secs: u64,
    pub autostart: bool,

    // menu bar
    pub tray_text: bool,
    pub tray_format: String, // "full" | "short" | "margin"
    pub tray_flash: bool, // a green pill behind the score of the team that just scored
    pub tray_teams: String,  // "both" (logos as the icon + abbreviations) | "name" | "logo"

    // floating widget
    pub widget: bool,
    pub widget_scope: String, // "auto" | "favorite" | "live" | "all"
    pub widget_max: u32,
    pub widget_layout: String, // "one" (one line a game) | "two" (score / clock)
    pub widget_position: String, // "top-left" | "top-right" | "bottom-left" | "bottom-right" | "custom"
    pub widget_x: f64,
    pub widget_y: f64,
    // custom: which corner of the widget sits at x, y ("top-left" …, "" = top-left, from before 0.1.2)
    pub widget_anchor: String,
    pub widget_minimized: bool, // shrunk to a basketball
    pub widget_margin: u32,
    pub widget_font: String, // "system" | "mono" | "rounded"
    pub widget_size: u32,    // font size, px
    pub widget_bold: bool,
    pub widget_color: String,
    pub widget_background: String, // "none" | "shadow" | "dark" | "light"
    pub widget_opacity: f64,
    pub widget_tone: bool, // color the margin green / red
    pub widget_badge: bool, // favorite team: margin as a colored pill (+6, W)
    pub widget_flash: bool, // light up the score of the team that just scored
    pub widget_click_through: bool, // clicks go to the window below (games can then be picked from the menu bar only)
    pub widget_teams: String, // "both" (logo + abbreviation) | "name" | "logo"
    pub widget_hoop: String, // shots in the game detail: "hoop" (hoop + words) | "text" (words only) | "off"
    pub widget_pinned: bool, // can't be dragged ("widgetLocked", on by default, until 0.1.1)
    pub widget_hide_idle: bool,

    // alerts
    pub notify_start: bool,
    pub notify_clutch: bool,
    pub notify_final: bool,
    pub notify_lead: bool, // lead changes
    pub notify_run: bool,  // 8-0 runs
    pub notify_all: bool,
}

impl Default for Settings {
    fn default() -> Self {
        let lang = sys_locale::get_locale().unwrap_or_default();
        Settings {
            lang: if lang.starts_with("ko") { "ko".into() } else { "en".into() },
            favorite: String::new(),
            refresh_secs: 20,
            autostart: false,
            tray_text: true,
            tray_format: "full".into(),
            tray_flash: true,
            tray_teams: "both".into(),
            widget: true,
            widget_scope: "auto".into(),
            widget_max: 3,
            widget_layout: "one".into(),
            widget_position: "bottom-right".into(),
            widget_x: 0.0,
            widget_y: 0.0,
            widget_anchor: String::new(),
            widget_minimized: false,
            widget_margin: 16,
            widget_font: "system".into(),
            widget_size: 14,
            widget_bold: false,
            widget_color: "#ffffff".into(),
            widget_background: "shadow".into(),
            widget_opacity: 0.9,
            widget_tone: true,
            widget_badge: true,
            widget_flash: true,
            widget_click_through: false,
            widget_teams: "both".into(),
            widget_hoop: "hoop".into(),
            widget_pinned: false,
            widget_hide_idle: true,
            notify_start: true,
            notify_clutch: true,
            notify_final: true,
            notify_lead: false,
            notify_run: true,
            notify_all: false,
        }
    }
}

fn path(app: &AppHandle) -> Option<std::path::PathBuf> {
    app.path().app_config_dir().ok().map(|d| d.join("settings.json"))
}

pub fn is_first_run(app: &AppHandle) -> bool {
    path(app).map(|p| !p.exists()).unwrap_or(false)
}

pub fn load(app: &AppHandle) -> Settings {
    path(app)
        .and_then(|p| std::fs::read_to_string(p).ok())
        .and_then(|s| serde_json::from_str(&s).ok())
        .unwrap_or_default()
}

pub fn save(app: &AppHandle, s: &Settings) {
    let Some(p) = path(app) else { return };
    if let Some(dir) = p.parent() {
        let _ = std::fs::create_dir_all(dir);
    }
    if let Ok(json) = serde_json::to_string_pretty(s) {
        let _ = std::fs::write(p, json);
    }
}
