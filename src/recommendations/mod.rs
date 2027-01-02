// Recommendation module: hybrid collaborative + content-based scoring
// (see `handlers` for the pipeline and `scoring` for the hand-rolled
// TF-IDF/cosine-similarity model it uses for the content side).

mod handlers;
mod scoring;

use axum::routing::get;
use axum::Router;
use sqlx::PgPool;

// Two routes: the personalized list for the caller, and the site-wide
// trends used as a fallback when that list is empty (new account, no friends).
pub fn router() -> Router<PgPool> {
    Router::new()
        .route("/", get(handlers::list))
        .route("/trending", get(handlers::trending))
}
