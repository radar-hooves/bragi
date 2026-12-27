//! Another program driving the running app: search the library, play, queue,
//! duck and keep playlists. No transport lives here; each call is what one tool
//! of the app's MCP server ([`mcp`]) does.
//!
//! Playback goes to the audio engine, the one owner of the queue, so the
//! window, media keys, tray and scrobbling follow as they do for a click.
//! Every playback call answers with the state after it.

mod mcp;

pub(crate) use mcp::Tools;

use std::sync::Arc;
use std::time::Duration;

use serde::{Deserialize, Serialize};
use tauri_plugin_mcp_server::rmcp::schemars;
use tokio::sync::RwLock;

use crate::audio::{AudioCommand, AudioEngineHandle, QueueInsertPosition};
use crate::commands::playlist_name;
use crate::db::{Database, TrackSearch};
use crate::mediaserver::MediaClient;
use crate::models::{
    Ducked, JellyfinPlaylist, JellyfinPlaylistDetail, PlaybackState, QueueState, Track,
};
use crate::proxy::ProxyHandle;
use crate::state::AppState;

/// Upcoming tracks named in a state; [`Control::queue`] gives the whole queue.
const UPCOMING: usize = 20;
const MAX_IDS: usize = 500;
/// Ids travel in a request's query string, so a playlist is filled in batches.
const PLAYLIST_BATCH: usize = 100;
const DEFAULT_SEARCH_LIMIT: u32 = 50;
const MAX_SEARCH_LIMIT: u32 = 500;
const DEFAULT_DUCK_LEVEL: f32 = 0.5;
const DEFAULT_DUCK_SECONDS: f64 = 15.0;
const MAX_DUCK_SECONDS: f64 = 120.0;

#[derive(Debug, thiserror::Error)]
pub(crate) enum ControlError {
    /// The request itself is wrong.
    #[error("{0}")]
    Invalid(String),
    #[error("{0}")]
    NotFound(String),
    /// Bragi cannot do it just now: still starting, no server, no mpv.
    #[error("{0}")]
    Unavailable(String),
}

type Result<T> = std::result::Result<T, ControlError>;

fn unavailable(error: impl ToString) -> ControlError {
    ControlError::Unavailable(error.to_string())
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct TrackInfo {
    pub(crate) id: String,
    title: String,
    artist: String,
    album: String,
    genre: Option<String>,
    duration_ms: u64,
    /// Absent where the media server supplies no tempo.
    bpm: Option<u32>,
}

impl From<&Track> for TrackInfo {
    fn from(track: &Track) -> Self {
        Self {
            id: track.jellyfin_id.clone(),
            title: track.name.clone(),
            artist: track.artist_name.clone(),
            album: track.album_name.clone(),
            genre: track.genre.clone(),
            duration_ms: track.duration_ms,
            bpm: track.bpm,
        }
    }
}

/// Now playing, and what comes next.
#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct State {
    playing: bool,
    track: Option<TrackInfo>,
    position_ms: u64,
    duration_ms: u64,
    /// The user's volume, 0 to 1.
    volume: f32,
    ducked: Option<Ducked>,
    queue_index: i32,
    queue_length: usize,
    upcoming: Vec<TrackInfo>,
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct Queue {
    current_index: i32,
    tracks: Vec<TrackInfo>,
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct Playlist {
    id: String,
    name: String,
    track_count: u32,
}

/// Each text matches any part, ignoring case; `q` covers title, artist and album.
#[derive(Debug, Default, Deserialize, schemars::JsonSchema)]
#[serde(rename_all = "camelCase", default, deny_unknown_fields)]
pub(crate) struct Search {
    pub(crate) q: Option<String>,
    pub(crate) title: Option<String>,
    pub(crate) artist: Option<String>,
    pub(crate) album: Option<String>,
    pub(crate) genre: Option<String>,
    pub(crate) min_seconds: Option<u32>,
    pub(crate) max_seconds: Option<u32>,
    /// A track whose tempo, half or double falls in the range matches.
    pub(crate) min_bpm: Option<u32>,
    pub(crate) max_bpm: Option<u32>,
    pub(crate) limit: Option<u32>,
    pub(crate) offset: Option<u32>,
}

/// The parts of [`AppState`] the calls work through.
pub(crate) struct Control {
    db: Arc<Database>,
    media: Arc<RwLock<Option<MediaClient>>>,
    proxy: Arc<RwLock<Option<ProxyHandle>>>,
    audio: Arc<RwLock<Option<AudioEngineHandle>>>,
}

impl Control {
    pub(crate) fn new(state: &AppState) -> Self {
        Self {
            db: state.db.clone(),
            media: state.media.clone(),
            proxy: state.proxy.clone(),
            audio: state.audio.clone(),
        }
    }

    pub(crate) fn search(&self, search: Search) -> Result<Vec<TrackInfo>> {
        let found = self
            .db
            .filter_tracks(&TrackSearch {
                q: search.q,
                title: search.title,
                artist: search.artist,
                album: search.album,
                genre: search.genre,
                min_duration_ms: search.min_seconds.map(|s| i64::from(s) * 1000),
                max_duration_ms: search.max_seconds.map(|s| i64::from(s) * 1000),
                min_bpm: search.min_bpm,
                max_bpm: search.max_bpm,
                limit: search
                    .limit
                    .unwrap_or(DEFAULT_SEARCH_LIMIT)
                    .min(MAX_SEARCH_LIMIT),
                offset: search.offset.unwrap_or(0),
            })
            .map_err(unavailable)?;
        Ok(found.iter().map(TrackInfo::from).collect())
    }

    async fn engine(&self) -> Result<AudioEngineHandle> {
        self.audio
            .read()
            .await
            .clone()
            .ok_or_else(|| unavailable("Bragi is still starting"))
    }

    /// The engine answers in the order it was asked, so a snapshot requested
    /// after a command shows that command's effect.
    async fn snapshot(&self) -> Result<(PlaybackState, QueueState)> {
        let (tx, rx) = std::sync::mpsc::channel();
        self.engine()
            .await?
            .send(AudioCommand::QuerySnapshot(tx))
            .map_err(unavailable)?;
        tokio::task::spawn_blocking(move || rx.recv_timeout(Duration::from_secs(10)))
            .await
            .map_err(unavailable)?
            .map_err(|_| unavailable("The audio engine did not answer"))
    }

    pub(crate) async fn now(&self) -> Result<State> {
        let (playback, queue) = self.snapshot().await?;
        let after = usize::try_from(queue.current_index).map_or(0, |i| i + 1);
        Ok(State {
            playing: playback.is_playing,
            track: playback.current_track.as_ref().map(TrackInfo::from),
            position_ms: playback.current_time_ms,
            duration_ms: playback.duration_ms,
            volume: playback.volume,
            ducked: playback.ducked,
            queue_index: queue.current_index,
            queue_length: queue.tracks.len(),
            upcoming: queue
                .tracks
                .iter()
                .skip(after)
                .take(UPCOMING)
                .map(TrackInfo::from)
                .collect(),
        })
    }

    pub(crate) async fn queue(&self) -> Result<Queue> {
        let (_, queue) = self.snapshot().await?;
        Ok(Queue {
            current_index: queue.current_index,
            tracks: queue.tracks.iter().map(TrackInfo::from).collect(),
        })
    }

    async fn send(&self, command: AudioCommand) -> Result<State> {
        self.engine().await?.send(command).map_err(unavailable)?;
        self.now().await
    }

    /// Every id looked up in the active library; one unknown id refuses all.
    fn tracks(&self, ids: &[String]) -> Result<Vec<Track>> {
        if ids.is_empty() || ids.len() > MAX_IDS {
            return Err(ControlError::Invalid(format!("Give 1 to {MAX_IDS} ids")));
        }
        ids.iter()
            .map(|id| {
                self.db
                    .get_track(id)
                    .map_err(unavailable)?
                    .ok_or_else(|| ControlError::NotFound(format!("No track {id}")))
            })
            .collect()
    }

    async fn playable(&self, ids: &[String]) -> Result<Vec<(Track, String)>> {
        let tracks = self.tracks(ids)?;
        crate::commands::stream_urls(&self.media, &self.proxy, tracks)
            .await
            .map_err(unavailable)
    }

    /// Play these now, in this order. As with a click in the window, what the
    /// user queued with Play Next survives, after the first; their shuffle and
    /// repeat settings are not changed.
    pub(crate) async fn play(&self, ids: &[String]) -> Result<State> {
        let tracks = self.playable(ids).await?;
        let state = self
            .send(AudioCommand::PlayContext {
                tracks,
                start_index: 0,
                shuffle: None,
            })
            .await?;
        // The engine drops a command it cannot start mpv for.
        if state.track.as_ref().map(|t| &t.id) != ids.first() {
            return Err(unavailable("Playback did not start"));
        }
        Ok(state)
    }

    /// Play next, or add to the end of the queue.
    pub(crate) async fn add(&self, ids: &[String], position: QueueInsertPosition) -> Result<State> {
        let tracks = self.playable(ids).await?;
        self.send(AudioCommand::AddToQueue { tracks, position })
            .await
    }

    pub(crate) async fn pause(&self) -> Result<State> {
        self.send(AudioCommand::Pause).await
    }

    pub(crate) async fn resume(&self) -> Result<State> {
        self.send(AudioCommand::Resume).await
    }

    pub(crate) async fn next(&self) -> Result<State> {
        self.send(AudioCommand::SkipNext).await
    }

    pub(crate) async fn previous(&self) -> Result<State> {
        self.send(AudioCommand::SkipPrevious).await
    }

    pub(crate) async fn seek(&self, position_ms: u64) -> Result<State> {
        self.send(AudioCommand::Seek(position_ms)).await
    }

    pub(crate) async fn set_volume(&self, volume: f32) -> Result<State> {
        if !(0.0..=1.0).contains(&volume) {
            return Err(ControlError::Invalid("volume is 0 to 1".into()));
        }
        self.send(AudioCommand::SetVolume(volume)).await
    }

    /// Play at `level` times the volume, for a voice to be heard over, and come
    /// back by itself after `seconds`.
    pub(crate) async fn duck(&self, level: Option<f32>, seconds: Option<f64>) -> Result<State> {
        let level = level.unwrap_or(DEFAULT_DUCK_LEVEL);
        let seconds = seconds.unwrap_or(DEFAULT_DUCK_SECONDS);
        if !(0.0..=1.0).contains(&level) || !(seconds > 0.0 && seconds <= MAX_DUCK_SECONDS) {
            return Err(ControlError::Invalid(format!(
                "level is 0 to 1, seconds up to {MAX_DUCK_SECONDS}"
            )));
        }
        self.send(AudioCommand::Duck {
            level,
            duration: Duration::from_secs_f64(seconds),
        })
        .await
    }

    pub(crate) async fn unduck(&self) -> Result<State> {
        self.send(AudioCommand::Unduck).await
    }

    /// The connected server's client, cloned so no lock is held over a request.
    async fn server(&self) -> Result<MediaClient> {
        self.media
            .read()
            .await
            .clone()
            .ok_or_else(|| unavailable("Not connected to a music server"))
    }

    pub(crate) async fn playlists(&self) -> Result<Vec<Playlist>> {
        let found = self
            .server()
            .await?
            .get_playlists()
            .await
            .map_err(unavailable)?;
        Ok(found
            .into_iter()
            .map(|p: JellyfinPlaylist| Playlist {
                id: p.jellyfin_id,
                name: p.name,
                track_count: p.item_count,
            })
            .collect())
    }

    /// Make a playlist on the server, so every player of that library has it.
    pub(crate) async fn create_playlist(&self, name: &str, ids: &[String]) -> Result<Playlist> {
        let name = playlist_name(name).map_err(ControlError::Invalid)?;
        // Refuse bad ids before there is an empty playlist to show for it.
        if !ids.is_empty() {
            self.tracks(ids)?;
        }
        let server = self.server().await?;
        if !ids.is_empty() {
            self.on_server(&server, ids).await?;
        }
        let made = server.create_playlist(&name).await.map_err(unavailable)?;
        let filled = self.fill(&server, &made.jellyfin_id, ids).await?;
        Ok(Playlist {
            id: made.jellyfin_id,
            name: made.name,
            track_count: filled.tracks.len() as u32,
        })
    }

    /// Append to a playlist; answers with its track count.
    pub(crate) async fn add_to_playlist(&self, playlist: &str, ids: &[String]) -> Result<usize> {
        self.tracks(ids)?;
        let server = self.server().await?;
        self.on_server(&server, ids).await?;
        Ok(self.fill(&server, playlist, ids).await?.tracks.len())
    }

    /// Make a playlist hold exactly these, in this order, in one overwrite;
    /// answers with its track count.
    pub(crate) async fn replace_playlist(&self, playlist: &str, ids: &[String]) -> Result<usize> {
        self.tracks(ids)?;
        let server = self.server().await?;
        self.on_server(&server, ids).await?;
        let held = track_ids(&self.held(&server, playlist).await?);
        server
            .set_playlist_tracks(playlist, ids)
            .await
            .map_err(unavailable)?;
        let now = self.held(&server, playlist).await?;
        if track_ids(&now) != ids {
            server
                .set_playlist_tracks(playlist, &held)
                .await
                .map_err(unavailable)?;
            return Err(unavailable(format!(
                "The server took {} of {} tracks and was asked to restore the playlist, so read it before going on",
                now.tracks.len(),
                ids.len()
            )));
        }
        self.keep(&server, &now);
        Ok(now.tracks.len())
    }

    /// Refuse, before anything is written, a track the server has dropped since
    /// the last sync: a Jellyfin given one can re-apply its partial list after
    /// the old one is put back.
    async fn on_server(&self, server: &MediaClient, ids: &[String]) -> Result<()> {
        match server.missing_track(ids).await.map_err(unavailable)? {
            Some(id) => Err(ControlError::NotFound(format!(
                "The server no longer has track {id}; sync the library"
            ))),
            None => Ok(()),
        }
    }

    async fn held(&self, server: &MediaClient, playlist: &str) -> Result<JellyfinPlaylistDetail> {
        server
            .get_playlist_tracks(playlist, false)
            .await
            .map_err(unavailable)
    }

    /// The server's answer, kept for offline browsing.
    fn keep(&self, server: &MediaClient, playlist: &JellyfinPlaylistDetail) {
        if let Err(e) =
            self.db
                .replace_playlist_tracks(&playlist.jellyfin_id, &playlist.tracks, server.kind())
        {
            tracing::warn!("Failed to cache a playlist: {e}");
        }
    }

    /// Add `ids` to a playlist; answers with what it then holds.
    async fn fill(
        &self,
        server: &MediaClient,
        playlist: &str,
        ids: &[String],
    ) -> Result<JellyfinPlaylistDetail> {
        for batch in ids.chunks(PLAYLIST_BATCH) {
            server
                .add_tracks_to_playlist(playlist, batch)
                .await
                .map_err(unavailable)?;
        }
        let now = self.held(server, playlist).await?;
        self.keep(server, &now);
        Ok(now)
    }
}

fn track_ids(playlist: &JellyfinPlaylistDetail) -> Vec<String> {
    playlist
        .tracks
        .iter()
        .map(|t| t.jellyfin_id.clone())
        .collect()
}

#[cfg(test)]
mod tests {
    use std::sync::Mutex;

    use axum::extract::{Query, State as Held};
    use axum::http::StatusCode;
    use axum::routing::{get, post};
    use axum::{Json, Router};
    use serde_json::{Value, json};

    use super::*;
    use crate::db::CachedTrack;
    use crate::jellyfin::{JellyfinClient, JellyfinCredentials};
    use crate::mediaserver::ServerKind;

    fn row(id: &str, name: &str, seconds: u64, bpm: Option<u32>) -> CachedTrack {
        CachedTrack {
            jellyfin_id: id.into(),
            track_mbid: None,
            artist_mbid: None,
            release_mbid: None,
            name: name.into(),
            artist_name: Some("Artist".into()),
            album_jellyfin_id: None,
            track_number: Some(1),
            disc_number: Some(1),
            duration_ms: Some(seconds * 1000),
            genre: Some("Rock".into()),
            artwork_url: None,
            cached_file_path: None,
            file_size_bytes: None,
            normalization_gain_db: None,
            server_play_count: None,
            bpm,
        }
    }

    fn control(media: Option<MediaClient>) -> Control {
        let db = Database::open_in_memory().expect("database");
        let rows = [
            row("a", "100% Cotton", 100, Some(85)),
            row("b", "Bravo", 200, Some(170)),
            row("c", "Charlie", 300, Some(120)),
            row("d", "Delta", 400, None),
            row("refused", "Refused by the server", 500, None),
            row("gone", "Deleted on the server", 600, None),
        ];
        db.upsert_tracks(&rows, ServerKind::Jellyfin, None)
            .expect("tracks");
        Control::new(&AppState::assemble(db, std::env::temp_dir(), media, None))
    }

    fn ids(control: &Control, search: Search) -> String {
        let found = control.search(search).expect("search");
        found.into_iter().map(|t| t.id).collect()
    }

    #[test]
    fn search_filters_by_text_length_and_tempo_in_half_and_double() {
        let control = control(None);
        let text = |text: &str| Some(text.to_string());
        assert_eq!(ids(&control, Search::default()), "abcdgonerefused");
        assert_eq!(
            ids(
                &control,
                Search {
                    title: text("%"),
                    ..Search::default()
                }
            ),
            "a",
            "a typed % is literal"
        );
        assert_eq!(
            ids(
                &control,
                Search {
                    genre: text("rock"),
                    min_seconds: Some(300),
                    ..Search::default()
                }
            ),
            "cdgonerefused"
        );
        for (min, max) in [(80, 90), (165, 175)] {
            let cadence = Search {
                min_bpm: Some(min),
                max_bpm: Some(max),
                ..Search::default()
            };
            assert_eq!(ids(&control, cadence), "ab", "{min} to {max}");
        }
        let slow = Search {
            max_bpm: Some(60),
            ..Search::default()
        };
        assert_eq!(ids(&control, slow), "ac", "half of 85 and of 120");
    }

    #[tokio::test]
    async fn bad_requests_are_refused_before_anything_happens() {
        let control = control(None);
        let unknown = control.play(&["nope".into()]).await;
        assert!(matches!(unknown, Err(ControlError::NotFound(_))));
        let nothing = control.play(&[]).await;
        assert!(matches!(nothing, Err(ControlError::Invalid(_))));
        let loud = control.set_volume(1.5).await;
        assert!(matches!(loud, Err(ControlError::Invalid(_))));
        let forever = control.duck(None, Some(3600.0)).await;
        assert!(matches!(forever, Err(ControlError::Invalid(_))));
        let early = control.now().await;
        assert!(
            matches!(early, Err(ControlError::Unavailable(_))),
            "no engine yet"
        );
    }

    /// Entries of the one playlist, as (entry id, track id).
    type Entries = Arc<Mutex<Vec<(u32, String)>>>;

    /// Enough of Jellyfin's playlist API to hold one playlist.
    async fn fake_jellyfin() -> (MediaClient, Entries) {
        let entries: Entries = Arc::default();
        let next = Arc::new(Mutex::new(0u32));
        let router = Router::new()
            .route("/Playlists", post(|| async { Json(json!({ "Id": "list" })) }))
            .route(
                "/Users/user/Items",
                get(
                    |Query(query): Query<std::collections::HashMap<String, String>>| async move {
                        let items: Vec<Value> = query["Ids"]
                            .split(',')
                            .filter(|id| *id != "gone")
                            .map(|id| json!({ "Id": id, "Name": id, "Type": "Audio" }))
                            .collect();
                        Json(json!({ "Items": items, "TotalRecordCount": items.len() }))
                    },
                ),
            )
            .route(
                "/Playlists/list",
                post(
                    |Held((entries, next)): Held<(Entries, Arc<Mutex<u32>>)>,
                     Json(body): Json<Value>| async move {
                        let mut next = next.lock().expect("lock");
                        let mut entries = entries.lock().expect("lock");
                        entries.clear();
                        for id in body["Ids"].as_array().expect("ids") {
                            let id = id.as_str().expect("id");
                            if id != "refused" {
                                *next += 1;
                                entries.push((*next, id.to_string()));
                            }
                        }
                        StatusCode::NO_CONTENT
                    },
                ),
            )
            .route(
                "/Playlists/list/Items",
                get(|Held((entries, _)): Held<(Entries, Arc<Mutex<u32>>)>| async move {
                    let items: Vec<Value> = entries
                        .lock()
                        .expect("lock")
                        .iter()
                        .map(|(entry, id)| {
                            json!({ "Id": id, "Name": id, "Type": "Audio",
                                    "PlaylistItemId": entry.to_string() })
                        })
                        .collect();
                    Json(json!({ "Items": items, "TotalRecordCount": items.len() }))
                })
                .post(
                    |Held((entries, next)): Held<(Entries, Arc<Mutex<u32>>)>,
                     Query(query): Query<std::collections::HashMap<String, String>>| async move {
                        let mut next = next.lock().expect("lock");
                        for id in query["Ids"].split(',') {
                            *next += 1;
                            entries.lock().expect("lock").push((*next, id.to_string()));
                        }
                        StatusCode::NO_CONTENT
                    },
                ),
            )
            .with_state((entries.clone(), next));
        let listener = tokio::net::TcpListener::bind("127.0.0.1:0")
            .await
            .expect("bind");
        let address = listener.local_addr().expect("address");
        tokio::spawn(async move { axum::serve(listener, router).await });
        let client = JellyfinClient::from_credentials(&JellyfinCredentials {
            server_url: format!("http://{address}"),
            api_key: "test".into(),
            user_id: "user".into(),
        })
        .expect("client");
        (MediaClient::Jellyfin(client), entries)
    }

    #[tokio::test]
    async fn a_playlist_is_created_filled_and_replaced_on_the_server() {
        let (server, entries) = fake_jellyfin().await;
        let control = control(Some(server));
        let held = || -> String {
            entries
                .lock()
                .expect("lock")
                .iter()
                .map(|(_, id)| id.clone())
                .collect()
        };
        let list = |ids: &str| ids.chars().map(String::from).collect::<Vec<_>>();

        let made = control
            .create_playlist(" Workout ", &list("ab"))
            .await
            .expect("create");
        assert_eq!((made.name.as_str(), made.track_count), ("Workout", 2));
        assert_eq!(
            control
                .add_to_playlist(&made.id, &list("c"))
                .await
                .expect("add"),
            3
        );
        assert_eq!(held(), "abc");
        assert_eq!(
            control
                .replace_playlist(&made.id, &list("db"))
                .await
                .expect("replace"),
            2
        );
        assert_eq!(held(), "db");

        let unknown = control.replace_playlist(&made.id, &list("z")).await;
        assert!(matches!(unknown, Err(ControlError::NotFound(_))));
        assert_eq!(held(), "db", "a bad id empties nothing");

        let refused = control
            .replace_playlist(&made.id, &["a".into(), "refused".into()])
            .await;
        assert!(matches!(refused, Err(ControlError::Unavailable(_))));
        assert_eq!(
            held(),
            "db",
            "a track the server drops leaves the playlist as it was"
        );
    }
}
