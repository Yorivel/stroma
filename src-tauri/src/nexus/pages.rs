//! Mod pages' details for the Downloads view (#10): name, summary, author, picture, endorsements, the page's version,
//! asked of Nexus's GraphQL API (`legacyModsByDomain`), which needs no sign-in. Pages are asked for in batches and kept
//! for the run; Refresh asks again.

use serde::{Deserialize, Serialize};

use super::client::Client;
use super::config;
use crate::error::{Error, Result};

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
                         modId name summary author endorsements version pictureUrl thumbnailUrl status } } }";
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
