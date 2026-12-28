//! The Nexus Mods tab (#87, #108): a game's mods a page at a time (`nexus::browse`), and the account's download history
//! with its one read (`nexus::history`).

use std::collections::BTreeMap;
use std::sync::atomic::AtomicBool;
use std::sync::Mutex as StdMutex;

use tauri::{Emitter, Manager};

use super::*;
use crate::nexus::browse::{self, Card, Query};
use crate::nexus::history::{self, Place};

/// A read under way: how far it is (the next page, of how many mods), and what stops it.
struct Reading {
    at: (u32, u32),
    stop: Arc<AtomicBool>,
}

/// The reads under way, by account and game.
static READING: StdMutex<BTreeMap<(String, String), Reading>> = StdMutex::new(BTreeMap::new());

/// An account's download history of a game.
#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct HistoryView {
    account: String,
    cards: Vec<Card>,
    /// When all the game's pages were read (seconds since 1970); none: not yet.
    read: Option<u64>,
    /// The read was stopped: how far it was, of how many mods.
    stopped: Option<(u32, u32)>,
    /// The read is under way: the same.
    reading: Option<(u32, u32)>,
}

/// Something new in a history, sent as the `nexus-history` event: a step of the read, or a download (`cards` alone).
#[derive(Debug, Default, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
struct HistoryStep {
    account: String,
    domain: String,
    cards: Vec<Card>,
    /// How far the read is, of how many mods; none: this is no step of it.
    reading: Option<(u32, u32)>,
    /// The read ended (whole, stopped, or `failed`).
    ended: bool,
    failed: Option<String>,
}

/// Mods of the game on Nexus Mods, one page of what `query` asks for. Without a sign-in too.
#[tauri::command]
pub async fn nexus_mods(state: State<'_>, nexus: NexusState<'_>, game: String, query: Query) -> Answer<browse::Found> {
    let managed = answer(state.game(&game))?;
    let Some(domain) = managed.nexus_domain() else { return Ok(browse::Found::default()) };
    let credential = match nexus.view().account {
        Some(_) => Some(answer(nexus.credential().await)?),
        None => None,
    };
    answer(browse::find(nexus.client(), credential.as_ref(), domain, managed.nexus_game_id(), &query).await)
}

/// The signed-in account and where its history of the game is kept; none: no one is signed in, or the game isn't on
/// Nexus Mods.
async fn history_of(state: &State<'_>, nexus: &NexusState<'_>, game: &str) -> Result<Option<(String, String, Place)>> {
    let managed = state.game(game)?;
    let Some(domain) = managed.nexus_domain() else { return Ok(None) };
    let Some(account) = nexus.account_id().await? else { return Ok(None) };
    let place = Place::of(state.user_data()?, &account, domain)?;
    Ok(Some((account, domain.to_owned(), place)))
}

/// The account's download history of the game, as Stroma keeps it: Nexus isn't asked.
#[tauri::command]
pub async fn nexus_history(state: State<'_>, nexus: NexusState<'_>, game: String) -> Answer<Option<HistoryView>> {
    let Some((account, domain, place)) = answer(history_of(&state, &nexus, &game).await)? else { return Ok(None) };
    let kept = tauri::async_runtime::spawn_blocking(move || place.load()).await.map_err(|e| e.to_string())?;
    let kept = answer(kept)?;
    let reading = lock(&READING).get(&(account.clone(), domain)).map(|r| r.at);
    let stopped = kept.next.zip(kept.total).filter(|_| reading.is_none());
    Ok(Some(HistoryView { account, cards: kept.cards(), read: kept.read, stopped, reading }))
}

/// Reads all of the game's pages for what the account downloaded before, from where the last read stopped: only when the
/// user asks. Its steps come as `nexus-history` events. Whether it is under way (it already was, or this started it).
#[tauri::command]
pub async fn nexus_read_history(
    app: tauri::AppHandle,
    state: State<'_>,
    nexus: NexusState<'_>,
    game: String,
) -> Answer<bool> {
    let Some((account, domain, place)) = answer(history_of(&state, &nexus, &game).await)? else { return Ok(false) };
    let credential = answer(nexus.credential().await)?;
    let key = (account.clone(), domain.clone());
    let stop = Arc::new(AtomicBool::new(false));
    {
        let mut reading = lock(&READING);
        if reading.contains_key(&key) {
            return Ok(true);
        }
        reading.insert(key.clone(), Reading { at: (0, 0), stop: Arc::clone(&stop) });
    }
    tauri::async_runtime::spawn(async move {
        let nexus = app.state::<Nexus>();
        let told = HistoryStep { account, domain: domain.clone(), ..HistoryStep::default() };
        let read = history::read(nexus.client(), &credential, &domain, &place, &stop, |cards, next, total| {
            if let Some(reading) = lock(&READING).get_mut(&key) {
                reading.at = (next, total);
            }
            let _ = app.emit(
                "nexus-history",
                HistoryStep { cards: cards.to_vec(), reading: Some((next, total)), ..told.clone() },
            );
        })
        .await;
        lock(&READING).remove(&key);
        let failed = read.err().map(|e| {
            log::warn!("download history: {}", e.log_line());
            e.to_string()
        });
        let _ = app.emit("nexus-history", HistoryStep { ended: true, failed, ..told });
    });
    Ok(true)
}

/// Stops the read of the game's pages; it goes on from there the next time.
#[tauri::command]
pub async fn nexus_stop_history(state: State<'_>, nexus: NexusState<'_>, game: String) -> Answer<()> {
    if let Some((account, domain, _)) = answer(history_of(&state, &nexus, &game).await)? {
        if let Some(reading) = lock(&READING).get(&(account, domain)) {
            reading.stop.store(true, Ordering::Relaxed);
        }
    }
    Ok(())
}

/// Notes a finished download in the account's history. The file is there already, so a failure is only logged. The page's
/// name may have to be asked for: that is done after the download is told.
pub(super) fn note_download(app: tauri::AppHandle, data: &UserData, account: &str, domain: String, mod_id: u64) {
    let place = match Place::of(data, account, &domain) {
        Ok(place) => place,
        Err(e) => return log::warn!("download history: {}", e.log_line()),
    };
    let account = account.to_owned();
    tauri::async_runtime::spawn(async move {
        let nexus = app.state::<Nexus>();
        // (first of all what is known, as Stroma may be closed before Nexus answers)
        let note = |page: Option<&crate::nexus::pages::Page>| {
            let name = nexus.page_name(&domain, mod_id).unwrap_or_else(|| format!("Mod {mod_id}"));
            place.note(mod_id, &name, page).inspect_err(|e| log::warn!("download history: {}", e.log_line())).is_ok()
        };
        if !note(None) {
            return;
        }
        match nexus.pages(&domain, &[mod_id], false).await {
            Ok(pages) => drop(pages.first().map(|page| note(Some(page)))),
            Err(e) => log::warn!("download history, the page of mod {mod_id}: {}", e.log_line()),
        }
        let card = place.load().ok().and_then(|h| h.cards().into_iter().find(|c| c.mod_id == mod_id));
        let step = HistoryStep { account, domain, cards: card.into_iter().collect(), ..HistoryStep::default() };
        let _ = app.emit("nexus-history", step);
    });
}
