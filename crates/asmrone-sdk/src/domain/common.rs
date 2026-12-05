//! Cross-cutting domain types: pagination, sort options and user enums.

use serde::{Deserialize, Serialize};

/// Pagination block returned by list endpoints.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Pagination {
    #[serde(default)]
    pub current_page: u32,
    #[serde(default)]
    pub page_size: u32,
    #[serde(default)]
    pub total_count: u64,
}

impl Pagination {
    pub const fn total_pages(&self) -> u64 {
        if self.page_size == 0 {
            0
        } else {
            self.total_count.div_ceil(self.page_size as u64)
        }
    }

    pub const fn has_next(&self) -> bool {
        (self.current_page as u64) < self.total_pages()
    }
}

/// A page of results plus its pagination metadata.
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct Paged<T> {
    #[serde(default)]
    pub items: Vec<T>,
    #[serde(default)]
    pub pagination: Pagination,
}

impl<T> Paged<T> {
    pub fn map<U>(self, f: impl FnMut(T) -> U) -> Paged<U> {
        Paged {
            items: self.items.into_iter().map(f).collect(),
            pagination: self.pagination,
        }
    }
}

/// Fields accepted by the `order` query parameter.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum SortOrder {
    /// `release`
    Release,
    /// `create_date`
    #[default]
    CreateDate,
    /// `rating`
    Rating,
    /// `dl_count`
    DlCount,
    /// `price`
    Price,
    /// `rate_average_2dp`
    RateAverage,
    /// `review_count`
    ReviewCount,
    /// `id`
    Id,
    /// `nsfw` (ascending keeps SFW works first)
    Nsfw,
    /// `random`
    Random,
    /// `betterRandom` (stable random seeded by `seed`)
    BetterRandom,
}

impl SortOrder {
    pub const fn as_str(self) -> &'static str {
        match self {
            SortOrder::Release => "release",
            SortOrder::CreateDate => "create_date",
            SortOrder::Rating => "rating",
            SortOrder::DlCount => "dl_count",
            SortOrder::Price => "price",
            SortOrder::RateAverage => "rate_average_2dp",
            SortOrder::ReviewCount => "review_count",
            SortOrder::Id => "id",
            SortOrder::Nsfw => "nsfw",
            SortOrder::Random => "random",
            SortOrder::BetterRandom => "betterRandom",
        }
    }
}

impl std::fmt::Display for SortOrder {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(self.as_str())
    }
}

impl std::str::FromStr for SortOrder {
    type Err = crate::error::Error;

    fn from_str(raw: &str) -> crate::error::Result<Self> {
        match raw.trim().to_ascii_lowercase().as_str() {
            "release" => Ok(SortOrder::Release),
            "create_date" | "createdate" | "new" => Ok(SortOrder::CreateDate),
            "rating" => Ok(SortOrder::Rating),
            "dl_count" | "dlcount" | "downloads" => Ok(SortOrder::DlCount),
            "price" => Ok(SortOrder::Price),
            "rate_average_2dp" | "rate" | "rateaverage" => Ok(SortOrder::RateAverage),
            "review_count" | "reviews" => Ok(SortOrder::ReviewCount),
            "id" => Ok(SortOrder::Id),
            "nsfw" => Ok(SortOrder::Nsfw),
            "random" => Ok(SortOrder::Random),
            "betterrandom" | "better_random" => Ok(SortOrder::BetterRandom),
            other => Err(crate::error::Error::InvalidInput(format!(
                "unknown sort order `{other}`"
            ))),
        }
    }
}

/// Ascending / descending direction accepted by the `sort` parameter.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum SortDirection {
    Asc,
    #[default]
    Desc,
}

impl SortDirection {
    pub const fn as_str(self) -> &'static str {
        match self {
            SortDirection::Asc => "asc",
            SortDirection::Desc => "desc",
        }
    }
}

impl std::fmt::Display for SortDirection {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(self.as_str())
    }
}

impl std::str::FromStr for SortDirection {
    type Err = crate::error::Error;

    fn from_str(raw: &str) -> crate::error::Result<Self> {
        match raw.trim().to_ascii_lowercase().as_str() {
            "asc" | "ascending" => Ok(SortDirection::Asc),
            "desc" | "descending" => Ok(SortDirection::Desc),
            other => Err(crate::error::Error::InvalidInput(format!(
                "unknown sort direction `{other}`"
            ))),
        }
    }
}

/// Playlist visibility. Mirrors the integers used by the web client.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[repr(u8)]
pub enum Privacy {
    #[default]
    Private = 0,
    Known = 1,
    Public = 2,
}

impl Privacy {
    pub const fn as_u8(self) -> u8 {
        self as u8
    }
}

impl From<u8> for Privacy {
    fn from(value: u8) -> Self {
        match value {
            1 => Privacy::Known,
            2 => Privacy::Public,
            _ => Privacy::Private,
        }
    }
}

impl std::str::FromStr for Privacy {
    type Err = crate::error::Error;

    fn from_str(raw: &str) -> crate::error::Result<Self> {
        match raw.trim().to_ascii_lowercase().as_str() {
            "private" | "0" => Ok(Privacy::Private),
            "known" | "shared" | "1" => Ok(Privacy::Known),
            "public" | "2" => Ok(Privacy::Public),
            other => Err(crate::error::Error::InvalidInput(format!(
                "unknown privacy `{other}`"
            ))),
        }
    }
}

impl std::fmt::Display for Privacy {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(match self {
            Privacy::Private => "private",
            Privacy::Known => "known",
            Privacy::Public => "public",
        })
    }
}

/// Listening progress stored in a user review.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Progress {
    #[default]
    Marked,
    Listening,
    Listened,
    Replay,
    Postponed,
}

impl Progress {
    pub const fn as_str(self) -> &'static str {
        match self {
            Progress::Marked => "marked",
            Progress::Listening => "listening",
            Progress::Listened => "listened",
            Progress::Replay => "replay",
            Progress::Postponed => "postponed",
        }
    }
}

impl std::fmt::Display for Progress {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(self.as_str())
    }
}

impl std::str::FromStr for Progress {
    type Err = crate::error::Error;

    fn from_str(raw: &str) -> crate::error::Result<Self> {
        match raw.trim().to_ascii_lowercase().as_str() {
            "marked" | "mark" => Ok(Progress::Marked),
            "listening" => Ok(Progress::Listening),
            "listened" => Ok(Progress::Listened),
            "replay" => Ok(Progress::Replay),
            "postponed" => Ok(Progress::Postponed),
            other => Err(crate::error::Error::InvalidInput(format!(
                "unknown progress `{other}`"
            ))),
        }
    }
}

/// Vote direction for `/api/vote/vote-work-tag`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[repr(u8)]
pub enum VoteStatus {
    Upvote = 1,
    Downvote = 2,
}

impl VoteStatus {
    pub const fn as_u8(self) -> u8 {
        self as u8
    }
}

/// Node kind inside a work's track tree.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum NodeKind {
    Audio,
    Folder,
    Image,
    Text,
    Video,
    Other,
    #[default]
    #[serde(other)]
    Unknown,
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn pagination_math() {
        let page = Pagination {
            current_page: 1,
            page_size: 20,
            total_count: 41,
        };
        assert_eq!(page.total_pages(), 3);
        assert!(page.has_next());
    }

    #[test]
    fn sort_order_round_trip() {
        assert_eq!(SortOrder::RateAverage.as_str(), "rate_average_2dp");
        assert_eq!(
            "rate_average_2dp".parse::<SortOrder>().expect("parse"),
            SortOrder::RateAverage
        );
    }

    #[test]
    fn privacy_maps_numbers() {
        assert_eq!(Privacy::from(2), Privacy::Public);
        assert_eq!(Privacy::default().as_u8(), 0);
    }
}
