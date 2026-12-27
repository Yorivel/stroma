//! Nexus Mods collections (#64): a game's collections to browse, and one collection's mods, asked of Nexus's GraphQL
//! API (`collectionsV2`, `collectionRevision`), which needs no sign-in. A collection is a list: it holds no mod files.

use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};

use super::client::{Client, Credential};
use crate::error::{Error, Result};
use crate::library::fomod::Answer;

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

/// A page of a game's collections.
#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Found {
    /// Where the next page starts; none: this was the last. (Counted in what Nexus answered: collections without a
    /// published revision are left out of `cards`.)
    pub next: Option<u32>,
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

/// `domain`'s collections, most endorsed first, `PAGE` from `offset`; with `search`, those whose name matches;
/// adult ones only with `adult`.
pub async fn browse(client: &Client, domain: &str, search: Option<&str>, offset: u32, adult: bool) -> Result<Found> {
    let query = format!(
        "query($filter: CollectionsSearchFilter, $offset: Int, $count: Int) {{ collectionsV2(filter: $filter, \
         sort: [{{ endorsements: {{ direction: DESC }} }}], offset: $offset, count: $count) {{ totalCount nodes {{ {CARD} }} }} }}"
    );
    let mut filter = serde_json::json!({ "gameDomain": [{ "value": domain }] });
    if let Some(search) = search.map(str::trim).filter(|s| !s.is_empty()) {
        filter["name"] = serde_json::json!([{ "value": search, "op": "WILDCARD" }]);
    }
    if !adult {
        filter["adultContent"] = serde_json::json!([{ "value": false }]);
    }
    let vars = serde_json::json!({ "filter": filter, "offset": offset, "count": PAGE });
    let data = client.graphql("reading collections", &query, vars, None).await?;
    let nodes = data.pointer("/collectionsV2/nodes").and_then(|n| n.as_array()).cloned().unwrap_or_default();
    let total = data.pointer("/collectionsV2/totalCount").and_then(serde_json::Value::as_u64).unwrap_or_default();
    Ok(Found { next: next_page(offset, nodes.len(), total), cards: nodes.iter().filter_map(card).collect() })
}

/// Where the page after the one at `offset` with `read` collections starts, of `total`; none when there is no more, or
/// nothing came (asking again would bring nothing again).
fn next_page(offset: u32, read: usize, total: u64) -> Option<u32> {
    let next = offset.checked_add(u32::try_from(read).ok()?)?;
    (read > 0 && u64::from(next) < total).then_some(next)
}

/// The collection `slug` of `domain`'s game, its latest published revision; none: Nexus has no such collection.
pub async fn open(client: &Client, domain: &str, slug: &str) -> Result<Option<Collection>> {
    let query = format!(
        "query($slug: String!, $domain: String) {{ collection(slug: $slug, domainName: $domain) {{ {CARD} description \
         latestPublishedRevision {{ installationInfo modFiles {{ optional updatePolicy version fileId \
         file {{ name version size mod {{ modId name author summary thumbnailUrl }} }} }} }} }} }}"
    );
    let vars = serde_json::json!({ "slug": slug, "domain": domain });
    let data = client.graphql("reading a collection", &query, vars, None).await?;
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

/// The mods of `slug`'s revision `revision` (an earlier one, to compare with the latest); none: Nexus has no such
/// revision.
pub async fn revision_members(client: &Client, domain: &str, slug: &str, revision: u32) -> Result<Option<Vec<Member>>> {
    let query = "query($slug: String!, $domain: String, $revision: Int) { collectionRevision(slug: $slug, \
                 domainName: $domain, revision: $revision) { modFiles { optional updatePolicy version fileId \
                 file { name version size mod { modId name author summary thumbnailUrl } } } } }";
    let vars = serde_json::json!({ "slug": slug, "domain": domain, "revision": revision });
    let data = client.graphql("reading a collection's revision", query, vars, None).await?;
    let Some(files) = data.pointer("/collectionRevision/modFiles").and_then(|f| f.as_array()) else { return Ok(None) };
    Ok(Some(files.iter().filter_map(member).collect()))
}

/// The latest published revision of each of `slugs` on `domain` (those Nexus doesn't have are left out).
pub async fn latest(client: &Client, domain: &str, slugs: &[String]) -> Result<BTreeMap<String, u32>> {
    let mut found = BTreeMap::new();
    for slug in slugs {
        let query = "query($slug: String!, $domain: String) { collection(slug: $slug, domainName: $domain) { \
                     latestPublishedRevision { revisionNumber } } }";
        let data = client
            .graphql("checking collections", query, serde_json::json!({ "slug": slug, "domain": domain }), None)
            .await?;
        let number =
            data.pointer("/collection/latestPublishedRevision/revisionNumber").and_then(serde_json::Value::as_u64);
        if let Some(number) = number.and_then(|n| u32::try_from(n).ok()) {
            found.insert(slug.clone(), number);
        }
    }
    Ok(found)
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

/// What a collection's revision asks beyond its list (#64): `collection.json` in the revision's archive, which Nexus
/// gives a signed-in account.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Plan {
    /// Each mod file's installer answers, by file id (as Vortex's `choices` name them: step, group, options).
    pub answers: BTreeMap<u64, Vec<Answer>>,
    /// File ids in pairs: the first loads before the second, which wins where both have a file.
    pub before: Vec<(u64, u64)>,
    /// The curator's advice: install into a profile of its own.
    pub new_profile: bool,
}

/// The largest revision archive read (a manifest and its patches: kilobytes as a rule).
const MOST: usize = 64 << 20;

/// The plan of `slug`'s latest published revision on `domain`; None when Nexus has no such collection.
pub async fn plan(client: &Client, credential: &Credential, domain: &str, slug: &str) -> Result<Option<Plan>> {
    const ACTION: &str = "reading a collection's choices";
    let query = "query($slug: String!, $domain: String) { collection(slug: $slug, domainName: $domain) { \
                 latestPublishedRevision { downloadLink } } }";
    let data = client.graphql(ACTION, query, serde_json::json!({ "slug": slug, "domain": domain }), None).await?;
    let Some(link) = data.pointer("/collection/latestPublishedRevision/downloadLink").and_then(|l| l.as_str()) else {
        return Ok(None);
    };
    let links: Links = client.get_json(ACTION, &format!("{}{link}", super::config::API), Some(credential)).await?;
    let mirror = links.download_links.first().ok_or_else(|| Error::nexus(ACTION, "no download link"))?;
    let archive = client.get_stream(ACTION, &mirror.uri, 0).await?;
    let bytes = archive.bytes().await.map_err(|e| Error::nexus(ACTION, e.to_string()))?;
    if bytes.len() > MOST {
        return Err(Error::nexus(ACTION, "the revision's archive is larger than a collection's"));
    }
    let taken = crate::tools::take_files(&bytes, &["collection.json"]).map_err(|e| Error::nexus(ACTION, e))?;
    let (_, json) = taken.first().ok_or_else(|| Error::nexus(ACTION, "the revision has no collection.json"))?;
    let manifest: Manifest = serde_json::from_slice(json).map_err(|e| Error::nexus(ACTION, e.to_string()))?;
    Ok(Some(manifest.plan()))
}

/// A revision's download links (its archive on Nexus's servers).
#[derive(Deserialize)]
struct Links {
    download_links: Vec<Mirror>,
}

#[derive(Deserialize)]
struct Mirror {
    #[serde(rename = "URI")]
    uri: String,
}

/// `collection.json` as far as Stroma reads it (Vortex's format).
#[derive(Debug, Default, Deserialize)]
#[serde(rename_all = "camelCase")]
struct Manifest {
    #[serde(default)]
    mods: Vec<ManifestMod>,
    #[serde(default)]
    mod_rules: Vec<Rule>,
    #[serde(default)]
    collection_config: Config,
}

#[derive(Debug, Default, Deserialize)]
#[serde(rename_all = "camelCase")]
struct Config {
    #[serde(default)]
    recommend_new_profile: bool,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
struct ManifestMod {
    source: Source,
    #[serde(default)]
    choices: Option<Choices>,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
struct Source {
    #[serde(default)]
    file_id: Option<u64>,
    #[serde(default)]
    md5: Option<String>,
    #[serde(default)]
    logical_filename: Option<String>,
}

/// A FOMOD installer's answers: `options` are its steps.
#[derive(Debug, Deserialize)]
struct Choices {
    #[serde(default, rename = "type")]
    kind: String,
    #[serde(default)]
    options: Vec<Step>,
}

#[derive(Debug, Deserialize)]
struct Step {
    name: String,
    #[serde(default)]
    groups: Vec<Group>,
}

#[derive(Debug, Deserialize)]
struct Group {
    name: String,
    #[serde(default)]
    choices: Vec<Chosen>,
}

#[derive(Debug, Deserialize)]
struct Chosen {
    name: String,
}

#[derive(Debug, Deserialize)]
struct Rule {
    #[serde(rename = "type")]
    kind: String,
    source: Reference,
    reference: Reference,
}

/// Which mod a rule means: by its archive's MD5, else its logical file name.
#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
struct Reference {
    #[serde(default, rename = "fileMD5")]
    file_md5: Option<String>,
    #[serde(default)]
    logical_file_name: Option<String>,
}

impl Manifest {
    fn plan(&self) -> Plan {
        let answers = self
            .mods
            .iter()
            .filter_map(|m| {
                let choices = m.choices.as_ref().filter(|c| c.kind == "fomod")?;
                let answers = choices
                    .options
                    .iter()
                    .flat_map(|step| {
                        step.groups.iter().map(|group| Answer {
                            step: step.name.clone(),
                            group: group.name.clone(),
                            chosen: group.choices.iter().map(|o| o.name.clone()).collect(),
                        })
                    })
                    .collect();
                Some((m.source.file_id?, answers))
            })
            .collect();
        let file_of = |r: &Reference| {
            let same = |a: &Option<String>, b: &Option<String>| {
                a.as_ref().zip(b.as_ref()).is_some_and(|(a, b)| a.eq_ignore_ascii_case(b))
            };
            let by_md5 = self.mods.iter().find(|m| same(&m.source.md5, &r.file_md5));
            let by_name = || self.mods.iter().find(|m| same(&m.source.logical_filename, &r.logical_file_name));
            by_md5.or_else(by_name).and_then(|m| m.source.file_id)
        };
        let before = self
            .mod_rules
            .iter()
            .filter_map(|rule| {
                let (source, reference) = (file_of(&rule.source)?, file_of(&rule.reference)?);
                match rule.kind.as_str() {
                    "before" => Some((source, reference)),
                    "after" => Some((reference, source)),
                    _ => None,
                }
            })
            .collect();
        Plan { answers, before, new_profile: self.collection_config.recommend_new_profile }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn pages_end_with_the_last_collection_or_an_empty_answer() {
        assert_eq!(next_page(0, 30, 61), Some(30));
        assert_eq!(next_page(30, 30, 60), None);
        assert_eq!(next_page(30, 0, 60), None);
    }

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

    #[test]
    fn a_manifest_gives_answers_and_an_order() {
        // (as Visual & QoL's revision 33 has it, 2026-12-19, with a FOMOD mod's choices added in Vortex's shape)
        let json = r#"{
            "info": { "name": "Visual & QoL" },
            "mods": [
                { "name": "Clean Kills", "optional": false, "source": { "type": "nexus", "modId": 334, "fileId": 8150,
                  "md5": "800f2b7068d32e87587b78645234408c", "logicalFilename": "Clean Kills" } },
                { "name": "No Intro", "optional": false, "source": { "type": "nexus", "modId": 731, "fileId": 9000,
                  "md5": "dd8d316d751794268b1f8bb7be1b673f", "logicalFilename": "No Intro (JSONMM)" } },
                { "name": "Fancy", "source": { "type": "nexus", "fileId": 7 }, "choices": { "type": "fomod",
                  "options": [ { "name": "Main", "groups": [ { "name": "Look", "choices": [ { "name": "Dark", "idx": 1 } ] } ] } ] } }
            ],
            "modRules": [
                { "type": "before",
                  "reference": { "fileMD5": "800F2B7068D32E87587B78645234408C", "logicalFileName": "Clean Kills" },
                  "source": { "fileMD5": "nothing like it", "logicalFileName": "No Intro (JSONMM)" } },
                { "type": "requires", "reference": { "logicalFileName": "Clean Kills" }, "source": { "logicalFileName": "Fancy" } }
            ],
            "collectionConfig": { "recommendNewProfile": true }
        }"#;
        let plan = serde_json::from_str::<Manifest>(json).unwrap().plan();
        assert_eq!(plan.before, vec![(9000, 8150)], "by MD5 (any case), else the logical name; requires is no order");
        assert!(plan.new_profile);
        let fancy = &plan.answers[&7];
        assert_eq!((fancy[0].step.as_str(), fancy[0].group.as_str()), ("Main", "Look"));
        assert_eq!(fancy[0].chosen, ["Dark"]);
        assert_eq!(plan.answers.len(), 1);
    }
}
