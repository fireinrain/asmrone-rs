//! `playlist list|show|create|delete|add|remove|like|unlike`.

use anyhow::{Context, Result};
use asmrone_sdk::Privacy;
use asmrone_sdk::api;
use asmrone_sdk::domain::playlist::PlaylistFilter;

use crate::app::App;
use crate::cli::PlaylistCommand;
use crate::render;

pub async fn run(app: &App, command: PlaylistCommand) -> Result<()> {
    app.ensure_login().await?;
    match command {
        PlaylistCommand::List {
            page,
            page_size,
            filter,
        } => list(app, page, page_size, &filter).await,
        PlaylistCommand::Show {
            id,
            page,
            page_size,
        } => show(app, &id, page, page_size).await,
        PlaylistCommand::Create {
            name,
            description,
            privacy,
        } => create(app, &name, &description, &privacy).await,
        PlaylistCommand::Delete { id } => delete(app, &id).await,
        PlaylistCommand::Add { id, works } => mutate_works(app, &id, &works, true).await,
        PlaylistCommand::Remove { id, works } => mutate_works(app, &id, &works, false).await,
        PlaylistCommand::Like { id } => like(app, &id, true).await,
        PlaylistCommand::Unlike { id } => like(app, &id, false).await,
    }
}

async fn list(app: &App, page: u32, page_size: u32, filter: &str) -> Result<()> {
    let filter = filter
        .parse::<PlaylistFilter>()
        .context("invalid playlist filter")?;
    let page_data = api::playlists::list(&app.client, page, page_size, filter)
        .await
        .context("failed to list playlists")?;
    if app.json {
        println!("{}", render::to_json(&page_data));
    } else if page_data.playlists.is_empty() {
        println!("no playlists found");
    } else {
        print!("{}", render::playlists_table(&page_data));
        println!(
            "{}",
            render::pagination_footer(&page_data.pagination, "playlists")
        );
    }
    Ok(())
}

async fn show(app: &App, id: &str, page: u32, page_size: u32) -> Result<()> {
    let metadata = api::playlists::metadata(&app.client, id)
        .await
        .context("failed to fetch playlist metadata")?;
    let works = api::playlists::works(&app.client, id, page, page_size)
        .await
        .context("failed to fetch playlist works")?;

    if app.json {
        println!(
            "{}",
            render::to_json(&serde_json::json!({ "playlist": metadata, "works": works }))
        );
        return Ok(());
    }

    println!("{}  {}", metadata.name, metadata.id);
    if !metadata.description.is_empty() {
        println!("  {}", metadata.description);
    }
    println!(
        "  privacy {} · {} works · {} likes",
        metadata.privacy, metadata.works_count, metadata.liked_count
    );
    println!();
    print!("{}", render::playlist_works_table(&works));
    Ok(())
}

async fn create(app: &App, name: &str, description: &str, privacy: &str) -> Result<()> {
    let privacy = privacy
        .parse::<Privacy>()
        .context("invalid privacy level")?;
    let response = api::playlists::create(&app.client, name, description, privacy, "en", &[])
        .await
        .context("failed to create the playlist")?;
    if app.json {
        println!("{}", render::to_json(&response));
    } else {
        println!("created playlist {}", response.id);
    }
    Ok(())
}

async fn delete(app: &App, id: &str) -> Result<()> {
    api::playlists::delete(&app.client, id)
        .await
        .context("failed to delete the playlist")?;
    if app.json {
        println!("{}", render::to_json(&serde_json::json!({ "deleted": id })));
    } else {
        println!("deleted playlist {id}");
    }
    Ok(())
}

async fn mutate_works(app: &App, id: &str, works: &[String], add: bool) -> Result<()> {
    let mut ids = Vec::with_capacity(works.len());
    for raw in works {
        ids.push(
            api::works::resolve_work_id(raw)
                .with_context(|| format!("`{raw}` is not a valid work id"))?,
        );
    }

    if add {
        api::playlists::add_works(&app.client, id, &ids)
            .await
            .context("failed to add works to the playlist")?;
    } else {
        api::playlists::remove_works(&app.client, id, &ids)
            .await
            .context("failed to remove works from the playlist")?;
    }

    if app.json {
        println!(
            "{}",
            render::to_json(&serde_json::json!({ "playlist": id, "works": ids, "added": add }))
        );
    } else if add {
        println!("added {} work(s) to playlist {id}", ids.len());
    } else {
        println!("removed {} work(s) from playlist {id}", ids.len());
    }
    Ok(())
}

async fn like(app: &App, id: &str, yes: bool) -> Result<()> {
    if yes {
        api::playlists::like(&app.client, id)
            .await
            .context("failed to like the playlist")?;
    } else {
        api::playlists::unlike(&app.client, id)
            .await
            .context("failed to remove the like")?;
    }
    if app.json {
        println!(
            "{}",
            render::to_json(&serde_json::json!({ "playlist": id, "liked": yes }))
        );
    } else if yes {
        println!("liked playlist {id}");
    } else {
        println!("unliked playlist {id}");
    }
    Ok(())
}
