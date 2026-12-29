// The only file that talks to Google. One POST to the Gemini API's
// `generateContent` method, with the key in a header rather than in the
// URL so it never lands in an access log or a proxy cache.

use std::time::Duration;

use serde::Deserialize;

const TIMEOUT: Duration = Duration::from_secs(20);
const MAX_OUTPUT_TOKENS: u32 = 1024;

#[derive(Deserialize)]
struct Response {
    #[serde(default)]
    candidates: Vec<Candidate>,
}

#[derive(Deserialize)]
struct Candidate {
    content: Option<Content>,
}

#[derive(Deserialize)]
struct Content {
    #[serde(default)]
    parts: Vec<Part>,
}

#[derive(Deserialize)]
struct Part {
    #[serde(default)]
    text: String,
}

// Sends the prompt and returns the model's raw text answer.
// `Err` carries a short diagnostic for the log: it is never shown to the
// user (the API returns a generic "bot unavailable" instead).
pub async fn generate(http: &reqwest::Client, model: &str, key: &str, prompt: &str)
    -> Result<String, String>
{
    let url = format!(
        "https://generativelanguage.googleapis.com/v1beta/models/{model}:generateContent"
    );
    let body = serde_json::json!({
        "contents": [{ "role": "user", "parts": [{ "text": prompt }] }],
        "generationConfig": { "maxOutputTokens": MAX_OUTPUT_TOKENS }
    });

    let response = http
        .post(&url)
        .header("x-goog-api-key", key)
        .timeout(TIMEOUT)
        .json(&body)
        .send()
        .await
        .map_err(|err| format!("request failed: {err}"))?;

    let status = response.status();
    let text = response
        .text()
        .await
        .map_err(|err| format!("unreadable body: {err}"))?;

    if !status.is_success() {
        // The API's own message is useful (quota, bad model id, bad key) and
        // never contains the key itself. Truncated to keep the log readable.
        let short: String = text.chars().take(300).collect();
        return Err(format!("HTTP {status}: {short}"));
    }

    let parsed: Response =
        serde_json::from_str(&text).map_err(|err| format!("unexpected JSON: {err}"))?;

    // A response can be split over several parts: join them all.
    let answer: String = parsed
        .candidates
        .into_iter()
        .filter_map(|candidate| candidate.content)
        .flat_map(|content| content.parts)
        .map(|part| part.text)
        .collect();

    if answer.trim().is_empty() {
        return Err("empty answer".to_string());
    }
    Ok(answer)
}
