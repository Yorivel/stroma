//! The Nexus Mods tab's lists (#87, #108): a game's mod pages from Nexus's GraphQL API (`mods`), asked for a page at a
//! time as the user looks, searches or filters. Nexus searches, narrows and sorts them itself; a list of certain mods
//! (tracked, endorsed, installed) is asked for by their numbers. Nothing here is kept: the interface remembers what
//! it showed a moment ago, and the account's download history is [`super::history`]'s.

use serde::{Deserialize, Serialize};
use serde_json::{json, Value};

use super::client::{Client, Credential};
use crate::error::{Error, Result};

/// How many mods one request asks for (Nexus answers at most this many).
pub const PAGE: u32 = 80;
/// The shortest word Nexus searches for.
const SHORTEST: usize = 2;
/// What is asked of each page.
pub(super) const FIELDS: &str = "modId name summary author version endorsements downloads thumbnailUrl createdAt \
                                 updatedAt viewerDownloaded viewerTracked viewerEndorsed adultContent";

/// A mod page as the tab's card shows it, with what the signed-in account did with it.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Card {
    /// The page's id (the number in its address).
    pub mod_id: u64,
    pub name: String,
    #[serde(default)]
    pub summary: Option<String>,
    /// Who made it, as the page credits them.
    #[serde(default)]
    pub author: Option<String>,
    /// The page's version (a label: never compared).
    #[serde(default)]
    pub version: Option<String>,
    #[serde(default, deserialize_with = "or_default")]
    pub endorsements: u64,
    #[serde(default, deserialize_with = "or_default")]
    pub downloads: u64,
    /// Its picture's small copy.
    #[serde(default)]
    pub thumbnail_url: Option<String>,
    /// When the page was made and last updated (ISO 8601, UTC: sorts as text).
    #[serde(default)]
    pub created_at: Option<String>,
    #[serde(default)]
    pub updated_at: Option<String>,
    /// When the account last downloaded one of its files; none: never.
    #[serde(default, alias = "viewerDownloaded")]
    pub downloaded: Option<String>,
    #[serde(default, alias = "viewerTracked", deserialize_with = "or_default")]
    pub tracked: bool,
    #[serde(default, alias = "viewerEndorsed", deserialize_with = "or_default")]
    pub endorsed: bool,
    #[serde(default, alias = "adultContent", deserialize_with = "or_default")]
    pub adult: bool,
}

/// A value Nexus may answer `null` for, as its default (`serde(default)` only covers a missing one).
pub(super) fn or_default<'de, D: serde::Deserializer<'de>, T: Default + Deserialize<'de>>(
    d: D,
) -> std::result::Result<T, D::Error> {
    Ok(Option::<T>::deserialize(d)?.unwrap_or_default())
}

/// The orders Nexus knows (the day of the account's last download isn't one).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum Sort {
    Endorsements,
    Downloads,
    Updated,
    Created,
    Name,
}

impl Sort {
    /// As Nexus takes it: most and newest first, names A to Z. The day a page was made settles a tie, so that no mod is
    /// on two pages of the list.
    fn asked(self) -> Value {
        let (by, direction) = match self {
            Self::Endorsements => ("endorsements", "DESC"),
            Self::Downloads => ("downloads", "DESC"),
            Self::Updated => ("updatedAt", "DESC"),
            Self::Created => return json!([{ "createdAt": { "direction": "DESC" } }]),
            Self::Name => ("name", "ASC"),
        };
        json!([{ by: { "direction": direction } }, { "createdAt": { "direction": "ASC" } }])
    }
}

/// Which of a game's mods are asked for.
#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Query {
    /// Words the name or the author has, all of them.
    #[serde(default)]
    pub search: String,
    /// Only these mods; none: all.
    #[serde(default)]
    pub only: Option<Vec<u64>>,
    /// Not these.
    #[serde(default)]
    pub without: Vec<u64>,
    /// No adult mods...
    #[serde(default)]
    pub hide_adult: bool,
    /// ...but for these (the installed ones).
    #[serde(default)]
    pub adult_too: Vec<u64>,
    pub sort: Sort,
    /// The first one asked for, counted from 0.
    #[serde(default)]
    pub offset: u32,
}

impl Query {
    /// Whether no mod can be in it, so that Nexus needn't be asked.
    fn is_nothing(&self) -> bool {
        self.only.as_ref().is_some_and(Vec::is_empty)
    }

    /// The filter as Nexus takes it. Mods are named by their number in all of Nexus, which holds the game's: by the
    /// page's alone Nexus refuses inside a group.
    fn filter(&self, domain: &str, game_id: Option<u64>) -> Result<Value> {
        let numbers = |ids: &[u64], op: &str| -> Result<Value> {
            let game = game_id.ok_or_else(|| Error::nexus(ACTION, "Nexus Mods' number of the game isn't known"))?;
            Ok(ids.iter().map(|id| json!({ "value": ((game << 32) | id).to_string(), "op": op })).collect())
        };
        let mut all: Vec<Value> = Vec::new();
        for word in self.search.split_whitespace().filter(|w| w.chars().count() >= SHORTEST) {
            let is = json!([{ "value": word, "op": "WILDCARD" }]);
            all.push(json!({ "op": "OR", "name": is, "author": is }));
        }
        if let Some(only) = &self.only {
            all.push(json!({ "op": "OR", "id": numbers(only, "EQUALS")? }));
        }
        if !self.without.is_empty() {
            all.push(json!({ "op": "AND", "id": numbers(&self.without, "NOT_EQUALS")? }));
        }
        if self.hide_adult {
            let mut any = vec![json!({ "adultContent": [{ "value": false, "op": "EQUALS" }] })];
            if !self.adult_too.is_empty() {
                any.push(json!({ "op": "OR", "id": numbers(&self.adult_too, "EQUALS")? }));
            }
            all.push(json!({ "op": "OR", "filter": any }));
        }
        Ok(json!({ "op": "AND", "gameDomainName": [{ "value": domain, "op": "EQUALS" }], "filter": all }))
    }
}

/// What Nexus answered: the mods, and how many there are in all.
#[derive(Debug, Default, PartialEq, Eq, Serialize)]
pub struct Found {
    pub cards: Vec<Card>,
    pub total: u32,
}

const ACTION: &str = "reading the game's mods";

/// The mods of `domain`'s game that `query` asks for: [`PAGE`] of them at most, in one request.
///
/// # Errors
///
/// When Nexus can't be reached or refuses, or the query names mods and the game's number (`game_id`) isn't known.
pub async fn find(
    client: &Client,
    credential: Option<&Credential>,
    domain: &str,
    game_id: Option<u64>,
    query: &Query,
) -> Result<Found> {
    if query.is_nothing() {
        return Ok(Found::default());
    }
    ask(client, credential, &query.filter(domain, game_id)?, &query.sort.asked(), query.offset).await
}

/// One request's mods, from `offset`.
pub(super) async fn ask(
    client: &Client,
    credential: Option<&Credential>,
    filter: &Value,
    sort: &Value,
    offset: u32,
) -> Result<Found> {
    let query = format!(
        "query($filter: ModsFilter, $sort: [ModsSort!], $offset: Int, $count: Int) {{ mods(filter: $filter, sort: \
         $sort, offset: $offset, count: $count) {{ totalCount nodes {{ {FIELDS} }} }} }}"
    );
    let variables = json!({ "filter": filter, "sort": sort, "offset": offset, "count": PAGE });
    found_in(client.graphql(ACTION, &query, variables, credential).await?)
}

/// The mods in Nexus's answer. One that doesn't say how many there are is no answer: it would look like the end.
fn found_in(mut answer: Value) -> Result<Found> {
    let total = answer.pointer("/mods/totalCount").and_then(Value::as_u64);
    let total = total.ok_or_else(|| Error::nexus(ACTION, "Nexus Mods didn't say how many there are"))?;
    let nodes = answer.pointer_mut("/mods/nodes").map_or_default(Value::take);
    let cards = serde_json::from_value(nodes).map_err(|e| Error::nexus(ACTION, e.to_string()))?;
    Ok(Found { cards, total: u32::try_from(total).unwrap_or(u32::MAX) })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn query(from: Value) -> Query {
        serde_json::from_value(from).unwrap()
    }

    #[test]
    fn a_search_asks_for_every_word_in_the_name_or_the_author() {
        let filter = query(json!({ "search": " lux  a via", "sort": "name" })).filter("skyrim", None).unwrap();
        let word = |w: &str| {
            let is = json!([{ "value": w, "op": "WILDCARD" }]);
            json!({ "op": "OR", "name": is, "author": is })
        };
        // (Nexus refuses a word of one letter)
        assert_eq!(filter["filter"], json!([word("lux"), word("via")]));
        assert_eq!(filter["gameDomainName"][0]["value"], "skyrim");
    }

    #[test]
    fn certain_mods_are_named_with_the_games_number() {
        let asked =
            query(json!({ "only": [266], "without": [7], "hideAdult": true, "adultToo": [9], "sort": "updated" }));
        let filter = asked.filter("skyrim", Some(1704)).unwrap();
        let id = |id: u64, op: &str| json!([{ "value": ((1704_u64 << 32) | id).to_string(), "op": op }]);
        assert_eq!(
            filter["filter"],
            json!([
                { "op": "OR", "id": id(266, "EQUALS") },
                { "op": "AND", "id": id(7, "NOT_EQUALS") },
                { "op": "OR", "filter": [
                    { "adultContent": [{ "value": false, "op": "EQUALS" }] },
                    { "op": "OR", "id": id(9, "EQUALS") },
                ] },
            ])
        );
        assert!(asked.filter("skyrim", None).is_err(), "without the number it would ask for other mods");
        assert!(query(json!({ "only": [], "sort": "name" })).is_nothing());
        assert!(!query(json!({ "sort": "name" })).is_nothing());
    }

    #[test]
    fn an_answer_without_a_count_is_an_error_and_not_the_end() {
        let answer = |count: Value| json!({ "mods": { "totalCount": count, "nodes": [{ "modId": 1, "name": "A" }] } });
        let found = found_in(answer(json!(5))).unwrap();
        assert_eq!((found.total, found.cards.len()), (5, 1));
        assert!(found_in(answer(Value::Null)).is_err());
    }

    #[test]
    fn a_page_reads_nexuss_answer() {
        let card: Card = serde_json::from_value(json!({
            "modId": 941, "name": "Project Mersey", "summary": "Fixes", "author": "Mersey", "version": "1.2",
            "endorsements": 5, "downloads": 9, "thumbnailUrl": "https://example.org/t.jpg",
            "createdAt": "2020-01-01T00:00:00Z", "updatedAt": "2024-01-01T00:00:00Z",
            "viewerDownloaded": "2026-12-22T14:32:58Z", "viewerTracked": true, "viewerEndorsed": false,
            "adultContent": false
        }))
        .unwrap();
        assert_eq!(card.downloaded.as_deref(), Some("2026-12-22T14:32:58Z"));
        assert!(card.tracked && !card.endorsed && !card.adult);
        // (Nexus answers null for what it doesn't say: an account's flags on a page it never looked at)
        let nulls: Card = serde_json::from_value(json!({
            "modId": 1, "name": "X", "endorsements": null, "viewerTracked": null, "viewerEndorsed": null,
            "adultContent": null, "viewerDownloaded": null
        }))
        .unwrap();
        assert!(!nulls.tracked && !nulls.endorsed && nulls.endorsements == 0 && nulls.downloaded.is_none());
    }
}
