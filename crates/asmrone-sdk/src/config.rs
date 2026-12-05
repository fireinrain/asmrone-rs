//! Client configuration: mirror selection, timeouts, retries, proxy.

use std::time::Duration;

use crate::error::{Error, Result};

/// Public asmr.one mirrors. Each mirror exposes an `api.<host>` subdomain
/// serving the `/api` prefix used by the web client.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Mirror {
    /// `asmr.one` — the original site.
    #[default]
    Original,
    /// `asmr-100.com`
    Mirror100,
    /// `asmr-200.com` (the site's current "latest" mirror).
    Mirror200,
    /// `asmr-300.com`
    Mirror300,
}

impl Mirror {
    /// Host of the web frontend.
    pub const fn site_host(self) -> &'static str {
        match self {
            Mirror::Original => "asmr.one",
            Mirror::Mirror100 => "asmr-100.com",
            Mirror::Mirror200 => "asmr-200.com",
            Mirror::Mirror300 => "asmr-300.com",
        }
    }

    /// Base URL of the JSON API, including the `/api` prefix.
    pub fn api_base(self) -> String {
        format!("https://api.{}/api", self.site_host())
    }

    /// Origin used to build media/cover URLs.
    pub fn media_origin(self) -> String {
        format!("https://api.{}", self.site_host())
    }

    /// Stable identifier used in config files and CLI flags.
    pub const fn as_str(self) -> &'static str {
        match self {
            Mirror::Original => "original",
            Mirror::Mirror100 => "mirror-100",
            Mirror::Mirror200 => "mirror-200",
            Mirror::Mirror300 => "mirror-300",
        }
    }

    /// All mirrors, in the order the web client presents them.
    pub const ALL: [Mirror; 4] = [
        Mirror::Mirror200,
        Mirror::Original,
        Mirror::Mirror100,
        Mirror::Mirror300,
    ];
}

impl std::str::FromStr for Mirror {
    type Err = Error;

    fn from_str(value: &str) -> Result<Self> {
        let normalized = value.trim().to_ascii_lowercase();
        match normalized.as_str() {
            "original" | "asmr.one" | "asmr-one" => Ok(Mirror::Original),
            "mirror-100" | "asmr-100.com" | "asmr-100" | "100" => Ok(Mirror::Mirror100),
            "mirror-200" | "asmr-200.com" | "asmr-200" | "200" | "latest" => Ok(Mirror::Mirror200),
            "mirror-300" | "asmr-300.com" | "asmr-300" | "300" => Ok(Mirror::Mirror300),
            other => Err(Error::Config(format!("unknown mirror `{other}`"))),
        }
    }
}

impl std::fmt::Display for Mirror {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(self.site_host())
    }
}

/// Runtime configuration for [`crate::Client`].
#[derive(Debug, Clone)]
pub struct ClientConfig {
    /// Which mirror to talk to.
    pub mirror: Mirror,
    /// Override the API base URL entirely (takes precedence over `mirror`).
    pub base_url: Option<String>,
    /// Bearer token used for authenticated endpoints.
    pub token: Option<String>,
    /// Timeout applied to each request.
    ///
    /// JSON calls treat this as a total deadline for the whole exchange.
    /// Streaming downloads apply it per socket read instead, so a long transfer
    /// is never cut off as long as data keeps arriving.
    pub timeout: Duration,
    /// TCP connect timeout.
    pub connect_timeout: Duration,
    /// Maximum number of attempts for retryable failures (>= 1).
    pub max_retries: u32,
    /// Base backoff applied between retries; grows exponentially.
    pub retry_backoff: Duration,
    /// Optional proxy URL (http/https/socks5).
    pub proxy: Option<String>,
    /// `User-Agent` header sent with every request.
    pub user_agent: String,
}

impl Default for ClientConfig {
    fn default() -> Self {
        Self {
            mirror: Mirror::default(),
            base_url: None,
            token: None,
            timeout: Duration::from_secs(30),
            connect_timeout: Duration::from_secs(10),
            max_retries: 3,
            retry_backoff: Duration::from_millis(500),
            proxy: None,
            user_agent: concat!("asmrone-rs/", env!("CARGO_PKG_VERSION")).to_owned(),
        }
    }
}

impl ClientConfig {
    /// Start building a configuration.
    pub fn builder() -> ClientConfigBuilder {
        ClientConfigBuilder::default()
    }

    /// Resolved API base URL (no trailing slash).
    pub fn resolved_base_url(&self) -> String {
        let raw = self
            .base_url
            .clone()
            .unwrap_or_else(|| self.mirror.api_base());
        raw.trim_end_matches('/').to_owned()
    }

    pub(crate) fn validate(&self) -> Result<()> {
        if self.max_retries == 0 {
            return Err(Error::Config("max_retries must be >= 1".to_owned()));
        }
        if self.timeout.is_zero() {
            return Err(Error::Config(
                "timeout must be greater than zero".to_owned(),
            ));
        }
        if let Some(url) = &self.base_url {
            let parsed = url::Url::parse(url)
                .map_err(|err| Error::Config(format!("invalid base_url `{url}`: {err}")))?;
            if !matches!(parsed.scheme(), "http" | "https") {
                return Err(Error::Config("base_url must use http or https".to_owned()));
            }
        }
        Ok(())
    }
}

/// Fluent builder for [`ClientConfig`].
#[derive(Debug, Default)]
pub struct ClientConfigBuilder {
    config: ClientConfig,
}

impl ClientConfigBuilder {
    pub fn mirror(mut self, mirror: Mirror) -> Self {
        self.config.mirror = mirror;
        self
    }

    pub fn base_url(mut self, url: impl Into<String>) -> Self {
        self.config.base_url = Some(url.into());
        self
    }

    pub fn token(mut self, token: impl Into<String>) -> Self {
        self.config.token = Some(token.into());
        self
    }

    pub fn timeout(mut self, timeout: Duration) -> Self {
        self.config.timeout = timeout;
        self
    }

    pub fn connect_timeout(mut self, timeout: Duration) -> Self {
        self.config.connect_timeout = timeout;
        self
    }

    pub fn max_retries(mut self, retries: u32) -> Self {
        self.config.max_retries = retries;
        self
    }

    pub fn retry_backoff(mut self, backoff: Duration) -> Self {
        self.config.retry_backoff = backoff;
        self
    }

    pub fn proxy(mut self, proxy: impl Into<String>) -> Self {
        self.config.proxy = Some(proxy.into());
        self
    }

    pub fn user_agent(mut self, ua: impl Into<String>) -> Self {
        self.config.user_agent = ua.into();
        self
    }

    pub fn build(self) -> Result<ClientConfig> {
        self.config.validate()?;
        Ok(self.config)
    }
}
