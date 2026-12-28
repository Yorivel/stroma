//! Finding the mod that causes a problem (core: `library::fault_search`). Its starts are launches ([`super::Said`]).

use super::*;
use crate::library::fault_search::{self, FaultSearch, Now};

/// The search of a profile, for its card.
#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct FaultSearchView {
    #[serde(flatten)]
    now: Now,
    /// The mods that are on aren't those it began with any more: it has to begin again.
    changed: bool,
}

/// What a card can do to a search.
#[derive(Debug, Clone, Copy, PartialEq, Eq, serde::Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum SearchStep {
    /// It begins, or begins again, with the mods that are on now.
    Begin,
    /// The problem was still there at the last start.
    StillThere,
    /// It wasn't.
    Gone,
    /// The last answer was wrong.
    TakeBack,
    /// It is over; the list was never changed.
    End,
}

/// The search for the faulty mod in a profile (none: the one in use), after `step`, if one is done; None: there is none.
#[tauri::command]
pub async fn search_fault(
    state: State<'_>,
    game: String,
    profile: Option<String>,
    step: Option<SearchStep>,
) -> Answer<Option<FaultSearchView>> {
    let (managed, folder) = answer(super::game_check::open_at(&state, &game, profile.as_deref()))?;
    tauri::async_runtime::spawn_blocking(move || -> Result<Option<FaultSearchView>> {
        let _turn = alone(&managed.id.to_string());
        let (order, _) = managed.load_order()?;
        let (setup, dir) = (&managed.setup, managed.setup.profile_dir(managed.profile()));
        let mut search = FaultSearch::load(&dir)?;
        match (step, &mut search) {
            (Some(SearchStep::Begin), _) => {
                let plugin = managed
                    .plugin()
                    .ok_or_else(|| Error::refused("Game", managed.name.as_str(), "Stroma has no plugin for it yet"))?;
                let needs =
                    fault_search::needs(setup, &order, &folder, plugin, |name, info| managed.page_of(name, info))?;
                let mods: Vec<String> = fault_search::on(&order).map(str::to_owned).collect();
                log::info!("{}: search for the faulty mod among {}", managed.name, mods.len());
                search = Some(FaultSearch::begin(mods, needs));
            }
            (Some(SearchStep::End), _) => {
                FaultSearch::end(setup, &dir)?;
                return Ok(None);
            }
            (Some(SearchStep::StillThere), Some(search)) => search.answer(true),
            (Some(SearchStep::Gone), Some(search)) => search.answer(false),
            (Some(SearchStep::TakeBack), Some(search)) => search.take_back(),
            (_, _) => {}
        }
        let Some(search) = search else { return Ok(None) };
        let now = search.now();
        if step.is_some() {
            search.save(&dir)?;
            log::info!("{}: search: {} answered, {} suspected", managed.name, now.answered, now.suspects.len());
        }
        Ok(Some(FaultSearchView { now, changed: !search.is_of(&order) }))
    })
    .await
    .map_err(|e| e.to_string())
    .and_then(answer)
}
