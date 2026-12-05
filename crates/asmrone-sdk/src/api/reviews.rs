//! Review (rating / progress / note) endpoints.

use serde::{Deserialize, Serialize};

use crate::client::Client;
use crate::domain::WorkPage;
use crate::domain::common::Progress;
use crate::error::Result;
use crate::query::QueryParams;

/// Filter accepted by `GET /api/review`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ReviewFilter {
    Marked,
    Listening,
    Listened,
    Replay,
    Postponed,
}

impl ReviewFilter {
    pub const fn as_str(self) -> &'static str {
        match self {
            ReviewFilter::Marked => "marked",
            ReviewFilter::Listening => "listening",
            ReviewFilter::Listened => "listened",
            ReviewFilter::Replay => "replay",
            ReviewFilter::Postponed => "postponed",
        }
    }
}

impl From<Progress> for ReviewFilter {
    fn from(progress: Progress) -> Self {
        match progress {
            Progress::Marked => ReviewFilter::Marked,
            Progress::Listening => ReviewFilter::Listening,
            Progress::Listened => ReviewFilter::Listened,
            Progress::Replay => ReviewFilter::Replay,
            Progress::Postponed => ReviewFilter::Postponed,
        }
    }
}

/// List the user's reviews.
pub async fn list(
    client: &Client,
    page: u32,
    page_size: u32,
    filter: Option<ReviewFilter>,
) -> Result<WorkPage> {
    let mut params = QueryParams::new()
        .set("order", "id")
        .set("sort", "asc")
        .set("page", page)
        .set("pageSize", page_size);
    if let Some(filter) = filter {
        params = params.set("filter", filter.as_str());
    }
    client.get("review", &params).await
}

#[derive(Serialize)]
struct ReviewBody<'a> {
    work_id: u32,
    rating: Option<u8>,
    review_text: Option<&'a str>,
    progress: Option<&'a str>,
}

/// Update a review. Passing `None` clears that particular field.
pub async fn update(
    client: &Client,
    work_id: u32,
    rating: Option<u8>,
    review_text: Option<&str>,
    progress: Option<Progress>,
) -> Result<()> {
    let params = QueryParams::new().set("starOnly", false);
    let _: serde_json::Value = client
        .put_with_params(
            "review",
            &ReviewBody {
                work_id,
                rating,
                review_text,
                progress: progress.map(Progress::as_str),
            },
            &params,
        )
        .await?;
    Ok(())
}

/// Delete a review.
pub async fn delete(client: &Client, work_id: u32) -> Result<()> {
    let params = QueryParams::new().set("work_id", work_id);
    let _: serde_json::Value = client.delete("review", &params).await?;
    Ok(())
}

/// Export a set of reviewed works into a playlist.
///
/// `source` is one of `rated`, `marked`, `listening`, `listened`, `replay`,
/// `postponed` — the same values the web client's export dialog offers.
pub async fn export_to_playlist(client: &Client, source: &str, playlist_id: &str) -> Result<()> {
    #[derive(Serialize)]
    struct Body<'a> {
        #[serde(rename = "type")]
        kind: &'a str,
        #[serde(rename = "playlistID")]
        playlist_id: &'a str,
    }

    let _: serde_json::Value = client
        .post(
            "review/export-review-works-to-playlist",
            &Body {
                kind: source,
                playlist_id,
            },
        )
        .await?;
    Ok(())
}

/// Message-only acknowledgement returned by review mutations.
#[derive(Debug, Clone, Default, Deserialize)]
pub struct ReviewAck {
    #[serde(default)]
    pub message: Option<String>,
}
