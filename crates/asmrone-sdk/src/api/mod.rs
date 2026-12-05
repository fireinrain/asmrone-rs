//! Endpoint wrappers. Each submodule groups the routes the asmr.one web
//! client actually calls, and returns typed models from [`crate::domain`].
//!
//! All functions take `&Client` so they can be composed freely.

pub mod auth;
pub mod media;
pub mod playlists;
pub mod recommender;
pub mod reviews;
pub mod search;
pub mod system;
pub mod taxonomy;
pub mod votes;
pub mod works;
