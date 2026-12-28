//! The account's download history of a game (#108). Nexus has no list of an account's downloads, only a date on each mod
//! page (`viewerDownloaded`), so Stroma keeps the list itself: every download made through it goes in, and what was
//! downloaded before comes from one read of all the game's pages, which starts only when the user asks for it.
//!
//! The read goes through the pages oldest first, [`PAGE`] mods a request, [`AT_ONCE`] requests at a time (measured
//! 2026-12-22: about 1 s for The Witcher, 25 s for Cyberpunk 2077, 2 minutes for Skyrim), and keeps only the mods this account
//! downloaded. New pages come last, so one that was stopped goes on from where it was. Once whole it is never made again by
//! itself, however old it is.
//!
//! One file per account and game, `User\Download History\<account's number>\<game>.toml`.

use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Mutex, MutexGuard, PoisonError};

use serde::{Deserialize, Serialize};
use serde_json::json;

use super::browse::{self, Card, PAGE};
use super::client::{Client, Credential};
use crate::error::{io, Result};
use crate::files::{Document, FolderName};

/// How many requests the read has under way at once (more measured no faster; [`read`] joins this many).
const AT_ONCE: u32 = 4;
/// How many pages it reads between saving what it has (a crash loses at most these).
const SAVE_EVERY: u32 = 40;

/// A mod the account downloaded, with its page as it was last seen.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default, rename_all = "kebab-case")]
struct Kept {
    mod_id: u64,
    name: String,
    downloaded: String,
    author: Option<String>,
    version: Option<String>,
    summary: Option<String>,
    endorsements: u64,
    downloads: u64,
    picture: Option<String>,
    created: Option<String>,
    updated: Option<String>,
    adult: bool,
}

impl Kept {
    /// None: the account never downloaded it.
    fn of(card: Card) -> Option<Self> {
        Some(Self {
            downloaded: card.downloaded?,
            mod_id: card.mod_id,
            name: card.name,
            author: card.author,
            version: card.version,
            summary: card.summary,
            endorsements: card.endorsements,
            downloads: card.downloads,
            picture: card.thumbnail_url,
            created: card.created_at,
            updated: card.updated_at,
            adult: card.adult,
        })
    }

    fn card(self) -> Card {
        Card {
            mod_id: self.mod_id,
            name: self.name,
            summary: self.summary,
            author: self.author,
            version: self.version,
            endorsements: self.endorsements,
            downloads: self.downloads,
            thumbnail_url: self.picture,
            created_at: self.created,
            updated_at: self.updated,
            downloaded: Some(self.downloaded),
            adult: self.adult,
            ..Card::default()
        }
    }
}

/// The history as it is kept.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default, rename_all = "kebab-case")]
pub struct History {
    /// When all of the game's pages were read (seconds since 1970); none: not yet.
    pub read: Option<u64>,
    /// A read that was stopped: the page it goes on with, and how many mods the game had.
    pub next: Option<u32>,
    pub total: Option<u32>,
    #[serde(rename = "mod")]
    mods: Vec<Kept>,
}

impl Document for History {
    const HEADER: &'static str =
        "The mods this Nexus Mods account downloaded for this game, for Download History in the
Nexus Mods tab. Stroma adds each download made through it. Edit it while Stroma is closed. Deleted, only the
downloads made from then on are in it, until you press Get My Download History again.";
    const NOTES: &'static [(&'static str, &'static str)] = &[
        ("read", "When the downloads from before were looked up on Nexus Mods, in seconds since 1970."),
        ("next", "Looking them up was stopped: how many of the game's mods it had gone through."),
        ("total", "How many mods the game had then."),
        ("mod-id", "The number in the mod page's address."),
        ("downloaded", "When it was last downloaded (UTC)."),
    ];
}

impl History {
    /// The mods as cards.
    pub fn cards(&self) -> Vec<Card> {
        self.mods.iter().cloned().map(Kept::card).collect()
    }

    /// Takes in `cards`, those the account downloaded: each mod is in once, with its latest download.
    fn take(&mut self, cards: impl IntoIterator<Item = Card>) {
        for mut new in cards.into_iter().filter_map(Kept::of) {
            match self.mods.iter_mut().find(|m| m.mod_id == new.mod_id) {
                Some(kept) => {
                    if kept.downloaded > new.downloaded {
                        new.downloaded.clone_from(&kept.downloaded);
                    }
                    *kept = new;
                }
                None => self.mods.push(new),
            }
        }
    }

    /// The read came to `next` of `total`: whole, or to go on from there.
    fn came_to(&mut self, next: u32, total: u32) {
        if next >= total {
            (self.read, self.next, self.total) = (Some(crate::clock::now()), None, None);
        } else {
            (self.next, self.total) = (Some(next), Some(total));
        }
    }
}

/// Where an account's history of a game is kept.
#[derive(Debug, Clone)]
pub struct Place {
    file: PathBuf,
    /// The game's whole mod list as Stroma 0.65 and before kept it.
    before: PathBuf,
}

impl Place {
    /// The one of `account` (its number) for `domain`'s game.
    ///
    /// # Errors
    ///
    /// When the account's number can't be a folder's name.
    pub fn of(data: &crate::user_data::UserData, account: &str, domain: &str) -> Result<Self> {
        let account = FolderName::new(account)?.to_string();
        Ok(Self {
            file: data.user().join("Download History").join(account).join(format!("{domain}.toml")),
            before: data.cache().join("Nexus Mods").join(format!("{domain}.json")),
        })
    }

    /// The history kept here; an empty one when there is none yet.
    ///
    /// # Errors
    ///
    /// When its file can't be read: that isn't an empty history.
    pub fn load(&self) -> Result<History> {
        let _turn = turn();
        self.open()
    }

    /// Changes the history kept here; it is left as it is when it can't be read.
    fn change(&self, change: impl FnOnce(&mut History)) -> Result<()> {
        let _turn = turn();
        let mut history = self.open()?;
        change(&mut history);
        self.write(&history)
    }

    fn write(&self, history: &History) -> Result<()> {
        if let Some(folder) = self.file.parent() {
            crate::files::create_dirs([folder.to_owned()])?;
        }
        history.write(&self.file)
    }

    /// Reads it; the first time what was read before is taken over, so that nobody has to read it again. The old list
    /// doesn't say whose it was: it goes to the first account that asks.
    fn open(&self) -> Result<History> {
        if let Some(history) = History::read(&self.file)? {
            return Ok(history);
        }
        let Some(history) = taken_over(&self.before) else { return Ok(History::default()) };
        self.write(&history)?;
        log::info!("download history: {} mods taken over from the list read before", history.mods.len());
        if let Err(e) = std::fs::remove_file(&self.before).map_err(io("delete", &self.before)) {
            log::warn!("{e}");
        }
        Ok(history)
    }

    /// Notes a download made now. `page`: what is known of the mod's page; none: only `name`, unless the mod is in
    /// already.
    ///
    /// # Errors
    ///
    /// When the file can't be read or written.
    pub fn note(&self, mod_id: u64, name: &str, page: Option<&super::pages::Page>) -> Result<()> {
        self.change(|history| {
            let known = history.mods.iter().find(|m| m.mod_id == mod_id).cloned().map(Kept::card);
            let mut card = known.unwrap_or_else(|| Card { mod_id, name: name.to_owned(), ..Card::default() });
            if let Some(page) = page {
                card.name.clone_from(&page.name);
                card.summary.clone_from(&page.summary);
                card.author.clone_from(&page.author);
                card.version.clone_from(&page.version);
                card.thumbnail_url.clone_from(&page.thumbnail_url);
                card.endorsements = page.endorsements.unwrap_or(card.endorsements);
                card.adult = page.adult;
            }
            card.downloaded = Some(crate::library::install::now().to_string());
            history.take([card]);
        })
    }
}

/// One change of a history at a time: a download can end while the read saves.
fn turn() -> MutexGuard<'static, ()> {
    static TURN: Mutex<()> = Mutex::new(());
    TURN.lock().unwrap_or_else(PoisonError::into_inner)
}

/// What Stroma 0.65 and before kept of a game: all its mods, from a read that was made again every day.
#[derive(Deserialize)]
struct Before {
    #[serde(default)]
    scanned: Option<u64>,
    #[serde(default)]
    cards: Vec<Card>,
    #[serde(default)]
    partial: Option<Partial>,
}

/// Its read under way, or stopped.
#[derive(Deserialize)]
struct Partial {
    next: u32,
    total: u32,
    cards: Vec<Card>,
}

/// The history in the list kept before: a whole one counts as the one read, half a one goes on from where it was. None:
/// there is no such list, or it can't be read (it stays then).
fn taken_over(path: &Path) -> Option<History> {
    let text = std::fs::read(path).ok()?;
    let before: Before = serde_json::from_slice(&text)
        .inspect_err(|e| log::warn!("the mods read before ({}) can't be taken over: {e}", path.display()))
        .ok()?;
    let mut history = History { read: before.scanned, ..History::default() };
    history.take(before.cards);
    if let Some(partial) = before.partial {
        history.take(partial.cards);
        if history.read.is_none() {
            history.came_to(partial.next, partial.total);
        }
    }
    Some(history)
}

/// Reads all pages of `domain`'s game into the history at `place`, from where the last read stopped. `tell` hears the
/// mods found, how far it is and of how many. Ends early once `stop` is set. What it had by then is kept, after a failure
/// too.
///
/// # Errors
///
/// When Nexus can't be asked or refuses, or the history can't be read or written.
pub async fn read(
    client: &Client,
    credential: &Credential,
    domain: &str,
    place: &Place,
    stop: &AtomicBool,
    mut tell: impl FnMut(&[Card], u32, u32),
) -> Result<()> {
    const _: () = assert!(AT_ONCE == 4);
    let filter = json!({ "gameDomainName": [{ "value": domain, "op": "EQUALS" }] });
    let sort = json!([{ "createdAt": { "direction": "ASC" } }]);
    let page = |at: u32| browse::ask(client, Some(credential), &filter, &sort, at);
    // (a page back: mods deleted meanwhile moved those after them forward)
    let mut next = place.load()?.next.map_or(0, |next| next.saturating_sub(PAGE));
    let mut found: Vec<Card> = Vec::new();
    let mut unsaved = 0;
    loop {
        let pages = tokio::try_join!(page(next), page(next + PAGE), page(next + 2 * PAGE), page(next + 3 * PAGE));
        let (a, b, c, d) = match pages {
            Ok(pages) => pages,
            Err(e) => {
                place.change(|history| history.take(found))?;
                return Err(e);
            }
        };
        let total = a.total.max(b.total).max(c.total).max(d.total);
        let new: Vec<Card> =
            [a, b, c, d].into_iter().flat_map(|f| f.cards).filter(|c| c.downloaded.is_some()).collect();
        next = (next + PAGE * AT_ONCE).min(total);
        unsaved += AT_ONCE;
        tell(&new, next, total);
        found.extend(new);
        let stopped = stop.load(Ordering::Relaxed);
        if next >= total || stopped || unsaved >= SAVE_EVERY {
            let found = std::mem::take(&mut found);
            place.change(|history| {
                history.take(found);
                history.came_to(next, total);
            })?;
            unsaved = 0;
        }
        if next >= total || stopped {
            return Ok(());
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::user_data::UserData;

    fn card(mod_id: u64, name: &str, downloaded: Option<&str>) -> Card {
        Card { mod_id, name: name.into(), downloaded: downloaded.map(Into::into), ..Card::default() }
    }

    fn places(dir: &Path) -> (Place, Place) {
        let data = UserData { dir: dir.to_owned() };
        (Place::of(&data, "11", "witcher").unwrap(), Place::of(&data, "22", "witcher").unwrap())
    }

    fn names(history: &History) -> Vec<String> {
        history.cards().into_iter().map(|c| c.name).collect()
    }

    fn before(place: &Place, json: &serde_json::Value) {
        std::fs::create_dir_all(place.before.parent().unwrap()).unwrap();
        std::fs::write(&place.before, json.to_string()).unwrap();
    }

    #[test]
    fn a_download_is_in_the_history_once_with_its_latest_day() {
        let dir = tempfile::tempdir().unwrap();
        let (place, _) = places(dir.path());
        place.note(7, "Seven", None).unwrap(); // (before the one read was ever made)
        let noted = place.load().unwrap();
        assert_eq!((names(&noted), noted.read), (vec!["Seven".to_owned()], None));
        // (the read comes across it, as Nexus has it: an earlier day, and more of the page)
        let mut seen = card(7, "Seven Swords", Some("2020-01-01T00:00:00Z"));
        seen.author = Some("Ann \"A\" O'Hara".into());
        place
            .change(|h| {
                h.take([seen, card(8, "Never", None), card(9, "Nine", Some("2021-01-01T00:00:00Z"))]);
                h.came_to(400, 400);
            })
            .unwrap();
        let whole = place.load().unwrap();
        assert_eq!(names(&whole), ["Seven Swords", "Nine"]);
        assert_eq!(whole.cards()[0].downloaded, noted.cards()[0].downloaded);
        assert_eq!(whole.cards()[0].author.as_deref(), Some("Ann \"A\" O'Hara"));
        assert!(whole.read.is_some() && whole.next.is_none());
        // (downloaded again: what is known of the page stays)
        place.note(9, "Mod 9", None).unwrap();
        let again = place.load().unwrap();
        assert_eq!(names(&again), ["Seven Swords", "Nine"]);
        assert!(again.cards()[1].downloaded.as_deref() > Some("2026"));
    }

    #[test]
    fn each_account_has_its_own_and_one_that_cannot_be_read_is_left_alone() {
        let dir = tempfile::tempdir().unwrap();
        let (mine, other) = places(dir.path());
        mine.note(1, "Mine", None).unwrap();
        assert_eq!(other.load().unwrap(), History::default());
        std::fs::write(&mine.file, "read = \"soon").unwrap();
        assert!(mine.load().is_err());
        assert!(mine.note(2, "Two", None).is_err());
        assert_eq!(std::fs::read_to_string(&mine.file).unwrap(), "read = \"soon");
    }

    #[test]
    fn a_whole_list_from_before_counts_as_the_one_read() {
        let dir = tempfile::tempdir().unwrap();
        let (mine, other) = places(dir.path());
        let list = json!({
            "scanned": 5, "failed": null,
            "cards": [{ "modId": 1, "name": "Had", "downloaded": "2026-01-01T00:00:00Z" }, { "modId": 2, "name": "Not" }],
            // (the day's next read was under way)
            "partial": { "next": 80, "total": 800, "cards": [{ "modId": 3, "name": "New", "downloaded": "2026-02-01T00:00:00Z" }] },
        });
        before(&mine, &list);
        let history = mine.load().unwrap();
        assert_eq!((names(&history), history.read, history.next), (vec!["Had".into(), "New".into()], Some(5), None));
        assert!(!mine.before.exists());
        assert_eq!(mine.load().unwrap(), history);
        assert_eq!(other.load().unwrap(), History::default(), "another account's stays its own");
    }

    #[test]
    fn half_a_list_from_before_goes_on_from_where_it_was() {
        let dir = tempfile::tempdir().unwrap();
        let (mine, _) = places(dir.path());
        let had = json!([{ "modId": 1, "name": "Had", "downloaded": "2026-01-01T00:00:00Z" }]);
        before(&mine, &json!({ "scanned": null, "cards": [], "partial": { "next": 320, "total": 800, "cards": had } }));
        // (the first thing that happens after the update is a download)
        mine.note(4, "Four", None).unwrap();
        let history = mine.load().unwrap();
        assert_eq!((history.read, history.next, history.total), (None, Some(320), Some(800)));
        assert_eq!(names(&history), ["Had", "Four"]);
    }

    #[test]
    fn a_list_from_before_that_cannot_be_read_stays_and_the_history_starts_empty() {
        let dir = tempfile::tempdir().unwrap();
        let (mine, _) = places(dir.path());
        before(&mine, &json!("cut short"));
        assert_eq!(mine.load().unwrap(), History::default());
        assert!(mine.before.exists() && !mine.file.exists());
    }
}
