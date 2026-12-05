//! Typed async client for the asmr.one public API.
//!
//! The crate is split into layers:
//! - [`domain`]: pure data models and search-syntax rules, no I/O.
//! - [`api`]: endpoint wrappers built on top of [`Client`].
//! - [`Client`]: HTTP transport (timeouts, retries, rate limiting, auth header).
//! - [`download`]: track-tree flattening and resumable streaming downloads.

pub mod api;
pub mod auth;
pub mod client;
pub mod config;
pub mod domain;
pub mod download;
pub mod error;
pub mod query;
pub mod util;

pub use client::Client;
pub use config::{ClientConfig, ClientConfigBuilder, Mirror};
pub use error::{Error, Result};

pub use domain::common::{Paged, Pagination, Privacy, Progress, SortDirection, SortOrder};
pub use domain::playlist::{Playlist, PlaylistPage, PlaylistWorkQuery};
pub use domain::search::SearchQuery;
pub use domain::track::{TrackFile, TrackNode};
pub use domain::work::{Circle, Tag, User, Va, Work};

pub use auth::{CachedToken, Credentials, GUEST_PASSWORD, GUEST_USERNAME, Session, TokenCache};
pub use download::{DownloadEvent, DownloadOptions, DownloadSummary, SkipReason};
pub use util::{
    SourceId, SourcePrefix, format_bytes, format_duration, format_work_id, parse_work_id,
};
