//! The macOS menu bar, and what every menu item does. The events of this menu
//! and the tray's arrive in one listener, [`handle_menu_event`]. "Settings…"
//! and "Quit" are the desktop shell's own.

use tauri::menu::{MenuItem, PredefinedMenuItem, Submenu};
use tauri::{AppHandle, Emitter};
use tauri_plugin_opener::OpenerExt;

use crate::audio::AudioCommand;
use crate::{commands, tray, window};

pub(crate) mod ids {
    pub const PLAY_PAUSE: &str = "play-pause";
    pub const NEXT: &str = "next";
    pub const PREVIOUS: &str = "previous";
    pub const SHOW_WINDOW: &str = "show-window";
    pub const FIND: &str = "find";
    pub const COLUMN_BROWSER: &str = "column-browser";
    pub const UP_NEXT: &str = "up-next";
    pub const MINI_PLAYER: &str = "mini-player";
    pub const SHOW_PLAYING: &str = "show-playing";
    pub const ZOOM_IN: &str = "zoom-in";
    pub const ZOOM_OUT: &str = "zoom-out";
    pub const ZOOM_RESET: &str = "zoom-reset";
    pub const GITHUB: &str = "github";
}

const GITHUB_URL: &str = "https://github.com/radar-hooves/bragi";

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Action {
    PlayPause,
    Next,
    Previous,
    ShowWindow,
    MiniPlayer,
    /// Bring the player forward, then send `menu-command` to it.
    InPlayer(&'static str),
    /// Send `menu-command` without raising anything.
    Command(&'static str),
    GitHub,
}

fn action(id: &str) -> Option<Action> {
    Some(match id {
        ids::PLAY_PAUSE => Action::PlayPause,
        ids::NEXT => Action::Next,
        ids::PREVIOUS => Action::Previous,
        ids::SHOW_WINDOW => Action::ShowWindow,
        ids::MINI_PLAYER => Action::MiniPlayer,
        ids::FIND => Action::InPlayer("find"),
        ids::COLUMN_BROWSER => Action::InPlayer("column-browser"),
        ids::UP_NEXT => Action::InPlayer("up-next"),
        ids::SHOW_PLAYING => Action::InPlayer("show-playing"),
        ids::ZOOM_IN => Action::Command("zoom-in"),
        ids::ZOOM_OUT => Action::Command("zoom-out"),
        ids::ZOOM_RESET => Action::Command("zoom-reset"),
        ids::GITHUB => Action::GitHub,
        _ => return None,
    })
}

/// Set the menu bar. A no-op away from macOS.
pub(crate) fn bar(app: &AppHandle) -> tauri::Result<()> {
    let item =
        |id: &str, text: &str, key: Option<&str>| MenuItem::with_id(app, id, text, true, key);
    let find = item(ids::FIND, "Find…", Some("CmdOrCtrl+F"))?;
    let column_browser = item(ids::COLUMN_BROWSER, "Column Browser", Some("CmdOrCtrl+B"))?;
    let up_next = item(ids::UP_NEXT, "Up Next", Some("CmdOrCtrl+U"))?;
    let mini_player = item(ids::MINI_PLAYER, "MiniPlayer", Some("CmdOrCtrl+Shift+M"))?;
    let separator = PredefinedMenuItem::separator(app)?;
    let zoom_in = item(ids::ZOOM_IN, "Zoom In", Some("CmdOrCtrl+="))?;
    let zoom_out = item(ids::ZOOM_OUT, "Zoom Out", Some("CmdOrCtrl+-"))?;
    let zoom_reset = item(ids::ZOOM_RESET, "Actual Size", Some("CmdOrCtrl+0"))?;
    // No accelerators on the transport: a bare Space would break typing.
    let controls = Submenu::with_items(
        app,
        "Controls",
        true,
        &[
            &item(ids::PLAY_PAUSE, "Play/Pause", None)?,
            &item(ids::NEXT, "Next", None)?,
            &item(ids::PREVIOUS, "Previous", None)?,
            &PredefinedMenuItem::separator(app)?,
            &item(
                ids::SHOW_PLAYING,
                "Show Playing Track in Library",
                Some("CmdOrCtrl+L"),
            )?,
        ],
    )?;
    let github = item(ids::GITHUB, "Bragi on GitHub", None)?;

    desktop_shell::menus::bar(
        app,
        &desktop_shell::menus::Bar {
            edit: &[&find],
            view: &[
                &column_browser,
                &up_next,
                &mini_player,
                &separator,
                &zoom_in,
                &zoom_out,
                &zoom_reset,
            ],
            menus: &[&controls],
            help: &[&github],
            ..Default::default()
        },
    )
}

/// Handle a click in the menu bar or the tray menu. Other ids are the desktop
/// shell's.
pub(crate) fn handle_menu_event(app: &AppHandle, id: &str) {
    let Some(action) = action(id) else {
        return;
    };
    match action {
        Action::PlayPause => tray::send_audio_command(app, AudioCommand::TogglePlayPause),
        Action::Next => tray::send_audio_command(app, AudioCommand::SkipNext),
        Action::Previous => tray::send_audio_command(app, AudioCommand::SkipPrevious),
        Action::ShowWindow => window::show_active(app),
        Action::MiniPlayer => {
            // Off the event handler: building a window inside one deadlocks on Windows.
            let app = app.clone();
            tauri::async_runtime::spawn(async move {
                if let Err(e) = commands::toggle_mini(&app) {
                    tracing::error!("Failed to toggle the MiniPlayer: {}", e);
                }
            });
        }
        Action::InPlayer(command) => {
            // Closes the MiniPlayer if it is open, and shows `main` either way.
            commands::close_mini_player_inner(app);
            send_command(app, command);
        }
        Action::Command(command) => send_command(app, command),
        Action::GitHub => {
            if let Err(e) = app.opener().open_url(GITHUB_URL, None::<&str>) {
                tracing::warn!("Failed to open {}: {}", GITHUB_URL, e);
            }
        }
    }
}

fn send_command(app: &AppHandle, command: &str) {
    if let Err(e) = app.emit_to(window::MAIN_LABEL, "menu-command", command) {
        tracing::warn!("Failed to emit menu-command: {}", e);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::HashSet;

    const EXPECTED: [(&str, Action); 13] = [
        (ids::PLAY_PAUSE, Action::PlayPause),
        (ids::NEXT, Action::Next),
        (ids::PREVIOUS, Action::Previous),
        (ids::SHOW_WINDOW, Action::ShowWindow),
        (ids::MINI_PLAYER, Action::MiniPlayer),
        (ids::FIND, Action::InPlayer("find")),
        (ids::COLUMN_BROWSER, Action::InPlayer("column-browser")),
        (ids::UP_NEXT, Action::InPlayer("up-next")),
        (ids::SHOW_PLAYING, Action::InPlayer("show-playing")),
        (ids::ZOOM_IN, Action::Command("zoom-in")),
        (ids::ZOOM_OUT, Action::Command("zoom-out")),
        (ids::ZOOM_RESET, Action::Command("zoom-reset")),
        (ids::GITHUB, Action::GitHub),
    ];

    #[test]
    fn every_menu_id_maps_to_its_action() {
        for (id, expected) in EXPECTED {
            assert_eq!(action(id), Some(expected), "{id}");
        }
        assert_eq!(action("desktop-shell.settings"), None);
    }

    #[test]
    fn menu_ids_are_unique() {
        let unique: HashSet<&str> = EXPECTED.iter().map(|(id, _)| *id).collect();
        assert_eq!(unique.len(), EXPECTED.len());
    }
}
