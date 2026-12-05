//! `login` / `logout` / `whoami`.

use anyhow::{Context, Result};
use asmrone_sdk::api;

use crate::app::App;
use crate::render;

/// Prompt for a password on the terminal when `--password` was not supplied.
fn read_password() -> Result<String> {
    use std::io::{BufRead, BufReader, IsTerminal, Write};

    let stdin = std::io::stdin();
    if !stdin.is_terminal() {
        let mut line = String::new();
        BufReader::new(stdin.lock())
            .read_line(&mut line)
            .context("failed to read password from stdin")?;
        return Ok(line.trim_end().to_owned());
    }

    eprint!("password: ");
    std::io::stderr().flush().ok();
    let mut password = String::new();
    stdin
        .read_line(&mut password)
        .context("failed to read password from terminal")?;
    Ok(password.trim_end().to_owned())
}

/// Log in, persist the token and remember the username.
pub async fn login(app: &App, name: Option<String>, password: Option<String>) -> Result<()> {
    let name = match name {
        Some(name) => name,
        None => {
            use std::io::{BufRead, BufReader};
            eprint!("name: ");
            let mut line = String::new();
            BufReader::new(std::io::stdin().lock())
                .read_line(&mut line)
                .context("failed to read name from stdin")?;
            let trimmed = line.trim().to_owned();
            if trimmed.is_empty() {
                anyhow::bail!("a username is required to log in");
            }
            trimmed
        }
    };
    let password = match password {
        Some(password) => password,
        None => read_password()?,
    };
    if password.is_empty() {
        anyhow::bail!("a password is required to log in");
    }

    let mut session = app.session();
    let user = session
        .login(&name, &password)
        .await
        .with_context(|| format!("login as `{name}` failed"))?;

    let mut config = app.file_config();
    config.remember_username(&name, &app.config_path)?;

    if app.json {
        println!("{}", render::to_json(&user));
    } else {
        println!(
            "logged in as {} ({})",
            user.name,
            session.client().config().resolved_base_url()
        );
    }
    Ok(())
}

/// Clear the cached token.
pub async fn logout(app: &App) -> Result<()> {
    let mut session = app.session();
    session
        .logout()
        .context("failed to clear the cached token")?;
    if app.json {
        println!(
            "{}",
            render::to_json(&serde_json::json!({ "loggedOut": true }))
        );
    } else {
        println!("logged out");
    }
    Ok(())
}

/// Show the user behind the current token.
pub async fn whoami(app: &App) -> Result<()> {
    app.ensure_login().await?;
    let user = api::auth::me(&app.client)
        .await
        .context("failed to fetch the current user")?;
    if app.json {
        println!("{}", render::to_json(&user));
    } else {
        println!("{}", user.name);
        if let Some(email) = &user.email {
            println!("  email {email}");
        }
        println!("  logged in {}", user.logged_in);
    }
    Ok(())
}
