//! Nexus Mods collections (#64): a game's collections to browse, and one collection's mods, asked of Nexus's GraphQL
//! API (`collectionsV2`, `collectionRevision`), which needs no sign-in. A collection is a list: it holds no mod files.

use serde::{Deserialize, Serialize};

use super::client::Client;
use crate::error::Result;

/// How many collections one request asks for (the view asks for more as it is scrolled).
pub const PAGE: u32 = 30;

/// A collection as the Collections view lists it.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Card {
    /// Its id in addresses (`nexusmods.com/games/<game>/collections/<slug>`).
    pub slug: String,
    pub name: String,
    #[serde(default)]
    pub summary: String,
    /// Who made it.
    pub author: String,
    pub endorsements: u64,
    pub downloads: u64,
    /// Its tile picture, small.
    pub picture: Option<String>,
    /// Its latest published revision: its number, how many mods, their size in bytes, adult content.
    pub revision: u32,
    pub mods: u32,
    pub size: u64,
    pub adult: bool,
}

/// A page of a game's collections, and how many there are in all.
#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Found {
    pub total: u64,
    pub cards: Vec<Card>,
}

/// One mod of a collection's revision.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Member {
    pub mod_id: u64,
    pub name: String,
    pub author: String,
    pub summary: String,
    pub picture: Option<String>,
    /// The file the collection installs, and its version.
    pub file_id: u64,
    pub file_name: String,
    pub version: String,
    /// Its size in bytes.
    pub size: u64,
    /// The player chooses whether it goes in.
    pub optional: bool,
    /// How a newer file of it is taken: `exact` (only this file) or `latest` (the newest), as the curator chose.
    pub update_policy: String,
}

/// A collection opened: its card, its description and its mods.
#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Collection {
    #[serde(flatten)]
    pub card: Card,
    /// Its full description (Markdown-like text, as its curator wrote it).
    pub description: String,
    /// The curator's installation notes, if any.
    pub installation: Option<String>,
    pub members: Vec<Member>,
}

/// The fields a card is read from, in a `Collection` node.
const CARD: &str =
    "slug name summary endorsements totalDownloads user { name } tileImage { thumbnailUrl(size: small) } \
                    latestPublishedRevision { revisionNumber modCount totalSize adultContent }";

/// `domain`'s collections, most endorsed first, `PAGE` from `offset`; with `search`, those whose name matches.
pub async fn browse(client: &Client, domain: &str, search: Option<&str>, offset: u32) -> Result<Found> {
    let query = format!(
        "query($filter: CollectionsSearchFilter, $offset: Int, $count: Int) {{ collectionsV2(filter: $filter, \
         sort: [{{ endorsements: {{ direction: DESC }} }}], offset: $offset, count: $count) {{ totalCount nodes {{ {CARD} }} }} }}"
    );
    let mut filter = serde_json::json!({ "gameDomain": [{ "value": domain }] });
    if let Some(search) = search.map(str::trim).filter(|s| !s.is_empty()) {
        filter["name"] = serde_json::json!([{ "value": search, "op": "WILDCARD" }]);
    }
    let vars = serde_json::json!({ "filter": filter, "offset": offset, "count": PAGE });
    let data = client.graphql("reading collections", &query, vars).await?;
    let nodes = data.pointer("/collectionsV2/nodes").and_then(|n| n.as_array()).cloned().unwrap_or_default();
    Ok(Found {
        total: data.pointer("/collectionsV2/totalCount").and_then(serde_json::Value::as_u64).unwrap_or_default(),
        cards: nodes.iter().filter_map(card).collect(),
    })
}

/// The collection `slug` of `domain`'s game, its latest published revision; none: Nexus has no such collection.
pub async fn open(client: &Client, domain: &str, slug: &str) -> Result<Option<Collection>> {
    let query = format!(
        "query($slug: String!, $domain: String) {{ collection(slug: $slug, domainName: $domain) {{ {CARD} description \
         latestPublishedRevision {{ installationInfo modFiles {{ optional updatePolicy version fileId \
         file {{ name version size mod {{ modId name author summary thumbnailUrl }} }} }} }} }} }}"
    );
    let vars = serde_json::json!({ "slug": slug, "domain": domain });
    let data = client.graphql("reading a collection", &query, vars).await?;
    let Some(node) = data.get("collection").filter(|n| !n.is_null()) else { return Ok(None) };
    let Some(card) = card(node) else { return Ok(None) };
    let revision = &node["latestPublishedRevision"];
    let text = |v: &serde_json::Value| v.as_str().unwrap_or_default().to_owned();
    let members =
        revision["modFiles"].as_array().map_or_else(Vec::new, |files| files.iter().filter_map(member).collect());
    Ok(Some(Collection {
        card,
        description: text(&node["description"]),
        installation: revision["installationInfo"].as_str().map(str::trim).filter(|s| !s.is_empty()).map(str::to_owned),
        members,
    }))
}

/// A card from a `Collection` node; none for one without a published revision.
fn card(node: &serde_json::Value) -> Option<Card> {
    let revision = node.get("latestPublishedRevision").filter(|r| !r.is_null())?;
    let text = |v: &serde_json::Value| v.as_str().unwrap_or_default().to_owned();
    let number =
        |v: &serde_json::Value| v.as_u64().or_else(|| v.as_str().and_then(|s| s.parse().ok())).unwrap_or_default();
    Some(Card {
        slug: text(&node["slug"]),
        name: text(&node["name"]),
        summary: text(&node["summary"]),
        author: text(&node["user"]["name"]),
        endorsements: number(&node["endorsements"]),
        downloads: number(&node["totalDownloads"]),
        picture: node["tileImage"]["thumbnailUrl"].as_str().map(str::to_owned),
        revision: u32::try_from(number(&revision["revisionNumber"])).unwrap_or_default(),
        mods: u32::try_from(number(&revision["modCount"])).unwrap_or_default(),
        size: number(&revision["totalSize"]),
        adult: revision["adultContent"].as_bool().unwrap_or_default(),
    })
}

/// A member from a `CollectionRevisionMod` node; none when its file is gone from Nexus.
fn member(node: &serde_json::Value) -> Option<Member> {
    let file = node.get("file").filter(|f| !f.is_null())?;
    let page = &file["mod"];
    let text = |v: &serde_json::Value| v.as_str().unwrap_or_default().to_owned();
    Some(Member {
        mod_id: page["modId"].as_u64()?,
        name: text(&page["name"]),
        author: text(&page["author"]),
        summary: text(&page["summary"]),
        picture: page["thumbnailUrl"].as_str().map(str::to_owned),
        file_id: node["fileId"].as_u64()?,
        file_name: text(&file["name"]),
        version: text(&node["version"]),
        // (Nexus gives a file's size in KB)
        size: file["size"].as_u64().unwrap_or_default() * 1024,
        optional: node["optional"].as_bool().unwrap_or_default(),
        update_policy: text(&node["updatePolicy"]),
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_card_and_a_member_read_as_nexus_answers() {
        // (shapes as Nexus answered 2026-12-19: totalSize a string, a file's size in KB)
        let node = serde_json::json!({
            "slug": "n0nymh", "name": "CET+Essentials", "summary": "Includes ...", "endorsements": 1004,
            "totalDownloads": 352_705, "user": { "name": "Reyik" },
            "tileImage": { "thumbnailUrl": "https://media.nexusmods.com/x.webp" },
            "latestPublishedRevision": { "revisionNumber": 49, "modCount": 11, "totalSize": "41619010", "adultContent": false }
        });
        let read = card(&node).unwrap();
        assert_eq!((read.slug.as_str(), read.author.as_str(), read.revision, read.mods), ("n0nymh", "Reyik", 49, 11));
        assert_eq!((read.size, read.downloads, read.adult), (41_619_010, 352_705, false));
        assert!(card(&serde_json::json!({ "slug": "draft", "latestPublishedRevision": null })).is_none());

        let file = serde_json::json!({
            "optional": true, "updatePolicy": "latest", "version": "1.20.3", "fileId": 144_164,
            "file": { "name": "Codeware", "version": "1.20.3", "size": 1915,
                      "mod": { "modId": 7780, "name": "Codeware", "author": "psiberx", "summary": "", "thumbnailUrl": null } }
        });
        let one = member(&file).unwrap();
        assert_eq!((one.mod_id, one.file_id, one.size), (7780, 144_164, 1915 * 1024));
        assert!(one.optional && one.picture.is_none());
        assert!(member(&serde_json::json!({ "fileId": 1, "file": null })).is_none(), "a file gone from Nexus");
    }
}
