//! The tools of the app's MCP server: each is one [`Control`] call. The server
//! itself (loopback, token, the switch) is `tauri-plugin-mcp-server`'s.

use serde::{Deserialize, Serialize};
use tauri::{AppHandle, Emitter, Manager};
use tauri_plugin_mcp_server::ToolError;
use tauri_plugin_mcp_server::rmcp::handler::server::wrapper::Parameters;
use tauri_plugin_mcp_server::rmcp::{self, schemars, tool, tool_handler, tool_router};

use super::{Control, ControlError, Search};
use crate::audio::QueueInsertPosition;
use crate::state::AppState;

/// Tells the window a playlist changed on the server behind its back.
const PLAYLISTS_CHANGED: &str = "playlists-changed";

#[derive(Clone)]
pub(crate) struct Tools {
    app: AppHandle,
}

#[derive(Deserialize, schemars::JsonSchema)]
struct Ids {
    /// Track ids from `search`.
    ids: Vec<String>,
}

#[derive(Deserialize, schemars::JsonSchema)]
struct Enqueue {
    /// Track ids from `search`.
    ids: Vec<String>,
    /// `next` plays them after the current track; `end` adds them last.
    position: QueueInsertPosition,
}

#[derive(Deserialize, schemars::JsonSchema)]
#[serde(rename_all = "camelCase")]
struct Seek {
    /// Where in the current track, in milliseconds.
    position_ms: u64,
}

#[derive(Deserialize, schemars::JsonSchema)]
struct Volume {
    /// 0 to 1.
    volume: f32,
}

#[derive(Deserialize, schemars::JsonSchema)]
struct Duck {
    /// Fraction of the current volume to play at, 0 to 1 (default 0.5).
    level: Option<f32>,
    /// How long before it comes back by itself, up to 120 (default 15).
    seconds: Option<f64>,
}

#[derive(Deserialize, schemars::JsonSchema)]
struct NewPlaylist {
    name: String,
    /// Track ids from `search`; none makes an empty playlist.
    #[serde(default)]
    ids: Vec<String>,
}

#[derive(Deserialize, schemars::JsonSchema)]
struct PlaylistTracks {
    /// A playlist id from `playlists` or `create_playlist`.
    playlist: String,
    /// Track ids from `search`.
    ids: Vec<String>,
}

type Answer = Result<String, ToolError>;

fn answer<T: Serialize>(result: Result<T, ControlError>) -> Answer {
    let value = result.map_err(|error| {
        let code = match error {
            ControlError::Invalid(_) => "invalid",
            ControlError::NotFound(_) => "not_found",
            ControlError::Unavailable(_) => "unavailable",
        };
        ToolError::new(code, error.to_string())
    })?;
    serde_json::to_string(&value).map_err(|e| ToolError::new("unavailable", e.to_string()))
}

impl Tools {
    pub(crate) fn new(app: AppHandle) -> Self {
        Self { app }
    }

    fn control(&self) -> Control {
        Control::new(&self.app.state::<AppState>())
    }

    /// After any attempt at a change, a failed one included.
    fn playlists_changed(&self) {
        if let Err(e) = self.app.emit(PLAYLISTS_CHANGED, ()) {
            tracing::warn!("Failed to announce a playlist change: {e}");
        }
    }
}

#[tool_router]
impl Tools {
    #[tool(
        description = "Search the music library by text, genre, length or tempo; gives the track ids other tools take"
    )]
    async fn search(&self, Parameters(search): Parameters<Search>) -> Answer {
        answer(self.control().search(search))
    }

    #[tool(description = "What is playing: track, position, volume, ducking and what comes next")]
    async fn now_playing(&self) -> Answer {
        answer(self.control().now().await)
    }

    #[tool(description = "The whole play queue")]
    async fn queue(&self) -> Answer {
        answer(self.control().queue().await)
    }

    #[tool(description = "Play these tracks now, in this order")]
    async fn play(&self, Parameters(p): Parameters<Ids>) -> Answer {
        answer(self.control().play(&p.ids).await)
    }

    #[tool(description = "Play tracks next, or add them to the end of the queue")]
    async fn enqueue(&self, Parameters(p): Parameters<Enqueue>) -> Answer {
        answer(self.control().add(&p.ids, p.position).await)
    }

    #[tool(description = "Pause playback")]
    async fn pause(&self) -> Answer {
        answer(self.control().pause().await)
    }

    #[tool(description = "Resume playback")]
    async fn resume(&self) -> Answer {
        answer(self.control().resume().await)
    }

    #[tool(description = "Skip to the next track")]
    async fn next(&self) -> Answer {
        answer(self.control().next().await)
    }

    #[tool(description = "Go back: restarts the track if past its first seconds")]
    async fn previous(&self) -> Answer {
        answer(self.control().previous().await)
    }

    #[tool(description = "Move to a position in the current track")]
    async fn seek(&self, Parameters(p): Parameters<Seek>) -> Answer {
        answer(self.control().seek(p.position_ms).await)
    }

    #[tool(description = "Set the player's volume")]
    async fn set_volume(&self, Parameters(p): Parameters<Volume>) -> Answer {
        answer(self.control().set_volume(p.volume).await)
    }

    #[tool(description = "Lower the music for a spoken voice; it comes back by itself")]
    async fn duck(&self, Parameters(p): Parameters<Duck>) -> Answer {
        answer(self.control().duck(p.level, p.seconds).await)
    }

    #[tool(description = "End a duck early")]
    async fn unduck(&self) -> Answer {
        answer(self.control().unduck().await)
    }

    #[tool(description = "The playlists on the music server")]
    async fn playlists(&self) -> Answer {
        answer(self.control().playlists().await)
    }

    #[tool(
        description = "Make a playlist on the music server, so every player of the library has it"
    )]
    async fn create_playlist(&self, Parameters(p): Parameters<NewPlaylist>) -> Answer {
        let made = self.control().create_playlist(&p.name, &p.ids).await;
        self.playlists_changed();
        answer(made)
    }

    #[tool(
        description = "Append tracks to a playlist; answers with its track count, as a server may skip ones already in it"
    )]
    async fn add_to_playlist(&self, Parameters(p): Parameters<PlaylistTracks>) -> Answer {
        let count = self.control().add_to_playlist(&p.playlist, &p.ids).await;
        self.playlists_changed();
        answer(count)
    }

    #[tool(description = "Make a playlist hold exactly these tracks, in this order")]
    async fn replace_playlist(&self, Parameters(p): Parameters<PlaylistTracks>) -> Answer {
        let count = self.control().replace_playlist(&p.playlist, &p.ids).await;
        self.playlists_changed();
        answer(count)
    }
}

#[tool_handler(name = "bragi")]
impl rmcp::ServerHandler for Tools {}
