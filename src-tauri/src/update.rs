// Updates from GitHub Releases. The app looks for a new version by itself but installs it only when
// asked to from the menu, so it never restarts in the middle of a game. The updater checks every
// download against the public key in tauri.conf.json before installing it.

use std::time::Duration;

use tauri::{AppHandle, Manager};
use tauri_plugin_notification::NotificationExt;
use tauri_plugin_updater::UpdaterExt;

use crate::{refresh_menu, text::t, Shared};

const FIRST_CHECK: Duration = Duration::from_secs(10);
const CHECK_EVERY: Duration = Duration::from_secs(6 * 60 * 60);

/// What the menu's update item says, and what clicking it does.
#[derive(Default, Clone, PartialEq, Debug)]
pub enum State {
    #[default]
    Idle,
    Checking,
    Latest,
    Available(String),
    Installing,
    CheckFailed,
    InstallFailed(String),
}

impl State {
    pub fn label(&self, lang: &str) -> String {
        let ko = lang == "ko";
        match self {
            State::Idle => t(lang, "updateCheck").into(),
            State::Checking => t(lang, "updateChecking").into(),
            State::Latest => t(lang, "updateLatest").into(),
            State::Available(v) if ko => format!("v{v}(으)로 업데이트하고 다시 시작"),
            State::Available(v) => format!("Update to v{v} and Restart"),
            State::Installing => t(lang, "updateInstalling").into(),
            State::CheckFailed => t(lang, "updateCheckFailed").into(),
            State::InstallFailed(_) => t(lang, "updateInstallFailed").into(),
        }
    }

    /// While true, the item can't be clicked.
    pub fn busy(&self) -> bool {
        matches!(self, State::Checking | State::Installing)
    }

    fn installs(&self) -> bool {
        matches!(self, State::Available(_) | State::InstallFailed(_))
    }
}

/// Check now and then for as long as the app runs.
pub fn start(app: AppHandle) {
    if tauri::is_dev() {
        return;
    }
    tauri::async_runtime::spawn(async move {
        tokio::time::sleep(FIRST_CHECK).await;
        loop {
            check(&app, false).await;
            tokio::time::sleep(CHECK_EVERY).await;
        }
    });
}

/// The menu item was clicked: install the version that was found, or look for one.
pub fn clicked(app: &AppHandle) {
    let app = app.clone();
    tauri::async_runtime::spawn(async move {
        let installs = app.state::<Shared>().core.lock().unwrap().update.installs();
        if installs {
            install(&app).await;
        } else {
            check(&app, true).await;
        }
    });
}

fn set(app: &AppHandle, state: State) {
    app.state::<Shared>().core.lock().unwrap().update = state;
    refresh_menu(app);
}

/// Move to `next` unless a check or an install is already going on. Returns the state before.
fn begin(app: &AppHandle, next: State) -> Option<State> {
    let before = {
        let shared = app.state::<Shared>();
        let mut core = shared.core.lock().unwrap();
        if core.update.busy() {
            return None;
        }
        std::mem::replace(&mut core.update, next)
    };
    refresh_menu(app);
    Some(before)
}

async fn find(app: &AppHandle) -> tauri_plugin_updater::Result<Option<tauri_plugin_updater::Update>> {
    app.updater()?.check().await
}

/// Look for a new version. A check nobody asked for keeps quiet when it fails or finds nothing.
async fn check(app: &AppHandle, asked: bool) {
    let Some(before) = begin(app, State::Checking) else { return };
    match find(app).await {
        Ok(Some(u)) => {
            let found = State::Available(u.version);
            if !asked && before != found {
                announce(app, &found);
            }
            set(app, found);
        }
        Ok(None) => set(app, if asked { State::Latest } else { State::Idle }),
        Err(_) => set(app, if asked { State::CheckFailed } else { before }),
    }
}

async fn install(app: &AppHandle) {
    let Some(before) = begin(app, State::Installing) else { return };
    let version = match before {
        State::Available(v) | State::InstallFailed(v) => v,
        _ => String::new(),
    };
    // ask again rather than keep the first answer: a newer version may be out by now
    match find(app).await {
        Ok(Some(u)) => match u.download_and_install(|_, _| {}, || {}).await {
            // on Windows the installer has already closed the app; it starts the new one itself
            Ok(()) => app.restart(),
            Err(_) => set(app, State::InstallFailed(version)),
        },
        Ok(None) => set(app, State::Latest),
        Err(_) => set(app, State::InstallFailed(version)),
    }
}

fn announce(app: &AppHandle, found: &State) {
    let State::Available(version) = found else { return };
    let lang = app.state::<Shared>().core.lock().unwrap().settings.lang.clone();
    let title = format!("Corner Basket v{version}");
    let _ = app.notification().builder().title(title).body(t(&lang, "updateFound")).show();
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_a_found_version_installs() {
        for s in [State::Idle, State::Checking, State::Latest, State::Installing, State::CheckFailed] {
            assert!(!s.installs(), "{s:?}");
        }
        assert!(State::Available("1.0.0".into()).installs());
        assert!(State::InstallFailed("1.0.0".into()).installs());
        assert!(State::Installing.busy() && State::Checking.busy() && !State::Idle.busy());
    }

    #[test]
    fn every_label_is_translated() {
        for s in [State::Idle, State::Checking, State::Latest, State::Installing, State::CheckFailed, State::InstallFailed("1".into())] {
            for lang in ["ko", "en"] {
                assert!(!s.label(lang).starts_with("update"), "{s:?} {lang}");
            }
        }
    }
}
