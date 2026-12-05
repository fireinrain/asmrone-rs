//! Media URLs and binary endpoints: covers, streams, downloads and hash
//! verification.

use serde::Serialize;

use crate::client::Client;
use crate::error::Result;

/// Which cover rendition to request.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum CoverKind {
    #[default]
    Main,
    Sam,
    Thumb,
}

impl CoverKind {
    /// Value of the `type` query parameter.
    pub const fn query_value(self) -> &'static str {
        match self {
            CoverKind::Main => "main",
            CoverKind::Sam => "sam",
            CoverKind::Thumb => "240x240",
        }
    }
}

impl std::str::FromStr for CoverKind {
    type Err = crate::error::Error;

    fn from_str(raw: &str) -> crate::error::Result<Self> {
        match raw.trim().to_ascii_lowercase().as_str() {
            "main" | "detail" => Ok(CoverKind::Main),
            "sam" | "sample" => Ok(CoverKind::Sam),
            "thumb" | "thumbnail" | "240x240" => Ok(CoverKind::Thumb),
            other => Err(crate::error::Error::InvalidInput(format!(
                "unknown cover kind `{other}`"
            ))),
        }
    }
}

/// Build the cover URL for a work.
pub fn cover_url(client: &Client, work_id: u32, kind: CoverKind) -> String {
    format!(
        "{}/api/cover/{work_id}.jpg?type={}",
        client.media_origin(),
        kind.query_value()
    )
}

/// Build a streaming URL for a track hash.
pub fn stream_url(client: &Client, hash: &str, token: &str) -> String {
    format!(
        "{}/api/media/stream/{hash}?token={token}",
        client.media_origin()
    )
}

/// Build a download URL for a track hash.
pub fn download_url(client: &Client, hash: &str, token: &str) -> String {
    format!(
        "{}/api/media/download/{hash}?token={token}",
        client.media_origin()
    )
}

/// Download a cover image.
pub async fn cover(client: &Client, work_id: u32, kind: CoverKind) -> Result<Vec<u8>> {
    let url = cover_url(client, work_id, kind);
    client.get_bytes(&url, false).await
}

/// Download a media file by hash (requires a token in the query string).
pub async fn download(client: &Client, hash: &str) -> Result<Vec<u8>> {
    let token = client.token().unwrap_or_default();
    let url = download_url(client, hash, &token);
    client.get_bytes(&url, false).await
}

/// Open a streaming response for a media hash.
pub async fn stream(client: &Client, hash: &str) -> Result<reqwest::Response> {
    let token = client.token().unwrap_or_default();
    let url = stream_url(client, hash, &token);
    client.get_stream(&url, false).await
}

#[derive(Serialize)]
struct VerifyBody<'a> {
    #[serde(rename = "fileId")]
    file_id: u32,
    hash: &'a str,
    #[serde(rename = "UA")]
    user_agent: &'a str,
    #[serde(rename = "processorName")]
    processor_name: &'a str,
}

/// Report the hash of a downloaded file so the server can validate it.
pub async fn verify_hash(client: &Client, file_id: u32, hash: &str) -> Result<()> {
    let user_agent = client.config().user_agent.as_str();
    let _: serde_json::Value = client
        .post(
            "media/verify-workfile-hash",
            &VerifyBody {
                file_id,
                hash: &hash.to_lowercase(),
                user_agent,
                processor_name: "Native",
            },
        )
        .await?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn cover_kind_parses_aliases() {
        assert_eq!(
            "thumb".parse::<CoverKind>().expect("parse"),
            CoverKind::Thumb
        );
        assert_eq!(CoverKind::Thumb.query_value(), "240x240");
    }
}
