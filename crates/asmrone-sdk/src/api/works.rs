//! Work browsing, detail lookup and track trees.

use serde::Serialize;

use crate::client::Client;
use crate::domain::WorkPage;
use crate::domain::track::TrackNode;
use crate::domain::work::Work;
use crate::error::{Error, Result};
use crate::query::{QueryParams, WorkQuery};
use crate::util::parse_work_id;

/// Browse the work catalogue with sorting and pagination.
///
/// The web client switches to `POST /api/works` only when it has local
/// subtitle information to report; the same rule is applied here.
pub async fn list(client: &Client, query: &WorkQuery) -> Result<WorkPage> {
    if query.requires_post() {
        let mut body = query.to_body();
        if let Some(object) = body.as_object_mut() {
            object.insert(
                "withPlaylistStatus".to_owned(),
                query.with_playlist_status.clone().into(),
            );
        }
        client.post("works", &body).await
    } else {
        client.get("works", &query.to_params()).await
    }
}

/// Public metadata for a work (`/api/workInfo/{id}`).
pub async fn info(client: &Client, work_id: u32) -> Result<Work> {
    client
        .get_anonymous(&format!("workInfo/{work_id}"), &QueryParams::new())
        .await
}

/// Authenticated metadata for a work, including `userRating` and `progress`.
pub async fn detail(client: &Client, work_id: u32) -> Result<Work> {
    client
        .get(&format!("work/{work_id}"), &QueryParams::new())
        .await
}

/// Fetch the work's file tree. The API requires the fixed `v=2` parameter.
pub async fn tracks(client: &Client, work_id: u32) -> Result<Vec<TrackNode>> {
    let params = QueryParams::new().set("v", 2u64);
    client.get(&format!("tracks/{work_id}"), &params).await
}

/// Accept either a numeric id or an `RJ`/`VJ`/`BJ` product code.
pub fn resolve_work_id(raw: &str) -> Result<u32> {
    parse_work_id(raw).ok_or_else(|| Error::InvalidInput(format!("invalid work id `{raw}`")))
}

/// `GET /api/works` with a caller-supplied query string (advanced use).
pub async fn list_raw(client: &Client, params: &QueryParams) -> Result<WorkPage> {
    client.get("works", params).await
}

/// Request body for the POST variant of `/api/works`.
#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct WorkListBody {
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
    pub with_playlist_status: Vec<String>,
}

impl From<&WorkQuery> for WorkListBody {
    fn from(query: &WorkQuery) -> Self {
        Self {
            order: query.order.map(|order| order.as_str().to_owned()),
            sort: query.sort.map(|sort| sort.as_str().to_owned()),
            page: query.page,
            page_size: query.page_size,
            seed: query.seed,
            subtitle: query.subtitle,
            local_subtitled_works: query.local_subtitled_works.clone(),
            with_playlist_status: query.with_playlist_status.clone(),
        }
    }
}

/// Explicit POST variant of `/api/works`.
pub async fn list_post(client: &Client, query: &WorkQuery) -> Result<WorkPage> {
    client.post("works", &WorkListBody::from(query)).await
}
