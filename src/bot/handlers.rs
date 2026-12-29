// The two entry points: the home page (one person asks) and a watch room
// (the group asks). Same engine; the room version also posts the answer in
// the chat, as the "cinebot" service account.

use axum::extract::ws::Message;
use axum::extract::{Path, State};
use axum::{Extension, Json};
use serde::{Deserialize, Serialize};
use sqlx::PgPool;

use super::engine::{self, Pick};
use super::{BotState, BOT_USERNAME};
use crate::auth::AuthUser;
use crate::errors::ApiError;
use crate::ws::{ServerMessage, UserRef};

// What the frontend sends: the wishes, and the active locale so the model
// answers in the right language.
#[derive(Deserialize)]
pub struct SuggestRequest {
    wishes: String,
    #[serde(default)]
    locale: Option<String>,
}

#[derive(Serialize)]
pub struct SuggestResponse {
    picks: Vec<Pick>,
}

// Home page: one person, one answer, nothing written anywhere.
pub async fn suggest_home(
    auth: AuthUser,
    Extension(bot): Extension<BotState>,
    Json(request): Json<SuggestRequest>,
)
    -> Result<Json<SuggestResponse>, ApiError>
{
    if !bot.allow_request(auth.user_id) {
        return Err(ApiError::TooManyRequests("bot_rate_limited".into()));
    }

    let picks = engine::suggest(&bot, &request.wishes, locale(&request)).await?;
    Ok(Json(SuggestResponse { picks }))
}

// Room: same answer, plus a chat message everyone connected sees.
pub async fn suggest_room(
    auth: AuthUser,
    Extension(bot): Extension<BotState>,
    State(pool): State<PgPool>,
    Path(code): Path<String>,
    Json(request): Json<SuggestRequest>,
)
    -> Result<Json<SuggestResponse>, ApiError>
{
    if !bot.allow_request(auth.user_id) {
        return Err(ApiError::TooManyRequests("bot_rate_limited".into()));
    }

    let room_id: Option<i64> = sqlx::query_scalar("SELECT id FROM rooms WHERE code = $1")
        .bind(&code)
        .fetch_optional(&pool)
        .await
        .map_err(|err| {
            log::warn!("bot: room lookup failed: {err}");
            ApiError::Internal
        })?;
    let room_id = room_id.ok_or_else(|| ApiError::NotFound("room_not_found".into()))?;

    // Only someone actually in the room can make the bot talk in it.
    if !bot.rooms.is_member(room_id, auth.user_id) {
        return Err(ApiError::BadRequest("not_in_room".into()));
    }

    let picks = engine::suggest(&bot, &request.wishes, locale(&request)).await?;
    if let Err(err) = post_in_chat(&bot, &pool, room_id, &picks, locale(&request)).await {
        // The answer is still returned to the caller: losing the chat copy
        // must not throw away a suggestion the model already paid for.
        log::warn!("bot: could not post in room {room_id}: {err:?}");
    }
    Ok(Json(SuggestResponse { picks }))
}

// "fr" unless the site is in English: the only two languages of this build.
fn locale(request: &SuggestRequest)
    -> &str
{
    match request.locale.as_deref() {
        Some("en") => "en",
        _ => "fr",
    }
}

// Writes the bot's answer in the room chat and pushes it to every
// connected member. Same message shape as a normal chat message, so the
// existing chat UI renders it with no special case.
async fn post_in_chat(
    bot: &BotState,
    pool: &PgPool,
    room_id: i64,
    picks: &[Pick],
    locale: &str,
)
    -> Result<(), ApiError>
{
    let bot_user: Option<(i64, Option<String>)> =
        sqlx::query_as("SELECT id, avatar_url FROM users WHERE username = $1")
            .bind(BOT_USERNAME)
            .fetch_optional(pool)
            .await
            .map_err(|_| ApiError::Internal)?;
    let Some((bot_id, avatar_url)) = bot_user else {
        return Ok(());
    };

    let content = chat_text(picks, locale);
    let row: Result<(i64, chrono::DateTime<chrono::Utc>), _> = sqlx::query_as(
        "INSERT INTO messages (room_id, sender_id, content) VALUES ($1, $2, $3) \
         RETURNING id, created_at",
    )
    .bind(room_id)
    .bind(bot_id)
    .bind(&content)
    .fetch_one(pool)
    .await;
    let (id, created_at) = row.map_err(|err| {
        log::warn!("bot: message insert failed: {err}");
        ApiError::Internal
    })?;

    let message = ServerMessage::ChatMessage {
        id,
        sender: UserRef { id: bot_id, username: BOT_USERNAME.to_string(), avatar_url },
        content,
        created_at,
    };
    if let Ok(text) = serde_json::to_string(&message) {
        for target in bot.rooms.members_tx(room_id) {
            let _ = target.send(Message::Text(text.clone().into()));
        }
    }
    Ok(())
}

// The chat line itself, kept under the 500-character limit the composer
// enforces (a message that long would be rejected if a human wrote it).
fn chat_text(picks: &[Pick], locale: &str)
    -> String
{
    let mut text = if locale == "en" {
        String::from("🎬 Three picks from the catalogue:")
    } else {
        String::from("🎬 Trois films du catalogue :")
    };

    for (index, pick) in picks.iter().enumerate() {
        let year = pick.year.map(|year| format!(" ({year})")).unwrap_or_default();
        let line = format!("\n{}. {}{} — {}", index + 1, pick.title, year, pick.why);
        if text.chars().count() + line.chars().count() > 480 {
            break;
        }
        text.push_str(&line);
    }
    text
}
