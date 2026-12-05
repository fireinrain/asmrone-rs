//! Work (product) models plus the circle / voice-actor / tag taxonomy.

use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};

use crate::domain::common::Progress;

/// Deserialize a value that may be encoded as either a JSON string or number.
fn string_or_number<'de, D>(deserializer: D) -> Result<Option<String>, D::Error>
where
    D: serde::Deserializer<'de>,
{
    use serde::de::Error as _;

    let value = Option::<serde_json::Value>::deserialize(deserializer)?;
    match value {
        None | Some(serde_json::Value::Null) => Ok(None),
        Some(serde_json::Value::String(text)) => Ok(Some(text)),
        Some(serde_json::Value::Number(number)) => Ok(Some(number.to_string())),
        Some(other) => Err(D::Error::custom(format!(
            "expected string or number, got {other}"
        ))),
    }
}

/// A translation entry for a tag, keyed by locale (`zh-CN`, `en`, `ja`).
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct TagTranslation {
    #[serde(default)]
    pub name: Option<String>,
    #[serde(default)]
    pub censored: Option<String>,
}

/// A tag attached to a work.
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct Tag {
    #[serde(default)]
    pub id: u32,
    #[serde(default)]
    pub name: String,
    /// Per-locale translations; the site only fills `zh-CN`/`en`/`ja`.
    #[serde(default)]
    pub i18n: BTreeMap<String, TagTranslation>,
    /// How many works carry this tag (used by the client to rank suggestions).
    #[serde(default)]
    pub count: u64,
}

impl Tag {
    /// Resolve the display name for a locale, falling back to the raw name.
    pub fn localized_name(&self, locale: &str) -> &str {
        self.i18n
            .get(locale)
            .and_then(|entry| entry.name.as_deref())
            .unwrap_or(&self.name)
    }
}

/// A voice actor credited on a work.
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct Va {
    #[serde(default, deserialize_with = "string_or_number")]
    pub id: Option<String>,
    #[serde(default)]
    pub name: String,
    #[serde(default)]
    pub count: u64,
}

/// A production circle (doujin group / label).
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct Circle {
    #[serde(default, deserialize_with = "string_or_number")]
    pub id: Option<String>,
    #[serde(default)]
    pub name: String,
    #[serde(default)]
    pub count: u64,
}

/// The current authenticated user, as returned by `GET /api/auth/me`.
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct User {
    #[serde(default)]
    pub name: String,
    #[serde(default)]
    pub logged_in: bool,
    #[serde(default)]
    pub email: Option<String>,
    /// Stable identifier used by the recommender endpoints.
    #[serde(default)]
    pub recommender_uuid: Option<String>,
}

/// One bucket of the rating histogram (`rate_count_detail`).
#[derive(Debug, Clone, Copy, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct RateCount {
    #[serde(default)]
    pub review_point: u8,
    #[serde(default)]
    pub count: u64,
}

/// Full metadata for a work (`/api/workInfo/{id}` and `/api/work/{id}`).
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct Work {
    #[serde(default)]
    pub id: u32,
    #[serde(default)]
    pub title: String,
    #[serde(default)]
    pub name: String,
    #[serde(default)]
    pub circle: Option<Circle>,
    #[serde(default)]
    pub vas: Vec<Va>,
    #[serde(default)]
    pub tags: Vec<Tag>,
    #[serde(default)]
    pub release: Option<String>,
    #[serde(default)]
    pub dl_count: u64,
    #[serde(default)]
    pub price: u32,
    #[serde(default)]
    pub review_count: u64,
    #[serde(default)]
    pub rate_average_2dp: f64,
    #[serde(default)]
    pub rate_count: u64,
    #[serde(default)]
    pub rate_count_detail: Vec<RateCount>,
    /// Total audio duration in seconds.
    #[serde(default)]
    pub duration: u32,
    #[serde(default)]
    pub source_url: Option<String>,
    #[serde(default)]
    pub source_id: Option<String>,
    #[serde(default)]
    pub source_type: Option<String>,
    /// `general`, `r15` or `adult`.
    #[serde(default)]
    pub age_category_string: Option<String>,
    #[serde(default)]
    pub has_subtitle: bool,
    #[serde(default)]
    pub main_cover_url: Option<String>,
    #[serde(default)]
    pub sam_cover_url: Option<String>,
    #[serde(default)]
    pub thumbnail_cover_url: Option<String>,
    /// Rating left by the current user (requires an authenticated request).
    #[serde(default)]
    pub user_rating: Option<u8>,
    /// Listening progress set by the current user.
    #[serde(default)]
    pub progress: Option<Progress>,
}

impl Work {
    /// `true` when the work is flagged as adult content.
    pub fn is_adult(&self) -> bool {
        matches!(self.age_category_string.as_deref(), Some("adult"))
    }

    /// Display title, preferring the (localized) `title` field.
    pub fn display_title(&self) -> &str {
        if self.title.is_empty() {
            &self.name
        } else {
            &self.title
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn work_tolerates_mixed_case_fields() {
        let raw = serde_json::json!({
            "id": 123456,
            "title": "Sample",
            "mainCoverUrl": "https://example.com/a.jpg",
            "dl_count": 42,
            "rate_average_2dp": 4.5,
            "age_category_string": "adult",
            "vas": [{ "id": "100", "name": "VA" }],
            "tags": [{ "id": 7, "name": "耳かき", "i18n": { "en": { "name": "Ear cleaning" } } }]
        });
        let work: Work = serde_json::from_value(raw).expect("decode");
        assert_eq!(work.id, 123456);
        assert_eq!(work.dl_count, 42);
        assert!(work.is_adult());
        assert_eq!(work.vas[0].id.as_deref(), Some("100"));
        assert_eq!(work.tags[0].localized_name("en"), "Ear cleaning");
    }

    #[test]
    fn work_defaults_when_fields_missing() {
        let work: Work = serde_json::from_value(serde_json::json!({ "id": 1 })).expect("decode");
        assert_eq!(work.title, "");
        assert!(!work.is_adult());
        assert_eq!(work.display_title(), "");
    }
}
