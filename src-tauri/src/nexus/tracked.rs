//! The account's tracked mods (#47): Nexus's v1 `user/tracked_mods.json`, read (GET: every tracked mod, any game)
//! and changed (POST tracks a mod, DELETE untracks it; the game in the address, the mod in a form). Any signed-in
//! account, free or Premium.

use serde::Deserialize;

use super::client::{Client, Credential};
use super::config;
use crate::error::Result;

/// One tracked mod, as Nexus lists it.
#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
pub struct Tracked {
    pub mod_id: u64,
    /// The game's name on Nexus Mods (`crimsondesert`).
    pub domain_name: String,
}

fn url() -> String {
    format!("{}/v1/user/tracked_mods.json", config::API)
}

/// Every mod the account tracks.
///
/// # Errors
///
/// When Nexus can't be reached or refuses.
pub async fn fetch(client: &Client, credential: &Credential) -> Result<Vec<Tracked>> {
    client.get_json("reading your tracked mods", &url(), Some(credential)).await
}

/// Tracks (`track`) or untracks mod `mod_id` of the game `domain`.
///
/// # Errors
///
/// When Nexus can't be reached or refuses.
pub async fn set(client: &Client, credential: &Credential, domain: &str, mod_id: u64, track: bool) -> Result<()> {
    let (action, method) = if track {
        ("tracking the mod", reqwest::Method::POST)
    } else {
        ("untracking the mod", reqwest::Method::DELETE)
    };
    let url = format!("{}?domain_name={domain}", url());
    client.send_form(action, method, &url, credential, &[("mod_id", &mod_id.to_string())]).await
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reads_nexus_list_of_tracked_mods() {
        let answer =
            r#"[{"mod_id":4029,"domain_name":"crimsondesert"},{"mod_id":266,"domain_name":"skyrimspecialedition"}]"#;
        let tracked: Vec<Tracked> = serde_json::from_str(answer).unwrap();
        assert_eq!(tracked[0], Tracked { mod_id: 4029, domain_name: "crimsondesert".into() });
        assert_eq!(tracked.len(), 2);
    }
}
