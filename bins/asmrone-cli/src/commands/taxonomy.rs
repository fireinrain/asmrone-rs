//! `tags list|show`.

use anyhow::{Context, Result, bail};
use asmrone_sdk::api;
use asmrone_sdk::query::WorkQuery;

use crate::app::App;
use crate::cli::{DictionaryKind, TaxonomyCommand};
use crate::render;

pub async fn run(app: &App, command: TaxonomyCommand) -> Result<()> {
    match command {
        TaxonomyCommand::List { kind } => list(app, kind).await,
        TaxonomyCommand::Show { kind, id } => show(app, kind, &id).await,
    }
}

async fn list(app: &App, kind: DictionaryKind) -> Result<()> {
    match kind {
        DictionaryKind::Tags => {
            let tags = api::taxonomy::tags(&app.client)
                .await
                .context("failed to list tags")?;
            if app.json {
                println!("{}", render::to_json(&tags));
            } else {
                print!("{}", render::tags_table(&tags, "en"));
            }
        }
        DictionaryKind::Circles => {
            let circles = api::taxonomy::circles(&app.client)
                .await
                .context("failed to list circles")?;
            if app.json {
                println!("{}", render::to_json(&circles));
            } else {
                print!("{}", render::circles_table(&circles));
            }
        }
        DictionaryKind::Vas => {
            let vas = api::taxonomy::vas(&app.client)
                .await
                .context("failed to list voice actors")?;
            if app.json {
                println!("{}", render::to_json(&vas));
            } else {
                print!("{}", render::vas_table(&vas));
            }
        }
    }
    Ok(())
}

async fn show(app: &App, kind: DictionaryKind, id: &str) -> Result<()> {
    let probe = WorkQuery::new().page(1).page_size(1);
    match kind {
        DictionaryKind::Tags => {
            let parsed = id
                .parse::<u32>()
                .with_context(|| format!("`{id}` is not a numeric tag id"))?;
            let tag = api::taxonomy::tag(&app.client, parsed)
                .await
                .context("failed to fetch the tag")?;
            let works = api::taxonomy::tag_works(&app.client, parsed, &probe)
                .await
                .context("failed to count works for the tag")?
                .pagination
                .total_count;
            if app.json {
                println!(
                    "{}",
                    render::to_json(&serde_json::json!({
                        "id": tag.id,
                        "name": tag.name,
                        "works": works,
                    }))
                );
            } else {
                println!("{}  {}", tag.id, tag.name);
                println!("  works {works}");
            }
        }
        DictionaryKind::Circles => {
            let circle = api::taxonomy::circle(&app.client, id)
                .await
                .context("failed to fetch the circle")?;
            let works = api::taxonomy::circle_works(&app.client, id, &probe)
                .await
                .context("failed to count works for the circle")?
                .pagination
                .total_count;
            if app.json {
                println!(
                    "{}",
                    render::to_json(&serde_json::json!({
                        "id": circle.id,
                        "name": circle.name,
                        "works": works,
                    }))
                );
            } else {
                println!("{}", circle.name);
                println!("  works {works}");
            }
        }
        DictionaryKind::Vas => {
            let page = api::taxonomy::va_works(&app.client, id, &probe)
                .await
                .context("failed to fetch works for the voice actor")?;
            let works = page.pagination.total_count;
            let credited = page.works.first().and_then(|work| {
                work.vas
                    .iter()
                    .find(|va| va.id.as_deref() == Some(id))
                    .map(|va| va.name.clone())
            });
            let name = match credited {
                Some(name) => name,
                None => lookup_va_name(app, id).await?,
            };
            if app.json {
                println!(
                    "{}",
                    render::to_json(&serde_json::json!({
                        "id": id,
                        "name": name,
                        "works": works,
                    }))
                );
            } else {
                println!("{name}");
                println!("  works {works}");
            }
        }
    }
    Ok(())
}

async fn lookup_va_name(app: &App, id: &str) -> Result<String> {
    let vas = api::taxonomy::vas(&app.client)
        .await
        .context("failed to list voice actors")?;
    match vas.iter().find(|va| va.id.as_deref() == Some(id)) {
        Some(va) => Ok(va.name.clone()),
        None => bail!("no voice actor with id `{id}`"),
    }
}
