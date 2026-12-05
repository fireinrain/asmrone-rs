//! `health`.

use anyhow::{Context, Result};
use asmrone_sdk::api;

use crate::app::App;
use crate::render;

pub async fn health(app: &App) -> Result<()> {
    let health = api::system::health(&app.client)
        .await
        .context("health check failed")?;
    if app.json {
        println!("{}", render::to_json(&health));
    } else {
        let status = health
            .status
            .or_else(|| health.message.clone())
            .unwrap_or_else(|| "ok".to_owned());
        println!("{}", status);
    }
    Ok(())
}
