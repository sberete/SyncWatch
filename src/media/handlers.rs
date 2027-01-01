// HTTP handlers for the media catalogue: searching across both
// providers in parallel, and fetching one item's playable details. The
// details endpoint also doubles as the single instrumentation point
// for watch history (see `log_watch`).

use axum::extract::{Path, Query, State};
use axum::{Extension, Json};
use serde::{Deserialize, Serialize};
use sqlx::PgPool;

use super::{archive, peertube, MediaClient, MediaDetails, MediaItem, ProviderId};
use crate::auth::{AuthUser, OptionalUser};
use crate::errors::ApiError;

const MAX_QUERY_LEN: usize = 100;

#[derive(Deserialize)]
pub struct SearchParams {
    // May be empty when `sort=popular`: that row asks for the collection's
    // most-watched films rather than for a keyword.
    q: Option<String>,
    // Optional: restricts the search to a single source (the frontend's themed rows).
    provider: Option<ProviderId>,
    // "popular": rank by the source's own watch counts.
    sort: Option<String>,
    // Optional first year of a decade (1920 -> 1920-1929).
    decade: Option<u16>,
}

// Search and details are public: an anonymous visitor must be able to
// browse and watch. They stay cheap on our side (one upstream call, cached
// for search), so opening them does not turn the server into a free relay.
//
// Queries both providers in parallel. A source that's down doesn't fail
// the whole search: it's logged and the other results are kept
// (equivalent to Movix's Promise.allSettled).
pub async fn search(_auth: OptionalUser, Extension(client): Extension<MediaClient>, Query(params): Query<SearchParams>)
    -> Result<Json<Vec<MediaItem>>, ApiError>
{
    let popular = params.sort.as_deref() == Some("popular");
    let query = params.q.as_deref().unwrap_or("").trim();
    if query.len() > MAX_QUERY_LEN {
        return Err(ApiError::BadRequest(format!(
            "q must be between 1 and {MAX_QUERY_LEN} characters"
        )));
    }
    // Only a popular row may leave the keyword empty; every other search must
    // name what it is looking for.
    if query.is_empty() && !popular {
        return Err(ApiError::BadRequest(format!(
            "q must be between 1 and {MAX_QUERY_LEN} characters"
        )));
    }

    let items = super::search_catalogue(&client, query, params.provider, popular, params.decade).await;
    Ok(Json(items))
}

// Fetches one item's full details (description, backdrop, playable
// streams) after validating the id's format, and logs it as watched.
pub async fn details(
    auth: OptionalUser,
    Extension(client): Extension<MediaClient>,
    State(pool): State<PgPool>,
    Path((provider, id)): Path<(ProviderId, String)>,
)
    -> Result<Json<MediaDetails>, ApiError>
{
    let details = match provider {
        ProviderId::Archive => {
            if !archive::is_valid_id(&id) {
                return Err(ApiError::BadRequest("invalid archive id".into()));
            }
            archive::details(&client, &id).await
        }
        ProviderId::Peertube => {
            if !peertube::is_valid_id(&id) {
                return Err(ApiError::BadRequest("invalid peertube id".into()));
            }
            peertube::details(&client, &id).await
        }
    }
    .map_err(|err| {
        log::warn!("media details failed for {provider:?}/{id}: {err}");
        ApiError::BadGateway("the video source is unavailable, try again later".into())
    })?;

    if details.streams.is_empty() {
        return Err(ApiError::NotFound("no playable stream for this media".into()));
    }

    // The one instrumented spot for the recommendation system: both
    // WatchView AND RoomView go through this same endpoint (RoomView calls
    // it again whenever the room's video changes), so a single line covers
    // both solo and in-room watching. Best-effort, must never fail the
    // video display itself.
    // Guests have no history worth keeping (the account is disposable and
    // the row would be purged with it): only real accounts are logged.
    if let Some(user_id) = auth.user_id {
        log_watch(&pool, user_id, provider, &id, &details.item).await;
    }

    Ok(Json(details))
}

// Records (or bumps the timestamp of) one watched item, best-effort.
async fn log_watch(pool: &PgPool, user_id: i64, provider: ProviderId, id: &str, item: &MediaItem) {
    if let Err(err) = sqlx::query(
        "INSERT INTO watch_history (user_id, provider, media_id, title, year, thumbnail_url, watched_at)
         VALUES ($1, $2, $3, $4, $5, $6, now())
         ON CONFLICT (user_id, provider, media_id) DO UPDATE SET watched_at = now()",
    )
    .bind(user_id)
    .bind(provider.as_str())
    .bind(id)
    .bind(&item.title)
    .bind(item.year)
    .bind(&item.thumbnail)
    .execute(pool)
    .await
    {
        log::warn!("failed to log watch_history for user {user_id}: {err}");
    }
}

#[derive(Deserialize)]
pub struct ProgressPayload {
    position_seconds: i64,
    duration_seconds: Option<i64>,
}

#[derive(Serialize)]
pub struct ProgressResponse {
    // INT columns, hence i32: decoding an int4 into i64 fails at runtime.
    position_seconds: Option<i32>,
    duration_seconds: Option<i32>,
}

// "Reprendre ou j'en etais": the saved position for one video, for the
// signed-in account. Guests get an empty answer - they have no account to
// resume on, and the frontend invites them to sign in instead.
pub async fn get_progress(
    auth: AuthUser,
    State(pool): State<PgPool>,
    Path((provider, id)): Path<(ProviderId, String)>,
)
    -> Result<Json<ProgressResponse>, ApiError>
{
    let row: Option<(i32, Option<i32>)> = sqlx::query_as(
        "SELECT position_seconds, duration_seconds FROM playback_progress
         WHERE user_id = $1 AND provider = $2 AND media_id = $3",
    )
    .bind(auth.user_id)
    .bind(provider.as_str())
    .bind(&id)
    .fetch_optional(&pool)
    .await
    .map_err(|_| ApiError::Internal)?;

    Ok(Json(match row {
        Some((position_seconds, duration_seconds)) => ProgressResponse {
            position_seconds: Some(position_seconds),
            duration_seconds,
        },
        None => ProgressResponse { position_seconds: None, duration_seconds: None },
    }))
}

// Saves the current playback position. Clamped server-side: a crafted
// request must not be able to store a position that makes the next visit
// jump past the end of the film.
pub async fn put_progress(
    auth: AuthUser,
    State(pool): State<PgPool>,
    Path((provider, id)): Path<(ProviderId, String)>,
    Json(payload): Json<ProgressPayload>,
)
    -> Result<axum::http::StatusCode, ApiError>
{
    const MAX_POSITION: i64 = 24 * 3600;
    let position = payload.position_seconds.clamp(0, MAX_POSITION);
    let duration = payload.duration_seconds.map(|d| d.clamp(0, MAX_POSITION));

    // A guest's progress dies with the guest account, so there is nothing
    // to store: answer 204 (success, nothing kept) rather than an error the
    // player would have to special-case.
    let is_guest: Option<(bool,)> = sqlx::query_as("SELECT is_guest FROM users WHERE id = $1")
        .bind(auth.user_id)
        .fetch_optional(&pool)
        .await
        .map_err(|_| ApiError::Internal)?;
    if is_guest.map(|(guest,)| guest).unwrap_or(true) {
        return Ok(axum::http::StatusCode::NO_CONTENT);
    }

    sqlx::query(
        "INSERT INTO playback_progress
             (user_id, provider, media_id, position_seconds, duration_seconds, updated_at)
         VALUES ($1, $2, $3, $4, $5, now())
         ON CONFLICT (user_id, provider, media_id) DO UPDATE
             SET position_seconds = EXCLUDED.position_seconds,
                 duration_seconds = EXCLUDED.duration_seconds,
                 updated_at = now()",
    )
    .bind(auth.user_id)
    .bind(provider.as_str())
    .bind(&id)
    .bind(position)
    .bind(duration)
    .execute(&pool)
    .await
    .map_err(|_| ApiError::Internal)?;

    Ok(axum::http::StatusCode::NO_CONTENT)
}
