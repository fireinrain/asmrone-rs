//! Track-tree flattening and resumable downloads.
//!
//! The flow mirrors the reference downloaders:
//! 1. resolve the work's numeric id,
//! 2. fetch metadata + the `v=2` track tree,
//! 3. flatten folders into file paths,
//! 4. stream each file into `<work>/<path>` with optional `Range` resume,
//! 5. write `cover.jpg` when requested.

use std::path::{Path, PathBuf};
use std::time::Duration;

use futures_util::StreamExt;
use futures_util::stream;
use tokio::io::AsyncWriteExt;
use tokio::sync::mpsc::UnboundedSender;

use crate::api;
use crate::client::Client;
use crate::domain::track::{TrackFile, flatten_tracks};
use crate::domain::work::Work;
use crate::error::{Error, Result};
use crate::util::{format_work_id, parse_work_id};

/// How to write downloaded files to disk.
#[derive(Debug, Clone)]
pub struct DownloadOptions {
    /// Root directory; each work gets its own subdirectory.
    pub output_dir: PathBuf,
    /// Replace existing files instead of skipping them.
    pub overwrite: bool,
    /// Also download the `main` cover as `cover.jpg`.
    pub cover: bool,
    /// Drop the folder structure and write every file into the work directory.
    pub flatten: bool,
    /// Resume a partially downloaded `.part` file using a `Range` request.
    pub resume: bool,
    /// Glob patterns; when non-empty, only matching paths are downloaded.
    pub include: Vec<String>,
    /// Glob patterns; matching paths are skipped.
    pub exclude: Vec<String>,
    /// Maximum number of files downloaded concurrently (>= 1).
    pub concurrency: usize,
}

impl Default for DownloadOptions {
    fn default() -> Self {
        Self {
            output_dir: PathBuf::from("."),
            overwrite: false,
            cover: true,
            flatten: false,
            resume: true,
            include: Vec::new(),
            exclude: Vec::new(),
            concurrency: 4,
        }
    }
}

impl DownloadOptions {
    pub fn new(output_dir: impl Into<PathBuf>) -> Self {
        Self {
            output_dir: output_dir.into(),
            ..Self::default()
        }
    }

    /// `true` when `path` passes the include/exclude filters.
    pub fn accepts(&self, path: &str) -> bool {
        let included = self.include.is_empty()
            || self
                .include
                .iter()
                .any(|pattern| matches_any(pattern, path));
        if !included {
            return false;
        }
        !self
            .exclude
            .iter()
            .any(|pattern| matches_any(pattern, path))
    }
}

/// Progress notifications emitted while downloading.
#[derive(Debug, Clone)]
pub enum DownloadEvent {
    WorkStarted {
        work_id: u32,
        files: usize,
    },
    FileStarted {
        path: String,
        size: Option<u64>,
    },
    FileProgress {
        path: String,
        downloaded: u64,
        total: Option<u64>,
    },
    FileFinished {
        path: String,
    },
    FileSkipped {
        path: String,
        reason: SkipReason,
    },
    FileFailed {
        path: String,
        error: String,
    },
    CoverFinished {
        path: String,
    },
    WorkFinished {
        work_id: u32,
    },
}

/// Why a file was not downloaded.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SkipReason {
    Exists,
    Filtered,
    NoUrl,
}

/// Aggregate result of a work download.
#[derive(Debug, Clone, Default)]
pub struct DownloadSummary {
    pub work_id: u32,
    pub downloaded: usize,
    pub skipped: usize,
    pub failed: usize,
    pub bytes: u64,
}

impl DownloadSummary {
    pub fn total(&self) -> usize {
        self.downloaded + self.skipped + self.failed
    }
}

/// Directory a work is written to: `<output_dir>/<RJxxxxxxx> <title>`.
pub fn work_directory(work: &Work, options: &DownloadOptions) -> PathBuf {
    let id = format_work_id(work.id);
    let title = sanitize_component(work.display_title());
    if title.is_empty() {
        options.output_dir.join(id)
    } else {
        options.output_dir.join(format!("{id} {title}"))
    }
}

/// Download a whole work without progress reporting.
pub async fn download_work(
    client: &Client,
    work_id: u32,
    options: &DownloadOptions,
) -> Result<DownloadSummary> {
    download_work_with_events(client, work_id, options, None).await
}

/// Download a whole work, optionally reporting progress through `events`.
pub async fn download_work_with_events(
    client: &Client,
    work_id: u32,
    options: &DownloadOptions,
    events: Option<UnboundedSender<DownloadEvent>>,
) -> Result<DownloadSummary> {
    let work = api::works::detail(client, work_id).await?;
    let nodes = api::works::tracks(client, work_id).await?;
    download_tracks(client, &work, &nodes, options, events.as_ref()).await
}

/// Download already-fetched track nodes for a work.
pub async fn download_tracks(
    client: &Client,
    work: &Work,
    nodes: &[crate::domain::track::TrackNode],
    options: &DownloadOptions,
    events: Option<&UnboundedSender<DownloadEvent>>,
) -> Result<DownloadSummary> {
    let directory = work_directory(work, options);
    tokio::fs::create_dir_all(&directory).await?;

    let mut files = flatten_tracks(nodes);
    if options.flatten {
        files = flatten_paths(files);
    }

    emit(
        events,
        DownloadEvent::WorkStarted {
            work_id: work.id,
            files: files.len(),
        },
    );

    let mut summary = DownloadSummary {
        work_id: work.id,
        ..DownloadSummary::default()
    };

    let concurrency = options.concurrency.max(1);
    let results: Vec<FileResult> = stream::iter(files.into_iter().map(|file| {
        let directory = directory.clone();
        async move { process_file(client, &directory, &file, options, events).await }
    }))
    .buffer_unordered(concurrency)
    .collect()
    .await;

    for result in results {
        match result.outcome {
            FileOutcome::Downloaded(bytes) => {
                summary.downloaded += 1;
                summary.bytes += bytes;
            }
            FileOutcome::Skipped => summary.skipped += 1,
            FileOutcome::Failed => summary.failed += 1,
        }
    }

    if options.cover {
        match download_cover(client, work.id, &directory, events).await {
            Ok(Some(path)) => {
                emit(events, DownloadEvent::CoverFinished { path });
            }
            Ok(None) => {}
            Err(err) => {
                summary.failed += 1;
                emit(
                    events,
                    DownloadEvent::FileFailed {
                        path: "cover.jpg".to_owned(),
                        error: err.to_string(),
                    },
                );
            }
        }
    }

    emit(events, DownloadEvent::WorkFinished { work_id: work.id });
    Ok(summary)
}

/// Per-file outcome after filters and transfer.
enum FileOutcome {
    Downloaded(u64),
    Skipped,
    Failed,
}

struct FileResult {
    outcome: FileOutcome,
}

/// Apply filters, resolve the URL and transfer one file, reporting events.
async fn process_file(
    client: &Client,
    directory: &Path,
    file: &TrackFile,
    options: &DownloadOptions,
    events: Option<&UnboundedSender<DownloadEvent>>,
) -> FileResult {
    if !options.accepts(&file.path) {
        emit(
            events,
            DownloadEvent::FileSkipped {
                path: file.path.clone(),
                reason: SkipReason::Filtered,
            },
        );
        return FileResult {
            outcome: FileOutcome::Skipped,
        };
    }

    let Some(url) = resolve_url(client, file) else {
        emit(
            events,
            DownloadEvent::FileSkipped {
                path: file.path.clone(),
                reason: SkipReason::NoUrl,
            },
        );
        return FileResult {
            outcome: FileOutcome::Skipped,
        };
    };

    let target = directory.join(&file.path);
    match download_file(client, &url, &target, file, options, events).await {
        Ok(DownloadOutcome::Downloaded(bytes)) => FileResult {
            outcome: FileOutcome::Downloaded(bytes),
        },
        Ok(DownloadOutcome::Skipped) => {
            emit(
                events,
                DownloadEvent::FileSkipped {
                    path: file.path.clone(),
                    reason: SkipReason::Exists,
                },
            );
            FileResult {
                outcome: FileOutcome::Skipped,
            }
        }
        Err(err) => {
            emit(
                events,
                DownloadEvent::FileFailed {
                    path: file.path.clone(),
                    error: err.to_string(),
                },
            );
            FileResult {
                outcome: FileOutcome::Failed,
            }
        }
    }
}

/// Resolve the download URL for a flattened track.
fn resolve_url(client: &Client, file: &TrackFile) -> Option<String> {
    if let Some(url) = &file.url {
        if !url.trim().is_empty() {
            return Some(url.clone());
        }
    }
    let hash = file.hash.as_deref()?;
    let token = client.token().unwrap_or_default();
    Some(api::media::download_url(client, hash, &token))
}

enum DownloadOutcome {
    Downloaded(u64),
    Skipped,
}

async fn download_file(
    client: &Client,
    url: &str,
    target: &Path,
    file: &TrackFile,
    options: &DownloadOptions,
    events: Option<&UnboundedSender<DownloadEvent>>,
) -> Result<DownloadOutcome> {
    if target.exists() && !options.overwrite {
        return Ok(DownloadOutcome::Skipped);
    }
    if let Some(parent) = target.parent() {
        tokio::fs::create_dir_all(parent).await?;
    }

    let part = part_path(target);
    let existing = if options.resume && part.exists() {
        tokio::fs::metadata(&part).await.map(|meta| meta.len()).ok()
    } else {
        None
    };
    let start = existing.filter(|size| *size > 0);

    // A `.part` file that already reached the expected size needs no transfer.
    if let (Some(size), Some(expected)) = (start, file.size) {
        if size >= expected {
            finalize_part(&part, target, options.overwrite).await?;
            emit(
                events,
                DownloadEvent::FileFinished {
                    path: file.path.clone(),
                },
            );
            return Ok(DownloadOutcome::Skipped);
        }
    }

    emit(
        events,
        DownloadEvent::FileStarted {
            path: file.path.clone(),
            size: file.size,
        },
    );

    let max_attempts = client.config().max_retries.max(1);
    // `progress` drives the UI (bytes present on disk); `transferred` is what
    // this run actually pulled, which is what the summary reports.
    let mut progress = start.unwrap_or(0);
    let mut transferred = 0u64;

    for attempt in 1..=max_attempts {
        if attempt > 1 {
            let backoff = client
                .config()
                .retry_backoff
                .saturating_mul(1 << (attempt - 2));
            tokio::time::sleep(backoff.min(Duration::from_secs(30))).await;
        }

        let resume_from = (progress > 0).then_some(progress);
        let response = match client.get_stream_with_range(url, false, resume_from).await {
            Ok(response) => response,
            // `416` means the server thinks the partial file is already complete.
            Err(Error::Api { status: 416, .. }) if resume_from.is_some() => {
                finalize_part(&part, target, options.overwrite).await?;
                emit(
                    events,
                    DownloadEvent::FileFinished {
                        path: file.path.clone(),
                    },
                );
                return Ok(DownloadOutcome::Skipped);
            }
            Err(err) => {
                if attempt < max_attempts {
                    continue;
                }
                return Err(Error::Api {
                    status: 0,
                    message: format!("failed to open {}: {err}", file.path),
                });
            }
        };

        let resumed =
            resume_from.is_some() && response.status() == reqwest::StatusCode::PARTIAL_CONTENT;

        // The server ignored our range, so the existing bytes are unusable.
        if resume_from.is_some() && !resumed {
            progress = 0;
        }

        let total = file.size.or_else(|| {
            response.content_length().map(|len| {
                if resumed {
                    len + resume_from.unwrap_or(0)
                } else {
                    len
                }
            })
        });

        let mut out = if resumed {
            tokio::fs::OpenOptions::new()
                .append(true)
                .open(&part)
                .await?
        } else {
            tokio::fs::File::create(&part).await?
        };

        let mut stream = response.bytes_stream();
        let mut failure = None;
        while let Some(chunk) = stream.next().await {
            match chunk {
                Ok(chunk) => {
                    out.write_all(&chunk).await?;
                    transferred += chunk.len() as u64;
                    progress += chunk.len() as u64;
                    emit(
                        events,
                        DownloadEvent::FileProgress {
                            path: file.path.clone(),
                            downloaded: progress,
                            total,
                        },
                    );
                }
                Err(err) => {
                    failure = Some(err);
                    break;
                }
            }
        }
        out.flush().await?;
        drop(out);

        match failure {
            None => {
                finalize_part(&part, target, options.overwrite).await?;
                emit(
                    events,
                    DownloadEvent::FileFinished {
                        path: file.path.clone(),
                    },
                );
                return Ok(DownloadOutcome::Downloaded(transferred));
            }
            Some(err) if attempt < max_attempts => {
                tracing::debug!(
                    path = %file.path,
                    attempt,
                    "transfer interrupted after {progress} bytes, resuming: {err}"
                );
                continue;
            }
            Some(err) => {
                return Err(Error::Api {
                    status: 0,
                    message: format!("failed to download {}: {err}", file.path),
                });
            }
        }
    }

    Err(Error::Api {
        status: 0,
        message: format!("failed to download {}: attempts exhausted", file.path),
    })
}

/// Move a finished `.part` file into place, replacing `target` when allowed.
async fn finalize_part(part: &Path, target: &Path, overwrite: bool) -> Result<()> {
    if overwrite && target.exists() {
        tokio::fs::remove_file(target).await.ok();
    }
    tokio::fs::rename(part, target).await?;
    Ok(())
}

/// Path of the temporary file used while downloading.
fn part_path(target: &Path) -> PathBuf {
    let mut name = target.as_os_str().to_owned();
    name.push(".part");
    PathBuf::from(name)
}

async fn download_cover(
    client: &Client,
    work_id: u32,
    directory: &Path,
    events: Option<&UnboundedSender<DownloadEvent>>,
) -> Result<Option<String>> {
    let path = directory.join("cover.jpg");
    if path.exists() {
        return Ok(None);
    }
    let bytes = api::media::cover(client, work_id, api::media::CoverKind::Main).await?;
    if bytes.is_empty() {
        return Ok(None);
    }
    tokio::fs::write(&path, &bytes).await?;
    let display = path.to_string_lossy().to_string();
    emit(
        events,
        DownloadEvent::FileFinished {
            path: display.clone(),
        },
    );
    Ok(Some(display))
}

/// Move every file into the work directory root, de-duplicating names.
fn flatten_paths(files: Vec<TrackFile>) -> Vec<TrackFile> {
    let mut out = Vec::with_capacity(files.len());
    let mut seen: std::collections::HashSet<String> = std::collections::HashSet::new();
    for mut file in files {
        let mut name = file.file_name().to_owned();
        if !seen.insert(name.clone()) {
            let mut counter = 1u32;
            loop {
                let candidate = format!("{counter}-{name}");
                if seen.insert(candidate.clone()) {
                    name = candidate;
                    break;
                }
                counter += 1;
            }
        }
        file.path = name;
        out.push(file);
    }
    out
}

fn emit(events: Option<&UnboundedSender<DownloadEvent>>, event: DownloadEvent) {
    if let Some(sender) = events {
        let _ = sender.send(event);
    }
}

/// Sanitize a single path component (no separators or control characters).
fn sanitize_component(raw: &str) -> String {
    let cleaned: String = raw
        .chars()
        .map(|ch| match ch {
            '/' | '\\' | '\0' | ':' => '_',
            ch if ch.is_control() => '_',
            ch => ch,
        })
        .collect();
    cleaned.trim().trim_matches('.').to_owned()
}

/// Match a path against a glob, falling back to the file name when the pattern
/// contains no `/`.
fn matches_any(pattern: &str, path: &str) -> bool {
    let name = path.rsplit('/').next().unwrap_or(path);
    wildcard_match(pattern, path) || (name != path && wildcard_match(pattern, name))
}

/// Iterative wildcard matcher supporting `*` and `?`.
fn wildcard_match(pattern: &str, text: &str) -> bool {
    let pattern: Vec<char> = pattern.chars().collect();
    let text: Vec<char> = text.chars().collect();
    let (mut pi, mut ti) = (0usize, 0usize);
    let mut star: Option<usize> = None;
    let mut mark = 0usize;

    while ti < text.len() {
        if pi < pattern.len() && (pattern[pi] == '?' || pattern[pi] == text[ti]) {
            pi += 1;
            ti += 1;
        } else if pi < pattern.len() && pattern[pi] == '*' {
            star = Some(pi);
            pi += 1;
            mark = ti;
        } else if let Some(star_index) = star {
            pi = star_index + 1;
            mark += 1;
            ti = mark;
        } else {
            return false;
        }
    }
    while pi < pattern.len() && pattern[pi] == '*' {
        pi += 1;
    }
    pi == pattern.len()
}

/// Convenience: resolve a user-supplied work reference before downloading.
pub fn resolve_work_id(raw: &str) -> Result<u32> {
    parse_work_id(raw).ok_or_else(|| Error::InvalidInput(format!("invalid work id `{raw}`")))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn wildcard_matches_star_and_question() {
        assert!(wildcard_match("*.mp3", "01.mp3"));
        assert!(wildcard_match("Disc */01.mp3", "Disc 1/01.mp3"));
        assert!(wildcard_match("0?.mp3", "01.mp3"));
        assert!(!wildcard_match("*.flac", "01.mp3"));
    }

    #[test]
    fn filters_fall_back_to_file_name() {
        let options = DownloadOptions {
            include: vec!["*.mp3".to_owned()],
            exclude: vec!["*SE*.mp3".to_owned()],
            ..DownloadOptions::default()
        };
        assert!(options.accepts("Disc 1/01.mp3"));
        assert!(!options.accepts("Disc 1/01_SE.mp3"));
        assert!(!options.accepts("cover.jpg"));
    }

    #[test]
    fn flattening_de_duplicates_names() {
        let files = flatten_paths(vec![
            TrackFile {
                path: "A/01.mp3".to_owned(),
                title: "01.mp3".to_owned(),
                kind: crate::domain::common::NodeKind::Audio,
                url: None,
                duration: None,
                size: None,
                hash: None,
            },
            TrackFile {
                path: "B/01.mp3".to_owned(),
                title: "01.mp3".to_owned(),
                kind: crate::domain::common::NodeKind::Audio,
                url: None,
                duration: None,
                size: None,
                hash: None,
            },
        ]);
        assert_eq!(files[0].path, "01.mp3");
        assert_eq!(files[1].path, "1-01.mp3");
    }

    #[test]
    fn part_path_appends_suffix() {
        assert_eq!(
            part_path(Path::new("a/b.mp3")),
            PathBuf::from("a/b.mp3.part")
        );
    }
}
