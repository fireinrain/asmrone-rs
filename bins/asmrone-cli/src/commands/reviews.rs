//! `review list|set|delete` and `vote`.

use anyhow::{Context, Result};
use asmrone_sdk::Progress;
use asmrone_sdk::api;
use asmrone_sdk::api::reviews::ReviewFilter;
use asmrone_sdk::domain::common::VoteStatus;

use crate::app::App;
use crate::cli::{ReviewCommand, VoteArgs};
use crate::render;

pub async fn run(app: &App, command: ReviewCommand) -> Result<()> {
    app.ensure_login().await?;
    match command {
        ReviewCommand::List {
            page,
            page_size,
            filter,
        } => list(app, page, page_size, filter.as_deref()).await,
        ReviewCommand::Set {
            id,
            rating,
            progress,
            note,
        } => set(app, &id, rating, progress.as_deref(), note.as_deref()).await,
        ReviewCommand::Delete { id } => delete(app, &id).await,
    }
}

async fn list(app: &App, page: u32, page_size: u32, filter: Option<&str>) -> Result<()> {
    let filter = match filter {
        Some(raw) => Some(parse_filter(raw)?),
        None => None,
    };
    let page_data = api::reviews::list(&app.client, page, page_size, filter)
        .await
        .context("failed to list reviews")?;
    if app.json {
        println!("{}", render::to_json(&page_data));
    } else if page_data.works.is_empty() {
        println!("no reviews found");
    } else {
        print!("{}", render::works_table(&page_data.works));
        println!(
            "{}",
            render::pagination_footer(&page_data.pagination, "reviews")
        );
    }
    Ok(())
}

fn parse_filter(raw: &str) -> Result<ReviewFilter> {
    match raw.trim().to_ascii_lowercase().as_str() {
        "marked" | "mark" => Ok(ReviewFilter::Marked),
        "listening" => Ok(ReviewFilter::Listening),
        "listened" => Ok(ReviewFilter::Listened),
        "replay" => Ok(ReviewFilter::Replay),
        "postponed" => Ok(ReviewFilter::Postponed),
        other => anyhow::bail!("unknown review filter `{other}`"),
    }
}

async fn set(
    app: &App,
    id: &str,
    rating: Option<u8>,
    progress: Option<&str>,
    note: Option<&str>,
) -> Result<()> {
    if rating.is_none() && progress.is_none() && note.is_none() {
        anyhow::bail!("nothing to update; pass --rating, --progress or --note");
    }
    if let Some(rating) = rating {
        if !(1..=5).contains(&rating) {
            anyhow::bail!("--rating must be between 1 and 5");
        }
    }

    let work_id = api::works::resolve_work_id(id)
        .with_context(|| format!("`{id}` is not a valid work id"))?;
    let progress = match progress {
        Some(raw) => Some(raw.parse::<Progress>().context("invalid progress value")?),
        None => None,
    };

    api::reviews::update(&app.client, work_id, rating, note, progress)
        .await
        .context("failed to update the review")?;

    if app.json {
        println!(
            "{}",
            render::to_json(&serde_json::json!({ "work": work_id, "updated": true }))
        );
    } else {
        println!(
            "updated review for {}",
            asmrone_sdk::format_work_id(work_id)
        );
    }
    Ok(())
}

async fn delete(app: &App, id: &str) -> Result<()> {
    let work_id = api::works::resolve_work_id(id)
        .with_context(|| format!("`{id}` is not a valid work id"))?;
    api::reviews::delete(&app.client, work_id)
        .await
        .context("failed to delete the review")?;
    if app.json {
        println!(
            "{}",
            render::to_json(&serde_json::json!({ "work": work_id, "deleted": true }))
        );
    } else {
        println!(
            "deleted review for {}",
            asmrone_sdk::format_work_id(work_id)
        );
    }
    Ok(())
}

pub async fn vote(app: &App, args: VoteArgs) -> Result<()> {
    app.ensure_login().await?;
    let work_id = api::works::resolve_work_id(&args.work_id)
        .with_context(|| format!("`{}` is not a valid work id", args.work_id))?;
    let status = if args.down {
        VoteStatus::Downvote
    } else {
        VoteStatus::Upvote
    };
    api::votes::vote_tag(&app.client, work_id, args.tag_id, status)
        .await
        .context("failed to vote on the tag")?;
    if app.json {
        println!(
            "{}",
            render::to_json(
                &serde_json::json!({ "work": work_id, "tag": args.tag_id, "status": status.as_u8() })
            )
        );
    } else {
        println!(
            "voted {} on tag {} for {}",
            if args.down { "down" } else { "up" },
            args.tag_id,
            asmrone_sdk::format_work_id(work_id)
        );
    }
    Ok(())
}
