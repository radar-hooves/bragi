//! Scrobble and skip sync endpoints for the music service client.
//!
//! Bulk sync operations combining scrobble import and skip recording.

use url::Url;

use super::client::{MusicServiceClient, ScrobbleSyncOutcome};
use super::models::{ScrobbleRequest, SkipRequest};
use crate::error::AppError;

impl MusicServiceClient {
    /// Bulk sync scrobbles and skips using a cloned client (static version).
    ///
    /// Scrobbles are synced via the native client API (`POST /client/sync`).
    /// Skips are synced via `POST /client/skips` and will be silently
    /// skipped if the service doesn't support them.
    pub async fn sync_with_skips_with_client(
        http: &reqwest_middleware::ClientWithMiddleware,
        base_url: &Url,
        scrobbles: &[ScrobbleRequest],
        skips: &[SkipRequest],
    ) -> Result<(ScrobbleSyncOutcome, u32), AppError> {
        if scrobbles.is_empty() && skips.is_empty() {
            return Ok((ScrobbleSyncOutcome::default(), 0));
        }

        // Sync scrobbles via LB import
        let mut scrobble_outcome =
            Self::sync_scrobbles_with_client(http, base_url, scrobbles).await;
        if scrobble_outcome.error.is_some() {
            // The service is down or the token is bad: skips would fail the
            // same way, so they stay queued for the next drain.
            return Ok((scrobble_outcome, 0));
        }

        // Sync skips via the scrobble server's extension (best-effort). The returned
        // count is a PREFIX length over `skips` — the caller marks exactly
        // that many, in order, as drained — so every processed skip must
        // count, and the loop must only stop early on a transient failure.
        let mut total_skips_synced: u32 = 0;
        for skip in skips {
            match Self::record_skip_with_client(http, base_url, skip).await {
                // Recorded, duplicate, or unsupported by the service — all
                // drained: none of these can succeed differently on retry.
                Ok(_) => total_skips_synced += 1,
                Err(AppError::InvalidOperation(msg)) => {
                    // Permanently rejected: retrying the same payload would
                    // wedge the drain forever. Drop it and move on.
                    tracing::warn!("Dropping rejected skip: {}", msg);
                    total_skips_synced += 1;
                }
                Err(AppError::Network(e)) => {
                    // Transient failure: leave the remainder queued for the
                    // next drain.
                    tracing::debug!(
                        "Skip sync interrupted ({}); {} remaining stay queued",
                        e,
                        skips.len() - total_skips_synced as usize
                    );
                    break;
                }
                Err(e) => {
                    // Auth or the like: the scrobbles already accepted still
                    // report as drained beside the error.
                    scrobble_outcome.error = Some(e);
                    break;
                }
            }
        }

        Ok((scrobble_outcome, total_skips_synced))
    }
}
