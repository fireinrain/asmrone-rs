mod app;
mod cli;
mod commands;
mod config;
mod render;

use anyhow::Result;

#[tokio::main]
async fn main() -> Result<()> {
    let cli = cli::Cli::parse_args();
    app::run(cli).await
}
