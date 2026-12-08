use tauri::Manager;
use tauri_plugin_global_shortcut::{GlobalShortcutExt, ShortcutState};

use crate::audio::AudioCommand;
use crate::state::AppState;

pub(crate) fn setup(app: &tauri::App) {
    let audio_for_shortcuts = app.state::<AppState>().audio.clone();
    let gs = app.global_shortcut();

    let media_keys: &[(&str, AudioCommand)] = &[
        ("MediaPlayPause", AudioCommand::TogglePlayPause),
        ("MediaTrackNext", AudioCommand::SkipNext),
        ("MediaTrackPrev", AudioCommand::SkipPrevious),
    ];

    let mut registered = 0u32;
    for (key_name, command) in media_keys {
        let audio = audio_for_shortcuts.clone();
        let cmd = command.clone();
        let name = *key_name;
        match gs.on_shortcut(*key_name, move |_app, _shortcut, event| {
            tracing::debug!("Media key event: {} state={:?}", name, event.state);
            if event.state == ShortcutState::Pressed
                && let Ok(guard) = audio.try_read()
                && let Some(handle) = guard.as_ref()
            {
                let _ = handle.send(cmd.clone());
            }
        }) {
            Ok(()) => {
                tracing::info!("Registered media key: {}", key_name);
                registered += 1;
            }
            Err(e) => tracing::warn!(
                "Failed to register {} media key (Accessibility permission may be required): {}",
                key_name,
                e,
            ),
        }
    }

    if registered == media_keys.len() as u32 {
        tracing::info!("All media key shortcuts registered");
    } else {
        tracing::warn!(
            "Only {}/{} media key shortcuts registered. \
             On macOS, grant Accessibility permission to Bragi in \
             System Settings > Privacy & Security > Accessibility",
            registered,
            media_keys.len(),
        );
    }
}
