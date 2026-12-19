//! Mod pages' details for the Downloads view (#10): name, summary, author, picture, endorsements, the page's version,
//! what it lists as required (for the mod list's warnings), asked of Nexus's GraphQL API (`legacyModsByDomain`), which needs no sign-in. Pages are asked for in batches and kept
//! for the run; Refresh asks again.

use serde::{Deserialize, Serialize};

use super::client::Client;
use super::config;
use crate::error::{Error, Result};
use crate::library::mod_info::Requirement;

/// How many pages one request asks for.
const BATCH: usize = 50;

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
        dlc: false,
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
    let body = serde_json::json!({ "query": QUERY, "variables": { "ids": [{ "gameDomain": domain, "modId": id }] } });
    let answer: serde_json::Value = client.post_json(ACTION, config::GRAPHQL, &body).await?;
    if let Some(message) = answer.pointer("/errors/0/message").and_then(|m| m.as_str()) {
        return Err(Error::nexus(ACTION, message));
    }
    Ok(answer.pointer("/data/legacyModsByDomain/nodes/0/description").and_then(|d| d.as_str()).map(str::to_owned))
}

/// The pages of `ids` on `domain`'s game, as Nexus has them (pages it doesn't know are left out).
pub async fn fetch(client: &Client, domain: &str, ids: &[u64]) -> Result<Vec<Page>> {
    // (the answer comes in pages, 20 by default: `count` asks for the whole batch)
    const QUERY: &str = "query($ids: [CompositeDomainWithIdInput!]!, $count: Int) { legacyModsByDomain(ids: $ids, \
                         count: $count) { nodes { \
                         modId name summary author endorsements version pictureUrl thumbnailUrl status \
                         modRequirements { nexusRequirements { nodes { modId modName notes url externalRequirement } } \
                         dlcRequirements { gameExpansion { name } notes } } } } }";
    let mut pages = Vec::new();
    for batch in ids.chunks(BATCH) {
        let ids: Vec<_> = batch.iter().map(|id| serde_json::json!({ "gameDomain": domain, "modId": id })).collect();
        let body = serde_json::json!({ "query": QUERY, "variables": { "ids": ids, "count": BATCH } });
        let answer: serde_json::Value = client.post_json("reading mod pages", config::GRAPHQL, &body).await?;
        if let Some(message) = answer.pointer("/errors/0/message").and_then(|m| m.as_str()) {
            return Err(Error::nexus("reading mod pages", message));
        }
        let nodes = answer.pointer("/data/legacyModsByDomain/nodes").cloned().unwrap_or_default();
        pages.extend(
            serde_json::from_value::<Vec<Page>>(nodes).map_err(|e| Error::nexus("reading mod pages", e.to_string()))?,
        );
    }
    Ok(pages)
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
}
