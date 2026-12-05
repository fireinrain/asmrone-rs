//! Playlist models and the query used to browse works inside a playlist.

use serde::{Deserialize, Serialize};

use crate::domain::common::{Pagination, Privacy, SortDirection, SortOrder};
use crate::domain::work::Work;

/// A playlist as returned by `/api/playlist/get-playlists`.
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Playlist {
    #[serde(default)]
    pub id: String,
    #[serde(default)]
    pub name: String,
    #[serde(default)]
    pub description: String,
    #[serde(default)]
    pub privacy: u8,
    #[serde(default)]
    pub works_count: u64,
    #[serde(default)]
    pub liked_count: u64,
    #[serde(default)]
    pub user_name: Option<String>,
    #[serde(default)]
    pub latest_work_id: Option<u32>,
}

impl Playlist {
    pub fn privacy_level(&self) -> Privacy {
        Privacy::from(self.privacy)
    }
}

/// A page of playlists.
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct PlaylistPage {
    #[serde(default)]
    pub playlists: Vec<Playlist>,
    #[serde(default)]
    pub pagination: Pagination,
}

/// A page of works belonging to a playlist.
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct PlaylistWorks {
    #[serde(default)]
    pub works: Vec<Work>,
    #[serde(default)]
    pub pagination: Pagination,
}

/// Filters accepted by `/api/playlist/get-playlists`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum PlaylistFilter {
    #[default]
    All,
    Owned,
    Liked,
}

impl PlaylistFilter {
    pub const fn as_str(self) -> &'static str {
        match self {
            PlaylistFilter::All => "all",
            PlaylistFilter::Owned => "owned",
            PlaylistFilter::Liked => "liked",
        }
    }
}

impl std::str::FromStr for PlaylistFilter {
    type Err = crate::error::Error;

    fn from_str(raw: &str) -> crate::error::Result<Self> {
        match raw.trim().to_ascii_lowercase().as_str() {
            "all" => Ok(PlaylistFilter::All),
            "owned" | "mine" => Ok(PlaylistFilter::Owned),
            "liked" | "favorite" => Ok(PlaylistFilter::Liked),
            other => Err(crate::error::Error::InvalidInput(format!(
                "unknown playlist filter `{other}`"
            ))),
        }
    }
}

/// Request body for `/api/playlist/get-playlist-works-by-keyword`.
#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct PlaylistWorkQuery {
    pub id: String,
    pub keyword: String,
    pub page: u32,
    pub page_size: u32,
    pub order_by: String,
    pub sort: String,
    pub subtitles_only: bool,
    pub local_subtitled_works: Vec<u32>,
    pub include_translation_works: bool,
}

impl PlaylistWorkQuery {
    pub fn new(
        id: impl Into<String>,
        keyword: impl Into<String>,
        page: u32,
        page_size: u32,
    ) -> Self {
        Self {
            id: id.into(),
            keyword: keyword.into(),
            page,
            page_size,
            order_by: SortOrder::CreateDate.as_str().to_owned(),
            sort: SortDirection::Desc.as_str().to_owned(),
            subtitles_only: false,
            local_subtitled_works: Vec::new(),
            include_translation_works: true,
        }
    }

    pub fn order(mut self, order: SortOrder, direction: SortDirection) -> Self {
        self.order_by = order.as_str().to_owned();
        self.sort = direction.as_str().to_owned();
        self
    }

    pub fn subtitles_only(mut self, yes: bool) -> Self {
        self.subtitles_only = yes;
        self
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn decodes_playlist_page() {
        let raw = serde_json::json!({
            "playlists": [
                { "id": "abc", "name": "Favorites", "privacy": 2, "works_count": 5, "liked_count": 3 }
            ],
            "pagination": { "currentPage": 1, "pageSize": 12, "totalCount": 1 }
        });
        let page: PlaylistPage = serde_json::from_value(raw).expect("decode");
        assert_eq!(page.playlists[0].name, "Favorites");
        assert_eq!(page.playlists[0].privacy_level(), Privacy::Public);
        assert_eq!(page.pagination.total_count, 1);
    }

    #[test]
    fn playlist_query_defaults() {
        let query = PlaylistWorkQuery::new("abc", "hello", 2, 20);
        assert_eq!(query.order_by, "create_date");
        assert_eq!(query.sort, "desc");
        let body = serde_json::to_value(&query).expect("serialize");
        assert_eq!(body["includeTranslationWorks"], true);
        assert_eq!(body["subtitlesOnly"], false);
    }

    #[test]
    fn filter_parses() {
        assert_eq!(
            "owned".parse::<PlaylistFilter>().expect("parse"),
            PlaylistFilter::Owned
        );
    }
}
