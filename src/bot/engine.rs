// The engine: ask the model for candidate titles, then keep only the ones
// the catalogue can actually play. The model never decides alone - it
// proposes, the catalogue disposes.

use futures_util::future::join_all;
use serde::{Deserialize, Serialize};

use super::{gemini, BotState};
use crate::errors::ApiError;
use crate::media::{self, ProviderId};

// How many titles we ask for per call, and how many we finally show. The
// margin covers the proposals that turn out not to be in the catalogue.
const CANDIDATES: usize = 9;
const PICKS: usize = 3;
// At most two calls to the model: if too few proposals were found in the
// catalogue, one more round asks for others rather than showing a short
// list.
const ROUNDS: usize = 2;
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

    let mut picks: Vec<Pick> = Vec::new();
    let mut proposed: Vec<String> = Vec::new();

    for round in 0..ROUNDS {
        let prompt = prompt(wishes, locale, &proposed);
        let answer = match gemini::generate(&bot.http, &bot.model, key, &prompt).await {
            Ok(answer) => answer,
            // A failed second round keeps the picks already found.
            Err(err) if round > 0 => {
                log::warn!("bot: second gemini call failed: {err}");
                break;
            }
            Err(err) => {
                log::warn!("bot: gemini call failed: {err}");
                return Err(ApiError::BadGateway("bot_unavailable".into()));
            }
        };

        let candidates = match parse(&answer) {
            Ok(candidates) => candidates,
            Err(err) if round > 0 => {
                log::warn!("bot: unparsable second answer: {err:?}");
                break;
            }
            Err(err) => return Err(err),
        };
        if candidates.is_empty() {
            break;
        }
        proposed.extend(candidates.iter().map(|candidate| candidate.title.clone()));

        resolve(bot, &candidates, &mut picks).await;
        if picks.len() >= PICKS {
            break;
        }
    }

    if picks.is_empty() {
        // Everything the model proposed is absent from the catalogue: an
        // honest answer rather than inventing films.
        return Err(ApiError::BadGateway("bot_no_match".into()));
    }
    picks.truncate(PICKS);
    Ok(picks)
}

// Looks every proposal up in the catalogue, all at once (archive.org can
// take a few seconds; doing them one by one would make the bot feel
// broken), and appends the ones that really exist.
async fn resolve(bot: &BotState, candidates: &[Candidate], picks: &mut Vec<Pick>)
{
    let searches = candidates
        .iter()
        .map(|candidate| media::search_catalogue(&bot.media, candidate.title.trim(), None, false, None));
    let results = join_all(searches).await;

    for (candidate, items) in candidates.iter().zip(results) {
        let Some(item) = items
            .into_iter()
            .filter(|item| {
                title_matches(&candidate.title, candidate.year, &item.title, item.year)
            })
            .max_by_key(|item| year_score(candidate.year, item.year))
        else {
            // Not in the catalogue: dropped, never guessed.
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
            return;
        }
    }
}

// The instructions sent to the model. Kept short: a long prompt costs
// tokens and buys nothing here.
fn prompt(wishes: &str, locale: &str, already: &[String])
    -> String
{
    let language = if locale == "en" { "English" } else { "French" };

    let repeat = if already.is_empty() {
        String::new()
    } else {
        format!(
            "\nDo not propose any of these again: {}.\n",
            already.join(", ")
        )
    };

    format!(
        "You run the film-picking bot of SyncWatch, a site that only streams legal, free \
         video: public-domain classics, Creative Commons films and documentaries from \
         Internet Archive and PeerTube.\n\n\
         What the audience wants: \"{wishes}\"\n{repeat}\n\
         Suggest {CANDIDATES} films or documentaries that really exist and are commonly \
         found in those catalogues. Favour classics, public-domain titles and well-known \
         documentaries. Use the exact original title of the film, without adding the year \
         to it. For each: the title, the year, and a short reason (12 words maximum) that \
         answers the request.\n\n\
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

// Is this catalogue entry the film the model meant?
//
// The title must match from the first word (catalogue titles often append
// the year, the studio, "Free Download..."): a plain substring test is not
// enough, it made "The Kid" match "Billy The Kid (1944) FRONTIER OUTLAWS".
// When both years are known they must agree too.
fn title_matches(wanted: &str, wanted_year: Option<i32>, found: &str, found_year: Option<i32>)
    -> bool
{
    let wanted_words = words(wanted);
    let found_words = words(found);
    if wanted_words.is_empty() || found_words.is_empty() {
        return false;
    }

    // A single short word matches far too much ("Up", "It", "The Kid").
    if wanted_words.len() == 1 && wanted_words[0].len() < 4 {
        return false;
    }

    if !(starts_with(&found_words, &wanted_words) || starts_with(&wanted_words, &found_words)) {
        return false;
    }

    match (wanted_year, found_year) {
        // One year of tolerance: release year vs catalogue date.
        (Some(wanted_year), Some(found_year)) => (wanted_year - found_year).abs() <= 1,
        _ => true,
    }
}

// True when `haystack` begins with all of `prefix`.
fn starts_with(haystack: &[String], prefix: &[String])
    -> bool
{
    prefix.len() <= haystack.len() && haystack[..prefix.len()] == *prefix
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

// Lowercase words, punctuation removed: "L'Atalante (1934)" becomes
// ["l", "atalante", "1934"], the same shape as the catalogue's title.
fn words(text: &str)
    -> Vec<String>
{
    let lowered: String = text.chars().flat_map(char::to_lowercase).collect();
    lowered
        .split(|c: char| !c.is_alphanumeric())
        .filter(|word| !word.is_empty())
        .map(str::to_string)
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn words_drop_punctuation_and_case() {
        assert_eq!(words("L'Atalante (1934)"), vec!["l", "atalante", "1934"]);
        assert_eq!(words("  METROPOLIS  "), vec!["metropolis"]);
    }

    // The real failure: "The Kid" (Chaplin) must not become a western.
    #[test]
    fn rejects_a_title_that_only_appears_in_the_middle() {
        assert!(!title_matches(
            "The Kid",
            Some(1921),
            "Billy The Kid ( 1944) FRONTIER OUTLAWS",
            Some(1944)
        ));
        assert!(!title_matches(
            "The Kid",
            None,
            "Billy The Kid ( 1944) FRONTIER OUTLAWS",
            None
        ));
    }

    #[test]
    fn accepts_catalogue_titles_that_start_with_the_film() {
        assert!(title_matches(
            "Nosferatu",
            Some(1922),
            "Nosferatu (1922) : Free Download, Borrow, and Streaming",
            Some(1922)
        ));
        assert!(title_matches("The Kid", Some(1921), "The Kid (1921)", Some(1921)));
        // The model sometimes keeps the year in its title.
        assert!(title_matches("Metropolis 1927", None, "Metropolis (1927)", Some(1927)));
        // The catalogue entry is a shorter form of what the model wrote.
        assert!(title_matches("Nosferatu 1922", None, "Nosferatu", None));
    }

    // Same title, wrong decade: dropped.
    #[test]
    fn rejects_a_different_film_with_the_same_title() {
        assert!(!title_matches("The Kid", Some(1921), "The Kid", Some(1999)));
    }

    // Too short to mean anything on its own.
    #[test]
    fn rejects_single_short_words() {
        assert!(!title_matches("Up", None, "Up in the Air", None));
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
