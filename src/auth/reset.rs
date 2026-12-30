// "Forgot my password": a single-use, time-limited token handed out as a
// link. Like sessions, only the token's SHA-256 hash is stored, so a
// database dump doesn't hand out working reset links.
//
// This project has no mail server, so the link is written to the backend
// log (see `forgot_password`); sending it for real means plugging an SMTP
// sender in at that one place.

use axum::extract::{Extension, State};
use axum::http::{HeaderMap, StatusCode};
use axum::Json;
use chrono::{Duration, Utc};
use rand::RngCore;
use serde::Deserialize;
use sha2::{Digest, Sha256};
use sqlx::PgPool;

use super::client_ip;
use super::password;
use super::rate_limit::LoginRateLimiter;
use crate::errors::ApiError;

// How long a reset link stays valid.
const RESET_TOKEN_MINUTES: i64 = 60;
// Enough for a real user who mistyped their address, useless for a script
// that wants to spray addresses or fill the log.
const MAX_REQUESTS_PER_MINUTE: u32 = 5;
// Same rule as signup and the profile's password change.
const PASSWORD_MIN_LEN: usize = 8;

#[derive(Deserialize)]
pub struct ForgotPasswordRequest {
    email: String,
}

#[derive(Deserialize)]
pub struct ResetPasswordRequest {
    token: String,
    password: String,
}

// The token is stored hashed; only the raw value in the link works.
fn hash_token(token: &str) -> String
{
    let mut hasher = Sha256::new();
    hasher.update(token.as_bytes());
    hex::encode(hasher.finalize())
}

// Where the reset link points: the first configured frontend origin.
fn frontend_base_url() -> String
{
    std::env::var("FRONTEND_URL")
        .unwrap_or_else(|_| "http://localhost:8080".to_string())
        .split(',')
        .next()
        .unwrap_or("http://localhost:8080")
        .trim()
        .trim_end_matches('/')
        .to_string()
}

// Asks for a reset link. Always answers 202, whether or not the address has
// an account: the response must never tell an attacker which addresses are
// registered.
pub async fn forgot_password(
    State(pool): State<PgPool>,
    Extension(rate_limiter): Extension<LoginRateLimiter>,
    headers: HeaderMap,
    Json(payload): Json<ForgotPasswordRequest>,
)
    -> Result<StatusCode, ApiError>
{
    let key = format!("forgot:{}", client_ip(&headers));
    if !rate_limiter.allow_up_to(&key, MAX_REQUESTS_PER_MINUTE) {
        return Err(ApiError::TooManyRequests(
            "too many requests, try again later".into(),
        ));
    }

    let email = payload.email.trim();
    if email.is_empty() {
        return Ok(StatusCode::ACCEPTED);
    }

    let user: Option<(i64, Option<String>)> =
        sqlx::query_as("SELECT id, password_hash FROM users WHERE lower(email) = lower($1)")
            .bind(email)
            .fetch_optional(&pool)
            .await
            .map_err(|_| ApiError::Internal)?;

    // An OAuth-only account has no password to reset: same silent answer.
    let Some((user_id, Some(_))) = user else {
        return Ok(StatusCode::ACCEPTED);
    };

    let mut raw = [0u8; 32];
    rand::thread_rng().fill_bytes(&mut raw);
    let token = hex::encode(raw);
    let expires_at = Utc::now() + Duration::minutes(RESET_TOKEN_MINUTES);

    // Only the newest link works: asking again drops the previous one.
    sqlx::query("DELETE FROM password_reset_tokens WHERE user_id = $1")
        .bind(user_id)
        .execute(&pool)
        .await
        .map_err(|_| ApiError::Internal)?;
    sqlx::query(
        "INSERT INTO password_reset_tokens (user_id, token_hash, expires_at)
         VALUES ($1, $2, $3)",
    )
    .bind(user_id)
    .bind(hash_token(&token))
    .bind(expires_at)
    .execute(&pool)
    .await
    .map_err(|_| ApiError::Internal)?;

    // No mail server in this project: the link goes to the backend log,
    // where the operator reads it. Replace this line with an SMTP send to
    // deliver it for real.
    log::info!(
        "password reset link for user {user_id}: {}/reset-password?token={token}",
        frontend_base_url()
    );

    Ok(StatusCode::ACCEPTED)
}

// Consumes a reset link: sets the new password and signs every device out.
pub async fn reset_password(
    State(pool): State<PgPool>,
    Json(payload): Json<ResetPasswordRequest>,
)
    -> Result<StatusCode, ApiError>
{
    if payload.password.chars().count() < PASSWORD_MIN_LEN {
        return Err(ApiError::BadRequest(format!(
            "password must be at least {PASSWORD_MIN_LEN} characters"
        )));
    }

    let token_hash = hash_token(payload.token.trim());
    let row: Option<(i64,)> = sqlx::query_as(
        "SELECT user_id FROM password_reset_tokens
         WHERE token_hash = $1 AND used_at IS NULL AND expires_at > now()",
    )
    .bind(&token_hash)
    .fetch_optional(&pool)
    .await
    .map_err(|_| ApiError::Internal)?;

    // Same answer for "unknown", "already used" and "expired": the caller
    // gets one message and learns nothing about the token's history.
    let Some((user_id,)) = row else {
        return Err(ApiError::BadRequest(
            "this reset link is invalid or has expired".into(),
        ));
    };

    let new_hash = password::hash_password(&payload.password).map_err(|_| ApiError::Internal)?;
    sqlx::query("UPDATE users SET password_hash = $1 WHERE id = $2")
        .bind(&new_hash)
        .bind(user_id)
        .execute(&pool)
        .await
        .map_err(|_| ApiError::Internal)?;
    sqlx::query("UPDATE password_reset_tokens SET used_at = now() WHERE token_hash = $1")
        .bind(&token_hash)
        .execute(&pool)
        .await
        .map_err(|_| ApiError::Internal)?;
    // A reset is also the way back into an account someone else may have
    // opened: every existing session goes.
    sqlx::query("DELETE FROM sessions WHERE user_id = $1")
        .bind(user_id)
        .execute(&pool)
        .await
        .map_err(|_| ApiError::Internal)?;

    Ok(StatusCode::NO_CONTENT)
}
