//! `download` and `cover`.

use std::path::PathBuf;

use anyhow::{Context, Result};
use asmrone_sdk::api;
use asmrone_sdk::download::{
    DownloadEvent, DownloadOptions, SkipReason, download_work_with_events,
};
use asmrone_sdk::{format_bytes, format_work_id};
use indicatif::{ProgressBar, ProgressStyle};
use tokio::sync::mpsc;

use crate::app::App;
use crate::cli::{CoverArgs, DownloadArgs};
use crate::render;

/// Turn the CLI flags into download options.
fn build_options(args: &DownloadArgs) -> DownloadOptions {
    DownloadOptions {
        output_dir: args.output.clone(),
        overwrite: args.overwrite,
        cover: !args.no_cover,
        flatten: args.flatten,
        resume: !args.no_resume,
        include: args.include.clone(),
        exclude: args.exclude.clone(),
        concurrency: args.concurrency,
    }
}

pub async fn run(app: &App, args: DownloadArgs) -> Result<()> {
    let options = build_options(&args);

    let mut ids = Vec::with_capacity(args.ids.len());
    for raw in &args.ids {
        ids.push(
            api::works::resolve_work_id(raw)
                .with_context(|| format!("`{raw}` is not a valid work id"))?,
        );
    }

    let mut failures = 0usize;
    let mut summaries = Vec::with_capacity(ids.len());

    for work_id in ids {
        if app.json {
            let summary = download_work_with_events(&app.client, work_id, &options, None)
                .await
                .with_context(|| format!("failed to download {}", format_work_id(work_id)))?;
            summaries.push(summary);
            continue;
        }

        println!("downloading {}", format_work_id(work_id));
        let (sender, mut receiver) = mpsc::unbounded_channel();
        let progress = ProgressBar::new(0);
        progress.set_style(
            ProgressStyle::with_template("{spinner} {msg}")
                .unwrap_or_else(|_| ProgressStyle::default_spinner()),
        );
        progress.set_message("fetching metadata");

        let download = download_work_with_events(&app.client, work_id, &options, Some(sender));
        tokio::pin!(download);

        let summary = loop {
            tokio::select! {
                result = &mut download => {
                    progress.finish_and_clear();
                    break result.with_context(|| {
                        format!("failed to download {}", format_work_id(work_id))
                    })?;
                }
                Some(event) = receiver.recv() => handle_event(&progress, event),
            }
        };

        if summary.failed > 0 {
            failures += summary.failed;
        }
        println!(
            "  {} downloaded · {} skipped · {} failed · {}",
            summary.downloaded,
            summary.skipped,
            summary.failed,
            format_bytes(summary.bytes)
        );
        summaries.push(summary);
    }

    if app.json {
        println!(
            "{}",
            render::to_json(
                &summaries
                    .iter()
                    .map(|summary| serde_json::json!({
                        "workId": summary.work_id,
                        "downloaded": summary.downloaded,
                        "skipped": summary.skipped,
                        "failed": summary.failed,
                        "bytes": summary.bytes,
                    }))
                    .collect::<Vec<_>>()
            )
        );
    }

    if failures > 0 {
        anyhow::bail!("{failures} file(s) failed to download");
    }
    Ok(())
}

/// Update the progress bar for a single download event.
fn handle_event(progress: &ProgressBar, event: DownloadEvent) {
    match event {
        DownloadEvent::WorkStarted { files, .. } => {
            progress.set_message(format!("{files} file(s) to process"));
        }
        DownloadEvent::FileStarted { path, size } => {
            let suffix = size
                .map(|size| format!(" ({})", format_bytes(size)))
                .unwrap_or_default();
            progress.set_message(format!("{path}{suffix}"));
        }
        DownloadEvent::FileProgress {
            path,
            downloaded,
            total,
        } => {
            let label = match total {
                Some(total) => format!(
                    "{path}  {} / {}",
                    format_bytes(downloaded),
                    format_bytes(total)
                ),
                None => format!("{path}  {}", format_bytes(downloaded)),
            };
            progress.set_message(label);
        }
        DownloadEvent::FileFinished { path } => {
            progress.set_message(format!("finished {path}"));
        }
        DownloadEvent::FileSkipped { path, reason } => {
            let reason = match reason {
                SkipReason::Exists => "already exists",
                SkipReason::Filtered => "filtered out",
                SkipReason::NoUrl => "no download url",
            };
            progress.set_message(format!("skipped {path} ({reason})"));
        }
        DownloadEvent::FileFailed { path, error } => {
            progress.set_message(format!("failed {path}: {error}"));
            progress.suspend(|| {
                eprintln!("failed {path}: {error}");
            });
        }
        DownloadEvent::CoverFinished { path } => {
            progress.set_message(format!("cover saved to {path}"));
        }
        DownloadEvent::WorkFinished { .. } => {}
    }
}

pub async fn cover(app: &App, args: CoverArgs) -> Result<()> {
    let work_id = api::works::resolve_work_id(&args.id)
        .with_context(|| format!("`{}` is not a valid work id", args.id))?;
    let bytes = api::media::cover(&app.client, work_id, args.kind.to_cover_kind())
        .await
        .context("failed to fetch the cover image")?;

    let output = args
        .output
        .unwrap_or_else(|| PathBuf::from(format!("{}.jpg", format_work_id(work_id))));

    if let Some(parent) = output.parent() {
        if !parent.as_os_str().is_empty() {
            std::fs::create_dir_all(parent)
                .with_context(|| format!("failed to create `{}`", parent.display()))?;
        }
    }
    std::fs::write(&output, &bytes)
        .with_context(|| format!("failed to write `{}`", output.display()))?;

    if app.json {
        println!(
            "{}",
            render::to_json(&serde_json::json!({
                "work": work_id,
                "path": output,
                "bytes": bytes.len(),
            }))
        );
    } else {
        println!(
            "saved {} ({})",
            output.display(),
            format_bytes(bytes.len() as u64)
        );
    }
    Ok(())
}
