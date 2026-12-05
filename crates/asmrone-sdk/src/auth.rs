//! Login state: JWT expiry inspection plus an on-disk token cache.
//!
//! The cache is a small JSON file keyed by `base_url + username`, mirroring the
//! behaviour of the reference Python client, so a token can be reused across
//! CLI invocations without storing the password.

use std::collections::HashMap;
use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};

use crate::client::Client;
use crate::domain::work::User;
use crate::error::{Error, Result};
use crate::util::jwt_expiry;

/// Name of the built-in guest account used when no credentials are supplied.
pub const GUEST_USERNAME: &str = "guest";

/// Password of the built-in guest account.
pub const GUEST_PASSWORD: &str = "guest";

/// One cached credential set.
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct CachedToken {
    pub username: String,
    pub base_url: String,
    pub token: String,
    /// UNIX timestamp (seconds) taken from the JWT `exp` claim.
    #[serde(default)]
    pub expires_at: Option<i64>,
    #[serde(default)]
    pub recommender_uuid: Option<String>,
}

impl CachedToken {
    /// `true` when the token is missing an `exp` claim or has already expired.
    pub fn is_expired(&self) -> bool {
        match self.expires_at {
            Some(exp) => exp <= now_epoch(),
            None => true,
        }
    }

    /// `true` when the token is present and not expired.
    pub fn is_usable(&self) -> bool {
        !self.token.trim().is_empty() && !self.is_expired()
    }
}

/// Current UNIX time in seconds.
fn now_epoch() -> i64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|duration| duration.as_secs() as i64)
        .unwrap_or(0)
}

/// JSON-backed token cache.
#[derive(Debug, Clone, Default)]
pub struct TokenCache {
    path: PathBuf,
    entries: HashMap<String, CachedToken>,
}

impl TokenCache {
    /// Default location: `$XDG_CONFIG_HOME/asmrone/tokens.json`, falling back
    /// to `~/.config/asmrone/tokens.json`.
    pub fn default_path() -> PathBuf {
        let base = std::env::var_os("XDG_CONFIG_HOME")
            .map(PathBuf::from)
            .or_else(|| std::env::var_os("HOME").map(|home| PathBuf::from(home).join(".config")))
            .unwrap_or_else(|| PathBuf::from(".asmrone"));
        base.join("asmrone").join("tokens.json")
    }

    /// Load an existing cache file, or an empty cache when it is absent.
    pub fn load(path: impl Into<PathBuf>) -> Self {
        let path = path.into();
        let entries = std::fs::read_to_string(&path)
            .ok()
            .and_then(|text| serde_json::from_str::<HashMap<String, CachedToken>>(&text).ok())
            .unwrap_or_default();
        Self { path, entries }
    }

    /// Load from the default location.
    pub fn load_default() -> Self {
        Self::load(Self::default_path())
    }

    pub fn path(&self) -> &Path {
        &self.path
    }

    /// Stable key for a (server, user) pair.
    fn key(base_url: &str, username: &str) -> String {
        format!("{base_url}|{username}")
    }

    /// Look up a token without validating expiry.
    pub fn get(&self, base_url: &str, username: &str) -> Option<&CachedToken> {
        self.entries.get(&Self::key(base_url, username))
    }

    /// Look up a token only when it is still usable.
    pub fn get_usable(&self, base_url: &str, username: &str) -> Option<&CachedToken> {
        self.get(base_url, username)
            .filter(|entry| entry.is_usable())
    }

    /// Insert or replace an entry.
    pub fn insert(&mut self, entry: CachedToken) {
        let key = Self::key(&entry.base_url, &entry.username);
        self.entries.insert(key, entry);
    }

    /// Remove an entry, returning `true` when something was deleted.
    pub fn remove(&mut self, base_url: &str, username: &str) -> bool {
        self.entries
            .remove(&Self::key(base_url, username))
            .is_some()
    }

    /// All cached entries, newest-agnostic ordering (insertion order is lost).
    pub fn entries(&self) -> impl Iterator<Item = &CachedToken> {
        self.entries.values()
    }

    /// Persist the cache to disk, creating parent directories as needed.
    pub fn save(&self) -> Result<()> {
        if let Some(parent) = self.path.parent() {
            std::fs::create_dir_all(parent)?;
        }
        let text = serde_json::to_string_pretty(&self.entries)?;
        std::fs::write(&self.path, text)?;
        Ok(())
    }
}

/// A token plus the user it belongs to.
#[derive(Debug, Clone)]
pub struct Credentials {
    pub token: String,
    pub user: User,
    pub expires_at: Option<i64>,
}

impl Credentials {
    /// Build from a raw token, extracting the expiry claim when possible.
    pub fn from_token(token: impl Into<String>, user: User) -> Self {
        let token = token.into();
        let expires_at = jwt_expiry(&token);
        Self {
            token,
            user,
            expires_at,
        }
    }

    pub fn to_cached(&self, base_url: &str) -> CachedToken {
        CachedToken {
            username: self.user.name.clone(),
            base_url: base_url.to_owned(),
            token: self.token.clone(),
            expires_at: self.expires_at,
            recommender_uuid: self.user.recommender_uuid.clone(),
        }
    }
}

/// Login flow that knows about the token cache.
#[derive(Debug, Clone)]
pub struct Session {
    client: Client,
    cache: Option<TokenCache>,
}

impl Session {
    /// Create a session without persistence.
    pub fn new(client: Client) -> Self {
        Self {
            client,
            cache: None,
        }
    }

    /// Create a session that persists tokens to `path`.
    pub fn with_cache(client: Client, path: impl Into<PathBuf>) -> Self {
        Self {
            client,
            cache: Some(TokenCache::load(path)),
        }
    }

    /// Create a session backed by the default cache file.
    pub fn with_default_cache(client: Client) -> Self {
        Self {
            client,
            cache: Some(TokenCache::load_default()),
        }
    }

    pub fn client(&self) -> &Client {
        &self.client
    }

    pub fn cache(&self) -> Option<&TokenCache> {
        self.cache.as_ref()
    }

    /// Log in, attach the token to the client and persist it.
    pub async fn login(&mut self, name: &str, password: &str) -> Result<User> {
        let response = crate::api::auth::login(&self.client, name, password).await?;
        let parts = response.into_parts()?;
        let token = parts.token;
        let user = parts.user;
        let credentials = Credentials::from_token(token.clone(), user.clone());
        self.client.set_token(Some(token));

        if let Some(cache) = self.cache.as_mut() {
            cache.insert(credentials.to_cached(&self.client.config().resolved_base_url()));
            cache.save()?;
        }
        Ok(user)
    }

    /// Log in as the built-in guest account (`guest` / `guest`).
    ///
    /// Used when a command needs a session but the caller never supplied
    /// credentials, so authenticated endpoints stay usable out of the box.
    pub async fn login_guest(&mut self) -> Result<User> {
        self.login(GUEST_USERNAME, GUEST_PASSWORD).await
    }

    /// Restore a cached token for `name`, returning `None` when it is absent or
    /// expired.
    pub fn restore(&mut self, name: &str) -> Result<Option<User>> {
        let base_url = self.client.config().resolved_base_url();
        let entry = self
            .cache
            .as_ref()
            .and_then(|cache| cache.get_usable(&base_url, name))
            .cloned();

        match entry {
            Some(entry) => {
                self.client.set_token(Some(entry.token.clone()));
                let user = User {
                    name: entry.username.clone(),
                    logged_in: true,
                    email: None,
                    recommender_uuid: entry.recommender_uuid.clone(),
                };
                Ok(Some(user))
            }
            None => Ok(None),
        }
    }

    /// Drop the in-memory token and the cached entry for the active user.
    ///
    /// The entry matching the token currently attached to the client is
    /// removed first, so a cached guest session never masks the account the
    /// caller actually wants to forget.
    pub fn logout(&mut self) -> Result<()> {
        let base_url = self.client.config().resolved_base_url();
        let current = self.client.token();
        let name = self.cache.as_ref().and_then(|cache| {
            let by_token = current.as_deref().and_then(|token| {
                cache
                    .entries()
                    .find(|entry| entry.base_url == base_url && entry.token == token)
            });
            let entry =
                by_token.or_else(|| cache.entries().find(|entry| entry.base_url == base_url))?;
            Some(entry.username.clone())
        });
        self.client.set_token(None);
        if let (Some(cache), Some(name)) = (self.cache.as_mut(), name) {
            if cache.remove(&base_url, &name) {
                cache.save()?;
            }
        }
        Ok(())
    }

    /// Verify the current token by calling `/api/auth/me`.
    pub async fn me(&self) -> Result<User> {
        if !self.client.has_token() {
            return Err(Error::Unauthorized("no bearer token configured".to_owned()));
        }
        crate::api::auth::me(&self.client).await
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn expired_tokens_are_unusable() {
        let entry = CachedToken {
            token: "abc".to_owned(),
            expires_at: Some(1),
            ..CachedToken::default()
        };
        assert!(entry.is_expired());
        assert!(!entry.is_usable());
    }

    #[test]
    fn cache_round_trips_through_json() {
        let mut cache = TokenCache::load("/tmp/does-not-exist.json");
        cache.insert(CachedToken {
            username: "u".to_owned(),
            base_url: "https://api.asmr.one/api".to_owned(),
            token: "t".to_owned(),
            expires_at: Some(i64::MAX / 2),
            recommender_uuid: None,
        });
        let text = serde_json::to_string(&cache.entries).expect("serialize");
        let parsed: HashMap<String, CachedToken> =
            serde_json::from_str(&text).expect("deserialize");
        assert_eq!(parsed.len(), 1);
    }

    #[test]
    fn cache_keys_include_base_url() {
        assert_eq!(
            TokenCache::key("https://a/api", "user"),
            "https://a/api|user"
        );
    }

    #[test]
    fn guest_credentials_are_guest_guest() {
        assert_eq!(GUEST_USERNAME, "guest");
        assert_eq!(GUEST_PASSWORD, "guest");
    }

    #[test]
    fn logout_removes_the_entry_behind_the_active_token() {
        let path = std::env::temp_dir().join("asmrone-logout-selection-test.json");
        let _ = std::fs::remove_file(&path);

        let client = Client::with_defaults().expect("default client is valid");
        let base_url = client.config().resolved_base_url();
        client.set_token(Some("guest-token".to_owned()));

        let mut cache = TokenCache::load(&path);
        for (username, token) in [("alice", "alice-token"), (GUEST_USERNAME, "guest-token")] {
            cache.insert(CachedToken {
                username: username.to_owned(),
                base_url: base_url.clone(),
                token: token.to_owned(),
                expires_at: Some(i64::MAX / 2),
                recommender_uuid: None,
            });
        }

        let mut session = Session::new(client);
        session.cache = Some(cache);
        session.logout().expect("logout clears the active entry");

        let cache = session.cache().expect("cache is still attached");
        assert!(cache.get(&base_url, GUEST_USERNAME).is_none());
        assert!(cache.get(&base_url, "alice").is_some());

        let _ = std::fs::remove_file(&path);
    }
}
