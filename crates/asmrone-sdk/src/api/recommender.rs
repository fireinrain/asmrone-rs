//! Recommendation endpoints. All of them are POST with a JSON body.

use serde::Serialize;

use crate::client::Client;
use crate::domain::WorkPage;
use crate::error::Result;

/// Feedback event names the web client emits to the recommender.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum FeedbackEvent {
    StartListen,
    Listen5Mins,
    Listen15Mins,
    Listen30Mins,
}

impl FeedbackEvent {
    pub const fn as_str(self) -> &'static str {
        match self {
            FeedbackEvent::StartListen => "start-listen",
            FeedbackEvent::Listen5Mins => "listen-5mins",
            FeedbackEvent::Listen15Mins => "listen-15mins",
            FeedbackEvent::Listen30Mins => "listen-30mins",
        }
    }
}

#[derive(Serialize)]
struct CommonBody<'a> {
    keyword: &'a str,
    page: u32,
    page_size: u32,
    subtitle: u8,
    local_subtitled_works: &'a [u32],
    with_playlist_status: &'a [String],
}

/// Personalised recommendations (`POST /api/recommender/recommend-for-user`).
pub async fn recommend_for_user(
    client: &Client,
    recommender_uuid: &str,
    keyword: &str,
    page: u32,
    page_size: u32,
) -> Result<WorkPage> {
    #[derive(Serialize)]
    struct Body<'a> {
        keyword: &'a str,
        #[serde(rename = "recommenderUuid")]
        recommender_uuid: &'a str,
        page: u32,
        #[serde(rename = "pageSize")]
        page_size: u32,
        subtitle: u8,
        #[serde(rename = "localSubtitledWorks")]
        local_subtitled_works: &'a [u32],
        #[serde(rename = "withPlaylistStatus")]
        with_playlist_status: &'a [String],
    }

    client
        .post(
            "recommender/recommend-for-user",
            &Body {
                keyword,
                recommender_uuid,
                page,
                page_size,
                subtitle: 0,
                local_subtitled_works: &[],
                with_playlist_status: &[],
            },
        )
        .await
}

/// Site-wide popular works (`POST /api/recommender/popular`).
pub async fn popular(
    client: &Client,
    keyword: &str,
    page: u32,
    page_size: u32,
) -> Result<WorkPage> {
    client
        .post(
            "recommender/popular",
            &CommonBody {
                keyword,
                page,
                page_size,
                subtitle: 0,
                local_subtitled_works: &[],
                with_playlist_status: &[],
            },
        )
        .await
}

/// Works similar to a given work (`POST /api/recommender/item-neighbors`).
pub async fn item_neighbors(client: &Client, item_id: u32, keyword: &str) -> Result<WorkPage> {
    #[derive(Serialize)]
    struct Body<'a> {
        keyword: &'a str,
        #[serde(rename = "itemId")]
        item_id: u32,
        #[serde(rename = "localSubtitledWorks")]
        local_subtitled_works: &'a [u32],
        #[serde(rename = "withPlaylistStatus")]
        with_playlist_status: &'a [String],
    }

    client
        .post(
            "recommender/item-neighbors",
            &Body {
                keyword,
                item_id,
                local_subtitled_works: &[],
                with_playlist_status: &[],
            },
        )
        .await
}

/// Report a listening milestone to the recommender.
pub async fn feedback(
    client: &Client,
    event: FeedbackEvent,
    recommender_uuid: &str,
    item_id: u32,
) -> Result<()> {
    #[derive(Serialize)]
    struct Body<'a> {
        #[serde(rename = "type")]
        kind: &'a str,
        #[serde(rename = "recommenderUuid")]
        recommender_uuid: &'a str,
        #[serde(rename = "itemId")]
        item_id: u32,
    }

    let _: serde_json::Value = client
        .post(
            "recommender/feedback",
            &Body {
                kind: event.as_str(),
                recommender_uuid,
                item_id,
            },
        )
        .await?;
    Ok(())
}
