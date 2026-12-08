//! Native system media controls.

#[cfg(target_os = "linux")]
#[path = "media_keys/linux.rs"]
mod platform;
#[cfg(target_os = "macos")]
#[path = "media_keys/macos.rs"]
mod platform;
#[cfg(windows)]
#[path = "media_keys/windows.rs"]
mod platform;

pub(crate) use platform::setup;
#[cfg(windows)]
pub(crate) use platform::shutdown;

#[cfg(any(target_os = "macos", windows))]
pub(crate) fn update_now_playing(app: &tauri::AppHandle, event: &crate::audio::AudioEvent) {
    use crate::{audio::AudioEvent, state::AppState};
    use tauri::Manager;

    if let AudioEvent::StateChanged {
        current_track,
        is_playing,
        current_time_ms,
        duration_ms,
        ..
    } = event
    {
        let artwork_path = current_track.as_ref().and_then(|t| {
            app.try_state::<AppState>().and_then(|s| {
                crate::artwork::cached_artwork_path(&s.artwork_cache_dir, &t.album_jellyfin_id)
            })
        });
        platform::update(
            app,
            current_track.as_ref(),
            *is_playing,
            *current_time_ms,
            *duration_ms,
            artwork_path.as_deref(),
        );
    }
}
