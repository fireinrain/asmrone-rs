//! Typed query-string construction for the list endpoints.
//!
//! The web client distinguishes between "omit the parameter" and "send it
//! explicitly", and several endpoints accept arrays that must be encoded as
//! repeated `key=value` pairs. Building the query here keeps those rules in
//! one place instead of scattering `format!` calls across the API layer.

use crate::domain::common::{SortDirection, SortOrder};

/// A query parameter that may be a scalar or a repeated list.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Value {
    Str(String),
    Num(u64),
    Bool(bool),
    List(Vec<String>),
}

impl Value {
    fn write_into(&self, key: &str, out: &mut String) {
        match self {
            Value::Str(text) => push_pair(out, key, text),
            Value::Num(number) => push_pair(out, key, &number.to_string()),
            Value::Bool(flag) => push_pair(out, key, if *flag { "true" } else { "false" }),
            Value::List(items) => {
                for item in items {
                    push_pair(out, key, item);
                }
            }
        }
    }
}

/// Ordered collection of query parameters. Order is preserved so URLs stay
/// stable and easy to compare in tests.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct QueryParams {
    pairs: Vec<(String, Value)>,
}

impl QueryParams {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn is_empty(&self) -> bool {
        self.pairs.is_empty()
    }

    /// Add a parameter, replacing any existing value for the same key.
    pub fn set(mut self, key: impl Into<String>, value: impl Into<Value>) -> Self {
        let key = key.into();
        if let Some(slot) = self.pairs.iter_mut().find(|(existing, _)| existing == &key) {
            slot.1 = value.into();
        } else {
            self.pairs.push((key, value.into()));
        }
        self
    }

    /// Add a parameter only when the value is present.
    pub fn set_opt(self, key: impl Into<String>, value: Option<impl Into<Value>>) -> Self {
        match value {
            Some(value) => self.set(key, value),
            None => self,
        }
    }

    pub fn set_list(self, key: impl Into<String>, items: Vec<String>) -> Self {
        self.set(key, Value::List(items))
    }

    /// Render as `a=1&b=2` with percent-encoding applied to each component.
    pub fn to_query_string(&self) -> String {
        let mut out = String::new();
        for (key, value) in &self.pairs {
            value.write_into(key, &mut out);
        }
        out
    }
}

impl From<String> for Value {
    fn from(value: String) -> Self {
        Value::Str(value)
    }
}

impl From<&str> for Value {
    fn from(value: &str) -> Self {
        Value::Str(value.to_owned())
    }
}

impl From<u64> for Value {
    fn from(value: u64) -> Self {
        Value::Num(value)
    }
}

impl From<u32> for Value {
    fn from(value: u32) -> Self {
        Value::Num(u64::from(value))
    }
}

impl From<bool> for Value {
    fn from(value: bool) -> Self {
        Value::Bool(value)
    }
}

fn push_pair(out: &mut String, key: &str, value: &str) {
    if !out.is_empty() {
        out.push('&');
    }
    out.push_str(&encode(key));
    out.push('=');
    out.push_str(&encode(value));
}

/// Percent-encode a query component (RFC 3986 unreserved set only).
fn encode(raw: &str) -> String {
    let mut out = String::with_capacity(raw.len());
    for byte in raw.bytes() {
        match byte {
            b'A'..=b'Z' | b'a'..=b'z' | b'0'..=b'9' | b'-' | b'.' | b'_' | b'~' => {
                out.push(byte as char);
            }
            _ => out.push_str(&format!("%{byte:02X}")),
        }
    }
    out
}

/// Parameters accepted by `/api/works` and `/api/search/*`.
#[derive(Debug, Clone, Default)]
pub struct WorkQuery {
    pub order: Option<SortOrder>,
    pub sort: Option<SortDirection>,
    pub page: Option<u32>,
    pub page_size: Option<u32>,
    pub seed: Option<u64>,
    /// `0` (any) / `1` (with subtitles) / `2` (without).
    pub subtitle: Option<u8>,
    /// Work ids the client has already downloaded subtitles for.
    pub local_subtitled_works: Vec<u32>,
    /// Playlist ids to report membership status for.
    pub with_playlist_status: Vec<String>,
}

impl WorkQuery {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn order(mut self, order: SortOrder, direction: SortDirection) -> Self {
        self.order = Some(order);
        self.sort = Some(direction);
        self
    }

    pub fn page(mut self, page: u32) -> Self {
        self.page = Some(page);
        self
    }

    pub fn page_size(mut self, page_size: u32) -> Self {
        self.page_size = Some(page_size);
        self
    }

    pub fn seed(mut self, seed: u64) -> Self {
        self.seed = Some(seed);
        self
    }

    pub fn subtitle(mut self, subtitle: u8) -> Self {
        self.subtitle = Some(subtitle);
        self
    }

    /// Build the query string for the GET variant.
    pub fn to_params(&self) -> QueryParams {
        let mut params = QueryParams::new()
            .set_opt("order", self.order.map(|order| order.as_str()))
            .set_opt("sort", self.sort.map(|sort| sort.as_str()))
            .set_opt("page", self.page)
            .set_opt("pageSize", self.page_size)
            .set_opt("seed", self.seed)
            .set_opt("subtitle", self.subtitle.map(u64::from));
        if !self.with_playlist_status.is_empty() {
            params = params.set_list("withPlaylistStatus", self.with_playlist_status.clone());
        }
        params
    }

    /// `true` when the request needs the POST body variant, because the web
    /// client only POSTs when it must send `localSubtitledWorks`.
    pub fn requires_post(&self) -> bool {
        self.subtitle.is_some() && !self.local_subtitled_works.is_empty()
    }

    /// Serialize the POST body used by `/api/works`.
    ///
    /// Absent options are omitted rather than sent as `null`, matching the
    /// behaviour of the web client's `axios` JSON serialization.
    pub fn to_body(&self) -> serde_json::Value {
        let mut map = serde_json::Map::new();
        if let Some(order) = self.order {
            map.insert("order".to_owned(), order.as_str().into());
        }
        if let Some(sort) = self.sort {
            map.insert("sort".to_owned(), sort.as_str().into());
        }
        if let Some(page) = self.page {
            map.insert("page".to_owned(), page.into());
        }
        if let Some(page_size) = self.page_size {
            map.insert("pageSize".to_owned(), page_size.into());
        }
        if let Some(seed) = self.seed {
            map.insert("seed".to_owned(), seed.into());
        }
        if let Some(subtitle) = self.subtitle {
            map.insert("subtitle".to_owned(), subtitle.into());
        }
        map.insert(
            "localSubtitledWorks".to_owned(),
            self.local_subtitled_works.clone().into(),
        );
        map.insert(
            "withPlaylistStatus".to_owned(),
            self.with_playlist_status.clone().into(),
        );
        serde_json::Value::Object(map)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn encodes_basic_params() {
        let query = WorkQuery::new()
            .order(SortOrder::Release, SortDirection::Desc)
            .page(2)
            .page_size(20);
        assert_eq!(
            query.to_params().to_query_string(),
            "order=release&sort=desc&page=2&pageSize=20"
        );
    }

    #[test]
    fn encodes_repeated_lists() {
        let query = WorkQuery::new();
        let mut params = query.to_params();
        params = params.set_list("withPlaylistStatus", vec!["a".to_owned(), "b".to_owned()]);
        assert_eq!(
            params.to_query_string(),
            "withPlaylistStatus=a&withPlaylistStatus=b"
        );
    }

    #[test]
    fn percent_encodes_values() {
        let params = QueryParams::new().set("keyword", "耳かき & more");
        assert_eq!(
            params.to_query_string(),
            "keyword=%E8%80%B3%E3%81%8B%E3%81%8D%20%26%20more"
        );
    }

    #[test]
    fn post_is_only_required_for_local_subtitles() {
        let mut query = WorkQuery::new().subtitle(1);
        assert!(!query.requires_post());
        query.local_subtitled_works = vec![1, 2, 3];
        assert!(query.requires_post());
    }
}
