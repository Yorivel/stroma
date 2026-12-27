//! Mod pages' details for the Downloads view (#10): name, summary, author, picture, endorsements, the page's version,
//! what it lists as required (for the mod list's warnings), asked of Nexus's GraphQL API (`legacyModsByDomain`), which needs no sign-in. Pages are asked for in batches and kept
//! for the run; Refresh asks again.

use serde::{Deserialize, Serialize};

use super::browse::or_default;
use super::client::Client;
use crate::error::{Error, Result};
use crate::library::mod_info::{one_of_many, Requirement};

/// How many pages one request asks for.
const BATCH: usize = 50;

/// How many required mods Nexus names of each page in such a request; of a page with more they are asked for one by one.
const LISTED: usize = 20;
/// How many it names at most then.
const MOST: usize = 100;

/// What a mod page says of itself.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Page {
    /// The page's id (the number in its address).
    pub mod_id: u64,
    pub name: String,
    /// Its short description.
    #[serde(default)]
    pub summary: Option<String>,
    /// Who made it, as the page credits them.
    #[serde(default)]
    pub author: Option<String>,
    #[serde(default)]
    pub endorsements: Option<u64>,
    /// The page's version (a label: never compared).
    #[serde(default)]
    pub version: Option<String>,
    /// Its picture, and the small copy.
    #[serde(default)]
    pub picture_url: Option<String>,
    #[serde(default)]
    pub thumbnail_url: Option<String>,
    /// Nexus's state of the page: `published`, `hidden`, `removed`...
    #[serde(default)]
    pub status: Option<String>,
    /// Adult content: its pictures show as the account has it ([`super::adult`]).
    #[serde(default, alias = "adultContent", deserialize_with = "or_default")]
    pub adult: bool,
    /// What it lists as required (the interface has them from the mods' `Mod.toml`).
    #[serde(default, rename = "modRequirements", deserialize_with = "requirements", skip_serializing)]
    pub requirements: Vec<Requirement>,
}

/// A page's `modRequirements`, as Nexus answers: other pages (of the game's, or elsewhere with an address) and DLCs.
fn requirements<'de, D: serde::Deserializer<'de>>(d: D) -> std::result::Result<Vec<Requirement>, D::Error> {
    #[derive(Deserialize)]
    #[serde(rename_all = "camelCase")]
    struct Answer {
        #[serde(default)]
        nexus_requirements: Nodes,
        #[serde(default)]
        dlc_requirements: Vec<Dlc>,
    }
    #[derive(Default, Deserialize)]
    struct Nodes {
        nodes: Vec<Other>,
    }
    #[derive(Deserialize)]
    #[serde(rename_all = "camelCase")]
    struct Other {
        mod_id: Option<String>,
        mod_name: Option<String>,
        notes: Option<String>,
        url: Option<String>,
        #[serde(default)]
        external_requirement: bool,
    }
    #[derive(Deserialize)]
    #[serde(rename_all = "camelCase")]
    struct Dlc {
        game_expansion: Option<Expansion>,
        notes: Option<String>,
    }
    #[derive(Deserialize)]
    struct Expansion {
        name: Option<String>,
    }
    let given = |s: Option<String>| s.map(|s| s.trim().to_owned()).filter(|s| !s.is_empty());
    let Some(answer) = Option::<Answer>::deserialize(d)? else { return Ok(Vec::new()) };
    let others = answer.nexus_requirements.nodes.into_iter().map(|o| Requirement {
        nexus_id: o.mod_id.and_then(|id| id.parse().ok()).filter(|&id| id > 0 && !o.external_requirement),
        name: given(o.mod_name).unwrap_or_default(),
        url: given(o.url).filter(|_| o.external_requirement),
        notes: given(o.notes),
        ..Requirement::default()
    });
    let dlcs = answer.dlc_requirements.into_iter().map(|d| Requirement {
        name: given(d.game_expansion.and_then(|e| e.name)).unwrap_or_default(),
        notes: given(d.notes),
        dlc: true,
        ..Requirement::default()
    });
    Ok(others.chain(dlcs).filter(|r| !r.name.is_empty()).collect())
}

/// The whole description of page `id` on `domain`'s game, as its author wrote it (`BBCode`, with `<br />`); none: Nexus
/// doesn't have the page.
pub async fn description(client: &Client, domain: &str, id: u64) -> Result<Option<String>> {
    const ACTION: &str = "reading a mod's description";
    const QUERY: &str =
        "query($ids: [CompositeDomainWithIdInput!]!) { legacyModsByDomain(ids: $ids) { nodes { description } } }";
    let variables = serde_json::json!({ "ids": [{ "gameDomain": domain, "modId": id }] });
    let answer = client.graphql(ACTION, QUERY, variables, None).await?;
    Ok(answer.pointer("/legacyModsByDomain/nodes/0/description").and_then(|d| d.as_str()).map(str::to_owned))
}

/// The pages of `ids` on `domain`'s game, as Nexus has them (pages it doesn't know are left out).
pub async fn fetch(client: &Client, domain: &str, ids: &[u64]) -> Result<Vec<Page>> {
    // (the answer comes in pages, 20 by default: `count` asks for the whole batch)
    const QUERY: &str = "query($ids: [CompositeDomainWithIdInput!]!, $count: Int) { legacyModsByDomain(ids: $ids, \
                         count: $count) { nodes { \
                         modId name summary author endorsements version pictureUrl thumbnailUrl status adultContent \
                         modRequirements { nexusRequirements { nodes { modId modName notes url externalRequirement } } \
                         dlcRequirements { gameExpansion { name } notes } } } } }";
    let plugin = crate::plugins::installed().find(|p| p.game().nexus_domain == domain);
    let mut pages = Vec::new();
    for batch in ids.chunks(BATCH) {
        let ids: Vec<_> = batch.iter().map(|id| serde_json::json!({ "gameDomain": domain, "modId": id })).collect();
        let variables = serde_json::json!({ "ids": ids, "count": BATCH });
        let answer = client.graphql("reading mod pages", QUERY, variables, None).await?;
        let nodes = answer.pointer("/legacyModsByDomain/nodes").cloned().unwrap_or_default();
        let mut read: Vec<Page> =
            serde_json::from_value(nodes).map_err(|e| Error::nexus("reading mod pages", e.to_string()))?;
        for page in &mut read {
            if page.requirements.iter().filter(|r| !r.dlc).count() >= LISTED {
                match all_required(client, domain, page.mod_id).await {
                    Ok(all) => page.requirements = all,
                    Err(e) => log::warn!("{}: only the first {LISTED} it requires are known: {e}", page.name),
                }
            }
            let named = std::mem::take(&mut page.requirements);
            page.requirements = named.into_iter().map(|r| r.recognised(domain, plugin)).collect();
            one_of_many(&page.name, &mut page.requirements);
        }
        pages.append(&mut read);
    }
    Ok(pages)
}

/// Everything the page `id` lists as required.
async fn all_required(client: &Client, domain: &str, id: u64) -> Result<Vec<Requirement>> {
    const QUERY: &str = "query($ids: [CompositeDomainWithIdInput!]!, $listed: Int) { legacyModsByDomain(ids: $ids, \
                         count: 1) { nodes { modId name \
                         modRequirements { nexusRequirements(count: $listed) { nodes { modId modName notes url \
                         externalRequirement } } dlcRequirements { gameExpansion { name } notes } } } } }";
    let variables = serde_json::json!({ "ids": [{ "gameDomain": domain, "modId": id }], "listed": MOST });
    let answer = client.graphql("reading mod pages", QUERY, variables, None).await?;
    let node = answer.pointer("/legacyModsByDomain/nodes/0").cloned().unwrap_or_default();
    let page: Page = serde_json::from_value(node).map_err(|e| Error::nexus("reading mod pages", e.to_string()))?;
    Ok(page.requirements)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_pages_requirements_are_read_from_nexuss_answer() {
        // (Nexus's answer, trimmed: a page of the game's, one elsewhere, one with no name, and a DLC)
        let page: Page = serde_json::from_value(serde_json::json!({
            "modId": 24377, "name": "Dialogue",
            "modRequirements": {
                "nexusRequirements": { "nodes": [
                    { "modId": "12001", "modName": "Audioware", "notes": "Version 1.5.0+ ", "url": "",
                      "externalRequirement": false },
                    { "modId": "0", "modName": "A Tool", "notes": "", "url": "https://example.org/tool",
                      "externalRequirement": true },
                    { "modId": "5", "modName": "", "notes": "", "url": "", "externalRequirement": false }
                ] },
                "dlcRequirements": [ { "gameExpansion": { "name": "Phantom Liberty" }, "notes": "" } ]
            }
        }))
        .unwrap();
        let named = |name: &str| Requirement { name: name.into(), ..Requirement::default() };
        assert_eq!(
            page.requirements,
            [
                Requirement { nexus_id: Some(12001), notes: Some("Version 1.5.0+".into()), ..named("Audioware") },
                Requirement { url: Some("https://example.org/tool".into()), ..named("A Tool") },
                Requirement { dlc: true, ..named("Phantom Liberty") },
            ]
        );
        let none: Page = serde_json::from_value(serde_json::json!({ "modId": 1, "name": "X" })).unwrap();
        assert_eq!(none.requirements, []);
    }

    #[test]
    fn a_page_says_whether_it_is_adult() {
        let adult = |given: serde_json::Value| {
            let mut node = serde_json::json!({ "modId": 1, "name": "X" });
            node["adultContent"] = given;
            let page: Page = serde_json::from_value(node).unwrap();
            serde_json::to_value(page).unwrap()["adult"].clone()
        };
        assert_eq!([adult(true.into()), adult(false.into()), adult(serde_json::Value::Null)], [true, false, false]);
    }
}
