//! `works` / `search` / `work` / `tracks`.

use anyhow::{Context, Result};
use asmrone_sdk::api;
use asmrone_sdk::domain::WorkPage;
use asmrone_sdk::domain::track::flatten_tracks;
use asmrone_sdk::query::WorkQuery;

use crate::app::App;
use crate::cli::{SearchArgs, TracksArgs, WorkArgs, WorksArgs};
use crate::render;

/// Build a query from the shared paging/sorting flags.
fn build_query(
    page: u32,
    page_size: u32,
    order: crate::cli::OrderArg,
    sort: crate::cli::DirectionArg,
) -> WorkQuery {
    WorkQuery::new()
        .page(page)
        .page_size(page_size)
        .order(order.to_sort_order(), sort.to_direction())
}

/// Print a page of works and its pagination footer.
fn print_page(app: &App, page: &WorkPage) {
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

pub async fn list(app: &App, args: WorksArgs) -> Result<()> {
    let query = build_query(args.page, args.page_size, args.order, args.sort);
    let page = api::works::list(&app.client, &query)
        .await
        .context("failed to list works")?;
    print_page(app, &page);
    Ok(())
}

pub async fn search(app: &App, args: SearchArgs) -> Result<()> {
    let query = build_query(args.page, args.page_size, args.order, args.sort);
    let page = api::search::search(&app.client, &args.keyword, &query)
        .await
        .with_context(|| format!("search for `{}` failed", args.keyword))?;
    print_page(app, &page);
    Ok(())
}

pub async fn show(app: &App, args: WorkArgs) -> Result<()> {
    let work_id = api::works::resolve_work_id(&args.id)
        .with_context(|| format!("`{}` is not a valid work id", args.id))?;
    let work = api::works::detail(&app.client, work_id)
        .await
        .context("failed to fetch the work")?;

    if app.json {
        if args.tracks {
            let nodes = api::works::tracks(&app.client, work_id)
                .await
                .context("failed to fetch the track tree")?;
            let files = flatten_tracks(&nodes);
            println!(
                "{}",
                render::to_json(&serde_json::json!({ "work": work, "tracks": files }))
            );
        } else {
            println!("{}", render::to_json(&work));
        }
        return Ok(());
    }

    print!("{}", render::work_card(&work));
    if args.tracks {
        let nodes = api::works::tracks(&app.client, work_id)
            .await
            .context("failed to fetch the track tree")?;
        let files = flatten_tracks(&nodes);
        println!();
        print!("{}", render::tracks_table(&files));
    }
    Ok(())
}

pub async fn tracks(app: &App, args: TracksArgs) -> Result<()> {
    let work_id = api::works::resolve_work_id(&args.id)
        .with_context(|| format!("`{}` is not a valid work id", args.id))?;
    let nodes = api::works::tracks(&app.client, work_id)
        .await
        .context("failed to fetch the track tree")?;
    let files = flatten_tracks(&nodes);
    if app.json {
        println!("{}", render::to_json(&files));
    } else {
        print!("{}", render::tracks_table(&files));
    }
    Ok(())
}
