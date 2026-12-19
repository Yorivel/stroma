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

/// A collection a profile of the game was installed from, and its latest revision (#64: an update when newer).
#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct InstalledCollection {
    profile: String,
    slug: String,
    name: String,
    revision: u32,
    /// None: Nexus couldn't say (it is checked again next time).
    latest: Option<u32>,
}

/// The collections the game's profiles were installed from, each with its latest revision.
#[tauri::command]
pub async fn installed_collections(
    state: State<'_>,
    nexus: NexusState<'_>,
    game: String,
) -> Answer<Vec<InstalledCollection>> {
    let managed = answer(state.user_data().and_then(|data| ManagedGame::open(data, &game)))?;
    let mut found = Vec::new();
    for profile in answer(managed.setup.profile_names())? {
        let dir = managed.setup.profile_dir(&profile);
        found.extend(crate::library::collections::installed(&dir).into_iter().map(|c| (profile.to_string(), c)));
    }
    let mut slugs: Vec<String> = found.iter().map(|(_, c)| c.slug.clone()).collect();
    slugs.sort();
    slugs.dedup();
    let latest = match (managed.nexus_domain(), slugs.is_empty()) {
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
            latest: latest.get(&c.slug).copied(),
            profile,
            slug: c.slug,
            name: c.name,
            revision: c.revision,
        })
        .collect())
}

/// Keeps that the game's profile `profile` has the collection `slug` at `revision` (installed or updated).
#[tauri::command]
pub fn record_collection(
    state: State<'_>,
    game: String,
    profile: String,
    slug: String,
    name: String,
    revision: u32,
) -> Answer<()> {
    let managed = answer(state.user_data().and_then(|data| ManagedGame::open(data, &game)))?;
    let profile = answer(managed.setup.existing_profile(&profile))?;
    let this = crate::library::collections::Installed { slug, name, revision };
    answer(crate::library::collections::record(&managed.setup.profile_dir(&profile), this))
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
