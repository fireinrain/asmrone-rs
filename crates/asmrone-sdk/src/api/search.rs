//! Work search: `GET /api/search/{keyword}` and `POST /api/search/`.

use serde::Serialize;

use crate::client::Client;
use crate::domain::WorkPage;
use crate::domain::search::SearchQuery;
use crate::error::Result;
use crate::query::WorkQuery;

/// Percent-encode the keyword the way `encodeURIComponent` does, so `$tag:…$`
/// filters survive the path segment.
fn encode_keyword(keyword: &str) -> String {
    let mut out = String::with_capacity(keyword.len());
    for byte in keyword.bytes() {
        match byte {
            b'A'..=b'Z'
            | b'a'..=b'z'
            | b'0'..=b'9'
            | b'-'
            | b'.'
            | b'_'
            | b'~'
            | b'!'
            | b'*'
            | b'\''
            | b'('
            | b')' => out.push(byte as char),
            _ => out.push_str(&format!("%{byte:02X}")),
        }
    }
    out
}

/// Request body for `POST /api/search/`.
#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct SearchBody {
    pub keyword: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub order: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub sort: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub page: Option<u32>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub page_size: Option<u32>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub seed: Option<u64>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub subtitle: Option<u8>,
    pub local_subtitled_works: Vec<u32>,
    pub include_translation_works: bool,
    pub with_playlist_status: Vec<String>,
}

impl SearchBody {
    pub fn new(keyword: impl Into<String>, query: &WorkQuery) -> Self {
        Self {
            keyword: keyword.into(),
            order: query.order.map(|order| order.as_str().to_owned()),
            sort: query.sort.map(|sort| sort.as_str().to_owned()),
            page: query.page,
            page_size: query.page_size,
            seed: query.seed,
            subtitle: query.subtitle,
            local_subtitled_works: query.local_subtitled_works.clone(),
            include_translation_works: true,
            with_playlist_status: query.with_playlist_status.clone(),
        }
    }
}

/// Search using the raw keyword string.
///
/// Mirrors the web client's heuristic: POST is used when local subtitles are
/// involved or the keyword is too long for a path segment (> 500 bytes).
pub async fn search(client: &Client, keyword: &str, query: &WorkQuery) -> Result<WorkPage> {
    let needs_post = (query.subtitle.is_some() && !query.local_subtitled_works.is_empty())
        || keyword.len() > 500;
    if needs_post {
        client
            .post("search/", &SearchBody::new(keyword, query))
            .await
    } else {
        let mut params = query.to_params();
        params = params.set("includeTranslationWorks", true);
        let path = format!("search/{}", encode_keyword(keyword));
        client.get(&path, &params).await
    }
}

/// Search from a structured [`SearchQuery`].
pub async fn search_query(
    client: &Client,
    query: &SearchQuery,
    options: &WorkQuery,
) -> Result<WorkPage> {
    query.validate_namespaces()?;
    search(client, &query.to_keyword(), options).await
}

/// `GET /api/search/{keyword}` only, for callers that need to force GET.
pub async fn search_get(client: &Client, keyword: &str, query: &WorkQuery) -> Result<WorkPage> {
    let mut params = query.to_params();
    params = params.set("includeTranslationWorks", true);
    let path = format!("search/{}", encode_keyword(keyword));
    client.get(&path, &params).await
}

/// `POST /api/search/` only, for callers that need to force POST.
pub async fn search_post(client: &Client, keyword: &str, query: &WorkQuery) -> Result<WorkPage> {
    client
        .post("search/", &SearchBody::new(keyword, query))
        .await
}

/// Convenience: search with an empty [`WorkQuery`].
pub async fn search_plain(client: &Client, keyword: &str) -> Result<WorkPage> {
    search(client, keyword, &WorkQuery::new()).await
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn encodes_full_special_keyword() {
        assert_eq!(
            encode_keyword("$tag:耳かき$"),
            "%24tag%3A%E8%80%B3%E3%81%8B%E3%81%8D%24"
        );
    }

    #[test]
    fn keeps_uri_component_safe_chars() {
        assert_eq!(encode_keyword("abc-_.~!*'()"), "abc-_.~!*'()");
    }

    #[test]
    fn search_body_uses_camel_case() {
        let query = WorkQuery::new().page(1).page_size(20);
        let body = serde_json::to_value(SearchBody::new("hello", &query)).expect("serialize");
        assert_eq!(body["pageSize"], 20);
        assert_eq!(body["includeTranslationWorks"], true);
        assert!(body.get("order").is_none());
    }

    #[test]
    fn post_is_selected_for_local_subtitles() {
        let mut query = WorkQuery::new().subtitle(1);
        query.local_subtitled_works = vec![1];
        assert!(query.requires_post());
    }
}
