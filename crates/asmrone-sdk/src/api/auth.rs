//! Authentication endpoints: login, registration, password and email flows.

use serde::{Deserialize, Serialize};

use crate::client::Client;
use crate::domain::work::User;
use crate::error::{Error, Result};
use crate::query::QueryParams;

/// Response of `POST /api/auth/me` (the login endpoint).
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct LoginResponse {
    #[serde(default)]
    pub token: String,
    #[serde(default)]
    pub user: User,
}

/// The parts of a login response a caller usually needs.
#[derive(Debug, Clone, Default)]
pub struct LoginParts {
    pub token: String,
    pub user: User,
}

impl LoginResponse {
    /// Reject an empty token before it is persisted.
    pub fn into_token(self) -> Result<String> {
        Ok(self.into_parts()?.token)
    }

    /// Split the response into the token and the user record.
    pub fn into_parts(self) -> Result<LoginParts> {
        if self.token.trim().is_empty() {
            return Err(Error::Unauthorized(
                "login response did not include a token".to_owned(),
            ));
        }
        Ok(LoginParts {
            token: self.token,
            user: self.user,
        })
    }
}

/// `true` when the server accepts anonymous registration.
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct RegistrationStatus {
    #[serde(default)]
    pub reg: bool,
}

/// A verification handle issued by the reset-password / link-email flows.
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct VerifyDetail {
    #[serde(default)]
    pub email: String,
    #[serde(default)]
    pub verify_id: String,
}

/// Poll result for a pending email verification.
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct VerifyCheck {
    #[serde(default)]
    pub status: String,
    #[serde(default)]
    pub message: Option<String>,
    #[serde(default)]
    pub verify_id: Option<String>,
}

#[derive(Deserialize)]
struct MeWrapper {
    #[serde(default)]
    user: Option<User>,
    #[serde(default)]
    name: Option<String>,
    #[serde(default)]
    logged_in: Option<bool>,
    #[serde(default)]
    recommender_uuid: Option<String>,
}

/// Fetch the currently authenticated user.
pub async fn me(client: &Client) -> Result<User> {
    let wrapper: MeWrapper = client.get("auth/me", &QueryParams::new()).await?;
    let mut user = wrapper.user.unwrap_or_default();
    if user.name.is_empty() {
        user.name = wrapper.name.unwrap_or_default();
    }
    if wrapper.logged_in == Some(true) {
        user.logged_in = true;
    }
    if user.recommender_uuid.is_none() {
        user.recommender_uuid = wrapper.recommender_uuid;
    }
    Ok(user)
}

#[derive(Serialize)]
struct LoginBody<'a> {
    name: &'a str,
    password: &'a str,
}

/// Log in with a username and password.
///
/// The token is *not* stored on the client automatically; call
/// [`Client::set_token`] with the result when the caller wants to persist it.
pub async fn login(client: &Client, name: &str, password: &str) -> Result<LoginResponse> {
    client
        .post_anonymous("auth/me", &LoginBody { name, password })
        .await
}

/// Query whether registration is open.
pub async fn registration_status(client: &Client) -> Result<bool> {
    let status: RegistrationStatus = client
        .get_anonymous("auth/reg", &QueryParams::new())
        .await?;
    Ok(status.reg)
}

#[derive(Serialize)]
struct RegisterBody<'a> {
    name: &'a str,
    password: &'a str,
    #[serde(rename = "recommenderUuid", skip_serializing_if = "Option::is_none")]
    recommender_uuid: Option<&'a str>,
}

/// Create a new account.
pub async fn register(
    client: &Client,
    name: &str,
    password: &str,
    recommender_uuid: Option<&str>,
) -> Result<LoginResponse> {
    client
        .post_anonymous(
            "auth/reg",
            &RegisterBody {
                name,
                password,
                recommender_uuid,
            },
        )
        .await
}

#[derive(Serialize)]
struct ChangePasswordBody<'a> {
    #[serde(rename = "newPassword")]
    new_password: &'a str,
}

/// Change the password of the currently authenticated user.
pub async fn change_password(client: &Client, new_password: &str) -> Result<()> {
    let _: serde_json::Value = client
        .post("auth/change-password", &ChangePasswordBody { new_password })
        .await?;
    Ok(())
}

#[derive(Serialize)]
struct EmailBody<'a> {
    email: &'a str,
}

/// Start a password reset by email.
pub async fn start_password_reset(client: &Client, email: &str) -> Result<VerifyDetail> {
    client
        .post_anonymous("auth/reset-password/start", &EmailBody { email })
        .await
}

/// Poll a password-reset verification handle.
pub async fn check_password_reset(client: &Client, verify_id: &str) -> Result<VerifyCheck> {
    client
        .get_anonymous(
            &format!("auth/reset-password/check/{verify_id}"),
            &QueryParams::new(),
        )
        .await
}

#[derive(Serialize)]
struct ResetPasswordBody<'a> {
    #[serde(rename = "verifyId")]
    verify_id: &'a str,
    #[serde(rename = "newPassword")]
    new_password: &'a str,
}

/// Finish a password reset with the verified handle.
pub async fn reset_password(client: &Client, verify_id: &str, new_password: &str) -> Result<()> {
    let _: serde_json::Value = client
        .post_anonymous(
            "auth/reset-password/reset",
            &ResetPasswordBody {
                verify_id,
                new_password,
            },
        )
        .await?;
    Ok(())
}

/// Request linking an email address to the current account.
pub async fn link_email(client: &Client, email: &str) -> Result<VerifyDetail> {
    client
        .post("auth/link-email/link", &EmailBody { email })
        .await
}

/// Poll an email-link verification handle.
pub async fn check_email_link(client: &Client, verify_id: &str) -> Result<VerifyCheck> {
    client
        .get(
            &format!("auth/link-email/check/{verify_id}"),
            &QueryParams::new(),
        )
        .await
}

/// Remove a previously linked email.
pub async fn unlink_email(client: &Client) -> Result<()> {
    let _: serde_json::Value = client
        .post("auth/link-email/unlink", &serde_json::json!({}))
        .await?;
    Ok(())
}
