// Authentication module: signup/login/logout with hashed passwords,
// session validation, OAuth 2.0 (Google/GitHub), and login rate
// limiting. Re-exports the pieces other modules need (the `AuthUser`
// extractor, session validation) so they don't reach into submodules.

mod extractor;
mod handlers;
mod oauth;
pub(crate) mod password;
pub mod rate_limit;
mod reset;
pub(crate) mod session;

use axum::routing::{get, post};
use axum::Router;
use sqlx::PgPool;

pub use extractor::{AuthUser, OptionalUser};
pub(crate) use handlers::client_ip;
pub use oauth::OAuthConfig;
pub use rate_limit::LoginRateLimiter;
pub use session::validate_session;

// REST routes for this module: local auth plus the OAuth flow.
pub fn router()
    -> Router<PgPool>
{
    Router::new()
        .route("/signup", post(handlers::signup))
        .route("/login", post(handlers::login))
        .route("/guest", post(handlers::guest))
        .route("/logout", post(handlers::logout))
        .route("/forgot-password", post(reset::forgot_password))
        .route("/reset-password", post(reset::reset_password))
        .route("/oauth/providers", get(oauth::providers))
        .route("/oauth/{provider}/start", get(oauth::start))
        .route("/oauth/{provider}/callback", get(oauth::callback))
}
