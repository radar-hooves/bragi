//! Windows SMTC integration through souvlaki's maintained WinRT backend.

use std::{
    ffi::c_void,
    path::Path,
    sync::{Arc, Mutex},
    time::Duration,
};

use souvlaki::{
    MediaControlEvent, MediaControls, MediaMetadata, MediaPlayback, MediaPosition, PlatformConfig,
};
use tauri::Manager;
use tokio::sync::RwLock;

use crate::audio::{AudioCommand, AudioEngineHandle};
use crate::state::AppState;

pub(crate) fn setup(app: &tauri::App) {
    let result = app
        .get_webview_window(crate::window::MAIN_LABEL)
        .ok_or_else(|| "Main window unavailable".to_string())
        .and_then(|window| window.hwnd().map_err(|error| error.to_string()))
        .and_then(|hwnd| {
            register_media_commands(app.state::<AppState>().audio.clone(), hwnd.0.cast())
        });
    match result {
        Ok(handle) => {
            app.manage(handle);
        }
        Err(error) => tracing::warn!(%error, "Failed to register Windows media controls"),
    }
}

pub(super) fn update(
    app: &tauri::AppHandle,
    track: Option<&crate::models::Track>,
    is_playing: bool,
    elapsed_ms: u64,
    duration_ms: u64,
    artwork_path: Option<&Path>,
) {
    if let Some(handle) = app.try_state::<MediaKeyHandle>()
        && let Err(error) =
            handle.update_now_playing(track, is_playing, elapsed_ms, duration_ms, artwork_path)
    {
        tracing::warn!(%error, "Failed to update Windows media controls");
    }
}

pub(crate) fn shutdown(app: &tauri::AppHandle) {
    if let Some(handle) = app.try_state::<MediaKeyHandle>()
        && let Err(error) = handle.shutdown()
    {
        tracing::warn!(%error, "Failed to unregister Windows media controls");
    }
}

/// Keeps SMTC registration alive while the main window is hidden to the tray.
struct MediaKeyHandle(Mutex<MediaControls>);

fn register_media_commands(
    audio: Arc<RwLock<Option<AudioEngineHandle>>>,
    hwnd: *mut c_void,
) -> Result<MediaKeyHandle, String> {
    if hwnd.is_null() {
        return Err("SMTC requires the main window handle".into());
    }
    let mut controls = MediaControls::new(PlatformConfig {
        display_name: "Bragi",
        dbus_name: "bragi",
        hwnd: Some(hwnd),
    })
    .map_err(|error| error.to_string())?;
    controls
        .attach(move |event| {
            let Some(command) = audio_command(event) else {
                return;
            };
            let audio = audio.clone();
            // WinRT delivers on a background thread. Queue behind a state writer
            // rather than dropping a hardware key when try_read would fail.
            tauri::async_runtime::spawn(async move {
                if let Some(handle) = audio.read().await.as_ref()
                    && let Err(error) = handle.send(command)
                {
                    tracing::warn!(%error, "Failed to deliver Windows media command");
                }
            });
        })
        .map_err(|error| error.to_string())?;
    controls
        .set_playback(MediaPlayback::Stopped)
        .map_err(|error| error.to_string())?;
    Ok(MediaKeyHandle(Mutex::new(controls)))
}

fn audio_command(event: MediaControlEvent) -> Option<AudioCommand> {
    match event {
        MediaControlEvent::Play => Some(AudioCommand::Resume),
        MediaControlEvent::Pause => Some(AudioCommand::Pause),
        MediaControlEvent::Toggle => Some(AudioCommand::TogglePlayPause),
        MediaControlEvent::Next => Some(AudioCommand::SkipNext),
        MediaControlEvent::Previous => Some(AudioCommand::SkipPrevious),
        MediaControlEvent::Stop => Some(AudioCommand::Stop),
        MediaControlEvent::SetPosition(MediaPosition(position)) => Some(AudioCommand::Seek(
            position.as_millis().min(u64::MAX as u128) as u64,
        )),
        _ => None,
    }
}

impl MediaKeyHandle {
    fn update_now_playing(
        &self,
        track: Option<&crate::models::Track>,
        is_playing: bool,
        elapsed_ms: u64,
        duration_ms: u64,
        artwork_path: Option<&Path>,
    ) -> Result<(), String> {
        let mut controls = self.0.lock().map_err(|error| error.to_string())?;
        let progress = Some(MediaPosition(Duration::from_millis(elapsed_ms)));
        let playback = match (track, is_playing) {
            (None, _) => MediaPlayback::Stopped,
            (Some(_), true) => MediaPlayback::Playing { progress },
            (Some(_), false) => MediaPlayback::Paused { progress },
        };
        // Commit playback even if artwork cannot be loaded by Windows.
        controls
            .set_playback(playback)
            .map_err(|error| error.to_string())?;
        // Souvlaki's Windows backend expects the literal local path after
        // file:// and opens it with StorageFile, rather than parsing a URL.
        let cover = artwork_path
            .and_then(Path::to_str)
            .map(|path| format!("file://{path}"));
        controls
            .set_metadata(MediaMetadata {
                title: Some(track.map_or("", |track| track.name.as_str())),
                artist: Some(track.map_or("", |track| track.artist_name.as_str())),
                album: Some(track.map_or("", |track| track.album_name.as_str())),
                cover_url: cover.as_deref(),
                duration: Some(Duration::from_millis(duration_ms)),
            })
            .map_err(|error| error.to_string())
    }

    /// Tauri exits without dropping managed state; explicitly disable SMTC.
    fn shutdown(&self) -> Result<(), String> {
        self.0
            .lock()
            .map_err(|error| error.to_string())?
            .detach()
            .map_err(|error| error.to_string())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn system_buttons_map_to_audio_commands() {
        assert!(matches!(
            audio_command(MediaControlEvent::Play),
            Some(AudioCommand::Resume)
        ));
        assert!(matches!(
            audio_command(MediaControlEvent::Pause),
            Some(AudioCommand::Pause)
        ));
        assert!(matches!(
            audio_command(MediaControlEvent::Toggle),
            Some(AudioCommand::TogglePlayPause)
        ));
        assert!(matches!(
            audio_command(MediaControlEvent::Next),
            Some(AudioCommand::SkipNext)
        ));
        assert!(matches!(
            audio_command(MediaControlEvent::Previous),
            Some(AudioCommand::SkipPrevious)
        ));
        assert!(matches!(
            audio_command(MediaControlEvent::SetPosition(MediaPosition(
                Duration::from_millis(1234)
            ))),
            Some(AudioCommand::Seek(1234))
        ));
        assert!(audio_command(MediaControlEvent::OpenUri("ignored".into())).is_none());
    }
}
