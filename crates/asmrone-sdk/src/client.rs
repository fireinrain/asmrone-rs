//! HTTP transport layer: a thin wrapper around `reqwest` that adds bearer
//! authentication, retries with exponential backoff, and uniform error
//! mapping. Every endpoint module in [`crate::api`] goes through this type.

use std::sync::RwLock;
use std::time::Duration;

use reqwest::header::{ACCEPT, CONTENT_TYPE, HeaderMap, HeaderValue};
use reqwest::{Method, Response, StatusCode};
use serde::Serialize;
use serde::de::DeserializeOwned;

use crate::config::{ClientConfig, ClientConfigBuilder};
use crate::error::{Error, Result};
use crate::query::QueryParams;

/// Maximum number of attempts for a request before giving up.
const MAX_BACKOFF: Duration = Duration::from_secs(30);

/// An asynchronous client for the asmr.one JSON API.
///
/// Cloning is cheap: the inner `reqwest::Client` shares a connection pool, and
/// the token is stored behind an `Arc`-like handle via `RwLock`.
#[derive(Debug, Clone)]
pub struct Client {
    http: reqwest::Client,
    config: ClientConfig,
    token: std::sync::Arc<RwLock<Option<String>>>,
}

impl Client {
    /// Build a client from a validated [`ClientConfig`].
    pub fn new(config: ClientConfig) -> Result<Self> {
        config.validate()?;

        let mut headers = HeaderMap::new();
        headers.insert(ACCEPT, HeaderValue::from_static("application/json"));
        headers.insert(CONTENT_TYPE, HeaderValue::from_static("application/json"));

        // `timeout` bounds the whole request, body included, so it must not be
        // set on the shared client: a multi-gigabyte track would be cut off
        // mid-transfer. `read_timeout` only fires when the socket stalls, which
        // is the behaviour downloads need. JSON calls re-apply the full timeout
        // per request in `execute`.
        let mut builder = reqwest::Client::builder()
            .read_timeout(config.timeout)
            .connect_timeout(config.connect_timeout)
            .user_agent(config.user_agent.clone())
            .default_headers(headers)
            .gzip(true);

        if let Some(proxy) = &config.proxy {
            let proxy = reqwest::Proxy::all(proxy)
                .map_err(|err| Error::Config(format!("invalid proxy `{proxy}`: {err}")))?;
            builder = builder.proxy(proxy);
        }

        let http = builder
            .build()
            .map_err(|err| Error::Config(format!("failed to build HTTP client: {err}")))?;

        let token = std::sync::Arc::new(RwLock::new(config.token.clone()));
        Ok(Self {
            http,
            config,
            token,
        })
    }

    /// Start from the default configuration.
    pub fn with_defaults() -> Result<Self> {
        Self::new(ClientConfig::default())
    }

    /// Start building a configuration, then call [`ClientConfigBuilder::build`]
    /// and [`Client::new`].
    pub fn builder() -> ClientConfigBuilder {
        ClientConfig::builder()
    }

    /// The configuration this client was built with.
    pub fn config(&self) -> &ClientConfig {
        &self.config
    }

    /// The bearer token currently attached to requests, if any.
    pub fn token(&self) -> Option<String> {
        self.token.read().ok().and_then(|guard| guard.clone())
    }

    /// Attach (or clear) the bearer token used for authenticated endpoints.
    pub fn set_token(&self, token: Option<String>) {
        if let Ok(mut guard) = self.token.write() {
            *guard = token;
        }
    }

    /// `true` when a bearer token is configured.
    pub fn has_token(&self) -> bool {
        self.token().is_some()
    }

    /// Absolute URL for an API path such as `works` or `tracks/123`.
    pub fn api_url(&self, path: &str) -> String {
        let base = self.config.resolved_base_url();
        let path = path.trim_start_matches('/');
        format!("{base}/{path}")
    }

    /// Origin used for media and cover URLs.
    pub fn media_origin(&self) -> String {
        if let Some(base) = &self.config.base_url {
            let trimmed = base.trim_end_matches('/');
            let without_api = trimmed.strip_suffix("/api").unwrap_or(trimmed);
            without_api.to_owned()
        } else {
            self.config.mirror.media_origin()
        }
    }

    /// Perform a GET and decode the JSON body.
    pub async fn get<T: DeserializeOwned>(&self, path: &str, params: &QueryParams) -> Result<T> {
        let url = self.build_url(path, params);
        let response = self
            .execute::<()>(Method::GET, url, None, true, Some(self.config.timeout))
            .await?;
        self.decode(response).await
    }

    /// Perform a GET without requiring a token (used by public endpoints).
    pub async fn get_anonymous<T: DeserializeOwned>(
        &self,
        path: &str,
        params: &QueryParams,
    ) -> Result<T> {
        let url = self.build_url(path, params);
        let response = self
            .execute::<()>(Method::GET, url, None, false, Some(self.config.timeout))
            .await?;
        self.decode(response).await
    }

    /// Perform a POST with a JSON body and decode the JSON response.
    pub async fn post<B: Serialize + ?Sized, T: DeserializeOwned>(
        &self,
        path: &str,
        body: &B,
    ) -> Result<T> {
        let url = self.api_url(path);
        let response = self
            .execute(
                Method::POST,
                url,
                Some(body),
                true,
                Some(self.config.timeout),
            )
            .await?;
        self.decode(response).await
    }

    /// POST without attaching a token (login, registration).
    pub async fn post_anonymous<B: Serialize + ?Sized, T: DeserializeOwned>(
        &self,
        path: &str,
        body: &B,
    ) -> Result<T> {
        let url = self.api_url(path);
        let response = self
            .execute(
                Method::POST,
                url,
                Some(body),
                false,
                Some(self.config.timeout),
            )
            .await?;
        self.decode(response).await
    }

    /// PUT with a JSON body.
    pub async fn put<B: Serialize + ?Sized, T: DeserializeOwned>(
        &self,
        path: &str,
        body: &B,
    ) -> Result<T> {
        let url = self.api_url(path);
        let response = self
            .execute(
                Method::PUT,
                url,
                Some(body),
                true,
                Some(self.config.timeout),
            )
            .await?;
        self.decode(response).await
    }

    /// PUT with both a JSON body and query parameters (used by `/api/review`).
    pub async fn put_with_params<B: Serialize + ?Sized, T: DeserializeOwned>(
        &self,
        path: &str,
        body: &B,
        params: &QueryParams,
    ) -> Result<T> {
        let url = self.build_url(path, params);
        let response = self
            .execute(
                Method::PUT,
                url,
                Some(body),
                true,
                Some(self.config.timeout),
            )
            .await?;
        self.decode(response).await
    }

    /// DELETE with query parameters.
    pub async fn delete<T: DeserializeOwned>(&self, path: &str, params: &QueryParams) -> Result<T> {
        let url = self.build_url(path, params);
        let response = self
            .execute::<()>(Method::DELETE, url, None, true, Some(self.config.timeout))
            .await?;
        self.decode(response).await
    }

    /// Perform an unauthenticated GET and return the raw body text.
    ///
    /// Used by endpoints that do not answer with JSON (e.g. `/api/health`
    /// returns the plain-text body `OK`).
    pub async fn get_text(&self, path: &str, params: &QueryParams) -> Result<String> {
        let url = self.build_url(path, params);
        let response = self
            .execute::<()>(Method::GET, url, None, false, Some(self.config.timeout))
            .await?;
        Ok(response.text().await?)
    }

    /// Fetch raw bytes (covers, media). Bounded only by the idle read timeout,
    /// so a large cover or preview is not cut off mid-transfer.
    pub async fn get_bytes(&self, url: &str, authenticated: bool) -> Result<Vec<u8>> {
        let response = self
            .execute::<()>(Method::GET, url.to_owned(), None, authenticated, None)
            .await?;
        Ok(response.bytes().await?.to_vec())
    }

    /// Open a streaming response for large downloads.
    pub async fn get_stream(&self, url: &str, authenticated: bool) -> Result<Response> {
        self.execute::<()>(Method::GET, url.to_owned(), None, authenticated, None)
            .await
    }

    /// Open a streaming response, optionally resuming from `start` bytes via a
    /// `Range` header. Returns 206 for a resumed body, or 200 when the server
    /// ignores the range (callers should then rewrite the file).
    ///
    /// No total timeout is applied: a large body is bounded only by the client
    /// wide `read_timeout`. Retryable connect/timeout errors are retried here;
    /// failures mid-body are the caller's responsibility.
    pub async fn get_stream_with_range(
        &self,
        url: &str,
        authenticated: bool,
        start: Option<u64>,
    ) -> Result<Response> {
        let attempts = self.config.max_retries.max(1);
        let mut last_error = None;

        for attempt in 0..attempts {
            if attempt > 0 {
                let backoff = self.config.retry_backoff.saturating_mul(1 << (attempt - 1));
                tokio::time::sleep(backoff.min(MAX_BACKOFF)).await;
            }

            let mut request = self.http.request(Method::GET, url);
            if authenticated {
                if let Some(token) = self.token() {
                    request = request.bearer_auth(token);
                }
            }
            if let Some(start) = start {
                request = request.header(reqwest::header::RANGE, format!("bytes={start}-"));
            }

            match request.send().await {
                Ok(response) => {
                    let status = response.status();
                    if status.is_success() {
                        return Ok(response);
                    }
                    let error = self.map_status_error(status, response).await;
                    if error.is_retryable() {
                        last_error = Some(error);
                        continue;
                    }
                    return Err(error);
                }
                Err(err) => {
                    let error = Error::Transport(err);
                    if error.is_retryable() {
                        last_error = Some(error);
                        continue;
                    }
                    return Err(error);
                }
            }
        }

        Err(last_error.unwrap_or_else(|| {
            Error::InvalidInput("request attempts exhausted without a response".to_owned())
        }))
    }

    fn build_url(&self, path: &str, params: &QueryParams) -> String {
        let base = self.api_url(path);
        let query = params.to_query_string();
        if query.is_empty() {
            base
        } else {
            format!("{base}?{query}")
        }
    }

    /// Execute a request, retrying retryable failures with exponential backoff.
    ///
    /// `total_timeout` bounds the entire request including the body. JSON calls
    /// pass the configured timeout; streaming downloads pass `None` so a large
    /// body is only bounded by the client-wide `read_timeout`.
    async fn execute<B: Serialize + ?Sized>(
        &self,
        method: Method,
        url: String,
        body: Option<&B>,
        authenticated: bool,
        total_timeout: Option<Duration>,
    ) -> Result<Response> {
        let attempts = self.config.max_retries.max(1);
        let mut last_error = None;

        for attempt in 0..attempts {
            if attempt > 0 {
                let backoff = self.config.retry_backoff.saturating_mul(1 << (attempt - 1));
                let backoff = backoff.min(MAX_BACKOFF);
                tracing::debug!(attempt, url = %url, "retrying request after {backoff:?}");
                tokio::time::sleep(backoff).await;
            }

            let mut request = self.http.request(method.clone(), &url);
            if let Some(timeout) = total_timeout {
                request = request.timeout(timeout);
            }
            if authenticated {
                if let Some(token) = self.token() {
                    request = request.bearer_auth(token);
                }
            }
            if let Some(body) = body {
                request = request.json(body);
            }

            match request.send().await {
                Ok(response) => {
                    if response.status().is_success() {
                        return Ok(response);
                    }
                    let status = response.status();
                    let error = self.map_status_error(status, response).await;
                    if error.is_retryable() {
                        last_error = Some(error);
                        continue;
                    }
                    return Err(error);
                }
                Err(err) => {
                    let error = Error::Transport(err);
                    if error.is_retryable() {
                        last_error = Some(error);
                        continue;
                    }
                    return Err(error);
                }
            }
        }

        Err(last_error.unwrap_or_else(|| {
            Error::InvalidInput("request attempts exhausted without a response".to_owned())
        }))
    }

    async fn decode<T: DeserializeOwned>(&self, response: Response) -> Result<T> {
        let status = response.status();
        let text = response.text().await?;
        if text.trim().is_empty() {
            return serde_json::from_str("null").map_err(Error::Decode);
        }
        serde_json::from_str(&text).map_err(|err| {
            tracing::debug!(status = status.as_u16(), body = %text, "failed to decode JSON");
            Error::Decode(err)
        })
    }

    /// Turn an unsuccessful response into a structured error.
    async fn map_status_error(&self, status: StatusCode, response: Response) -> Error {
        let status_code = status.as_u16();
        let body = response.text().await.unwrap_or_default();

        if status == StatusCode::UNAUTHORIZED {
            let message =
                extract_message(&body).unwrap_or_else(|| "invalid or expired token".to_owned());
            return Error::Unauthorized(message);
        }

        let message = extract_message(&body).unwrap_or_else(|| {
            status
                .canonical_reason()
                .unwrap_or("request failed")
                .to_owned()
        });
        Error::Api {
            status: status_code,
            message,
        }
    }
}

/// Pull a human-readable message out of common error payload shapes.
fn extract_message(body: &str) -> Option<String> {
    let trimmed = body.trim();
    if trimmed.is_empty() {
        return None;
    }
    if let Ok(value) = serde_json::from_str::<serde_json::Value>(trimmed) {
        for key in ["error", "message", "detail"] {
            if let Some(text) = value.get(key).and_then(|value| value.as_str()) {
                if !text.is_empty() {
                    return Some(text.to_owned());
                }
            }
        }
    }
    let plain: String = trimmed.chars().take(200).collect();
    Some(plain)
}

impl Default for Client {
    fn default() -> Self {
        Self::new(ClientConfig::default()).expect("default client configuration is valid")
    }
}

/// Build the `User-Agent` header value used by the SDK by default.
pub fn default_user_agent() -> &'static str {
    concat!("asmrone-rs/", env!("CARGO_PKG_VERSION"))
}
