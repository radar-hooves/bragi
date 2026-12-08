//! mpv process lifecycle management.
//!
//! Spawning, connecting, and configuring the mpv subprocess.

use std::path::{Path, PathBuf};
use std::process::Command;

use std::sync::OnceLock;
use std::thread;
use std::time::{Duration, Instant};

use super::mpv_ipc::MpvIpc;

#[cfg(unix)]
#[path = "mpv_process/unix.rs"]
mod platform;
#[cfg(windows)]
#[path = "mpv_process/windows.rs"]
mod platform;

#[cfg(windows)]
pub(crate) use platform::set_resource_dir;
pub(crate) use platform::{MpvChild, cleanup_endpoint, get_socket_path, reap_orphaned_mpv};

const MPV_STARTUP_TIMEOUT: Duration = Duration::from_secs(5);

fn find_on_path(binary: &str) -> Option<PathBuf> {
    let path = std::env::var_os("PATH").unwrap_or_default();
    std::env::split_paths(&path)
        .map(|dir| dir.join(binary))
        .find(|candidate| candidate.is_file())
}

/// Resolve the mpv binary, cached for the process lifetime.
///
/// Order: `BRAGI_MPV_PATH`, Windows bundled resources, PATH, then Unix
/// installation directories (nix system/user profiles, Homebrew).
pub(crate) fn resolve_mpv_path() -> Option<&'static Path> {
    static MPV_PATH: OnceLock<Option<PathBuf>> = OnceLock::new();
    MPV_PATH
        .get_or_init(|| {
            if let Ok(override_path) = std::env::var("BRAGI_MPV_PATH") {
                let p = PathBuf::from(override_path);
                if p.is_file() {
                    return Some(p);
                }
                tracing::warn!(
                    "BRAGI_MPV_PATH is set but does not point at a file: {}",
                    p.display()
                );
            }

            platform::find_mpv()
        })
        .as_deref()
}

/// Spawn mpv with its JSON IPC endpoint.
pub(crate) fn spawn_mpv(socket_path: &Path, device_name: Option<&str>) -> Result<MpvChild, String> {
    cleanup_endpoint(socket_path);

    let mpv_path = resolve_mpv_path().ok_or_else(|| {
        "mpv binary not found on PATH or in known install locations. \
         Enter the nix devShell (`nix develop`) or install mpv where the app can find it, \
         or set BRAGI_MPV_PATH."
            .to_string()
    })?;

    let mut cmd = Command::new(mpv_path);
    cmd.args([
        "--idle=yes",              // Start in idle mode
        "--no-video",              // Audio only
        "--no-terminal",           // No terminal output
        "--gapless-audio=yes",     // Enable gapless playback
        "--prefetch-playlist=yes", // Prefetch next track
        "--audio-buffer=0.5",      // Small buffer for responsiveness
        // Cache settings for HTTP streams (especially OGG/Opus)
        "--cache=yes",                 // Enable caching for network streams
        "--demuxer-max-bytes=50M",     // Allow buffering up to 50MB
        "--demuxer-readahead-secs=60", // Read ahead 60 seconds
        // Never sit in paused-for-cache for long: resume after at most 2 s of
        // buffered audio. Without this, a seek into an unbuffered region of an
        // HTTP stream freezes playback for ~10 s while the full readahead
        // window refills.
        "--cache-pause-wait=2",
        "--cache-pause-initial=yes",
        // Disable mpv's ReplayGain - we handle normalization via Jellyfin's API metadata
        // (using adjusted_volume() with normalization_gain_db from Jellyfin)
        "--replaygain=no",
        &format!("--input-ipc-server={}", socket_path.display()),
    ]);

    // Set audio device if specified
    if let Some(device) = device_name {
        cmd.arg(format!("--audio-device={}", device));
    }

    // Extra mpv arguments for diagnostics and tuning (whitespace-separated).
    if let Ok(extra) = std::env::var("BRAGI_MPV_EXTRA_ARGS") {
        for arg in extra.split_whitespace() {
            cmd.arg(arg);
        }
    }

    // Audio output override for headless runs (e.g. BRAGI_MPV_AO=null lets
    // playback run silently with normal event timing on machines without a
    // usable audio device).
    if let Ok(ao) = std::env::var("BRAGI_MPV_AO")
        && !ao.is_empty()
    {
        cmd.arg(format!("--ao={}", ao));
    }

    platform::spawn(&mut cmd).map_err(|e| format!("Failed to spawn mpv: {e}"))
}

/// Wait for mpv to open its IPC endpoint and connect.
pub(crate) fn connect_to_mpv(socket_path: &Path) -> Result<MpvIpc, String> {
    let start = Instant::now();
    while start.elapsed() < MPV_STARTUP_TIMEOUT {
        if let Ok(ipc) = MpvIpc::connect(socket_path) {
            return Ok(ipc);
        }
        thread::sleep(Duration::from_millis(50));
    }

    Err("Timeout waiting for mpv to start".to_string())
}

/// Set up property observers for playback state.
pub(crate) fn setup_property_observers(ipc: &MpvIpc) -> Result<(), String> {
    // Observe key properties for state updates
    ipc.observe_property(1, "time-pos")?;
    ipc.observe_property(2, "pause")?;
    ipc.observe_property(3, "playlist-pos")?;
    ipc.observe_property(4, "duration")?;
    ipc.observe_property(5, "idle-active")?;
    Ok(())
}
