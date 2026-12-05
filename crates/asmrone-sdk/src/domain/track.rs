//! Track tree returned by `GET /api/tracks/{id}?v=2`.

use serde::{Deserialize, Serialize};

use crate::domain::common::NodeKind;

/// A node in the work's file tree. Folders carry `children`; leaf files carry
/// download/stream URLs.
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct TrackNode {
    #[serde(default, rename = "type")]
    pub kind: NodeKind,
    #[serde(default)]
    pub title: String,
    #[serde(default)]
    pub children: Vec<TrackNode>,
    /// Direct download URL (`mediaDownloadUrl`); folders omit it.
    #[serde(default)]
    pub media_download_url: Option<String>,
    /// Streaming URL (`mediaStreamUrl`).
    #[serde(default)]
    pub media_stream_url: Option<String>,
    #[serde(default)]
    pub duration: Option<f64>,
    #[serde(default)]
    pub size: Option<u64>,
    #[serde(default)]
    pub hash: Option<String>,
    #[serde(default)]
    pub work_title: Option<String>,
    /// Present when the work exposes a subtitle for this audio file.
    #[serde(default)]
    pub subtitle: Option<String>,
}

impl TrackNode {
    pub fn is_folder(&self) -> bool {
        matches!(self.kind, NodeKind::Folder) || !self.children.is_empty()
    }
}

/// A flattened leaf entry with its folder path resolved.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct TrackFile {
    /// Path components inside the work, joined with `/`.
    pub path: String,
    pub title: String,
    pub kind: NodeKind,
    pub url: Option<String>,
    pub duration: Option<f64>,
    pub size: Option<u64>,
    pub hash: Option<String>,
}

impl TrackFile {
    /// File name including any subtitle marker, suitable for on-disk output.
    pub fn file_name(&self) -> &str {
        self.path.rsplit('/').next().unwrap_or(&self.title)
    }

    /// `true` when the node is playable audio.
    pub fn is_audio(&self) -> bool {
        matches!(self.kind, NodeKind::Audio)
    }
}

/// Walk the tree depth-first and yield every leaf with a resolved path.
pub fn flatten_tracks(nodes: &[TrackNode]) -> Vec<TrackFile> {
    let mut out = Vec::new();
    walk(nodes, "", &mut out);
    out
}

fn walk(nodes: &[TrackNode], prefix: &str, out: &mut Vec<TrackFile>) {
    for node in nodes {
        let title = sanitize_segment(&node.title);
        if node.is_folder() {
            let next_prefix = if prefix.is_empty() {
                title
            } else {
                format!("{prefix}/{title}")
            };
            walk(&node.children, &next_prefix, out);
        } else {
            let path = if prefix.is_empty() {
                title
            } else {
                format!("{prefix}/{title}")
            };
            out.push(TrackFile {
                path,
                title: node.title.clone(),
                kind: node.kind,
                url: node
                    .media_download_url
                    .clone()
                    .or_else(|| node.media_stream_url.clone()),
                duration: node.duration,
                size: node.size,
                hash: node.hash.clone(),
            });
        }
    }
}

/// Strip path separators and control characters from a single path segment.
fn sanitize_segment(raw: &str) -> String {
    let cleaned: String = raw
        .chars()
        .map(|ch| match ch {
            '/' | '\\' | '\0' => '_',
            ch if ch.is_control() => '_',
            ch => ch,
        })
        .collect();
    let trimmed = cleaned.trim().trim_matches('.').to_string();
    if trimmed.is_empty() {
        "_".to_owned()
    } else {
        trimmed
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn flattens_nested_folders() {
        let nodes: Vec<TrackNode> = serde_json::from_value(serde_json::json!([
            {
                "type": "folder",
                "title": "Disc 1",
                "children": [
                    { "type": "audio", "title": "01.mp3", "mediaDownloadUrl": "https://x/1.mp3", "duration": 120.0, "size": 1000 },
                    { "type": "folder", "title": "Bonus", "children": [
                        { "type": "audio", "title": "02.mp3", "mediaDownloadUrl": "https://x/2.mp3" }
                    ]}
                ]
            },
            { "type": "image", "title": "cover.jpg", "mediaDownloadUrl": "https://x/cover.jpg" }
        ]))
        .expect("decode");

        let files = flatten_tracks(&nodes);
        assert_eq!(files.len(), 3);
        assert_eq!(files[0].path, "Disc 1/01.mp3");
        assert!(files[0].is_audio());
        assert_eq!(files[1].path, "Disc 1/Bonus/02.mp3");
        assert_eq!(files[2].path, "cover.jpg");
        assert_eq!(files[2].file_name(), "cover.jpg");
    }

    #[test]
    fn sanitizes_path_traversal() {
        let node = TrackNode {
            kind: NodeKind::Audio,
            title: "../evil".to_owned(),
            ..TrackNode::default()
        };
        let files = flatten_tracks(&[node]);
        assert!(!files[0].path.contains(".."));
    }
}
