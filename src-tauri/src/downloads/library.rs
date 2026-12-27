//! "Keep whole library offline": every library track downloaded, kept in step
//! with the server by the background sync tick.
//!
//! The download path never evicts (a full cache refuses a download), so while
//! this is on `cache_has_room` ignores the cap and nothing is ever evicted.

use std::collections::HashMap;
use std::path::Path;

use serde::Serialize;

use crate::db::{Database, keys};
use crate::error::AppError;
use crate::state::AppState;

use super::types::{DownloadRequest, DownloadStatus};

/// On unless the user switched it off.
pub fn keep_library_offline(db: &Database) -> bool {
    db.get_setting(keys::KEEP_LIBRARY_OFFLINE)
        .ok()
        .flatten()
        .is_none_or(|v| v != "false")
}

/// Free bytes on the volume holding `path`.
pub fn free_disk_bytes(path: &Path) -> Result<u64, AppError> {
    fs4::available_space(path).map_err(|error| {
        AppError::InvalidOperation(format!("Could not read free disk space: {error}"))
    })
}

/// What downloading the rest of the library needs, against the disk.
#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct OfflineFit {
    pub needed_bytes: u64,
    pub free_bytes: u64,
}

impl OfflineFit {
    pub fn fits(&self) -> bool {
        self.needed_bytes <= self.free_bytes
    }
}

pub fn offline_fit(db: &Database, dir: &Path) -> Result<OfflineFit, AppError> {
    Ok(OfflineFit {
        needed_bytes: db.get_undownloaded_bytes()?,
        free_bytes: free_disk_bytes(dir)?,
    })
}

/// Queue every library track not yet downloaded, when the setting is on, the
/// physical network is unmetered, the queue has drained and the rest fits on
/// disk. Cheap when there is nothing to do, so the scheduler calls it each tick.
pub async fn queue_missing(state: &AppState) {
    if !keep_library_offline(&state.db) || !crate::network::is_unmetered() {
        return;
    }
    let Ok(manager) = state.get_download_manager().await else {
        return;
    };
    let busy = manager.get_queue().await.map_or(true, |queue| {
        queue.iter().any(|d| {
            matches!(
                d.status,
                DownloadStatus::Pending | DownloadStatus::Downloading
            )
        })
    });
    if busy {
        return;
    }
    match offline_fit(&state.db, &state.artwork_cache_dir) {
        Ok(fit) if !fit.fits() => {
            tracing::warn!(
                "Keep library offline: needs {} bytes, {} free; not downloading",
                fit.needed_bytes,
                fit.free_bytes
            );
            return;
        }
        Ok(_) => {}
        Err(e) => {
            tracing::warn!("Keep library offline: {e}");
            return;
        }
    }
    let Ok(missing) = state.db.get_undownloaded_tracks() else {
        return;
    };
    let mut by_album: HashMap<String, Vec<DownloadRequest>> = HashMap::new();
    for (track_id, track_name, artist_name, album_id) in missing {
        by_album
            .entry(album_id.clone())
            .or_default()
            .push(DownloadRequest {
                track_id,
                track_name,
                artist_name,
                album_id: Some(album_id),
            });
    }
    for (album_id, tracks) in by_album {
        if let Err(e) = manager.queue_album(album_id, tracks).await {
            tracing::warn!("Keep library offline: {e}");
            return;
        }
    }
}

/// Delete the downloaded files of tracks the server no longer has, before the
/// sync's stale cleanup drops their rows and orphans the files.
pub async fn remove_stale_files(db: &Database, since: i64, source: &str) {
    let Ok(stale) = db.get_stale_cached_files(since, source) else {
        return;
    };
    for (track_id, path) in stale {
        if let Err(e) = super::worker::delete_cached_file(&std::path::PathBuf::from(&path)).await {
            tracing::warn!("Could not delete downloaded file of removed track {track_id}: {e}");
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::db::{CachedAlbum, CachedTrack};
    use crate::mediaserver::ServerKind;

    const ALBUM_ID: &str = "album123456789012345678901234567";

    fn seed(db: &Database, tracks: &[(&str, Option<&str>, Option<u64>)], stamp: i64) {
        db.upsert_album(
            &CachedAlbum {
                jellyfin_id: ALBUM_ID.to_string(),
                release_mbid: None,
                name: "Album".to_string(),
                artist_name: None,
                artist_jellyfin_id: None,
                year: None,
                genre: None,
                artwork_url: None,
                track_count: None,
                duration_ms: None,
                date_created: None,
            },
            ServerKind::Jellyfin,
            Some(stamp),
        )
        .unwrap();
        let cached: Vec<CachedTrack> = tracks
            .iter()
            .map(|(id, path, size)| CachedTrack {
                bpm: None,
                jellyfin_id: id.to_string(),
                track_mbid: None,
                artist_mbid: None,
                release_mbid: None,
                name: id.to_string(),
                artist_name: Some("Artist".to_string()),
                album_jellyfin_id: Some(ALBUM_ID.to_string()),
                track_number: None,
                disc_number: None,
                duration_ms: None,
                genre: None,
                artwork_url: None,
                cached_file_path: path.map(String::from),
                file_size_bytes: *size,
                normalization_gain_db: None,
                server_play_count: None,
            })
            .collect();
        db.upsert_tracks(&cached, ServerKind::Jellyfin, Some(stamp))
            .unwrap();
    }

    #[test]
    fn undownloaded_bytes_uses_server_sizes_and_the_average_for_unsized() {
        let db = Database::open_in_memory().unwrap();
        seed(
            &db,
            &[
                ("t1000000000000000000000000000001", None, Some(100)),
                ("t1000000000000000000000000000002", None, Some(300)),
                ("t1000000000000000000000000000003", None, None),
                (
                    "t1000000000000000000000000000004",
                    Some("/x/4.flac"),
                    Some(999),
                ),
            ],
            10,
        );

        assert_eq!(db.get_undownloaded_bytes().unwrap(), 100 + 300 + 200);
        assert_eq!(db.get_undownloaded_tracks().unwrap().len(), 3);
    }

    #[test]
    fn stale_cached_files_are_the_unsynced_downloads_only() {
        let db = Database::open_in_memory().unwrap();
        seed(
            &db,
            &[
                (
                    "t1000000000000000000000000000001",
                    Some("/x/1.flac"),
                    Some(1),
                ),
                ("t1000000000000000000000000000002", None, Some(1)),
            ],
            10,
        );

        assert!(
            db.get_stale_cached_files(10, "jellyfin")
                .unwrap()
                .is_empty()
        );
        assert_eq!(
            db.get_stale_cached_files(11, "jellyfin").unwrap(),
            vec![(
                "t1000000000000000000000000000001".to_string(),
                "/x/1.flac".to_string()
            )]
        );
    }

    #[test]
    fn keep_library_offline_is_on_until_switched_off() {
        let db = Database::open_in_memory().unwrap();
        assert!(keep_library_offline(&db));
        db.set_setting(keys::KEEP_LIBRARY_OFFLINE, "false").unwrap();
        assert!(!keep_library_offline(&db));
        db.set_setting(keys::KEEP_LIBRARY_OFFLINE, "true").unwrap();
        assert!(keep_library_offline(&db));
    }

    #[test]
    fn free_disk_bytes_reads_the_volume() {
        assert!(free_disk_bytes(&std::env::temp_dir()).unwrap() > 0);
    }

    /// The monitor starts and answers (the real answer depends on the link).
    #[cfg(target_os = "macos")]
    #[test]
    fn network_monitor_starts_and_answers() {
        let _ = crate::network::is_unmetered();
        std::thread::sleep(std::time::Duration::from_millis(500));
        eprintln!("unmetered = {}", crate::network::is_unmetered());
    }
}
