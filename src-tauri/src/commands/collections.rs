//! Nexus Mods collections (#64): the Collections view's list and an opened collection.

use super::*;

/// The game `game`'s domain on Nexus Mods; None while Stroma doesn't know it.
fn domain_of(state: &State<'_>, game: &str) -> Result<Option<String>> {
    let managed = state.game(game)?;
    Ok(managed.nexus_domain().map(str::to_owned))
}

/// The game's collections, most endorsed first, a page from `offset`; with `search`, those whose name has it; adult ones only with `adult`.
/// None: the game isn't known to Nexus Mods.
#[tauri::command]
pub async fn collections(
    state: State<'_>,
    nexus: NexusState<'_>,
    game: String,
    search: Option<String>,
    offset: u32,
    adult: bool,
) -> Answer<Option<crate::nexus::collections::Found>> {
    let Some(domain) = answer(domain_of(&state, &game))? else { return Ok(None) };
    answer(crate::nexus::collections::browse(nexus.client(), &domain, search.as_deref(), offset, adult).await.map(Some))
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

/// A collection a profile of the game was installed from, and its latest revision (#64: an update when newer).
#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct InstalledCollection {
    profile: String,
    slug: String,
    name: String,
    /// The revision all of whose mods are in; None while the first one is still being installed.
    revision: Option<u32>,
    /// The revision being installed, and the files still to come.
    installing: Option<crate::library::collections::Installing>,
    /// The profile is a copy of this one, and only based on the collection: it gets none of its updates.
    copy_of: Option<String>,
    /// None: Nexus couldn't say (it is checked again next time), or wasn't asked.
    latest: Option<u32>,
}

/// The collections the game's profiles were installed from, each with its latest revision when Nexus is `ask`ed.
#[tauri::command]
pub async fn installed_collections(
    state: State<'_>,
    nexus: NexusState<'_>,
    game: String,
    ask: bool,
) -> Answer<Vec<InstalledCollection>> {
    let managed = answer(state.game(&game))?;
    let mut found = Vec::new();
    for profile in answer(managed.setup.profile_names())? {
        let dir = managed.setup.profile_dir(&profile);
        found.extend(crate::library::collections::installed(&dir).into_iter().map(|c| (profile.to_string(), c)));
    }
    let mut slugs: Vec<String> =
        found.iter().filter(|(_, c)| c.copy_of.is_none()).map(|(_, c)| c.slug.clone()).collect();
    slugs.sort();
    slugs.dedup();
    let latest = match (managed.nexus_domain(), slugs.is_empty() || !ask) {
        (Some(domain), false) => {
            crate::nexus::collections::latest(nexus.client(), domain, &slugs).await.unwrap_or_else(|e| {
                log::warn!("{}: collections' revisions: {e}", managed.name);
                std::collections::BTreeMap::new()
            })
        }
        _ => std::collections::BTreeMap::new(),
    };
    Ok(found
        .into_iter()
        .map(|(profile, c)| InstalledCollection {
            latest: latest.get(&c.slug).copied().filter(|_| c.copy_of.is_none()),
            profile,
            slug: c.slug,
            name: c.name,
            revision: c.revision,
            installing: c.installing,
            copy_of: c.copy_of,
        })
        .collect())
}

/// Keeps that the game's profile `profile` has the collection `slug` at `revision`, and what it still waits for of the
/// revision being installed (`installing`); `lock`: its list is whole now, and locked from here on. Answers true.
#[tauri::command(async)]
#[expect(clippy::too_many_arguments, reason = "a command's arguments are what the interface sends")]
pub fn record_collection(
    state: State<'_>,
    game: String,
    profile: String,
    slug: String,
    name: String,
    revision: Option<u32>,
    installing: Option<crate::library::collections::Installing>,
    lock: bool,
) -> Answer<bool> {
    let mut managed = answer(state.game(&game))?;
    let _alone = alone(&game);
    answer(managed.show_profile(&profile))?;
    let profile = managed.profile().clone();
    let dir = managed.setup.profile_dir(&profile);
    if !crate::library::collections::installed(&dir).iter().any(|c| c.slug == slug && c.copy_of.is_none()) {
        // (a locked list takes its own collection's revisions, not another collection)
        answer(managed.setup.may_change_list(&profile))?;
    }
    if lock {
        // (before the record: with that written, nobody would come back to a lock that failed)
        answer(super::mod_list::lock_list(&state, &managed, true))?;
    }
    let this = crate::library::collections::Installed { slug, name, revision, installing, copy_of: None };
    answer(crate::library::collections::record(&dir, this))?;
    Ok(true)
}

/// The mods of the collection `slug`'s revision `revision` (an earlier one, to see what the latest changes).
#[tauri::command]
pub async fn collection_revision(
    state: State<'_>,
    nexus: NexusState<'_>,
    game: String,
    slug: String,
    revision: u32,
) -> Answer<Option<Vec<crate::nexus::collections::Member>>> {
    let Some(domain) = answer(domain_of(&state, &game))? else { return Ok(None) };
    answer(crate::nexus::collections::revision_members(nexus.client(), &domain, &slug, revision).await)
}
