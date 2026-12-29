// Film-picking bot ("CinéBot"): one recommendation engine, two entry
// points - the home page (one person says what they feel like) and a watch
// room (the group does).
//
// The model only *proposes* titles and a one-line reason; every title is
// then matched against the real catalogue before it is shown, so the bot
// can never suggest a film the site is unable to play.
//
// Deliberately small: one HTTP call to Gemini, one catalogue search per
// proposed title, and (in a room) one chat message.

mod engine;
mod gemini;
mod handlers;

use std::sync::{Arc, Mutex};

use axum::routing::post;
use axum::Router;
use chrono::Utc;
use sqlx::PgPool;

use crate::auth::LoginRateLimiter;
use crate::config::Config;
use crate::media::MediaClient;
use crate::ws::RoomRegistry;

// Username of the service account the bot writes with (migration 0007).
pub const BOT_USERNAME: &str = "cinebot";

// Caps on the free Gemini tier: per user per minute, and in total per day.
// The daily one is what protects the API key from a runaway page.
const PER_MINUTE: u32 = 5;
const PER_DAY: u32 = 150;

// Everything the bot handlers need, shared through an Extension (built
// once in `server::run`, like MediaClient/OAuthConfig).
#[derive(Clone)]
pub struct BotState {
    pub media: MediaClient,
    pub http: reqwest::Client,
    pub api_key: Option<String>,
    pub model: String,
    pub rooms: RoomRegistry,
    per_user: LoginRateLimiter,
    daily: Arc<Mutex<DailyCounter>>,
}

struct DailyCounter {
    day: String,
    count: u32,
}

impl BotState {
    // `api_key` stays None when GEMINI_API_KEY is unset: the bot then
    // answers "not configured" instead of failing in the middle of a call.
    pub fn new(config: &Config, rooms: RoomRegistry, media: MediaClient) -> Self {
        // One client for the whole process: it keeps the TLS session and
        // the connection to Google warm between requests.
        let http = reqwest::Client::builder()
            .user_agent(concat!("ft_transcendence/", env!("CARGO_PKG_VERSION")))
            .build()
            .expect("failed to build the bot HTTP client");

        BotState {
            media,
            http,
            api_key: config.gemini_api_key.clone(),
            model: config.gemini_model.clone(),
            rooms,
            per_user: LoginRateLimiter::new(),
            daily: Arc::new(Mutex::new(DailyCounter { day: String::new(), count: 0 })),
        }
    }

    // True if this user may ask the bot now: at most PER_MINUTE per minute
    // (reusing the login limiter, same sliding window) and PER_DAY in total
    // for the whole site.
    pub fn allow_request(&self, user_id: i64) -> bool {
        if !self.per_user.allow_up_to(&format!("bot:{user_id}"), PER_MINUTE) {
            return false;
        }

        let today = Utc::now().date_naive().to_string();
        let mut daily = self.daily.lock().unwrap();
        if daily.day != today {
            daily.day = today;
            daily.count = 0;
        }
        if daily.count >= PER_DAY {
            return false;
        }
        daily.count += 1;
        true
    }
}

// Routes: the home page bot and the room bot. Mounted under /bot by `routes`.
pub fn router() -> Router<PgPool> {
    Router::new()
        .route("/suggest", post(handlers::suggest_home))
        .route("/rooms/{code}/suggest", post(handlers::suggest_room))
}
