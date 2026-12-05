//! `recommend for-user|popular|similar`.

use anyhow::{Context, Result};
use asmrone_sdk::api;

use crate::app::App;
use crate::cli::RecommendCommand;
use crate::render;

pub async fn run(app: &App, command: RecommendCommand) -> Result<()> {
    match command {
        RecommendCommand::ForUser {
            keyword,
            page,
            page_size,
        } => for_user(app, &keyword, page, page_size).await,
        RecommendCommand::Popular {
            keyword,
            page,
            page_size,
        } => popular(app, &keyword, page, page_size).await,
        RecommendCommand::Similar { id, keyword } => similar(app, &id, &keyword).await,
    }
}

async fn for_user(app: &App, keyword: &str, page: u32, page_size: u32) -> Result<()> {
    app.ensure_login().await?;
    let user = api::auth::me(&app.client)
        .await
        .context("failed to fetch the current user")?;
    let uuid = user
        .recommender_uuid
        .clone()
        .filter(|uuid| !uuid.is_empty())
        .ok_or_else(|| {
            anyhow::anyhow!(
                "the server returned no recommender uuid for `{}`; the guest account may not have one — run `asmrone login` with your own account",
                user.name
            )
        })?;
    let page_data =
        api::recommender::recommend_for_user(&app.client, &uuid, keyword, page, page_size)
            .await
            .context("failed to fetch recommendations")?;
    print_page(app, &page_data);
    Ok(())
}

async fn popular(app: &App, keyword: &str, page: u32, page_size: u32) -> Result<()> {
    let page_data = api::recommender::popular(&app.client, keyword, page, page_size)
        .await
        .context("failed to fetch popular works")?;
    print_page(app, &page_data);
    Ok(())
}

async fn similar(app: &App, id: &str, keyword: &str) -> Result<()> {
    let work_id = api::works::resolve_work_id(id)
        .with_context(|| format!("`{id}` is not a valid work id"))?;
    let page_data = api::recommender::item_neighbors(&app.client, work_id, keyword)
        .await
        .context("failed to fetch similar works")?;
    if page_data.works.is_empty() && !app.json {
        // Anonymous callers always get an empty page and the guest account has
        // no listening history, so only a real login can fill this in.
        println!(
            "no works found (this endpoint needs an account with listening history; log in with `asmrone login` to use your own)"
        );
        return Ok(());
    }
    print_page(app, &page_data);
    Ok(())
}

fn print_page(app: &App, page: &asmrone_sdk::domain::WorkPage) {
    if app.json {
        println!("{}", render::to_json(page));
        return;
    }
    if page.works.is_empty() {
        println!("no works found");
        return;
    }
    print!("{}", render::works_table(&page.works));
    println!("{}", render::pagination_footer(&page.pagination, "works"));
}
