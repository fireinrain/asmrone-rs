//! One module per command group. Every handler receives the resolved [`crate::app::App`]
//! and prints either a table or JSON.

pub mod auth;
pub mod download;
pub mod playlists;
pub mod recommend;
pub mod reviews;
pub mod system;
pub mod taxonomy;
pub mod works;
