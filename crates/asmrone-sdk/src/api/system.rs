//! `GET /api/health`.

use crate::client::Client;
use crate::domain::Health;
use crate::error::Result;
use crate::query::QueryParams;

/// Ping the API. Useful for probing a mirror before issuing real requests.
///
/// The live endpoint answers with the plain-text body `OK` (`text/html`),
/// so this accepts either that form or a JSON object.
pub async fn health(client: &Client) -> Result<Health> {
    let body = client.get_text("health", &QueryParams::new()).await?;
    let trimmed = body.trim();
    if trimmed.starts_with('{') {
        return serde_json::from_str(trimmed).map_err(crate::error::Error::Decode);
    }
    Ok(Health {
        status: Some(trimmed.to_owned()).filter(|text| !text.is_empty()),
        message: None,
    })
}
