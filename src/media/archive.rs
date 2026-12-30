// Source: Internet Archive, "feature_films" collection (public domain
// movies). Public API, no key required: https://archive.org/developers/

use reqwest::Url;
use serde::Deserialize;
use serde_json::Value;

use super::{MediaClient, MediaDetails, MediaItem, ProviderId, StreamKind, StreamLink, MAX_RESULTS_PER_PROVIDER};

const SEARCH_URL: &str = "https://archive.org/advancedsearch.php";
const METADATA_URL: &str = "https://archive.org/metadata/";
const DOWNLOAD_URL: &str = "https://archive.org/download/";
const THUMBNAIL_URL: &str = "https://archive.org/services/img/";

#[derive(Deserialize)]
struct SearchResponse {
    response: SearchDocs,
}

#[derive(Deserialize)]
struct SearchDocs {
    docs: Vec<SearchDoc>,
}

// `title` and `year` are sometimes strings, sometimes numbers or
// arrays: kept as a raw Value and normalized ourselves.
#[derive(Deserialize)]
struct SearchDoc {
    identifier: String,
    title: Option<Value>,
    year: Option<Value>,
    // "1968" or "1968-10-01": the film's own date, not the upload's.
    date: Option<Value>,
}

#[derive(Deserialize)]
struct MetadataResponse {
    #[serde(default)]
    metadata: ItemMetadata,
    #[serde(default)]
    files: Vec<MetadataFile>,
}

#[derive(Deserialize, Default)]
struct ItemMetadata {
    title: Option<Value>,
    description: Option<Value>,
    year: Option<Value>,
    date: Option<Value>,
}

#[derive(Deserialize)]
struct MetadataFile {
    name: String,
    format: Option<String>,
    height: Option<String>,
}

// Archive identifiers only ever contain [A-Za-z0-9._-]. Validating this
// prevents injecting "../" or some other URL into the request path.
pub fn is_valid_id(id: &str)
    -> bool
{
    !id.is_empty()
        && id.len() <= 100
        && !id.starts_with('.')
        && id.chars().all(|c| c.is_ascii_alphanumeric() || matches!(c, '.' | '_' | '-'))
}

// Searches the feature_films collection by title and maps the results
// to our common MediaItem shape.
pub async fn search(client: &MediaClient, query: &str, popular: bool, decade: Option<u16>)
    -> Result<Vec<MediaItem>, reqwest::Error>
{
    // Archive search uses Lucene syntax: without sanitizing, a user could
    // write `x) OR mediatype:(texts` and broaden the query. Only letters,
    // digits and spaces are kept.
    let terms: String = query
        .chars()
        .map(|c| if c.is_alphanumeric() { c } else { ' ' })
        .collect();
    let terms = terms.split_whitespace().collect::<Vec<_>>().join(" ");
    // A popular row has no keyword at all: it asks for the whole collection,
    // best-watched first. A keyword search still needs its terms.
    if terms.is_empty() && !popular {
        return Ok(Vec::new());
    }

    let mut parts = vec![
        "mediatype:movies".to_string(),
        "collection:feature_films".to_string(),
    ];
    if let Some(first_year) = decade {
        parts.push(format!("year:[{first_year} TO {}]", first_year + 9));
    }
    if !terms.is_empty() {
        parts.push(format!("title:({terms})"));
    }
    let lucene = parts.join(" AND ");
    let rows = MAX_RESULTS_PER_PROVIDER.to_string();

    let mut request = client.http.get(SEARCH_URL).query(&[
        ("q", lucene.as_str()),
        ("fl[]", "identifier"),
        ("fl[]", "title"),
        ("fl[]", "year"),
        ("fl[]", "date"),
        ("rows", rows.as_str()),
        ("output", "json"),
    ]);
    // What the archive's own visitors watch most: a far better "what to watch
    // tonight" signal than matching a keyword against the title.
    if popular {
        request = request.query(&[("sort[]", "downloads desc")]);
    }
    let body: SearchResponse = client.get_json(request).await?;

    let items = body
        .response
        .docs
        .into_iter()
        .filter(|doc| is_valid_id(&doc.identifier))
        .map(|doc| MediaItem {
            provider: ProviderId::Archive,
            title: doc.title.as_ref().and_then(value_to_string).unwrap_or_else(|| doc.identifier.clone()),
            // `date` is the film's own date; `year` on a re-upload is often
            // the year the file was posted, which is how a 1963 film ends up
            // labelled 2021.
            year: doc
                .date
                .as_ref()
                .and_then(value_to_string)
                .and_then(|d| d.get(..4).and_then(|y| y.parse().ok()))
                .or_else(|| doc.year.as_ref().and_then(value_to_string).and_then(|y| y.parse().ok())),
            thumbnail: Some(format!("{THUMBNAIL_URL}{}", doc.identifier)),
            duration_seconds: None,
            id: doc.identifier,
        })
        .collect();

    Ok(items)
}

// Fetches an item's metadata and derives its playable MP4 streams from
// the file listing.
pub async fn details(client: &MediaClient, id: &str)
    -> Result<MediaDetails, reqwest::Error>
{
    let request = client
        .http
        .get(join_segment(METADATA_URL, id));
    let body: MetadataResponse = client.get_json(request).await?;

    let streams = body
        .files
        .into_iter()
        .filter(|file| {
            let is_mp4 = file.name.to_ascii_lowercase().ends_with(".mp4");
            let is_video = file.format.as_deref().is_some_and(|f| f.contains("MPEG4") || f.contains("h.264"));
            is_mp4 && is_video
        })
        .map(|file| StreamLink {
            kind: StreamKind::Mp4,
            url: join_segment(&format!("{DOWNLOAD_URL}{id}/"), &file.name).to_string(),
            quality: file.height.map(|h| format!("{h}p")),
        })
        .collect();

    let meta = body.metadata;
    // `year` is often absent, `date` is "1968" or "1968-10-01".
    let year = meta
        .date
        .or(meta.year)
        .as_ref()
        .and_then(value_to_string)
        .and_then(|d| d.get(..4).and_then(|y| y.parse().ok()));

    Ok(MediaDetails {
        item: MediaItem {
            provider: ProviderId::Archive,
            id: id.to_string(),
            title: meta.title.as_ref().and_then(value_to_string).unwrap_or_else(|| id.to_string()),
            year,
            thumbnail: Some(format!("{THUMBNAIL_URL}{id}")),
            duration_seconds: None,
        },
        description: meta.description.as_ref().and_then(value_to_string),
        backdrop: None,
        streams,
    })
}

// Appends a path segment with proper encoding (spaces, '#', '?'...)
// instead of concatenating raw strings.
fn join_segment(base: &str, segment: &str)
    -> Url
{
    let mut url = Url::parse(base).expect("hardcoded base URL is valid");
    url.path_segments_mut()
        .expect("https URL can have path segments")
        .pop_if_empty()
        .push(segment);
    url
}

// Normalizes Archive's inconsistent JSON shape (string, number, or
// array) for a metadata field into a plain string.
fn value_to_string(value: &Value)
    -> Option<String>
{
    match value {
        Value::String(s) => Some(s.clone()),
        Value::Number(n) => Some(n.to_string()),
        Value::Array(values) => values.first().and_then(value_to_string),
        _ => None,
    }
}
