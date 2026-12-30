// The only file that talks to Google. One POST to the Gemini API's
// `generateContent` method, with the key in a header rather than in the
// URL so it never lands in an access log or a proxy cache.
//
// Two traps this file handles, both learned the hard way:
//  - recent Gemini models "think" before answering, and the thinking
//    tokens are counted against maxOutputTokens: with the default thinking
//    level, a short answer can be squeezed out completely. We ask for the
//    minimal thinking level, and still read the answer defensively.
//  - the response is a list of parts, some of which are thoughts
//    (`"thought": true`) and must never be mistaken for the answer.

use std::time::Duration;

use serde::Deserialize;

const TIMEOUT: Duration = Duration::from_secs(25);
// Generous on purpose: on the models that think, the reasoning is billed
// against this same budget before the answer even starts.
const MAX_OUTPUT_TOKENS: u32 = 2048;

#[derive(Deserialize, Default)]
#[serde(rename_all = "camelCase")]
struct Response {
    #[serde(default)]
    candidates: Vec<Candidate>,
    #[serde(default)]
    prompt_feedback: Option<PromptFeedback>,
    #[serde(default)]
    usage_metadata: Option<UsageMetadata>,
}

#[derive(Deserialize, Default)]
#[serde(rename_all = "camelCase")]
struct Candidate {
    #[serde(default)]
    content: Option<Content>,
    // STOP (normal), MAX_TOKENS (ran out), SAFETY, RECITATION...
    #[serde(default)]
    finish_reason: Option<String>,
}

#[derive(Deserialize, Default)]
struct Content {
    #[serde(default)]
    parts: Vec<Part>,
}

#[derive(Deserialize, Default)]
struct Part {
    #[serde(default)]
    text: Option<String>,
    // true on the model's internal reasoning, absent on the actual answer.
    #[serde(default)]
    thought: Option<bool>,
}

#[derive(Deserialize, Default)]
#[serde(rename_all = "camelCase")]
struct PromptFeedback {
    #[serde(default)]
    block_reason: Option<String>,
}

#[derive(Deserialize, Default)]
#[serde(rename_all = "camelCase")]
struct UsageMetadata {
    #[serde(default)]
    prompt_token_count: Option<u32>,
    #[serde(default)]
    thoughts_token_count: Option<u32>,
    #[serde(default)]
    candidates_token_count: Option<u32>,
}

// Sends the prompt and returns the model's raw text answer.
// `Err` carries a short diagnostic for the log: it is never shown to the
// user (the API returns a generic "bot unavailable" instead), and it never
// contains the key.
pub async fn generate(http: &reqwest::Client, model: &str, key: &str, prompt: &str)
    -> Result<String, String>
{
    let url = format!(
        "https://generativelanguage.googleapis.com/v1beta/models/{model}:generateContent"
    );

    // First attempt: minimal thinking, so the tokens go to the answer.
    let body = request_body(prompt, true);
    let (status, text) = send(http, &url, key, &body).await?;

    // A model that does not know the thinking options rejects them with a
    // 400: retry once with the plain body rather than staying broken if the
    // configured model id is an older one.
    let (status, text) = if status == reqwest::StatusCode::BAD_REQUEST {
        log::info!("bot: model rejected the thinking options, retrying without them");
        send(http, &url, key, &request_body(prompt, false)).await?
    } else {
        (status, text)
    };

    if !status.is_success() {
        // The API's own message is useful (quota, bad model id, bad key) and
        // never contains the key itself. Truncated to keep the log readable.
        let short: String = text.chars().take(300).collect();
        return Err(format!("HTTP {status}: {short}"));
    }

    let parsed: Response =
        serde_json::from_str(&text).map_err(|err| format!("unexpected JSON: {err}"))?;

    answer_from(&parsed)
}

// The request body. `thinking` adds the thinking options (Gemini 3+ only).
fn request_body(prompt: &str, thinking: bool)
    -> serde_json::Value
{
    let mut config = serde_json::json!({ "maxOutputTokens": MAX_OUTPUT_TOKENS });
    if thinking {
        // MINIMAL: a film picker needs no deep reasoning, and thinking
        // tokens would otherwise eat the answer's budget.
        config["thinkingConfig"] = serde_json::json!({ "thinkingLevel": "MINIMAL" });
    }

    serde_json::json!({
        "contents": [{ "role": "user", "parts": [{ "text": prompt }] }],
        "generationConfig": config
    })
}

// One HTTP round trip: returns the status and the raw body.
async fn send(http: &reqwest::Client, url: &str, key: &str, body: &serde_json::Value)
    -> Result<(reqwest::StatusCode, String), String>
{
    let response = http
        .post(url)
        .header("x-goog-api-key", key)
        .timeout(TIMEOUT)
        .json(body)
        .send()
        .await
        .map_err(|err| format!("request failed: {err}"))?;

    let status = response.status();
    let text = response
        .text()
        .await
        .map_err(|err| format!("unreadable body: {err}"))?;
    Ok((status, text))
}

// Pulls the answer out of a response: every text part that is not a
// thought, joined. An empty answer is an error, with everything needed to
// understand why (finish reason, token counts, safety block).
fn answer_from(response: &Response)
    -> Result<String, String>
{
    let mut answer = String::new();
    let mut finish = "none".to_string();

    for candidate in &response.candidates {
        finish = candidate
            .finish_reason
            .clone()
            .unwrap_or_else(|| "unspecified".to_string());
        if let Some(content) = &candidate.content {
            for part in &content.parts {
                if part.thought == Some(true) {
                    continue;
                }
                if let Some(text) = &part.text {
                    answer.push_str(text);
                }
            }
        }
    }

    if !answer.trim().is_empty() {
        return Ok(answer);
    }

    let block = response
        .prompt_feedback
        .as_ref()
        .and_then(|feedback| feedback.block_reason.clone())
        .unwrap_or_else(|| "none".to_string());
    let usage = response.usage_metadata.as_ref();
    Err(format!(
        "empty answer (finishReason={finish}, candidates={}, blockReason={block}, promptTokens={}, thoughtTokens={}, answerTokens={})",
        response.candidates.len(),
        usage.and_then(|u| u.prompt_token_count).unwrap_or(0),
        usage.and_then(|u| u.thoughts_token_count).unwrap_or(0),
        usage.and_then(|u| u.candidates_token_count).unwrap_or(0),
    ))
}

#[cfg(test)]
mod tests {
    use super::*;

    // The normal case: one text part.
    #[test]
    fn reads_the_text_part() {
        let response: Response = serde_json::from_str(
            r#"{"candidates":[{"content":{"parts":[{"text":"{\"picks\":[]}"}]},"finishReason":"STOP"}]}"#,
        )
        .unwrap();
        assert_eq!(answer_from(&response).unwrap(), "{\"picks\":[]}");
    }

    // Thinking models send their reasoning as parts flagged `thought`:
    // they must never be read as the answer.
    #[test]
    fn skips_thought_parts() {
        let response: Response = serde_json::from_str(
            r#"{"candidates":[{"content":{"parts":[
                {"text":"Let me think about it...","thought":true},
                {"text":"{\"picks\":[]}"}
            ]},"finishReason":"STOP"}]}"#,
        )
        .unwrap();
        assert_eq!(answer_from(&response).unwrap(), "{\"picks\":[]}");
    }

    // The failure seen in production: the whole budget went to thinking,
    // so there is no answer part at all.
    #[test]
    fn explains_an_answer_cut_off_by_the_token_budget() {
        let response: Response = serde_json::from_str(
            r#"{"candidates":[{"content":{"parts":[{"text":"thinking...","thought":true}]},"finishReason":"MAX_TOKENS"}],
                "usageMetadata":{"promptTokenCount":320,"thoughtsTokenCount":1024,"candidatesTokenCount":0}}"#,
        )
        .unwrap();
        let error = answer_from(&response).unwrap_err();
        assert!(error.contains("MAX_TOKENS"), "{error}");
        assert!(error.contains("thoughtTokens=1024"), "{error}");
    }

    // A safety block has no candidates at all.
    #[test]
    fn explains_a_blocked_prompt() {
        let response: Response =
            serde_json::from_str(r#"{"promptFeedback":{"blockReason":"SAFETY"}}"#).unwrap();
        let error = answer_from(&response).unwrap_err();
        assert!(error.contains("blockReason=SAFETY"), "{error}");
    }
}
