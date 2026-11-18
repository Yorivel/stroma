//! Who is signed in: name, profile picture and Premium, from Nexus's userinfo (its claims `name`, `avatar`,
//! `membership_roles`, `premium_expiry`). Read once at sign-in and kept with the tokens, not on every start.

use serde::{Deserialize, Serialize};

use super::client::Client;
use super::config;
use crate::error::Result;

/// The account as the interface shows it.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct Account {
    /// The user name.
    pub name: String,
    /// The profile picture's address, if the account has one.
    pub avatar: Option<String>,
    /// Premium: downloads straight from Stroma (free accounts start each download on the site).
    pub premium: bool,
}

/// Userinfo's answer (the claims Stroma reads; the rest, the e-mail address included, is ignored).
#[derive(Deserialize)]
struct UserInfo {
    name: String,
    avatar: Option<String>,
    #[serde(default)]
    membership_roles: Vec<String>,
    premium_expiry: Option<u64>,
}

/// Reads the signed-in account.
///
/// # Errors
///
/// When Nexus can't be reached or refuses the token.
pub async fn fetch(client: &Client, access_token: &str) -> Result<Account> {
    let info: UserInfo = client.get_json("reading the account", config::USERINFO, Some(access_token)).await?;
    Ok(account_from(info, now()))
}

/// The account from userinfo. Premium: a role naming it, or a Premium expiry still ahead. (The role names are to be
/// checked against a real answer once Stroma can sign in.)
fn account_from(info: UserInfo, now: u64) -> Account {
    let premium = info.membership_roles.iter().any(|role| role.to_ascii_lowercase().contains("premium"))
        || info.premium_expiry.is_some_and(|expiry| expiry > now);
    Account { name: info.name, avatar: info.avatar.filter(|a| !a.is_empty()), premium }
}

fn now() -> u64 {
    std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(0, |d| d.as_secs())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn info(json: &str) -> UserInfo {
        serde_json::from_str(json).expect("userinfo")
    }

    #[test]
    fn free_and_premium_accounts() {
        let free = account_from(info(r#"{"sub":"1","name":"a","avatar":"","membership_roles":["member"]}"#), 100);
        assert_eq!(free, Account { name: "a".into(), avatar: None, premium: false });
        let by_role = account_from(info(r#"{"name":"b","membership_roles":["member","premium"]}"#), 100);
        assert!(by_role.premium);
        let by_expiry = account_from(info(r#"{"name":"c","premium_expiry":200}"#), 100);
        assert!(by_expiry.premium);
        let lapsed = account_from(info(r#"{"name":"d","premium_expiry":50}"#), 100);
        assert!(!lapsed.premium);
    }
}
