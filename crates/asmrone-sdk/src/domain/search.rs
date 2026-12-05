//! Advanced search keyword syntax used by the asmr.one web client.
//!
//! The grammar has four term shapes:
//! - plain text: `keyword`, `"quoted phrase"`, `-keyword`
//! - namespace only: `$tag`, `$-tag`
//! - partial special: `$tag:value`, `$-tag:value`
//! - full special: `$tag:value$`, `$-tag:value$`
//!
//! Exclusion is expressed with a leading `-` inside the dollar markers
//! (`$-tag:foo$`). Unknown namespaces are sent verbatim; the server ignores
//! terms it does not understand.

use crate::error::{Error, Result};

/// Known namespaces accepted by the search backend.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Namespace {
    Tag,
    Circle,
    Va,
    Rate,
    Price,
    Sell,
    Age,
    Duration,
    Lang,
}

impl Namespace {
    pub const fn as_str(self) -> &'static str {
        match self {
            Namespace::Tag => "tag",
            Namespace::Circle => "circle",
            Namespace::Va => "va",
            Namespace::Rate => "rate",
            Namespace::Price => "price",
            Namespace::Sell => "sell",
            Namespace::Age => "age",
            Namespace::Duration => "duration",
            Namespace::Lang => "lang",
        }
    }

    /// Resolve a namespace alias (`t`/`c`/`v`/`d` are the site's shorthands).
    pub fn from_alias(raw: &str) -> Option<Self> {
        match raw.trim().to_ascii_lowercase().as_str() {
            "tag" | "t" => Some(Namespace::Tag),
            "circle" | "c" => Some(Namespace::Circle),
            "va" | "v" => Some(Namespace::Va),
            "rate" => Some(Namespace::Rate),
            "price" => Some(Namespace::Price),
            "sell" => Some(Namespace::Sell),
            "age" => Some(Namespace::Age),
            "duration" | "d" => Some(Namespace::Duration),
            "lang" => Some(Namespace::Lang),
            _ => None,
        }
    }
}

/// One parsed search term.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Keyword {
    /// Free text, optionally negated.
    Plain { value: String, is_exclude: bool },
    /// A bare `$namespace` prefix used while the user is still typing.
    Namespace { namespace: String, is_exclude: bool },
    /// `$namespace:value` without the closing `$`.
    Partial {
        namespace: String,
        value: String,
        is_exclude: bool,
    },
    /// `$namespace:value$` — the complete, server-ready form.
    Full {
        namespace: String,
        value: String,
        is_exclude: bool,
    },
}

impl Keyword {
    pub fn is_exclude(&self) -> bool {
        match self {
            Keyword::Plain { is_exclude, .. }
            | Keyword::Namespace { is_exclude, .. }
            | Keyword::Partial { is_exclude, .. }
            | Keyword::Full { is_exclude, .. } => *is_exclude,
        }
    }

    pub fn namespace(&self) -> Option<&str> {
        match self {
            Keyword::Plain { .. } => None,
            Keyword::Namespace { namespace, .. }
            | Keyword::Partial { namespace, .. }
            | Keyword::Full { namespace, .. } => Some(namespace),
        }
    }

    pub fn value(&self) -> Option<&str> {
        match self {
            Keyword::Plain { value, .. }
            | Keyword::Partial { value, .. }
            | Keyword::Full { value, .. } => Some(value),
            Keyword::Namespace { .. } => None,
        }
    }

    /// Parse a single term, mirroring the web client's precedence order.
    pub fn parse_single(raw: &str) -> Self {
        let trimmed = raw.trim();
        if let Some(keyword) = Full::try_parse(trimmed) {
            return keyword;
        }
        if let Some(keyword) = Partial::try_parse(trimmed) {
            return keyword;
        }
        if let Some(keyword) = NamespaceOnly::try_parse(trimmed) {
            return keyword;
        }
        Plain::parse(trimmed)
    }

    /// Parse a full query into ordered terms.
    pub fn parse_multi(raw: &str) -> Vec<Keyword> {
        let mut spans: Vec<(usize, usize)> = Vec::new();
        collect_full_specials(raw, &mut spans);
        collect_quoted(raw, &mut spans);
        collect_plain_tokens(raw, &mut spans);
        spans.sort_by_key(|(start, _)| *start);
        spans
            .into_iter()
            .filter_map(|(start, end)| raw.get(start..end))
            .map(Keyword::parse_single)
            .collect()
    }

    /// Render the term back into the canonical search string.
    pub fn render(&self, force_quote: bool) -> String {
        match self {
            Keyword::Plain { value, is_exclude } => {
                let mut out = String::new();
                if *is_exclude {
                    out.push('-');
                }
                if value.contains(' ') || force_quote {
                    out.push('"');
                    out.push_str(value);
                    out.push('"');
                } else {
                    out.push_str(value);
                }
                out
            }
            Keyword::Namespace {
                namespace,
                is_exclude,
            } => {
                if *is_exclude {
                    format!("$-{namespace}")
                } else {
                    format!("${namespace}")
                }
            }
            Keyword::Partial {
                namespace,
                value,
                is_exclude,
            } => {
                if *is_exclude {
                    format!("$-{namespace}:{value}")
                } else {
                    format!("${namespace}:{value}")
                }
            }
            Keyword::Full {
                namespace,
                value,
                is_exclude,
            } => {
                if *is_exclude {
                    format!("$-{namespace}:{value}$")
                } else {
                    format!("${namespace}:{value}$")
                }
            }
        }
    }
}

impl std::fmt::Display for Keyword {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(&self.render(false))
    }
}

struct Full;
struct Partial;
struct NamespaceOnly;
struct Plain;

impl Full {
    fn try_parse(raw: &str) -> Option<Keyword> {
        let inner = raw.strip_prefix('$')?.strip_suffix('$')?;
        if !inner.contains(':') || raw.matches('$').count() != 2 {
            return None;
        }
        let (namespace, value, is_exclude) = split_namespace_value(inner);
        Some(Keyword::Full {
            namespace,
            value,
            is_exclude,
        })
    }
}

impl Partial {
    fn try_parse(raw: &str) -> Option<Keyword> {
        let inner = raw.strip_prefix('$')?;
        if !inner.contains(':') || inner.matches('$').count() != 0 {
            return None;
        }
        let (namespace, value, is_exclude) = split_namespace_value(inner);
        Some(Keyword::Partial {
            namespace,
            value,
            is_exclude,
        })
    }
}

impl NamespaceOnly {
    fn try_parse(raw: &str) -> Option<Keyword> {
        let inner = raw.strip_prefix('$')?;
        if inner.contains(':') || inner.matches('$').count() != 0 {
            return None;
        }
        let (namespace, _, is_exclude) = split_namespace_value(inner);
        Some(Keyword::Namespace {
            namespace,
            is_exclude,
        })
    }
}

impl Plain {
    fn parse(raw: &str) -> Keyword {
        let is_exclude = raw.starts_with('-');
        let body = if is_exclude { &raw[1..] } else { raw };
        let value = strip_quotes(body).trim().replace(['\'', '"'], "");
        Keyword::Plain { value, is_exclude }
    }
}

/// Split `namespace:value` (optionally prefixed with `-`) into its parts.
fn split_namespace_value(inner: &str) -> (String, String, bool) {
    let is_exclude = inner.starts_with('-');
    let body = if is_exclude { &inner[1..] } else { inner };
    let (namespace, value) = match body.split_once(':') {
        Some((namespace, value)) => (namespace.trim().to_owned(), value.to_owned()),
        None => (body.trim().to_owned(), String::new()),
    };
    (namespace, value, is_exclude)
}

fn strip_quotes(raw: &str) -> &str {
    if (raw.starts_with('"') && raw.ends_with('"'))
        || (raw.starts_with('\'') && raw.ends_with('\''))
    {
        &raw[1..raw.len() - 1]
    } else {
        raw
    }
}

fn push_span(spans: &mut Vec<(usize, usize)>, start: usize, end: usize) {
    if start >= end {
        return;
    }
    let overlaps = spans.iter().any(|&(s, e)| start <= e && end >= s);
    if !overlaps {
        spans.push((start, end));
    }
}

fn collect_full_specials(raw: &str, spans: &mut Vec<(usize, usize)>) {
    let bytes = raw.as_bytes();
    let mut index = 0;
    while index < bytes.len() {
        if bytes[index] != b'$' {
            index += 1;
            continue;
        }
        let Some(end_offset) = raw[index + 1..].find('$') else {
            break;
        };
        let end = index + 1 + end_offset + 1;
        let inner = raw.get(index + 1..end - 1).unwrap_or_default();
        if inner.contains(':') {
            push_span(spans, index, end);
        }
        index = end;
    }
}

fn collect_quoted(raw: &str, spans: &mut Vec<(usize, usize)>) {
    let mut chars = raw.char_indices().peekable();
    while let Some((start, ch)) = chars.next() {
        if ch != '"' && ch != '\'' {
            continue;
        }
        let quote = ch;
        for (end_index, next) in chars.by_ref() {
            if next == quote {
                let mut span_start = start;
                if raw[..start].ends_with('-') {
                    span_start -= 1;
                }
                push_span(spans, span_start, end_index + next.len_utf8());
                break;
            }
        }
    }
}

fn collect_plain_tokens(raw: &str, spans: &mut Vec<(usize, usize)>) {
    let mut start = None;
    for (index, ch) in raw.char_indices() {
        match ch {
            ch if ch.is_whitespace() => {
                if let Some(start_index) = start.take() {
                    push_span(spans, start_index, index);
                }
            }
            _ => {
                if start.is_none() {
                    start = Some(index);
                }
            }
        }
    }
    if let Some(start_index) = start {
        push_span(spans, start_index, raw.len());
    }
}

/// Builder for a complete search query (free text + advanced filters).
#[derive(Debug, Clone, Default)]
pub struct SearchQuery {
    terms: Vec<Keyword>,
}

impl SearchQuery {
    pub fn new() -> Self {
        Self::default()
    }

    /// Start from a raw query string, preserving the user's own syntax.
    pub fn parse(raw: &str) -> Self {
        Self {
            terms: Keyword::parse_multi(raw),
        }
    }

    pub fn is_empty(&self) -> bool {
        self.terms.is_empty()
    }

    pub fn terms(&self) -> &[Keyword] {
        &self.terms
    }

    pub fn push(&mut self, keyword: Keyword) -> &mut Self {
        self.terms.push(keyword);
        self
    }

    /// Append free text. Multi-word input is kept as a single quoted term.
    pub fn text(&mut self, value: impl Into<String>) -> &mut Self {
        let value = value.into();
        if !value.trim().is_empty() {
            self.terms.push(Keyword::Plain {
                value: value.trim().to_owned(),
                is_exclude: false,
            });
        }
        self
    }

    /// Append `$namespace:value$`.
    pub fn filter(&mut self, namespace: Namespace, value: impl Into<String>) -> &mut Self {
        self.terms.push(Keyword::Full {
            namespace: namespace.as_str().to_owned(),
            value: value.into(),
            is_exclude: false,
        });
        self
    }

    /// Append `$-namespace:value$`.
    pub fn exclude(&mut self, namespace: Namespace, value: impl Into<String>) -> &mut Self {
        self.terms.push(Keyword::Full {
            namespace: namespace.as_str().to_owned(),
            value: value.into(),
            is_exclude: true,
        });
        self
    }

    pub fn tag(&mut self, value: impl Into<String>) -> &mut Self {
        self.filter(Namespace::Tag, value)
    }

    pub fn exclude_tag(&mut self, value: impl Into<String>) -> &mut Self {
        self.exclude(Namespace::Tag, value)
    }

    pub fn circle(&mut self, value: impl Into<String>) -> &mut Self {
        self.filter(Namespace::Circle, value)
    }

    pub fn va(&mut self, value: impl Into<String>) -> &mut Self {
        self.filter(Namespace::Va, value)
    }

    pub fn rate(&mut self, value: impl Into<String>) -> &mut Self {
        self.filter(Namespace::Rate, value)
    }

    pub fn price(&mut self, value: impl Into<String>) -> &mut Self {
        self.filter(Namespace::Price, value)
    }

    pub fn sell(&mut self, value: impl Into<String>) -> &mut Self {
        self.filter(Namespace::Sell, value)
    }

    pub fn age(&mut self, value: impl Into<String>) -> &mut Self {
        self.filter(Namespace::Age, value)
    }

    pub fn duration(&mut self, value: impl Into<String>) -> &mut Self {
        self.filter(Namespace::Duration, value)
    }

    pub fn lang(&mut self, value: impl Into<String>) -> &mut Self {
        self.filter(Namespace::Lang, value)
    }

    /// Render the final keyword string sent to `/api/search/{keyword}`.
    pub fn to_keyword(&self) -> String {
        self.terms
            .iter()
            .map(|term| term.render(false))
            .collect::<Vec<_>>()
            .join(" ")
    }

    /// Validate that every namespace is one the server understands.
    pub fn validate_namespaces(&self) -> Result<()> {
        for term in &self.terms {
            if let Some(namespace) = term.namespace() {
                if Namespace::from_alias(namespace).is_none() {
                    return Err(Error::InvalidInput(format!(
                        "unknown search namespace `${namespace}`"
                    )));
                }
            }
        }
        Ok(())
    }
}

impl std::fmt::Display for SearchQuery {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(&self.to_keyword())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_full_special() {
        let keyword = Keyword::parse_single("$tag:耳かき$");
        assert!(matches!(keyword, Keyword::Full { .. }));
        assert_eq!(keyword.namespace(), Some("tag"));
        assert_eq!(keyword.value(), Some("耳かき"));
        assert_eq!(keyword.render(false), "$tag:耳かき$");
    }

    #[test]
    fn parses_excluded_full_special() {
        let keyword = Keyword::parse_single("$-va:声優$");
        assert!(keyword.is_exclude());
        assert_eq!(keyword.render(false), "$-va:声優$");
    }

    #[test]
    fn parses_namespace_only() {
        let keyword = Keyword::parse_single("$tag");
        assert!(matches!(keyword, Keyword::Namespace { .. }));
        assert_eq!(keyword.namespace(), Some("tag"));
    }

    #[test]
    fn parses_partial_special() {
        let keyword = Keyword::parse_single("$circle:Foo");
        assert!(matches!(keyword, Keyword::Partial { .. }));
        assert_eq!(keyword.render(false), "$circle:Foo");
    }

    #[test]
    fn parses_quoted_plain_text() {
        let keyword = Keyword::parse_single("\"two words\"");
        assert_eq!(keyword.value(), Some("two words"));
        assert_eq!(keyword.render(false), "\"two words\"");
    }

    #[test]
    fn parses_negated_plain_text() {
        let keyword = Keyword::parse_single("-hello");
        assert!(keyword.is_exclude());
        assert_eq!(keyword.value(), Some("hello"));
        assert_eq!(keyword.render(false), "-hello");
    }

    #[test]
    fn parse_multi_orders_terms_by_position() {
        let terms = Keyword::parse_multi("hello $tag:耳かき$ world");
        assert_eq!(terms.len(), 3);
        assert_eq!(terms[0].value(), Some("hello"));
        assert!(matches!(terms[1], Keyword::Full { .. }));
        assert_eq!(terms[2].value(), Some("world"));
    }

    #[test]
    fn builder_renders_full_specials() {
        let mut query = SearchQuery::new();
        query
            .text("hello")
            .tag("耳かき")
            .exclude(Namespace::Age, "adult");
        assert_eq!(query.to_keyword(), "hello $tag:耳かき$ $-age:adult$");
    }

    #[test]
    fn unknown_namespace_is_rejected() {
        let query = SearchQuery::parse("$bogus:value$");
        assert!(query.validate_namespaces().is_err());
    }

    #[test]
    fn aliases_resolve() {
        assert_eq!(Namespace::from_alias("t"), Some(Namespace::Tag));
        assert_eq!(Namespace::from_alias("d"), Some(Namespace::Duration));
        assert_eq!(Namespace::from_alias("nope"), None);
    }
}
