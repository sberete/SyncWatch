// The engine: ask the model for candidate titles, then keep only the ones
// the catalogue can actually play. The model never decides alone - it
// proposes, the catalogue disposes.

use futures_util::future::join_all;
use serde::{Deserialize, Serialize};

use super::{gemini, BotState};
use crate::errors::ApiError;
use crate::media::{self, ProviderId};

// How many titles we ask for, and how many we finally show. The margin
// covers the proposals that turn out not to be in the catalogue.
const CANDIDATES: usize = 6;
const PICKS: usize = 3;
const MAX_WISHES: usize = 300;

// One proposal as the model returns it.
#[derive(Deserialize)]
struct Candidate {
    title: String,
    #[serde(default)]
    year: Option<i32>,
    #[serde(default)]
    why: String,
}

#[derive(Deserialize)]
struct ModelAnswer {
    #[serde(default)]
    picks: Vec<Candidate>,
}

// One recommendation as the API returns it: a real catalogue item, plus
// the model's reason for it.
#[derive(Serialize, Clone)]
pub struct Pick {
    pub provider: ProviderId,
    pub id: String,
    pub title: String,
    pub year: Option<i32>,
    pub thumbnail: Option<String>,
    pub why: String,
}

// The whole pipeline for one request: prompt -> model -> catalogue -> picks.
pub async fn suggest(bot: &BotState, wishes: &str, locale: &str)
    -> Result<Vec<Pick>, ApiError>
{
    let wishes = wishes.trim();
    if wishes.is_empty() || wishes.chars().count() > MAX_WISHES {
        return Err(ApiError::BadRequest("bot_bad_wishes".into()));
    }

    let key = bot
        .api_key
        .as_deref()
        .ok_or_else(|| ApiError::Unavailable("bot_not_configured".into()))?;

    let answer = gemini::generate(&bot.http, &bot.model, key, &prompt(wishes, locale))
        .await
        .map_err(|err| {
            log::warn!("bot: gemini call failed: {err}");
            ApiError::BadGateway("bot_unavailable".into())
        })?;

    let candidates = parse(&answer)?.into_iter().take(CANDIDATES).collect::<Vec<_>>();

    // All the catalogue searches at once: archive.org can take a few
    // seconds, and doing them one by one would make the bot feel broken.
    let searches = candidates
        .iter()
        .map(|candidate| media::search_catalogue(&bot.media, candidate.title.trim(), None));
    let results = join_all(searches).await;

    let mut picks: Vec<Pick> = Vec::new();
    for (candidate, items) in candidates.into_iter().zip(results) {
        let Some(item) = items
            .into_iter()
            .filter(|item| title_matches(&candidate.title, &item.title))
            .max_by_key(|item| year_score(candidate.year, item.year))
        else {
            continue;
        };
        // Two proposals can land on the same film: keep it once.
        if picks.iter().any(|pick| pick.provider == item.provider && pick.id == item.id) {
            continue;
        }
        picks.push(Pick {
            provider: item.provider,
            id: item.id,
            title: item.title,
            year: item.year,
            thumbnail: item.thumbnail,
            why: candidate.why.trim().to_string(),
        });
        if picks.len() == PICKS {
            break;
        }
    }

    if picks.is_empty() {
        // Everything the model proposed is absent from the catalogue: an
        // honest answer rather than inventing films.
        return Err(ApiError::BadGateway("bot_no_match".into()));
    }
    Ok(picks)
}

// The instructions sent to the model. Kept short: a long prompt costs
// tokens and buys nothing here.
fn prompt(wishes: &str, locale: &str)
    -> String
{
    let language = if locale == "en" { "English" } else { "French" };
    format!(
        "You run the film-picking bot of SyncWatch, a site that only streams legal, free \
         video: public-domain classics, Creative Commons films and documentaries from \
         Internet Archive and PeerTube.\n\n\
         What the audience wants: \"{wishes}\"\n\n\
         Suggest {CANDIDATES} films or documentaries that really exist and are commonly \
         found in those catalogues. Favour classics, public-domain titles and well-known \
         documentaries. For each: the exact title, the year, and a short reason (12 words \
         maximum) that answers the request.\n\n\
         Answer with JSON only, no text around it, in this exact shape:\n\
         {{\"picks\":[{{\"title\":\"Metropolis\",\"year\":1927,\"why\":\"...\"}}]}}\n\
         Write the reasons in {language}."
    )
}

// The model is asked for raw JSON, but a code fence or a stray sentence
// around it is common enough to be worth stripping before parsing.
fn parse(answer: &str)
    -> Result<Vec<Candidate>, ApiError>
{
    let (Some(start), Some(end)) = (answer.find('{'), answer.rfind('}')) else {
        log::warn!("bot: answer contains no JSON object");
        return Err(ApiError::BadGateway("bot_bad_answer".into()));
    };
    let parsed: ModelAnswer = serde_json::from_str(&answer[start..=end]).map_err(|err| {
        log::warn!("bot: unparsable answer: {err}");
        ApiError::BadGateway("bot_bad_answer".into())
    })?;
    Ok(parsed.picks)
}

// Between two catalogue entries carrying the same title, the one from the
// year the model meant is the right one.
fn year_score(wanted: Option<i32>, found: Option<i32>)
    -> u8
{
    match (wanted, found) {
        (Some(wanted), Some(found)) if wanted == found => 2,
        (Some(_), Some(_)) => 0,
        _ => 1,
    }
}

// Catalogue titles are long ("Nosferatu (1922) : Free Download, Borrow,
// and Streaming"), so a substring test in either direction is enough to
// know we are looking at the same film.
fn title_matches(wanted: &str, found: &str)
    -> bool
{
    let wanted = normalize(wanted);
    let found = normalize(found);
    wanted.len() >= 4 && (found.contains(&wanted) || wanted.contains(&found))
}

// Lowercase, and everything that is not a letter or a digit becomes a
// space: "L'Atalante (1934)" and "l atalante 1934" then compare equal.
fn normalize(text: &str)
    -> String
{
    let lowered: String = text.chars().flat_map(char::to_lowercase).collect();
    lowered
        .split(|c: char| !c.is_alphanumeric())
        .filter(|word| !word.is_empty())
        .collect::<Vec<_>>()
        .join(" ")
}

#[cfg(test)]
mod tests {
    use super::*;

    // Catalogue titles are noisy: punctuation, year, marketing text.
    #[test]
    fn normalize_drops_punctuation_and_case() {
        assert_eq!(normalize("L'Atalante (1934)"), "l atalante 1934");
        assert_eq!(normalize("  METROPOLIS  "), "metropolis");
    }

    // The match is deliberately loose in both directions.
    #[test]
    fn title_matches_accepts_long_catalogue_titles() {
        assert!(title_matches(
            "Nosferatu",
            "Nosferatu (1922) : Free Download, Borrow, and Streaming"
        ));
        assert!(title_matches("Metropolis 1927", "Metropolis"));
        assert!(!title_matches("Metropolis", "Nosferatu"));
        // Too short to be meaningful: refused rather than matching everything.
        assert!(!title_matches("Up", "Up in the Air"));
    }

    #[test]
    fn year_score_prefers_the_right_year() {
        assert!(year_score(Some(1927), Some(1927)) > year_score(Some(1927), Some(2001)));
        assert!(year_score(Some(1927), None) > year_score(Some(1927), Some(2001)));
    }

    // The model is asked for raw JSON but sometimes wraps it in prose or a
    // code fence: both must still parse.
    #[test]
    fn parse_reads_json_even_when_wrapped() {
        let answer = "Voici :\n```json\n{\"picks\":[{\"title\":\"Metropolis\",\"year\":1927,\"why\":\"Un classique\"}]}\n```";
        let picks = parse(answer).expect("should parse");
        assert_eq!(picks.len(), 1);
        assert_eq!(picks[0].title, "Metropolis");
        assert_eq!(picks[0].year, Some(1927));
    }

    #[test]
    fn parse_rejects_an_answer_without_json() {
        assert!(parse("Je ne sais pas.").is_err());
    }
}
