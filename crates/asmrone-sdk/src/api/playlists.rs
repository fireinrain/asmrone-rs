//! Playlist CRUD and membership endpoints.

use serde::Serialize;

use crate::client::Client;
use crate::domain::common::Privacy;
use crate::domain::playlist::{
    Playlist, PlaylistFilter, PlaylistPage, PlaylistWorkQuery, PlaylistWorks,
};
use crate::error::Result;
use crate::query::QueryParams;

/// Response of `POST /api/playlist/create-playlist`.
#[derive(Debug, Clone, Default, serde::Serialize, serde::Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct CreatePlaylistResponse {
    #[serde(default)]
    pub id: String,
    #[serde(default)]
    pub message: Option<String>,
}

/// Detail of a playlist (`GET /api/playlist/get-playlist-metadata`).
#[derive(Debug, Clone, Default, serde::Serialize, serde::Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct PlaylistMetadata {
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
    pub created_at: Option<String>,
    #[serde(default)]
    pub updated_at: Option<String>,
    #[serde(default)]
    pub created_by_me: bool,
}

/// Liked status of a playlist.
#[derive(Debug, Clone, Default, serde::Serialize, serde::Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct LikedStatus {
    #[serde(default)]
    pub liked: bool,
}

/// List playlists (`GET /api/playlist/get-playlists`).
pub async fn list(
    client: &Client,
    page: u32,
    page_size: u32,
    filter: PlaylistFilter,
) -> Result<PlaylistPage> {
    let params = QueryParams::new()
        .set("page", page)
        .set("pageSize", page_size)
        .set("filterBy", filter.as_str());
    client.get("playlist/get-playlists", &params).await
}

/// Metadata for a single playlist.
pub async fn metadata(client: &Client, id: &str) -> Result<PlaylistMetadata> {
    let params = QueryParams::new().set("id", id);
    client.get("playlist/get-playlist-metadata", &params).await
}

/// Works inside a playlist (`GET /api/playlist/get-playlist-works`).
pub async fn works(client: &Client, id: &str, page: u32, page_size: u32) -> Result<PlaylistWorks> {
    let params = QueryParams::new()
        .set("id", id)
        .set("page", page)
        .set("pageSize", page_size);
    client.get("playlist/get-playlist-works", &params).await
}

/// Filter works inside a playlist by keyword.
pub async fn works_by_keyword(client: &Client, query: &PlaylistWorkQuery) -> Result<PlaylistWorks> {
    client
        .post("playlist/get-playlist-works-by-keyword", query)
        .await
}

#[derive(Serialize)]
struct CreatePlaylistBody<'a> {
    name: &'a str,
    privacy: u8,
    locale: &'a str,
    description: &'a str,
    works: &'a [u32],
}

/// Create a playlist.
pub async fn create(
    client: &Client,
    name: &str,
    description: &str,
    privacy: Privacy,
    locale: &str,
    works: &[u32],
) -> Result<CreatePlaylistResponse> {
    client
        .post(
            "playlist/create-playlist",
            &CreatePlaylistBody {
                name,
                privacy: privacy.as_u8(),
                locale,
                description,
                works,
            },
        )
        .await
}

#[derive(Serialize)]
struct EditPlaylistBody<'a> {
    id: &'a str,
    data: EditPlaylistData<'a>,
}

#[derive(Serialize)]
struct EditPlaylistData<'a> {
    name: &'a str,
    privacy: u8,
    description: &'a str,
}

/// Rename / re-describe / change visibility of a playlist.
pub async fn edit(
    client: &Client,
    id: &str,
    name: &str,
    description: &str,
    privacy: Privacy,
) -> Result<()> {
    let _: serde_json::Value = client
        .post(
            "playlist/edit-playlist-metadata",
            &EditPlaylistBody {
                id,
                data: EditPlaylistData {
                    name,
                    privacy: privacy.as_u8(),
                    description,
                },
            },
        )
        .await?;
    Ok(())
}

#[derive(Serialize)]
struct IdBody<'a> {
    id: &'a str,
}

/// Delete a playlist.
pub async fn delete(client: &Client, id: &str) -> Result<()> {
    let _: serde_json::Value = client
        .post("playlist/delete-playlist", &IdBody { id })
        .await?;
    Ok(())
}

#[derive(Serialize)]
struct WorksBody<'a> {
    id: &'a str,
    works: &'a [u32],
}

/// Add works to a playlist.
pub async fn add_works(client: &Client, id: &str, works: &[u32]) -> Result<()> {
    let _: serde_json::Value = client
        .post("playlist/add-works-to-playlist", &WorksBody { id, works })
        .await?;
    Ok(())
}

/// Remove works from a playlist.
pub async fn remove_works(client: &Client, id: &str, works: &[u32]) -> Result<()> {
    let _: serde_json::Value = client
        .post(
            "playlist/remove-works-from-playlist",
            &WorksBody { id, works },
        )
        .await?;
    Ok(())
}

/// Like a playlist.
pub async fn like(client: &Client, id: &str) -> Result<()> {
    let _: serde_json::Value = client
        .post("playlist/like-playlist", &IdBody { id })
        .await?;
    Ok(())
}

/// Remove a like from a playlist.
pub async fn unlike(client: &Client, id: &str) -> Result<()> {
    let _: serde_json::Value = client
        .post("playlist/remove-like-playlist", &IdBody { id })
        .await?;
    Ok(())
}

/// Whether the current user liked a playlist.
pub async fn liked_status(client: &Client, id: &str) -> Result<LikedStatus> {
    let params = QueryParams::new().set("id", id);
    client.get("playlist/get-liked-status", &params).await
}

/// The playlist the site marks works into by default.
pub async fn default_mark_target(client: &Client) -> Result<Playlist> {
    client
        .get(
            "playlist/get-default-mark-target-playlist",
            &QueryParams::new(),
        )
        .await
}

/// Membership status of a work across the user's playlists.
pub async fn work_exist_status(
    client: &Client,
    work_id: u32,
    page: u32,
    page_size: u32,
) -> Result<PlaylistPage> {
    let params = QueryParams::new()
        .set("workID", work_id)
        .set("page", page)
        .set("pageSize", page_size)
        .set("version", 2u64);
    client
        .get("playlist/get-work-exist-status-in-my-playlists", &params)
        .await
}
