//! The Nexus Mods tab's catalogue (#87): every mod page of a game, from Nexus's GraphQL API (`mods`), asked with the
//! account's credential so that each page also says what that account did with it: when it last downloaded the mod
//! (`viewerDownloaded`: the tab's Download History, as Nexus has no list of an account's downloads), and whether it
//! tracks or endorsed it.
//!
//! A scan reads the game's pages oldest first, [`PAGE`] mods a request, [`AT_ONCE`] requests at a time (measured
//! 2026-12-22: about 1 s for The Witcher, 25 s for Cyberpunk 2077, 2 minutes for Skyrim). New pages come last, so a
//! scan that stopped goes on from where it was. The catalogue is kept in Stroma's cache folder; the tab shows it at
//! once and scans again when the last whole scan is more than [`STALE`] old, or when the user asks (Rescan). Nexus's
//! terms ask that use stays "normal and expected": a whole game is never scanned more often than that by itself.

use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};

use super::client::{Client, Credential};
use crate::error::{Error, Result};

/// How many mods one request asks for (Nexus answers at most this many).
pub const PAGE: u32 = 80;
/// How many requests a scan has under way at once (more measured no faster; `scan` joins this many).
pub const AT_ONCE: usize = 4;
const _: () = assert!(AT_ONCE == 4);
/// How old the last whole scan may be before the tab scans again by itself.
pub const STALE: std::time::Duration = std::time::Duration::from_hours(24);
/// How many pages a scan reads between saving what it has (a scan that stops loses at most these).
const SAVE_EVERY: u32 = 40;

/// A mod page as the tab's card shows it, with what the signed-in account did with it.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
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

/// A game's catalogue as it is kept: the last whole scan's pages, and a scan's under way (or stopped) beside them.
#[derive(Debug, Default, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Catalogue {
    /// When the last whole scan ended (seconds since 1970); none: never.
    #[serde(default)]
    pub scanned: Option<u64>,
    /// Why the last scan stopped short; none: it didn't.
    #[serde(default)]
    pub failed: Option<String>,
    /// The pages of the last whole scan, by id.
    #[serde(default)]
    pub cards: Vec<Card>,
    /// The scan that is under way or stopped: how far it read, and what it read so far.
    #[serde(default)]
    pub partial: Option<Partial>,
}

/// A scan not yet whole.
#[derive(Debug, Default, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Partial {
    /// Where it goes on (the offset of its next page).
    pub next: u32,
    /// How many pages Nexus said the game has.
    pub total: u32,
    pub cards: Vec<Card>,
}

impl Catalogue {
    /// The cards to show: the last whole scan's, with those a scan under way read since in their place.
    pub fn shown(&self) -> Vec<Card> {
        let Some(partial) = &self.partial else { return self.cards.clone() };
        let mut cards = self.cards.clone();
        merge(&mut cards, partial.cards.iter().cloned());
        cards
    }

    /// Whether the tab scans again by itself (`now`: seconds since 1970): never scanned, a scan stopped short, or
    /// the last whole one is older than [`STALE`].
    pub fn stale(&self, now: u64) -> bool {
        self.partial.is_some() || self.scanned.is_none_or(|at| now.saturating_sub(at) >= STALE.as_secs())
    }

    /// Takes a scan's next pages (`cards`, read from `next`, of `total`); `whole`: they were its last, and it becomes
    /// the catalogue (pages it didn't see are gone from Nexus).
    pub fn take(&mut self, cards: Vec<Card>, next: u32, total: u32, now: u64) {
        let mut partial = self.partial.take().unwrap_or_default();
        merge(&mut partial.cards, cards);
        if next >= total {
            self.cards = partial.cards;
            self.scanned = Some(now);
            self.failed = None;
        } else {
            self.partial = Some(Partial { next, total, ..partial });
        }
    }

    /// Where a scan starts: where the last one stopped, else at the first page (`again`: always there).
    pub fn start(&mut self, again: bool) -> u32 {
        if again {
            self.partial = None;
        }
        self.partial.as_ref().map_or(0, |p| p.next)
    }
}

/// `cards` with `new` in, each in place of the one of the same page; kept in page order.
fn merge(cards: &mut Vec<Card>, new: impl IntoIterator<Item = Card>) {
    cards.extend(new);
    cards.sort_by_key(|c| c.mod_id);
    // (the last one of each page is the newest read)
    let mut kept: Vec<Card> = Vec::with_capacity(cards.len());
    for card in cards.drain(..) {
        match kept.last_mut() {
            Some(last) if last.mod_id == card.mod_id => *last = card,
            _ => kept.push(card),
        }
    }
    *cards = kept;
}

/// The catalogue's file of `domain`'s game in `cache` (Stroma's cache folder).
pub fn file(cache: &Path, domain: &str) -> PathBuf {
    cache.join("Nexus Mods").join(format!("{domain}.json"))
}

/// The catalogue kept at `path`; an empty one when there is none, or it can't be read (it is only a cache).
pub fn load(path: &Path) -> Catalogue {
    let Ok(text) = std::fs::read(path) else { return Catalogue::default() };
    serde_json::from_slice(&text).unwrap_or_else(|e| {
        log::warn!("the Nexus Mods catalogue {} couldn't be read, so it is scanned again: {e}", path.display());
        Catalogue::default()
    })
}

/// Keeps `catalogue` at `path`.
///
/// # Errors
///
/// When the file can't be written.
pub fn save(path: &Path, catalogue: &Catalogue) -> Result<()> {
    let json = serde_json::to_vec(catalogue).map_err(|e| Error::nexus("keeping the catalogue", e.to_string()))?;
    crate::files::write_atomic(path, &json)
}

/// One request's pages: `count` from `offset`, and how many the game has.
async fn page(client: &Client, credential: &Credential, domain: &str, offset: u32) -> Result<(Vec<Card>, u32)> {
    const ACTION: &str = "reading the game's mods";
    const QUERY: &str = "query($domain: String!, $offset: Int, $count: Int) { mods(filter: { gameDomainName: \
                         [{ value: $domain, op: EQUALS }] }, sort: [{ createdAt: { direction: ASC } }], offset: \
                         $offset, count: $count) { totalCount nodes { modId name summary author version endorsements \
                         downloads thumbnailUrl createdAt updatedAt viewerDownloaded viewerTracked viewerEndorsed \
                         adultContent } } }";
    let variables = serde_json::json!({ "domain": domain, "offset": offset, "count": PAGE });
    let mut answer = client.graphql(ACTION, QUERY, variables, Some(credential)).await?;
    let total = answer.pointer("/mods/totalCount").and_then(serde_json::Value::as_u64).unwrap_or_default();
    let nodes = answer.pointer_mut("/mods/nodes").map_or_default(serde_json::Value::take);
    let cards = serde_json::from_value(nodes).map_err(|e| Error::nexus(ACTION, e.to_string()))?;
    Ok((cards, u32::try_from(total).unwrap_or(u32::MAX)))
}

/// Scans `domain`'s game into the catalogue at `path` (see the module notes), from where the last scan stopped unless
/// `again`. `step` hears each batch's new pages, how far the scan is and of how many. A failure is kept in the
/// catalogue, with what was read before it.
///
/// # Errors
///
/// When Nexus can't be asked, or refuses; the catalogue can't be written.
pub async fn scan(
    client: &Client,
    credential: &Credential,
    domain: &str,
    path: &Path,
    again: bool,
    mut step: impl FnMut(&[Card], u32, u32),
) -> Result<()> {
    let mut catalogue = load(path);
    let mut next = catalogue.start(again);
    let mut since_saved = 0;
    loop {
        let offsets: [u32; AT_ONCE] = std::array::from_fn(|i| next + PAGE * u32::try_from(i).unwrap_or_default());
        let (first, second, third, fourth) = tokio::join!(
            page(client, credential, domain, offsets[0]),
            page(client, credential, domain, offsets[1]),
            page(client, credential, domain, offsets[2]),
            page(client, credential, domain, offsets[3]),
        );
        let read = [first, second, third, fourth].into_iter().collect::<Result<Vec<_>>>();
        let read = match read {
            Ok(read) => read,
            Err(e) => {
                catalogue.failed = Some(e.to_string());
                save(path, &catalogue)?;
                return Err(e);
            }
        };
        let total = read.iter().map(|(_, total)| *total).max().unwrap_or_default();
        let cards: Vec<Card> = read.into_iter().flat_map(|(cards, _)| cards).collect();
        next = (next + PAGE * u32::try_from(AT_ONCE).unwrap_or_default()).min(total);
        step(&cards, next, total);
        catalogue.take(cards, next, total, now());
        since_saved += u32::try_from(AT_ONCE).unwrap_or_default();
        if next >= total || since_saved >= SAVE_EVERY {
            save(path, &catalogue)?;
            since_saved = 0;
        }
        if next >= total {
            return Ok(());
        }
    }
}

/// Seconds since 1970.
pub fn now() -> u64 {
    std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(0, |d| d.as_secs())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn card(mod_id: u64, name: &str) -> Card {
        serde_json::from_value(serde_json::json!({ "modId": mod_id, "name": name })).unwrap()
    }

    #[test]
    fn a_scan_goes_on_where_it_stopped_and_its_end_drops_pages_gone_from_nexus() {
        let mut catalogue = Catalogue { cards: vec![card(1, "Old"), card(2, "Gone")], ..Catalogue::default() };
        assert!(catalogue.stale(100), "never scanned");
        assert_eq!(catalogue.start(false), 0);
        catalogue.take(vec![card(1, "New")], 80, 160, 100);
        // (while it reads, the last whole scan's pages show, the newer ones in their place)
        assert_eq!(catalogue.shown(), [card(1, "New"), card(2, "Gone")]);
        assert!(catalogue.stale(100), "a scan stopped short goes on");
        assert_eq!(catalogue.start(false), 80);
        catalogue.take(vec![card(3, "Third")], 160, 160, 200);
        assert_eq!(catalogue.cards, [card(1, "New"), card(3, "Third")]);
        assert_eq!((catalogue.partial.as_ref(), catalogue.scanned), (None, Some(200)));
        assert!(!catalogue.stale(200 + STALE.as_secs() - 1));
        assert!(catalogue.stale(200 + STALE.as_secs()));
    }

    #[test]
    fn rescan_starts_over_and_the_catalogue_survives_a_bad_file() {
        let mut catalogue = Catalogue::default();
        catalogue.take(vec![card(1, "A")], 80, 800, 1);
        assert_eq!(catalogue.start(true), 0);
        assert_eq!(catalogue.partial, None);
        let dir = tempfile::tempdir().unwrap();
        let path = file(dir.path(), "witcher");
        catalogue.take(vec![card(1, "A")], 80, 80, 5);
        save(&path, &catalogue).unwrap();
        assert_eq!(load(&path), catalogue);
        std::fs::write(&path, "not json").unwrap();
        assert_eq!(load(&path), Catalogue::default());
    }

    #[test]
    fn a_page_reads_nexuss_answer() {
        let card: Card = serde_json::from_value(serde_json::json!({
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
        let nulls: Card = serde_json::from_value(serde_json::json!({
            "modId": 1, "name": "X", "endorsements": null, "viewerTracked": null, "viewerEndorsed": null,
            "adultContent": null, "viewerDownloaded": null
        }))
        .unwrap();
        assert!(!nulls.tracked && !nulls.endorsed && nulls.endorsements == 0 && nulls.downloaded.is_none());
    }
}
