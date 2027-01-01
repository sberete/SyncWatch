// Reusable Axum extractor: any handler that takes `AuthUser` as a
// parameter automatically requires a valid Bearer token, with no
// repeated boilerplate in each handler.

use axum::extract::FromRequestParts;
use axum::http::request::Parts;
use sqlx::PgPool;

use super::session;
use crate::errors::ApiError;

pub struct AuthUser {
    pub user_id: i64,
}

impl FromRequestParts<PgPool> for AuthUser {
    type Rejection = ApiError;

    // Reads the Bearer token from the Authorization header, validates
    // the session, and bumps `last_seen_at` as an online-presence signal.
    async fn from_request_parts(parts: &mut Parts, pool: &PgPool)
        -> Result<Self, Self::Rejection>
    {
        let token = parts
            .headers
            .get("Authorization")
            .and_then(|value| value.to_str().ok())
            .and_then(|value| value.strip_prefix("Bearer "))
            .ok_or(ApiError::Unauthorized)?;

        let user_id = session::validate_session(pool, token)
            .await
            .map_err(|_| ApiError::Internal)?
            .ok_or(ApiError::Unauthorized)?;

        // Best-effort: an error here must never fail the request itself.
        if let Err(err) = sqlx::query("UPDATE users SET last_seen_at = now() WHERE id = $1")
            .bind(user_id)
            .execute(pool)
            .await
        {
            log::warn!("failed to update last_seen_at for user {user_id}: {err}");
        }

        Ok(AuthUser { user_id })
    }
}

// Same lookup as AuthUser, but never rejects: handlers an anonymous visitor
// may reach (public catalogue, media details, search) take this one and
// decide what to do when `user_id` is None.
pub struct OptionalUser {
    pub user_id: Option<i64>,
}

impl FromRequestParts<PgPool> for OptionalUser {
    type Rejection = std::convert::Infallible;

    async fn from_request_parts(parts: &mut Parts, pool: &PgPool)
        -> Result<Self, Self::Rejection>
    {
        let token = parts
            .headers
            .get("Authorization")
            .and_then(|value| value.to_str().ok())
            .and_then(|value| value.strip_prefix("Bearer "));

        let user_id = match token {
            Some(token) => session::validate_session(pool, token).await.ok().flatten(),
            None => None,
        };

        Ok(OptionalUser { user_id })
    }
}
