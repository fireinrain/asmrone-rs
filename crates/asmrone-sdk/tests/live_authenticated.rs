//! Live end-to-end checks for the SDK functions the CLI does not expose.
//!
//! These hit the real API and are therefore gated behind environment
//! variables, so a plain `cargo test` stays offline and hermetic:
//!
//! ```text
//! ASMRONE_LIVE_TOKEN=... ASMRONE_LIVE_PROXY=http://127.0.0.1:7890 \
//!   cargo test -p asmrone-sdk --test live_authenticated -- --nocapture
//! ```
//!
//! `ASMRONE_LIVE_PROXY` is optional. Without `ASMRONE_LIVE_TOKEN` every test
//! returns early, keeping CI green.

use std::time::Duration;

use asmrone_sdk::Client;
use asmrone_sdk::ClientConfig;
use asmrone_sdk::api;
use asmrone_sdk::domain::common::{Privacy, SortDirection, SortOrder};
use asmrone_sdk::domain::playlist::{PlaylistFilter, PlaylistWorkQuery};
use asmrone_sdk::query::WorkQuery;

const WORK_ID: u32 = 1683351;

fn live_client() -> Option<Client> {
    let token = std::env::var("ASMRONE_LIVE_TOKEN").ok()?;
    if token.trim().is_empty() {
        return None;
    }
    let mut builder = ClientConfig::builder()
        .token(token)
        .timeout(Duration::from_secs(30));
    if let Ok(proxy) = std::env::var("ASMRONE_LIVE_PROXY") {
        if !proxy.trim().is_empty() {
            builder = builder.proxy(proxy);
        }
    }
    Some(Client::new(builder.build().expect("config")).expect("client"))
}

#[tokio::test]
async fn playlists_edit_and_reads() {
    let Some(client) = live_client() else {
        eprintln!("skipping: ASMRONE_LIVE_TOKEN not set");
        return;
    };

    let created = api::playlists::create(
        &client,
        "asmrone-rs sdk e2e",
        "created by live test",
        Privacy::Private,
        "en",
        &[WORK_ID],
    )
    .await
    .expect("create playlist");
    assert!(!created.id.is_empty(), "create must return an id");
    let id = created.id;

    api::playlists::edit(&client, &id, "asmrone-rs renamed", "edited", Privacy::Known)
        .await
        .expect("edit playlist");

    let metadata = api::playlists::metadata(&client, &id)
        .await
        .expect("playlist metadata");
    assert_eq!(metadata.name, "asmrone-rs renamed");
    assert_eq!(metadata.description, "edited");

    let works = api::playlists::works(&client, &id, 1, 10)
        .await
        .expect("playlist works");
    assert!(works.works.iter().any(|w| w.id == WORK_ID));

    let query = PlaylistWorkQuery::new(&id, "", 1, 10);
    let by_keyword = api::playlists::works_by_keyword(&client, &query)
        .await
        .expect("playlist works by keyword");
    assert!(!by_keyword.works.is_empty());

    let liked = api::playlists::liked_status(&client, &id)
        .await
        .expect("liked status");
    assert!(!liked.liked, "own playlist must not be liked by default");

    let exist = api::playlists::work_exist_status(&client, WORK_ID, 1, 10)
        .await
        .expect("work exist status");
    assert!(!exist.playlists.is_empty());

    let mark_target = api::playlists::default_mark_target(&client)
        .await
        .expect("default mark target");
    assert!(!mark_target.id.is_empty());

    let owned = api::playlists::list(&client, 1, 10, PlaylistFilter::Owned)
        .await
        .expect("list owned playlists");
    assert!(
        owned.playlists.iter().any(|p| p.id == id),
        "the playlist we just made must be listed"
    );

    api::playlists::delete(&client, &id)
        .await
        .expect("delete playlist");
    let after = api::playlists::list(&client, 1, 10, PlaylistFilter::Owned)
        .await
        .expect("list after delete");
    assert!(
        !after.playlists.iter().any(|p| p.id == id),
        "deleted playlist must disappear"
    );
}

#[tokio::test]
async fn reviews_export_and_attach_tags() {
    let Some(client) = live_client() else {
        eprintln!("skipping: ASMRONE_LIVE_TOKEN not set");
        return;
    };

    let target = api::playlists::create(
        &client,
        "asmrone-rs export target",
        "",
        Privacy::Private,
        "en",
        &[],
    )
    .await
    .expect("create export target");

    api::reviews::update(&client, WORK_ID, Some(5), Some("live test"), None)
        .await
        .expect("update review");

    api::reviews::export_to_playlist(&client, "rated", &target.id)
        .await
        .expect("export reviews");

    let works = api::playlists::works(&client, &target.id, 1, 10)
        .await
        .expect("exported works");
    assert!(
        works.works.iter().any(|w| w.id == WORK_ID),
        "rated work must land in the export playlist"
    );

    let detail = api::works::detail(&client, WORK_ID)
        .await
        .expect("work detail");
    assert!(!detail.tags.is_empty());
    let tag_ids: Vec<u32> = detail.tags.iter().take(2).map(|t| t.id).collect();
    // The site refuses tag proposals until the account has a verified email
    // (`vote.mustBindEmailFirst`). Both outcomes prove the request is
    // well-formed and reaches the right endpoint.
    match api::votes::attach_tags(&client, WORK_ID, &tag_ids).await {
        Ok(()) => {}
        Err(err) => {
            let text = err.to_string();
            assert!(
                text.contains("mustBindEmailFirst"),
                "attach_tags failed for an unexpected reason: {text}"
            );
            eprintln!("attach_tags gated by server policy: {text}");
        }
    }

    api::reviews::delete(&client, WORK_ID)
        .await
        .expect("delete review");
    api::playlists::delete(&client, &target.id)
        .await
        .expect("delete export target");
}

#[tokio::test]
async fn recommender_and_search_variants() {
    let Some(client) = live_client() else {
        eprintln!("skipping: ASMRONE_LIVE_TOKEN not set");
        return;
    };

    let me = api::auth::me(&client).await.expect("auth me");
    assert!(me.logged_in, "token must resolve to a logged-in user");
    let uuid = me
        .recommender_uuid
        .clone()
        .expect("logged-in user must expose a uuid");
    assert!(!uuid.is_empty(), "uuid must not be empty");

    let page = api::recommender::recommend_for_user(&client, &uuid, "", 1, 5)
        .await
        .expect("recommend for user");
    assert!(!page.works.is_empty());

    api::recommender::feedback(
        &client,
        api::recommender::FeedbackEvent::StartListen,
        &uuid,
        WORK_ID,
    )
    .await
    .expect("recommender feedback");

    let query = WorkQuery::new()
        .order(SortOrder::Release, SortDirection::Desc)
        .page_size(3);
    let plain = api::search::search_plain(&client, "耳かき")
        .await
        .expect("search plain");
    assert!(!plain.works.is_empty());
    let forced_post = api::search::search_post(&client, "耳かき", &query)
        .await
        .expect("search post");
    assert!(!forced_post.works.is_empty());

    let raw = api::works::list_raw(&client, &query.to_params())
        .await
        .expect("works list raw");
    assert!(!raw.works.is_empty());
    let posted = api::works::list_post(&client, &query)
        .await
        .expect("works list post");
    assert!(!posted.works.is_empty());
}

#[tokio::test]
async fn auth_helpers_respond() {
    let Some(client) = live_client() else {
        eprintln!("skipping: ASMRONE_LIVE_TOKEN not set");
        return;
    };

    let status = api::auth::registration_status(&client)
        .await
        .expect("registration status");
    assert!(status, "site should accept registrations");

    let reset = api::auth::start_password_reset(&client, "nobody@example.invalid")
        .await
        .expect_err("unknown email must fail");
    assert!(
        format!("{reset}").to_lowercase().contains("usernotfound"),
        "got: {reset}"
    );

    let link = api::auth::check_email_link(&client, "deadbeef")
        .await
        .expect_err("bogus verify id must fail");
    assert!(
        format!("{link}").to_lowercase().contains("expired"),
        "got: {link}"
    );
}
