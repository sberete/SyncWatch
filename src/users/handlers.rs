// HTTP handlers for the current user's own profile and avatar: read,
// rename, upload a new avatar (validated by real file signature, not
// the declared Content-Type), and delete it, with disk cleanup on both
// replace and delete.

use axum::extract::{Multipart, State};
use axum::http::StatusCode;
use axum::Json;
use rand::RngCore;
use serde::{Deserialize, Serialize};
use sqlx::PgPool;

use crate::auth::{AuthUser, password, session};
use crate::errors::ApiError;

const MAX_AVATAR_BYTES: usize = 2 * 1024 * 1024;
// Must match VARCHAR(32) on users.username (migration 0001); see
// auth::handlers::USERNAME_MAX_LEN for the same constraint at signup.
const USERNAME_MAX_LEN: usize = 32;
// Same rule as signup (see auth::handlers): never weaker for a change.
const PASSWORD_MIN_LEN: usize = 8;

#[derive(Serialize, sqlx::FromRow)]
pub struct UserProfile {
    id: i64,
    username: String,
    email: String,
    avatar_url: Option<String>,
}

#[derive(Deserialize)]
pub struct UpdateProfileRequest {
    username: Option<String>,
}

#[derive(Deserialize)]
pub struct ChangePasswordRequest {
    current_password: String,
    new_password: String,
}

// The fresh session handed back after a password change: every other
// session is dropped, so the browser that made the change has to keep
// working without asking for the password again.
#[derive(Serialize)]
pub struct TokenResponse {
    token: String,
}

// Returns the caller's own profile.
pub async fn get_me(auth: AuthUser, State(pool): State<PgPool>)
    -> Result<Json<UserProfile>, ApiError>
{
    fetch_profile(&pool, auth.user_id).await.map(Json)
}

// Updates the caller's username (when provided), after validating its
// length, then returns the refreshed profile.
pub async fn update_me(auth: AuthUser, State(pool): State<PgPool>,
    Json(payload): Json<UpdateProfileRequest>)
        -> Result<Json<UserProfile>, ApiError>
{
    if let Some(username) = &payload.username {
        if username.trim().is_empty() {
            return Err(ApiError::BadRequest("username cannot be empty".into()));
        }
        if username.trim().chars().count() > USERNAME_MAX_LEN {
            return Err(ApiError::BadRequest(
                format!("username must be at most {USERNAME_MAX_LEN} characters"),
            ));
        }

        sqlx::query("UPDATE users SET username = $1 WHERE id = $2")
            .bind(username)
            .bind(auth.user_id)
            .execute(&pool)
            .await
            .map_err(|err| match &err {
                sqlx::Error::Database(db_err) if db_err.is_unique_violation() => {
                    ApiError::Conflict("username already taken".into())
                }
                _ => ApiError::Internal,
            })?;
    }

    fetch_profile(&pool, auth.user_id).await.map(Json)
}

// Changes the password of a local account. The current password must be
// proved, the new one follows the signup rule, and every existing session
// is invalidated (a password change exists to kick out whoever else had
// it) except the one handed back here.
pub async fn change_password(
    auth: AuthUser,
    State(pool): State<PgPool>,
    Json(payload): Json<ChangePasswordRequest>,
)
    -> Result<Json<TokenResponse>, ApiError>
{
    let stored: Option<Option<String>> = sqlx::query_scalar("SELECT password_hash FROM users WHERE id = $1")
        .bind(auth.user_id)
        .fetch_optional(&pool)
        .await
        .map_err(|_| ApiError::Internal)?;

    let Some(stored) = stored else {
        return Err(ApiError::NotFound("user not found".into()));
    };
    // OAuth-only accounts have no password to change.
    let Some(hash) = stored else {
        return Err(ApiError::BadRequest("this account signs in with Google or GitHub".into()));
    };

    let verified = password::verify_password(&payload.current_password, &hash)
        .map_err(|_| ApiError::Internal)?;
    if !verified {
        return Err(ApiError::Unauthorized);
    }
    if payload.new_password.chars().count() < PASSWORD_MIN_LEN {
        return Err(ApiError::BadRequest(format!(
            "password must be at least {PASSWORD_MIN_LEN} characters"
        )));
    }

    let new_hash = password::hash_password(&payload.new_password).map_err(|_| ApiError::Internal)?;
    sqlx::query("UPDATE users SET password_hash = $1 WHERE id = $2")
        .bind(&new_hash)
        .bind(auth.user_id)
        .execute(&pool)
        .await
        .map_err(|_| ApiError::Internal)?;

    sqlx::query("DELETE FROM sessions WHERE user_id = $1")
        .bind(auth.user_id)
        .execute(&pool)
        .await
        .map_err(|_| ApiError::Internal)?;
    let token = session::create_session(&pool, auth.user_id)
        .await
        .map_err(|_| ApiError::Internal)?;

    Ok(Json(TokenResponse { token }))
}

// Deletes the caller's account and everything attached to it: sessions,
// friends, messages, rooms they own, notifications and watch history all
// cascade from the users row. The avatar file is removed from disk first,
// because nothing else would ever point at it again.
pub async fn delete_me(auth: AuthUser, State(pool): State<PgPool>)
    -> Result<StatusCode, ApiError>
{
    let avatar_url = current_avatar_url(&pool, auth.user_id).await?;

    sqlx::query("DELETE FROM users WHERE id = $1")
        .bind(auth.user_id)
        .execute(&pool)
        .await
        .map_err(|err| {
            log::warn!("failed to delete user {}: {err}", auth.user_id);
            ApiError::Internal
        })?;

    if let Some(previous) = avatar_url {
        remove_avatar_file(&previous).await;
    }

    Ok(StatusCode::NO_CONTENT)
}

// Accepts a multipart image upload, validates its real type and size,
// writes it to disk under a random name, points the profile at it, and
// cleans up whatever avatar file it replaced.
pub async fn upload_avatar(auth: AuthUser, State(pool): State<PgPool>, mut multipart: Multipart) -> Result<Json<UserProfile>, ApiError>
{
    let field = multipart
        .next_field()
        .await
        .map_err(|_| ApiError::BadRequest("invalid multipart body".into()))?
        .ok_or(ApiError::BadRequest("missing file field".into()))?;

    let data = field.bytes().await.map_err(|_| ApiError::Internal)?;
    if data.len() > MAX_AVATAR_BYTES {
        return Err(ApiError::BadRequest("avatar must be under 2MB".into()));
    }

    // Never trusts the multipart Content-Type declared by the client
    // (anyone can lie about it): determines the real type from the byte
    // signature before picking the extension the file will be served
    // under statically (see sniff_image_type).
    let extension = sniff_image_type(&data)
        .ok_or_else(|| ApiError::BadRequest("avatar must be a real png, jpeg or webp file".into()))?;

    let filename = format!("{}.{extension}", random_filename_stem());
    let dir = "uploads/avatars";
    tokio::fs::create_dir_all(dir)
        .await
        .map_err(|_| ApiError::Internal)?;
    tokio::fs::write(format!("{dir}/{filename}"), &data)
        .await
        .map_err(|_| ApiError::Internal)?;

    // Fetches the previous avatar BEFORE overwriting the column: once the
    // new one is saved, there's no trace left of which file to clean up.
    let previous_avatar_url = current_avatar_url(&pool, auth.user_id).await?;

    let avatar_url = format!("/uploads/avatars/{filename}");
    sqlx::query("UPDATE users SET avatar_url = $1 WHERE id = $2")
        .bind(&avatar_url)
        .bind(auth.user_id)
        .execute(&pool)
        .await
        .map_err(|_| ApiError::Internal)?;

    if let Some(previous) = previous_avatar_url {
        remove_avatar_file(&previous).await;
    }

    fetch_profile(&pool, auth.user_id).await.map(Json)
}

// Clears the caller's avatar and removes the underlying file from disk.
pub async fn delete_avatar(auth: AuthUser, State(pool): State<PgPool>) -> Result<Json<UserProfile>, ApiError>
{
    let previous_avatar_url = current_avatar_url(&pool, auth.user_id).await?;

    sqlx::query("UPDATE users SET avatar_url = NULL WHERE id = $1")
        .bind(auth.user_id)
        .execute(&pool)
        .await
        .map_err(|_| ApiError::Internal)?;

    if let Some(previous) = previous_avatar_url {
        remove_avatar_file(&previous).await;
    }

    fetch_profile(&pool, auth.user_id).await.map(Json)
}

// Loads one user's public profile fields.
async fn fetch_profile(pool: &PgPool, user_id: i64) -> Result<UserProfile, ApiError>
{
    sqlx::query_as("SELECT id, username, email, avatar_url FROM users WHERE id = $1")
        .bind(user_id)
        .fetch_one(pool)
        .await
        .map_err(|_| ApiError::Internal)
}

// Reads just the current avatar_url, used before overwriting or clearing it.
async fn current_avatar_url(pool: &PgPool, user_id: i64) -> Result<Option<String>, ApiError>
{
    let row: (Option<String>,) = sqlx::query_as("SELECT avatar_url FROM users WHERE id = $1")
        .bind(user_id)
        .fetch_one(pool)
        .await
        .map_err(|_| ApiError::Internal)?;
    Ok(row.0)
}

// Best-effort: an avatar_url only ever points to a file we wrote
// ourselves under uploads/avatars/ (never an external URL, see the
// manual's Security section). If the removal fails, the request still
// doesn't fail because of it - an orphaned file breaks nothing, unlike
// a profile update that would otherwise look like it failed.
async fn remove_avatar_file(avatar_url: &str)
{
    let path = avatar_url.trim_start_matches('/');
    if let Err(err) = tokio::fs::remove_file(path).await {
        log::warn!("failed to remove old avatar file {path}: {err}");
    }
}

// Generates a random filename stem for a newly uploaded avatar.
fn random_filename_stem() -> String
{
    let mut raw = [0u8; 16];
    rand::thread_rng().fill_bytes(&mut raw);
    hex::encode(raw)
}

// Identifies png/jpeg/webp from their byte signature rather than a
// declared Content-Type (easy to lie about in a multipart body).
fn sniff_image_type(data: &[u8]) -> Option<&'static str>
{
    if data.starts_with(&[0x89, 0x50, 0x4E, 0x47, 0x0D, 0x0A, 0x1A, 0x0A]) {
        Some("png")
    } else if data.starts_with(&[0xFF, 0xD8, 0xFF]) {
        Some("jpg")
    } else if data.len() >= 12 && &data[0..4] == b"RIFF" && &data[8..12] == b"WEBP" {
        Some("webp")
    } else {
        None
    }
}
