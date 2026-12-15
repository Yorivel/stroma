//! The account's endorsements: Nexus's v1 `user/endorsements.json` (every mod the account endorsed or abstained
//! from, any game), and endorsing or abstaining (`games/<game>/mods/<id>/endorse.json`, `abstain.json`; the mod's
//! version in a form). Nexus only takes an endorsement from an account that downloaded the mod, and says so.

use serde::Deserialize;

use super::client::{Client, Credential};
use super::config;
use crate::error::Result;

/// One mod the account endorsed or abstained from, as Nexus lists it.
#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
pub struct Endorsement {
    pub mod_id: u64,
    /// The game's name on Nexus Mods (`crimsondesert`).
    pub domain_name: String,
    /// `Endorsed`, `Abstained` (or `Undecided`).
    #[serde(default)]
    pub status: String,
}

impl Endorsement {
    pub fn endorsed(&self) -> bool {
        self.status.eq_ignore_ascii_case("endorsed")
    }
}

/// Every endorsement of the account.
///
/// # Errors
///
/// When Nexus can't be reached or refuses.
pub async fn fetch(client: &Client, credential: &Credential) -> Result<Vec<Endorsement>> {
    let url = format!("{}/v1/user/endorsements.json", config::API);
    client.get_json("reading your endorsements", &url, Some(credential)).await
}

/// Endorses (`endorse`) mod `mod_id` of the game `domain`, or abstains from endorsing it; `version`: the version
/// the account has.
///
/// # Errors
///
/// When Nexus can't be reached or refuses (a mod the account never downloaded, its own mod).
pub async fn set(
    client: &Client,
    credential: &Credential,
    domain: &str,
    mod_id: u64,
    version: Option<&str>,
    endorse: bool,
) -> Result<()> {
    let (action, verb) = if endorse { ("endorsing the mod", "endorse") } else { ("abstaining", "abstain") };
    let url = format!("{}/v1/games/{domain}/mods/{mod_id}/{verb}.json", config::API);
    let form: Vec<(&str, &str)> = version.map(|v| ("version", v)).into_iter().collect();
    client.send_form(action, reqwest::Method::POST, &url, credential, &form).await
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reads_nexus_list_of_endorsements() {
        let answer = r#"[{"mod_id":4029,"domain_name":"crimsondesert","date":1765000000,"version":"0.8.4","status":"Endorsed"},
            {"mod_id":12,"domain_name":"crimsondesert","date":1765000001,"version":"1","status":"Abstained"}]"#;
        let found: Vec<Endorsement> = serde_json::from_str(answer).unwrap();
        assert!(found[0].endorsed());
        assert!(!found[1].endorsed());
        assert_eq!(found[0].mod_id, 4029);
    }
}
