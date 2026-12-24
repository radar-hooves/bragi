//! OpenSubsonic connection command.
//!
//! Unified with the Jellyfin path via `MediaClient` / `AppState.media`: a
//! successful login writes `MediaClient::Subsonic` into the shared media slot,
//! starts the Subsonic-signing proxy, and records the active backend — so
//! library browsing, sync and playback all flow through the same code paths as
//! Jellyfin. Status/disconnect are handled by the shared media commands
//! (`get_jellyfin_status` reports the active backend; `disconnect_jellyfin`
//! clears whichever backend is active).

use std::sync::Arc;

use crate::audit;
use crate::error::{AppError, CommandResult};
use crate::mediaserver::MediaClient;
use crate::mediaserver::subsonic::{SubsonicClient, SubsonicCredentials, store_credentials};
use crate::proxy;
use crate::state::AppState;

/// Ping, and only then watch for expiry: a wrong password at sign-in is not
/// the live session expiring.
async fn verify_then_watch(
    client: &mut SubsonicClient,
    auth_cb: Option<Arc<dyn Fn() + Send + Sync>>,
) -> Result<(), AppError> {
    client.test_connection().await?;
    if let Some(cb) = auth_cb {
        client.set_auth_expired_callback(cb);
    }
    Ok(())
}

/// Log in to an OpenSubsonic server (Navidrome, Gonic, Airsonic).
///
/// Verifies the credentials with a `ping` before storing anything, persists them
/// in the `bragi-subsonic` keyring, records `server_type = opensubsonic`, starts
/// the token-signing proxy, and publishes the client to `state.media`.
#[tauri::command]
pub async fn login_subsonic(
    state: tauri::State<'_, AppState>,
    server_url: String,
    username: String,
    password: String,
) -> CommandResult<()> {
    let cid = audit::correlation_id();
    audit::log_connection_event("subsonic", "login_attempt", &server_url, &cid);

    // Build the client (borrows the credentials); verify by pinging first.
    let mut client = SubsonicClient::new(&server_url, &username, &password).map_err(|e| {
        audit::log_auth_event("subsonic", "login", false, audit::error_kind(&e), &cid);
        e.to_string()
    })?;

    let auth_cb = state.auth_notifier.get().map(|n| n.callback());

    if let Err(e) = verify_then_watch(&mut client, auth_cb.clone()).await {
        audit::log_auth_event(
            "subsonic",
            "connection_test",
            false,
            audit::error_kind(&e),
            &cid,
        );
        return Err(e.to_string().into());
    }

    // Cleartext (http://) LAN parity is allowed (mirrors Jellyfin), but a
    // non-loopback http server means the non-expiring salted token and all audio
    // travel unencrypted — record it.
    if crate::mediaserver::is_cleartext_url(client.base_url()) {
        audit::log_connection_event(
            "subsonic",
            "cleartext_connection",
            client.base_url().as_str(),
            &cid,
        );
    }

    // Persist credentials (store the normalised base URL, not the raw input).
    let base = client.base_url().to_string();
    let creds = SubsonicCredentials {
        server_url: base.clone(),
        username: username.clone(),
        password: password.clone(),
    };
    match store_credentials(&creds) {
        Ok(()) => audit::log_credential_event("subsonic", "store", true, &cid),
        Err(e) => {
            audit::log_credential_event("subsonic", "store", false, &cid);
            return Err(e.to_string().into());
        }
    }

    // Record the active backend so startup/state-load restores OpenSubsonic.
    // Keep the persisted SERVER_TYPE and the in-memory read filter in lock-step.
    let _ = state
        .db
        .set_setting(crate::db::settings::keys::SERVER_TYPE, "opensubsonic");
    state
        .db
        .set_active_source(crate::mediaserver::ServerKind::OpenSubsonic);

    // Start the Subsonic-signing proxy before moving the client into shared
    // state (the proxy owns its own copy of the credentials for query signing).
    let proxy_handle = proxy::start_proxy(
        &base,
        proxy::ProxyUpstream::Subsonic { username, password },
        auth_cb,
    )
    .await
    .map_err(|e| format!("Failed to start local proxy: {}", e))?;

    {
        let mut media_guard = state.media.write().await;
        *media_guard = Some(MediaClient::Subsonic(client));
    }
    state.reset_auth_expired();
    state.set_proxy(proxy_handle).await;

    audit::log_auth_event("subsonic", "connect", true, "connected", &cid);
    Ok(())
}

#[cfg(test)]
mod tests {
    use std::sync::atomic::{AtomicBool, Ordering};

    use tokio::io::{AsyncReadExt, AsyncWriteExt};

    use super::*;

    #[tokio::test]
    async fn a_refused_sign_in_does_not_expire_the_live_session() {
        let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
        let address = listener.local_addr().unwrap();
        let server = tokio::spawn(async move {
            let (mut socket, _) = listener.accept().await.unwrap();
            let mut request = [0; 4096];
            assert!(socket.read(&mut request).await.unwrap() > 0);
            let body = r#"{"subsonic-response":{"status":"failed","error":{"code":40,"message":"Wrong password"}}}"#;
            let response = format!(
                "HTTP/1.1 200 OK\r\nContent-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{body}",
                body.len()
            );
            socket.write_all(response.as_bytes()).await.unwrap();
        });
        let mut client =
            SubsonicClient::new(&format!("http://{address}"), "demo", "wrong").unwrap();
        let fired = Arc::new(AtomicBool::new(false));
        let flag = fired.clone();

        let result = verify_then_watch(
            &mut client,
            Some(Arc::new(move || flag.store(true, Ordering::SeqCst))),
        )
        .await;

        assert!(result.is_err());
        assert!(!fired.load(Ordering::SeqCst));
        server.await.unwrap();
    }
}
