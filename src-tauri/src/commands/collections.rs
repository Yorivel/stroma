//! Nexus Mods collections (#64): the Collections view's list and an opened collection.

use super::*;

/// The game `game`'s domain on Nexus Mods; None while Stroma doesn't know it.
fn domain_of(state: &State<'_>, game: &str) -> Result<Option<String>> {
    let managed = ManagedGame::open(state.user_data()?, game)?;
    Ok(managed.nexus_domain().map(str::to_owned))
}

/// The game's collections, most endorsed first, a page from `offset`; with `search`, those whose name has it. None:
/// the game isn't known to Nexus Mods.
#[tauri::command]
pub async fn collections(
    state: State<'_>,
    nexus: NexusState<'_>,
    game: String,
    search: Option<String>,
    offset: u32,
) -> Answer<Option<crate::nexus::collections::Found>> {
    let Some(domain) = answer(domain_of(&state, &game))? else { return Ok(None) };
    answer(crate::nexus::collections::browse(nexus.client(), &domain, search.as_deref(), offset).await.map(Some))
}

/// What the collection `slug` asks beyond its list (its revision's `collection.json`: installer answers, load order),
/// which Nexus gives a signed-in account. None: Nexus has no such collection.
#[tauri::command]
pub async fn collection_plan(
    state: State<'_>,
    nexus: NexusState<'_>,
    game: String,
    slug: String,
) -> Answer<Option<crate::nexus::collections::Plan>> {
    let Some(domain) = answer(domain_of(&state, &game))? else { return Ok(None) };
    let credential = answer(nexus.credential().await)?;
    answer(crate::nexus::collections::plan(nexus.client(), &credential, &domain, &slug).await)
}

/// The collection `slug` of the game, its latest published revision; None: Nexus has no such collection.
#[tauri::command]
pub async fn collection(
    state: State<'_>,
    nexus: NexusState<'_>,
    game: String,
    slug: String,
) -> Answer<Option<crate::nexus::collections::Collection>> {
    let Some(domain) = answer(domain_of(&state, &game))? else { return Ok(None) };
    answer(crate::nexus::collections::open(nexus.client(), &domain, &slug).await)
}
