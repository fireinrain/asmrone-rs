//! Application assembly: config resolution, client construction, logging and
//! dispatch of every subcommand.

use std::path::PathBuf;

use anyhow::{Context, Result};
use asmrone_sdk::{Client, ClientConfig, GUEST_USERNAME, Mirror, Session, TokenCache};
use tracing_subscriber::filter::LevelFilter;
use tracing_subscriber::fmt;

use crate::cli::{Cli, Command};
use crate::commands;
use crate::config::FileConfig;

/// Fully resolved runtime context handed to each command.
pub struct App {
    pub client: Client,
    pub json: bool,
    pub config_path: PathBuf,
}

impl App {
    /// Build the client from the merged CLI + file configuration.
    fn build(cli: &Cli) -> Result<Self> {
        let config_path = cli
            .global
            .config
            .clone()
            .unwrap_or_else(FileConfig::default_path);
        let file = FileConfig::load(&config_path)?;

        let mut builder = ClientConfig::builder();

        let mirror = cli
            .global
            .mirror
            .as_deref()
            .or(file.mirror.as_deref())
            .and_then(|raw| raw.parse::<Mirror>().ok());
        if let Some(mirror) = mirror {
            builder = builder.mirror(mirror);
        }

        if let Some(base_url) = cli.global.base_url.as_deref().or(file.base_url.as_deref()) {
            builder = builder.base_url(base_url);
        }
        if let Some(proxy) = cli.global.proxy.as_deref().or(file.proxy.as_deref()) {
            builder = builder.proxy(proxy);
        }
        let timeout = cli.global.timeout.or(file.timeout);
        if let Some(seconds) = timeout {
            builder = builder.timeout(std::time::Duration::from_secs(seconds));
        }
        let retries = cli.global.retries.or(file.retries);
        if let Some(retries) = retries {
            builder = builder.max_retries(retries);
        }

        let config = builder.build().context("invalid client configuration")?;
        let client = Client::new(config).context("failed to build HTTP client")?;

        let token = cli
            .global
            .token
            .clone()
            .or_else(|| restore_token(&client, file.username.as_deref()));
        if let Some(token) = token {
            client.set_token(Some(token));
        }

        Ok(Self {
            client,
            json: cli.global.json,
            config_path,
        })
    }

    /// Session wrapper using the default token cache.
    pub fn session(&self) -> Session {
        Session::with_default_cache(self.client.clone())
    }

    /// Make sure a session exists before calling an endpoint that needs one.
    ///
    /// Commands never demand that the user log in first: when neither
    /// `--token` nor a cached token is available, the built-in `guest` account
    /// is used so playlists, reviews, votes and personalised recommendations
    /// work out of the box. Supplying real credentials with `asmrone login`
    /// still takes precedence.
    pub async fn ensure_login(&self) -> Result<()> {
        if self.client.has_token() {
            return Ok(());
        }
        let mut session = self.session();
        let user = session.login_guest().await.context(
            "automatic login with the guest account failed; run `asmrone login` to use your own account",
        )?;
        tracing::debug!(user = %user.name, "signed in with the guest account");
        Ok(())
    }

    /// File configuration, re-read so commands can persist changes.
    pub fn file_config(&self) -> FileConfig {
        FileConfig::load(&self.config_path).unwrap_or_default()
    }
}

/// Try to recover a usable token from the cache for the last used account.
///
/// The remembered username wins. When its entry is missing or expired, the
/// cached guest session is reused before falling back to a fresh guest login,
/// so a mirror switch does not silently resurrect another account's token.
fn restore_token(client: &Client, username: Option<&str>) -> Option<String> {
    let cache = TokenCache::load_default();
    let base_url = client.config().resolved_base_url();
    let entry = match username {
        Some(name) => cache
            .get_usable(&base_url, name)
            .or_else(|| cache.get_usable(&base_url, GUEST_USERNAME)),
        None => cache
            .entries()
            .find(|entry| entry.base_url == base_url && entry.is_usable()),
    };
    let entry = entry?;
    tracing::debug!(
        username = %entry.username,
        "restored a cached token for `{}`",
        base_url
    );
    Some(entry.token.clone())
}

/// Configure tracing according to `-v` count.
fn init_tracing(verbose: u8) {
    let level = match verbose {
        0 => LevelFilter::WARN,
        1 => LevelFilter::INFO,
        2 => LevelFilter::DEBUG,
        _ => LevelFilter::TRACE,
    };
    let _ = fmt()
        .with_max_level(level)
        .with_target(false)
        .without_time()
        .try_init();
}

/// Entry point: parse, log, dispatch.
pub async fn run(cli: Cli) -> Result<()> {
    init_tracing(cli.global.verbose);
    let app = App::build(&cli)?;

    match cli.command {
        Command::Login { name, password } => commands::auth::login(&app, name, password).await,
        Command::Logout => commands::auth::logout(&app).await,
        Command::Whoami => commands::auth::whoami(&app).await,
        Command::Health => commands::system::health(&app).await,

        Command::Works(args) => commands::works::list(&app, args).await,
        Command::Search(args) => commands::works::search(&app, args).await,
        Command::Work(args) => commands::works::show(&app, args).await,
        Command::Tracks(args) => commands::works::tracks(&app, args).await,
        Command::Download(args) => commands::download::run(&app, args).await,
        Command::Cover(args) => commands::download::cover(&app, args).await,

        Command::Tags(command) => commands::taxonomy::run(&app, command).await,
        Command::Playlist(command) => commands::playlists::run(&app, command).await,
        Command::Recommend(command) => commands::recommend::run(&app, command).await,
        Command::Review(command) => commands::reviews::run(&app, command).await,
        Command::Vote(args) => commands::reviews::vote(&app, args).await,
    }
}
