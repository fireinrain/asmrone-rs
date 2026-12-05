//! Command-line surface. Every subcommand is declared here; behaviour lives in
//! [`crate::commands`].

use std::path::PathBuf;

use asmrone_sdk::{SortDirection, SortOrder};
use clap::{Args, Parser, Subcommand, ValueEnum};

/// Typed client and downloader for asmr.one.
#[derive(Debug, Parser)]
#[command(name = "asmrone", version, about, long_about = None)]
pub struct Cli {
    #[command(flatten)]
    pub global: GlobalArgs,

    #[command(subcommand)]
    pub command: Command,
}

/// Options shared by every subcommand.
#[derive(Debug, Args)]
pub struct GlobalArgs {
    /// Path to the TOML config file.
    #[arg(long, global = true, env = "ASMRONE_CONFIG")]
    pub config: Option<PathBuf>,

    /// Mirror to use (original, mirror-100, mirror-200, mirror-300).
    #[arg(long, global = true, env = "ASMRONE_MIRROR")]
    pub mirror: Option<String>,

    /// Override the API base URL entirely.
    #[arg(long, global = true, env = "ASMRONE_BASE_URL")]
    pub base_url: Option<String>,

    /// Bearer token to use instead of a cached session.
    #[arg(long, global = true, env = "ASMRONE_TOKEN")]
    pub token: Option<String>,

    /// Proxy URL (http/https/socks5).
    #[arg(long, global = true, env = "ASMRONE_PROXY")]
    pub proxy: Option<String>,

    /// Request timeout in seconds (a stalled download is aborted, a steady one is not).
    #[arg(long, global = true)]
    pub timeout: Option<u64>,

    /// Maximum number of attempts per request.
    #[arg(long, global = true)]
    pub retries: Option<u32>,

    /// Emit machine-readable JSON instead of tables.
    #[arg(long, global = true)]
    pub json: bool,

    /// Increase log verbosity (-v info, -vv debug, -vvv trace).
    #[arg(long, short, global = true, action = clap::ArgAction::Count)]
    pub verbose: u8,
}

#[derive(Debug, Subcommand)]
pub enum Command {
    /// Log in and cache the session token.
    ///
    /// Only needed to use your own account: commands that require a session
    /// fall back to the built-in `guest` / `guest` account automatically.
    Login {
        /// Account name; prompted when omitted.
        name: Option<String>,
        /// Password; read from the terminal when omitted.
        #[arg(long)]
        password: Option<String>,
    },
    /// Forget the cached session token.
    ///
    /// The next authenticated command falls back to the `guest` account.
    Logout,
    /// Show the currently authenticated user (the guest account by default).
    Whoami,
    /// Ping the API.
    Health,

    /// Browse the work catalogue.
    Works(WorksArgs),
    /// Search works, supporting the `$tag:…$` filter syntax.
    Search(SearchArgs),
    /// Show work details.
    Work(WorkArgs),
    /// Print the track tree of a work.
    Tracks(TracksArgs),
    /// Download one or more works.
    Download(DownloadArgs),
    /// Download a cover image.
    Cover(CoverArgs),

    /// Browse tags, circles or voice actors.
    #[command(subcommand)]
    Tags(TaxonomyCommand),

    /// Manage playlists (uses the guest account when not logged in).
    #[command(subcommand)]
    Playlist(PlaylistCommand),

    /// Recommendation endpoints.
    #[command(subcommand)]
    Recommend(RecommendCommand),

    /// Manage reviews (rating / progress / notes); guest account when not logged in.
    #[command(subcommand)]
    Review(ReviewCommand),

    /// Vote on a tag attached to a work; uses the guest account when not logged in.
    Vote(VoteArgs),
}

/// Which dictionary to list.
#[derive(Debug, Clone, Copy, ValueEnum)]
pub enum DictionaryKind {
    Tags,
    Circles,
    Vas,
}

#[derive(Debug, Subcommand)]
pub enum TaxonomyCommand {
    /// List every entry in a dictionary.
    List {
        #[arg(value_enum)]
        kind: DictionaryKind,
    },
    /// Show a single dictionary entry by id.
    Show {
        #[arg(value_enum)]
        kind: DictionaryKind,
        id: String,
    },
}

#[derive(Debug, Args)]
pub struct WorksArgs {
    /// Page number, starting at 1.
    #[arg(long, default_value_t = 1)]
    pub page: u32,
    /// Results per page.
    #[arg(long, default_value_t = 20)]
    pub page_size: u32,
    /// Field to sort by.
    #[arg(long, value_enum, default_value_t = OrderArg::Release)]
    pub order: OrderArg,
    /// Sort direction.
    #[arg(long, value_enum, default_value_t = DirectionArg::Desc)]
    pub sort: DirectionArg,
}

#[derive(Debug, Args)]
pub struct SearchArgs {
    /// Keyword, including `$tag:…$` / `$-tag:…$` filters.
    pub keyword: String,
    #[arg(long, default_value_t = 1)]
    pub page: u32,
    #[arg(long, default_value_t = 20)]
    pub page_size: u32,
    #[arg(long, value_enum, default_value_t = OrderArg::Release)]
    pub order: OrderArg,
    #[arg(long, value_enum, default_value_t = DirectionArg::Desc)]
    pub sort: DirectionArg,
}

#[derive(Debug, Args)]
pub struct WorkArgs {
    /// Work id (`RJ123456`, `123456`, or a URL).
    pub id: String,
    /// Include the track tree in the output.
    #[arg(long)]
    pub tracks: bool,
}

#[derive(Debug, Args)]
pub struct TracksArgs {
    /// Work id (`RJ123456`, `123456`, or a URL).
    pub id: String,
}

#[derive(Debug, Args)]
pub struct DownloadArgs {
    /// Work ids to download.
    #[arg(required = true)]
    pub ids: Vec<String>,
    /// Root output directory.
    #[arg(long, short, default_value = ".")]
    pub output: PathBuf,
    /// Replace existing files.
    #[arg(long)]
    pub overwrite: bool,
    /// Do not download the cover image.
    #[arg(long)]
    pub no_cover: bool,
    /// Drop the folder hierarchy.
    #[arg(long)]
    pub flatten: bool,
    /// Disable resuming partial downloads.
    #[arg(long)]
    pub no_resume: bool,
    /// Only download paths matching this glob (repeatable).
    #[arg(long = "include")]
    pub include: Vec<String>,
    /// Skip paths matching this glob (repeatable).
    #[arg(long = "exclude")]
    pub exclude: Vec<String>,
    /// Number of files downloaded concurrently.
    #[arg(long, default_value_t = 4)]
    pub concurrency: usize,
}

#[derive(Debug, Args)]
pub struct CoverArgs {
    /// Work id.
    pub id: String,
    /// Which rendition to fetch.
    #[arg(long, value_enum, default_value_t = CoverKindArg::Main)]
    pub kind: CoverKindArg,
    /// Output file; defaults to `RJxxxxxxxx.jpg` in the current directory.
    #[arg(long, short)]
    pub output: Option<PathBuf>,
}

#[derive(Debug, Subcommand)]
pub enum PlaylistCommand {
    /// List playlists.
    List {
        #[arg(long, default_value_t = 1)]
        page: u32,
        #[arg(long, default_value_t = 20)]
        page_size: u32,
        #[arg(long, default_value = "all")]
        filter: String,
    },
    /// Show a playlist and its works.
    Show {
        id: String,
        #[arg(long, default_value_t = 1)]
        page: u32,
        #[arg(long, default_value_t = 20)]
        page_size: u32,
    },
    /// Create a playlist.
    Create {
        name: String,
        #[arg(long, default_value = "")]
        description: String,
        #[arg(long, default_value = "private")]
        privacy: String,
    },
    /// Delete a playlist.
    Delete { id: String },
    /// Add works to a playlist.
    Add {
        id: String,
        #[arg(required = true)]
        works: Vec<String>,
    },
    /// Remove works from a playlist.
    Remove {
        id: String,
        #[arg(required = true)]
        works: Vec<String>,
    },
    /// Like a playlist.
    Like { id: String },
    /// Remove a like from a playlist.
    Unlike { id: String },
}

#[derive(Debug, Subcommand)]
pub enum RecommendCommand {
    /// Personalised recommendations for the logged-in user.
    ForUser {
        #[arg(long, default_value = "")]
        keyword: String,
        #[arg(long, default_value_t = 1)]
        page: u32,
        #[arg(long, default_value_t = 20)]
        page_size: u32,
    },
    /// Popular works across the site.
    Popular {
        #[arg(long, default_value = "")]
        keyword: String,
        #[arg(long, default_value_t = 1)]
        page: u32,
        #[arg(long, default_value_t = 20)]
        page_size: u32,
    },
    /// Works similar to a given work.
    Similar {
        /// Work id.
        id: String,
        #[arg(long, default_value = "")]
        keyword: String,
    },
}

#[derive(Debug, Subcommand)]
pub enum ReviewCommand {
    /// List the user's reviews.
    List {
        #[arg(long, default_value_t = 1)]
        page: u32,
        #[arg(long, default_value_t = 20)]
        page_size: u32,
        /// marked / listening / listened / replay / postponed.
        #[arg(long)]
        filter: Option<String>,
    },
    /// Set the rating, progress or note of a work.
    Set {
        id: String,
        #[arg(long)]
        rating: Option<u8>,
        #[arg(long)]
        progress: Option<String>,
        #[arg(long)]
        note: Option<String>,
    },
    /// Delete a review.
    Delete { id: String },
}

#[derive(Debug, Args)]
pub struct VoteArgs {
    /// Work id.
    pub work_id: String,
    /// Tag id.
    pub tag_id: u32,
    /// Upvote instead of downvote.
    #[arg(long, conflicts_with = "down")]
    pub up: bool,
    /// Downvote instead of upvote.
    #[arg(long)]
    pub down: bool,
}

/// `--order` values, mapped onto the SDK enum.
#[derive(Debug, Clone, Copy, PartialEq, Eq, ValueEnum)]
pub enum OrderArg {
    Release,
    CreateDate,
    Rating,
    DlCount,
    Price,
    RateAverage,
    ReviewCount,
    Random,
}

impl OrderArg {
    pub const fn to_sort_order(self) -> SortOrder {
        match self {
            OrderArg::Release => SortOrder::Release,
            OrderArg::CreateDate => SortOrder::CreateDate,
            OrderArg::Rating => SortOrder::Rating,
            OrderArg::DlCount => SortOrder::DlCount,
            OrderArg::Price => SortOrder::Price,
            OrderArg::RateAverage => SortOrder::RateAverage,
            OrderArg::ReviewCount => SortOrder::ReviewCount,
            OrderArg::Random => SortOrder::Random,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, ValueEnum)]
pub enum DirectionArg {
    Asc,
    Desc,
}

impl DirectionArg {
    pub const fn to_direction(self) -> SortDirection {
        match self {
            DirectionArg::Asc => SortDirection::Asc,
            DirectionArg::Desc => SortDirection::Desc,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, ValueEnum)]
pub enum CoverKindArg {
    Main,
    Sam,
    Thumb,
}

impl CoverKindArg {
    pub const fn to_cover_kind(self) -> asmrone_sdk::api::media::CoverKind {
        match self {
            CoverKindArg::Main => asmrone_sdk::api::media::CoverKind::Main,
            CoverKindArg::Sam => asmrone_sdk::api::media::CoverKind::Sam,
            CoverKindArg::Thumb => asmrone_sdk::api::media::CoverKind::Thumb,
        }
    }
}

impl Cli {
    pub fn parse_args() -> Self {
        Self::parse()
    }
}
