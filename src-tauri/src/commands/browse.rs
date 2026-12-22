//! The Nexus Mods tab (#87): the game's catalogue as last scanned, and its scans (`nexus::browse`).

use std::collections::BTreeMap;
use std::sync::Mutex as StdMutex;

use super::*;
use crate::nexus::browse::{self, Card};

/// The scans under way, by game domain: how far each is (next page, of how many).
static SCANNING: StdMutex<BTreeMap<String, (u32, u32)>> = StdMutex::new(BTreeMap::new());

/// What the tab shows of a game's catalogue.
#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct CatalogueView {
    cards: Vec<Card>,
    /// When the last whole scan ended (seconds since 1970); none: never.
    scanned: Option<u64>,
    /// Why the last scan stopped short.
    failed: Option<String>,
    /// A scan under way: how far it is, of how many pages.
    scanning: Option<(u32, u32)>,
}

/// A scan's step, sent as the `nexus-scan` event: the pages it read, how far it is, and when it ends, whether it
/// failed.
#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
struct ScanStep {
    domain: String,
    cards: Vec<Card>,
    next: u32,
    total: u32,
    /// The scan ended (whole, or `failed`).
    ended: bool,
    failed: Option<String>,
}

/// The game's domain on Nexus Mods and its catalogue's file; none: Nexus Mods doesn't list the game.
fn catalogue_of(state: &State<'_>, game: &str) -> Result<Option<(String, std::path::PathBuf)>> {
    let managed = state.game(game)?;
    let cache = state.user_data()?.cache();
    Ok(managed.nexus_domain().map(|domain| (domain.to_owned(), browse::file(&cache, domain))))
}

/// The game's catalogue as last scanned (#87), at once; none: the game isn't on Nexus Mods.
#[tauri::command]
pub async fn nexus_catalogue(state: State<'_>, game: String) -> Answer<Option<CatalogueView>> {
    let Some((domain, path)) = answer(catalogue_of(&state, &game))? else { return Ok(None) };
    let catalogue =
        tauri::async_runtime::spawn_blocking(move || browse::load(&path)).await.map_err(|e| e.to_string())?;
    Ok(Some(CatalogueView {
        cards: catalogue.shown(),
        scanned: catalogue.scanned,
        failed: catalogue.failed,
        scanning: lock(&SCANNING).get(&domain).copied(),
    }))
}

/// Scans the game's catalogue when it is stale (`nexus::browse`), or `again` (Rescan: from its first page); its steps
/// come as `nexus-scan` events. Whether a scan is under way (one already was, or this started it).
#[tauri::command]
pub async fn nexus_scan(
    app: tauri::AppHandle,
    state: State<'_>,
    nexus: NexusState<'_>,
    game: String,
    again: bool,
) -> Answer<bool> {
    use tauri::{Emitter, Manager};
    let Some((domain, path)) = answer(catalogue_of(&state, &game))? else { return Ok(false) };
    if lock(&SCANNING).contains_key(&domain) {
        return Ok(true);
    }
    let catalogue = {
        let path = path.clone();
        tauri::async_runtime::spawn_blocking(move || browse::load(&path)).await.map_err(|e| e.to_string())?
    };
    if !again && !catalogue.stale(browse::now()) {
        return Ok(false);
    }
    let credential = answer(nexus.credential().await)?;
    let start = catalogue.partial.as_ref().filter(|_| !again).map_or((0, 0), |p| (p.next, p.total));
    lock(&SCANNING).insert(domain.clone(), start);
    tauri::async_runtime::spawn(async move {
        let nexus = app.state::<crate::nexus::Nexus>();
        let send = |step: ScanStep| drop(app.emit("nexus-scan", step));
        let scanned = browse::scan(nexus.client(), &credential, &domain, &path, again, |cards, next, total| {
            lock(&SCANNING).insert(domain.clone(), (next, total));
            let step =
                ScanStep { domain: domain.clone(), cards: cards.to_vec(), next, total, ended: false, failed: None };
            send(step);
        })
        .await;
        let (next, total) = lock(&SCANNING).remove(&domain).unwrap_or_default();
        let failed = scanned.err().map(|e| {
            log::warn!("{e}");
            e.to_string()
        });
        send(ScanStep { domain, cards: Vec::new(), next, total, ended: true, failed });
    });
    Ok(true)
}
