//! The sign-in's address and the token requests: the code exchange, the refresh and the revoke (OAuth 2.0
//! authorization code with PKCE, as a public client: Stroma has no client secret, a desktop app can't keep one).

use serde::Deserialize;

use super::client::Client;
use super::config;
use super::pkce::Pkce;
use super::tokens::Tokens;
use crate::error::{Error, Result};

/// The address of Nexus's sign-in page for this sign-in.
pub fn authorize_url(client_id: &str, redirect_uri: &str, pkce: &Pkce, state: &str) -> String {
    let mut url = url::Url::parse(config::AUTHORIZE).expect("a valid constant address");
    url.query_pairs_mut()
        .append_pair("response_type", "code")
        .append_pair("client_id", client_id)
        .append_pair("redirect_uri", redirect_uri)
        .append_pair("scope", config::SCOPES)
        .append_pair("state", state)
        .append_pair("code_challenge", &pkce.challenge)
        .append_pair("code_challenge_method", "S256");
    url.into()
}

/// The token endpoint's answer.
#[derive(Deserialize)]
struct TokenAnswer {
    access_token: String,
    refresh_token: Option<String>,
    expires_in: Option<u64>,
}

/// Exchanges the browser's code for tokens.
///
/// # Errors
///
/// When Nexus can't be reached or refuses the code.
pub async fn exchange(
    client: &Client,
    client_id: &str,
    code: &str,
    redirect_uri: &str,
    verifier: &str,
) -> Result<Tokens> {
    let form = [
        ("grant_type", "authorization_code"),
        ("client_id", client_id),
        ("code", code),
        ("redirect_uri", redirect_uri),
        ("code_verifier", verifier),
    ];
    let answer: TokenAnswer = client.post_form("signing in", config::TOKEN, &form).await?;
    let refresh = answer.refresh_token.ok_or_else(|| Error::nexus("signing in", "Nexus Mods sent no refresh token"))?;
    Ok(Tokens::new(answer.access_token, refresh, answer.expires_in))
}

/// New tokens from the refresh token (Nexus may send a new refresh token too; else the old one stays).
///
/// # Errors
///
/// When Nexus can't be reached or refuses the refresh token (expired or revoked: sign in again).
pub async fn refresh(client: &Client, client_id: &str, refresh_token: &str) -> Result<Tokens> {
    let form = [("grant_type", "refresh_token"), ("client_id", client_id), ("refresh_token", refresh_token)];
    let answer: TokenAnswer = client.post_form("renewing the sign-in", config::TOKEN, &form).await?;
    let refresh = answer.refresh_token.unwrap_or_else(|| refresh_token.to_owned());
    Ok(Tokens::new(answer.access_token, refresh, answer.expires_in))
}

/// Revokes a token at Nexus (a sign-out).
///
/// # Errors
///
/// When Nexus can't be reached or refuses.
pub async fn revoke(client: &Client, client_id: &str, token: &str) -> Result<()> {
    let form = [("client_id", client_id), ("token", token), ("token_type_hint", "refresh_token")];
    client.post_form_empty("signing out", config::REVOKE, &form).await
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_sign_in_address_carries_everything() {
        let pkce = Pkce { verifier: "v".to_owned(), challenge: "c-h".to_owned() };
        let url = url::Url::parse(&authorize_url("stroma", "http://127.0.0.1:5000/callback", &pkce, "st"))
            .expect("an address");
        let pairs: std::collections::HashMap<_, _> = url.query_pairs().into_owned().collect();
        assert_eq!(url.host_str(), Some("users.nexusmods.com"));
        assert_eq!(pairs["response_type"], "code");
        assert_eq!(pairs["client_id"], "stroma");
        assert_eq!(pairs["redirect_uri"], "http://127.0.0.1:5000/callback");
        assert_eq!(pairs["scope"], "openid public");
        assert_eq!(pairs["state"], "st");
        assert_eq!(pairs["code_challenge"], "c-h");
        assert_eq!(pairs["code_challenge_method"], "S256");
        assert!(!pairs.contains_key("code_verifier"), "the verifier never goes to the browser");
    }
}
