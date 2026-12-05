//! Tag voting and tag attachment endpoints.

use serde::Serialize;

use crate::client::Client;
use crate::domain::common::VoteStatus;
use crate::error::Result;

#[derive(Serialize)]
struct VoteBody {
    #[serde(rename = "workID")]
    work_id: u32,
    #[serde(rename = "tagID")]
    tag_id: u32,
    status: u8,
}

/// Upvote or downvote a tag on a work.
pub async fn vote_tag(
    client: &Client,
    work_id: u32,
    tag_id: u32,
    status: VoteStatus,
) -> Result<()> {
    let _: serde_json::Value = client
        .post(
            "vote/vote-work-tag",
            &VoteBody {
                work_id,
                tag_id,
                status: status.as_u8(),
            },
        )
        .await?;
    Ok(())
}

#[derive(Serialize)]
struct AttachBody {
    #[serde(rename = "tagIDs")]
    tag_ids: Vec<u32>,
    #[serde(rename = "workID")]
    work_id: u32,
}

/// Propose a set of tags for a work.
pub async fn attach_tags(client: &Client, work_id: u32, tag_ids: &[u32]) -> Result<()> {
    let _: serde_json::Value = client
        .post(
            "vote/attach-tags-to-work",
            &AttachBody {
                tag_ids: tag_ids.to_vec(),
                work_id,
            },
        )
        .await?;
    Ok(())
}
