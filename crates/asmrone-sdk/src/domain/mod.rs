//! Pure data models and rules. This module performs no I/O.

pub mod common;
pub mod playlist;
pub mod search;
pub mod track;
pub mod work;

use serde::{Deserialize, Serialize};

use crate::domain::common::Pagination;
use crate::domain::work::Work;

/// Response shape shared by `/api/works`, `/api/search/*` and the recommender
/// endpoints: a `works` array plus a `pagination` block.
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct WorkPage {
    #[serde(default)]
    pub works: Vec<Work>,
    #[serde(default)]
    pub pagination: Pagination,
}

/// Response shape for `/api/review` listing.
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct ReviewPage {
    #[serde(default)]
    pub works: Vec<Work>,
    #[serde(default)]
    pub pagination: Pagination,
}

/// Generic acknowledgement returned by mutating endpoints.
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct Ack {
    #[serde(default)]
    pub message: Option<String>,
    #[serde(default)]
    pub error: Option<serde_json::Value>,
}

/// Response for `/api/health`.
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct Health {
    #[serde(default)]
    pub message: Option<String>,
    #[serde(default)]
    pub status: Option<String>,
}
