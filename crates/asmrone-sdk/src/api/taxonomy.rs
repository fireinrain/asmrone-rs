//! Tag / circle / voice-actor dictionaries.
//!
//! The list endpoints return a bare JSON array; the detail endpoints return a
//! single object. Detail responses carry no `count` — the number of works is
//! only available from the `{id}/works` sub-routes, exposed here as the
//! `*_works` helpers.

use crate::client::Client;
use crate::domain::WorkPage;
use crate::domain::work::{Circle, Tag, Va};
use crate::error::Result;
use crate::query::{QueryParams, WorkQuery};

/// All tags (`GET /api/tags/`).
pub async fn tags(client: &Client) -> Result<Vec<Tag>> {
    client.get_anonymous("tags/", &QueryParams::new()).await
}

/// A single tag (`GET /api/tags/{id}`).
pub async fn tag(client: &Client, id: u32) -> Result<Tag> {
    client
        .get_anonymous(&format!("tags/{id}"), &QueryParams::new())
        .await
}

/// Works carrying a tag (`GET /api/tags/{id}/works`).
pub async fn tag_works(client: &Client, id: u32, query: &WorkQuery) -> Result<WorkPage> {
    client
        .get_anonymous(&format!("tags/{id}/works"), &query.to_params())
        .await
}

/// All circles (`GET /api/circles/`).
pub async fn circles(client: &Client) -> Result<Vec<Circle>> {
    client.get_anonymous("circles/", &QueryParams::new()).await
}

/// A single circle (`GET /api/circles/{id}`).
pub async fn circle(client: &Client, id: impl std::fmt::Display) -> Result<Circle> {
    client
        .get_anonymous(&format!("circles/{id}"), &QueryParams::new())
        .await
}

/// Works released by a circle (`GET /api/circles/{id}/works`).
pub async fn circle_works(
    client: &Client,
    id: impl std::fmt::Display,
    query: &WorkQuery,
) -> Result<WorkPage> {
    client
        .get_anonymous(&format!("circles/{id}/works"), &query.to_params())
        .await
}

/// All voice actors (`GET /api/vas/`).
pub async fn vas(client: &Client) -> Result<Vec<Va>> {
    client.get_anonymous("vas/", &QueryParams::new()).await
}

/// A single voice actor (`GET /api/vas/{id}`).
///
/// The upstream route validates `id` as a number while every id returned by
/// the list endpoint is a UUID, so this call fails for real voice actors.
/// Prefer [`va_works`], which accepts the UUID and also reports the work count.
pub async fn va(client: &Client, id: impl std::fmt::Display) -> Result<Va> {
    client
        .get_anonymous(&format!("vas/{id}"), &QueryParams::new())
        .await
}

/// Works credited to a voice actor (`GET /api/vas/{id}/works`).
pub async fn va_works(
    client: &Client,
    id: impl std::fmt::Display,
    query: &WorkQuery,
) -> Result<WorkPage> {
    client
        .get_anonymous(&format!("vas/{id}/works"), &query.to_params())
        .await
}
