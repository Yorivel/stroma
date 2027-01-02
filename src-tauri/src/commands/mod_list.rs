//! A game's mod list.

use super::*;
use crate::library::check::Kind;
use crate::library::from_game::{self, GameMod};
use crate::library::load_order::{EntryRef, Place};
use crate::library::relations::{self, Listed};
use crate::library::rules::Rule;
use crate::library::GameSetup;
use crate::profile_folders::Kind as OwnKind;
use tauri::Manager;

/// A profile, for the side bar.
#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ProfileView {
    name: String,
    /// The game's main one: what Launch on Home and a start outside Stroma play.
    main: bool,
    /// How many mods it has on; `None` when its load order can't be read (that is logged).
    enabled_count: Option<usize>,
    /// Its list is locked (#147), and whether it was changed since it was made.
    locked: bool,
    edited: bool,
    /// Its own saves and settings (#74), of each kind the game names where it keeps them.
    own: Vec<OwnView>,
    /// It is a copy of a profile that was installed from a collection (#147).
    based_on: Option<crate::library::collections::BasedOn>,
}

/// A kind of a profile's own folders ([`crate::profile_folders`]).
#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct OwnView {
    kind: OwnKind,
    /// The profile has its own.
    on: bool,
    /// It kept some when it turned them off: turning them on again can start with those.
    kept: bool,
}

/// One line of the mod list.
#[derive(Debug, Default, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
#[allow(clippy::struct_excessive_bools)] // (each a fact of its own that the list shows)
pub struct EntryView {
    /// The mod's folder name, or the separator's label.
    pub(super) name: String,
    pub(super) is_separator: bool,
    pub(super) enabled: bool,
    /// 1 = loaded first; separators have none.
    pub(super) priority: Option<usize>,
    pub(super) version: Option<String>,
    /// The mod's folder is gone.
    pub(super) missing: bool,
    /// A mod's modules or variants, and which of them this profile uses.
    parts: Option<PartsView>,
    /// The game update that touched files it replaces, until its files change or the note is dismissed (#11).
    update_note: Option<crate::games::update::Note>,
    /// Its Nexus Mods page (from its `Mod.toml`).
    nexus_id: Option<u64>,
    /// Its page elsewhere.
    page: Option<String>,
    /// Its own picture's file, beside its `Mod.toml`.
    picture: Option<String>,
    /// It was moved here out of the game's own folder, and can go back.
    from_game: bool,
    /// It is the `ReShade` that Stroma installed.
    reshade: bool,
    /// What Stroma does with its updates (`Mod.toml`; none: shows them).
    updates: Option<crate::library::mod_info::Updates>,
    /// How many changes the user made to its files (`library/mod_changes.rs`).
    changes: usize,
    /// Who made it.
    author: Option<String>,
    /// When it was installed, as `Mod.toml` has it (it sorts as text).
    installed: Option<String>,
    /// The user's notes on it.
    notes: Option<String>,
    /// What is wrong with its `Mod.toml`, when that can't be read: nothing it says is shown, or changed.
    pub(super) broken_record: Option<String>,
    /// Why the game gets nothing from it, when it doesn't (#55).
    trouble: Option<Trouble>,
    /// A tool mod: where its files go (#65).
    tool: Option<crate::library::mod_info::ToolFiles>,
    /// Whether Change Options... can ask its installer's questions again (#61): none, it has no installer; false, its
    /// archive is gone.
    options: Option<bool>,
    /// What its Nexus page lists as required, each as it stands in this profile.
    requirements: Vec<RequirementView>,
    /// What its author asks for of other mods, and the profile doesn't have.
    asks: Vec<relations::Ask>,
}

/// A requirement of a mod's ([`crate::library::mod_info::Requirement`]) as it stands in a profile.
#[derive(Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct RequirementView {
    pub(super) name: String,
    nexus_id: Option<u64>,
    url: Option<String>,
    notes: Option<String>,
    dlc: bool,
    /// Its author's note calls it optional ([`crate::library::mod_info::Requirement::optional`]): it never warns.
    pub(super) optional: bool,
    pub(super) state: Stands,
    /// The installed mod from its page (the first, in the load order), when there is one.
    pub(super) installed: Option<String>,
}

/// Where a requirement stands.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "kebab-case")]
pub enum Stands {
    /// A mod from its page is on.
    Met,
    /// Mods from its page are installed, all switched off in the profile.
    Off,
    /// Nothing from its page is installed.
    Missing,
    /// Switched off, and the user said not to warn about it.
    Ignored,
    /// Switched off, but this mod has every file of it itself (a mod built on another one that ships it whole).
    Included,
    /// Its work is done by Stroma itself (another mod manager, an ASI loader).
    ByStroma,
    /// Not a page of the game's on Nexus Mods (a DLC, or a page elsewhere): listed, never checked.
    Unchecked,
}

/// Where each of `info`'s requirements stands, given the profile's mods from each page (`pages`: page id -> whether
/// one is on, and the first mod); `includes` says whether this mod has every file of the named one itself.
pub(super) fn requirement_views(
    info: &ModInfo,
    pages: &std::collections::HashMap<u64, (bool, String)>,
    includes: impl Fn(&str) -> bool,
) -> Vec<RequirementView> {
    info.requirement
        .iter()
        .filter(|r| r.nexus_id.is_none() || r.nexus_id != info.nexus_id)
        .map(|r| {
            let page = r.nexus_id.and_then(|id| pages.get(&id));
            // (only a switched-off one warns, so only it can be ignored: pages list alternatives and related mods
            // as required too, so one that isn't installed is only listed)
            let state = match (r.nexus_id, page) {
                _ if r.by_stroma => Stands::ByStroma,
                (None, _) => Stands::Unchecked,
                (Some(_), Some((true, _))) => Stands::Met,
                (Some(_), Some((false, name))) if includes(name) => Stands::Included,
                (Some(id), Some((false, _))) if info.ignored_requirements.contains(&id) => Stands::Ignored,
                (Some(_), Some((false, _))) => Stands::Off,
                (Some(_), None) => Stands::Missing,
            };
            RequirementView {
                name: r.name.clone(),
                nexus_id: r.nexus_id,
                url: r.url.clone(),
                notes: r.notes.clone(),
                dlc: r.dlc,
                optional: r.optional(),
                state,
                installed: page.map(|p| p.1.clone()),
            }
        })
        .collect()
}

/// The Nexus pages the mods of `order` come from (`page_of` a mod): whether one of its mods is on, and the first of them.
pub(super) fn pages_of(
    order: &LoadOrder,
    page_of: impl Fn(&FolderName) -> Option<u64>,
) -> std::collections::HashMap<u64, (bool, String)> {
    let mut pages = std::collections::HashMap::new();
    for entry in &order.entries {
        let Entry::Mod { name, enabled, .. } = entry else { continue };
        if let Some(id) = page_of(name) {
            let page = pages.entry(id).or_insert_with(|| (false, name.to_string()));
            page.0 |= *enabled;
        }
    }
    pages
}

/// A mod's parts for the mod list and the install dialog.
#[derive(Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct PartsView {
    kind: PartsKind,
    list: Vec<Part>,
    /// What is used (in this profile; installing, the starting choice).
    choice: Choice,
}

impl PartsView {
    pub(super) fn of(parts: Parts, choice: Option<&Choice>) -> Self {
        let choice = parts.resolve(choice);
        Self { kind: parts.kind, list: parts.list, choice }
    }
}

/// Everything the mod list shows for a game.
#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct GameView {
    game: Game,
    profiles: Vec<ProfileView>,
    entries: Vec<EntryView>,
    /// The mods that lie in the game's own folder: every mod of the list wins over them.
    there: Vec<GameMod>,
    /// Which mod wins where another than the list says (#89).
    rules: Vec<Rule>,
    /// How many files `Game Output` holds.
    output: usize,
    /// Whether the profile's last change can be undone, and whether one that was can be made again.
    can_undo: bool,
    can_redo: bool,
    /// Whether the profile's mod list has changes that aren't saved.
    unsaved: bool,
}

/// The mod list's lines for a load order; `info_of` reads a mod's `Mod.toml` (only asked for mods that are there),
/// `trouble_of` says why it is broken, `includes(a, b)` whether mod `a` has every file of mod `b` itself, and `notes`
/// are the game updates' notes by mod.
pub(super) fn entry_views(
    order: &LoadOrder,
    report: &SyncReport,
    info_of: impl Fn(&FolderName) -> Result<ModInfo> + Sync,
    trouble_of: impl Fn(&FolderName, &ModInfo) -> Option<Trouble> + Sync,
    includes: impl Fn(&str, &str) -> bool,
    notes: &std::collections::BTreeMap<String, crate::games::update::Note>,
) -> Vec<EntryView> {
    let mut broken = std::collections::HashMap::new();
    // (each mod's Mod.toml read once; the pages the profile's mods come from, for their requirements)
    let looked = crate::files::at_once(&order.entries, |e| {
        let Entry::Mod { name, .. } = e else { return None };
        if report.missing.iter().any(|m| m == name.as_str()) {
            return None;
        }
        let (info, unread) = info_of(name).map_or_else(|e| (ModInfo::default(), Some(e.to_string())), |i| (i, None));
        let trouble = trouble_of(name, &info);
        Some((info, unread, trouble))
    });
    let mut found = Vec::new();
    let mut infos: Vec<Option<ModInfo>> = Vec::new();
    for (entry, looked) in order.entries.iter().zip(looked) {
        let (info, unread, trouble) = looked.map_or((None, None, None), |(info, unread, t)| (Some(info), unread, t));
        broken.extend(entry.mod_name().zip(unread).map(|(name, why)| (name.to_string(), why)));
        infos.push(info);
        found.push(trouble);
    }
    let ids: std::collections::HashMap<&FolderName, u64> = order
        .entries
        .iter()
        .zip(&infos)
        .filter_map(|(e, info)| match e {
            Entry::Mod { name, .. } => Some((name, info.as_ref()?.nexus_id?)),
            Entry::Separator { .. } => None,
        })
        .collect();
    let pages = pages_of(order, |name| ids.get(name).copied());
    let mut troubles: std::collections::HashMap<&str, Trouble> = std::collections::HashMap::new();
    let mut mods: Vec<Listed> = Vec::new();
    for ((entry, info), trouble) in order.entries.iter().zip(&infos).zip(found) {
        let (Entry::Mod { name, enabled, .. }, Some(info)) = (entry, info) else { continue };
        troubles.extend(trouble.map(|trouble| (name.as_str(), trouble)));
        // (what a launch leaves out: `GameSetup::without_broken`)
        let on = *enabled
            && info.tool != Some(crate::library::mod_info::ToolFiles::Own)
            && !troubles.contains_key(name.as_str());
        mods.push(Listed { name: name.as_str(), enabled: *enabled, on, info });
    }
    relations::leave_out(&mut mods);
    let mut asks: std::collections::HashMap<String, Vec<relations::Ask>> =
        mods.iter().enumerate().map(|(at, one)| (one.name.to_owned(), relations::asks(&mods, at))).collect();
    let mut priority = 0;
    order
        .entries
        .iter()
        .zip(infos)
        .map(|(e, info)| match e {
            Entry::Separator { label } => {
                EntryView { name: label.clone(), is_separator: true, enabled: true, ..EntryView::default() }
            }
            Entry::Mod { name, enabled, choice } => {
                priority += 1;
                let missing = info.is_none();
                let info = info.unwrap_or_default();
                let asks = asks.remove(name.as_str()).unwrap_or_default();
                let needs = || relations::left_out(&asks).map(|why| Trouble { kind: Kind::Needs, why });
                EntryView {
                    changes: info.changes(),
                    broken_record: broken.remove(name.as_str()),
                    trouble: if missing { None } else { troubles.remove(name.as_str()).or_else(needs) },
                    asks,
                    requirements: requirement_views(&info, &pages, |other| includes(name.as_str(), other)),
                    name: name.to_string(),
                    is_separator: false,
                    enabled: *enabled,
                    priority: Some(priority),
                    parts: info.parts().map(|p| PartsView::of(p, choice.as_ref())),
                    version: info.version,
                    missing,
                    update_note: notes.get(name.as_str()).cloned(),
                    nexus_id: info.nexus_id,
                    page: info.page,
                    from_game: !info.from_game.is_empty(),
                    reshade: info.reshade.is_some(),
                    updates: info.updates,
                    author: info.author,
                    installed: info.installed.map(|d| d.to_string()),
                    notes: info.notes,
                    tool: info.tool,
                    picture: info.picture,
                    options: (!info.fomod.is_empty())
                        .then(|| info.source.as_deref().is_some_and(|s| std::path::Path::new(s).is_file())),
                }
            }
        })
        .collect()
}

/// Whether mod `outer` has every file the game gets from mod `inner` at the same place (`inner` has some).
pub(super) fn mod_includes(setup: &crate::library::GameSetup, outer: &str, inner: &str) -> bool {
    let files = |name: &str| -> std::collections::HashSet<String> {
        setup.mod_files(name).map_or_else(
            |_| std::collections::HashSet::new(),
            |list| list.into_iter().filter(|f| !f.dir && !f.hidden).map(|f| f.path.to_lowercase()).collect(),
        )
    };
    let inner = files(inner);
    !inner.is_empty() && inner.is_subset(&files(outer))
}

/// Who says what the game does with its mods' files.
pub(super) fn judge<'a>(apps: &'a [SteamApp], game: &ManagedGame) -> Judge<'a> {
    let app = apps.iter().find(|a| Some(a.app_id) == game.steam_app_id());
    Judge { plugin: game.plugin(), game: app.map(|a| a.folder.as_path()) }
}

/// The view of an opened game.
fn view(state: &AppState, data: &UserData, apps: &[SteamApp], game: &ManagedGame) -> Result<GameView> {
    // (The active profile first: bringing it in step with the mod folders may save it, which the counts then see.)
    let (order, report) = game.load_order()?;
    let notes = crate::games::update::notes(&game.setup).unwrap_or_else(|e| {
        log::warn!("{e}");
        std::collections::BTreeMap::new()
    });
    let judge = judge(apps, game);
    let trouble_of = |name: &FolderName, info: &ModInfo| judge.trouble(&game.setup.mods_dir().join(name), info);
    let includes = |outer: &str, inner: &str| mod_includes(&game.setup, outer, inner);
    let info_of = |name: &FolderName| {
        let info = game.setup.mod_info_to_change(name)?;
        Ok(ModInfo { nexus_id: game.page_of(name, &info), ..info })
    };
    let entries = entry_views(&order, &report, info_of, trouble_of, includes, &notes);
    let taken: Vec<&str> = order.entries.iter().filter_map(|e| e.mod_name()).map(FolderName::as_str).collect();
    let there = from_game::list(judge.plugin, judge.game, &taken);
    let output = game.setup.output_files().map_or(0, |files| files.iter().filter(|f| !f.dir).count());
    let has = |redo| lock(&state.histories).get(&history_of(game)).is_some_and(|h| h.has(redo));
    let (can_undo, can_redo) = (has(false), has(true));
    Ok(GameView {
        game: game.summary(data, apps)?,
        profiles: profile_views(game)?,
        entries,
        there,
        rules: order.rules.clone(),
        output,
        can_undo,
        can_redo,
        unsaved: game.setup.has_changes(game.profile(), &order)?,
    })
}

/// A game's profiles, each with how many mods it has on.
pub(super) fn profile_views(game: &ManagedGame) -> Result<Vec<ProfileView>> {
    let names = game.setup.profile_names()?;
    let view = |p: FolderName| {
        let enabled_count = match game.setup.saved_load_order(&p) {
            Ok(order) => Some(order.enabled_count()),
            Err(e) => {
                log::warn!("{e}");
                None
            }
        };
        let dir = game.setup.profile_dir(&p);
        // (the game's own places need its plugin; where Game Output goes is Stroma's to say)
        let offered = OwnKind::EVERY.into_iter().filter(|&kind| {
            kind == OwnKind::Output || game.plugin().is_some_and(|plugin| crate::profile_folders::offered(plugin, kind))
        });
        let own = offered
            .map(|kind| OwnView {
                kind,
                on: crate::profile_folders::has(&dir, kind),
                kept: crate::profile_folders::kept(&dir, kind),
            })
            .collect();
        let lock = game.setup.lock_of(&p);
        let (locked, edited) = (lock.locked, lock.is_edited());
        let folder_of = |of: &str| {
            names.iter().find(|name| crate::files::same_name(name, of)).map(|name| game.setup.profile_dir(name))
        };
        let based_on = crate::library::collections::based_on(&dir, folder_of);
        let main = p.as_str() == game.default_profile();
        ProfileView { locked, edited, main, name: p.into(), enabled_count, own, based_on }
    };
    Ok(names.iter().cloned().map(view).collect())
}

/// Opens a game on `profile` (a tab's, #29; none: the one in use), lets `change` work on it, and answers with its view
/// afterwards. Every command answering with a game's view takes that `profile`.
///
/// One change to a game at a time: several run beside each other, off the window's thread, and each reads what it changes.
pub(super) fn change_game(
    state: &AppState,
    name: &str,
    profile: Option<&str>,
    change: impl FnOnce(&mut ManagedGame) -> Result<()>,
) -> Answer<GameView> {
    let _alone = alone(name);
    answer(state.user_data().and_then(|data| {
        let (game, _at_work) = change_open(state, name, profile, change)?;
        view(state, data, &state.steam_apps(false), &game)
    }))
}

/// [`change_game`] for a change that takes a while or asks the user something (an install): it takes its turn
/// ([`alone`]) itself, for what it writes.
pub(super) fn change_at_length(
    state: &AppState,
    name: &str,
    profile: Option<&str>,
    change: impl FnOnce(&mut ManagedGame) -> Result<()>,
) -> Answer<GameView> {
    answer(change_open(state, name, profile, change))?;
    change_game(state, name, profile, |_| Ok(()))
}

/// Opens a game on `profile` and lets `change` work on it; its folder stays where it is while the answer is held.
fn change_open<'a>(
    state: &'a AppState,
    name: &str,
    profile: Option<&str>,
    change: impl FnOnce(&mut ManagedGame) -> Result<()>,
) -> Result<(ManagedGame, super::InUse<'a>)> {
    let data = state.user_data()?;
    let mut game = ManagedGame::open(data, name)?;
    if let Some(profile) = profile {
        game.show_profile(profile)?;
    }
    let at_work = state.work_on(&game)?;
    state.hold(data, &game)?;
    change(&mut game)?;
    game.keep_index_current();
    Ok((game, at_work))
}

/// The turn to change `game`, until the answer is dropped.
pub(super) fn alone(game: &str) -> std::sync::MutexGuard<'static, ()> {
    static TURNS: Mutex<Vec<(String, &'static Mutex<()>)>> = Mutex::new(Vec::new());
    let mut turns = lock(&TURNS);
    let known = turns.iter().find(|(of, _)| of == game).map(|(_, turn)| *turn);
    let turn = known.unwrap_or_else(|| {
        // (kept for the run: one for each game changed in it)
        let turn: &'static Mutex<()> = Box::leak(Box::default());
        turns.push((game.to_owned(), turn));
        turn
    });
    drop(turns);
    lock(turn)
}

/// Which history is the shown profile's.
fn history_of(game: &ManagedGame) -> (String, String) {
    (game.id.to_string(), game.profile().to_string())
}

/// Lets `change` change the active profile's load order; it can be undone, and is unsaved until the user saves it (with the
/// `auto-save-mod-lists` setting it is saved at once, and what wasn't with it).
pub(super) fn undoable(
    state: &AppState,
    game: &ManagedGame,
    change: impl FnOnce(&ManagedGame) -> Result<()>,
) -> Result<()> {
    let (before, _) = game.load_order()?;
    if !state.settings().auto_save_mod_lists {
        game.setup.before_change(game.profile(), &before)?;
    }
    change(game)?;
    let (after, _) = game.load_order()?;
    if state.settings().auto_save_mod_lists {
        game.save_mod_list()?;
    }
    lock(&state.histories).entry(history_of(game)).or_default().changed(before, after);
    Ok(())
}

/// A mod of `game` has another name now: what can be undone goes by it.
pub(super) fn renamed_in_histories(state: &AppState, game: &ManagedGame, old: &str, new: &FolderName) {
    let id = game.id.to_string();
    lock(&state.histories).iter_mut().filter(|((of, _), _)| *of == id).for_each(|(_, h)| h.renamed(old, new));
}

/// A profile is gone: one made under its name starts without a history.
fn forget_history(state: &AppState, game: &str, profile: &str) {
    lock(&state.histories).retain(|(of, name), _| of != game || !crate::files::same_name(name, profile));
}

/// Undoes the profile's last change to its mod list, or with `redo` makes the one last undone again.
#[tauri::command(async)]
pub fn undo(state: State, game: String, profile: Option<String>, redo: bool) -> Answer<GameView> {
    change_game(&state, &game, profile.as_deref(), |g| {
        let (now, _) = g.load_order()?;
        let mut histories = lock(&state.histories);
        let Some(history) = histories.get_mut(&history_of(g)) else { return Ok(()) };
        let Some(order) = history.back(&now, redo) else { return Ok(()) };
        if state.settings().auto_save_mod_lists {
            g.save_mod_list()?;
        } else {
            g.setup.before_change(g.profile(), &now)?;
        }
        g.save_load_order(&order)?;
        history.went(redo);
        log::info!("{}, {}: last change {}", g.name, g.profile(), if redo { "made again" } else { "undone" });
        Ok(())
    })
}

/// Saves the changes to the profile's mod list.
#[tauri::command(async)]
pub fn save_mod_list(state: State, game: String, profile: Option<String>) -> Answer<GameView> {
    change_game(&state, &game, profile.as_deref(), |g| {
        g.save_mod_list()?;
        log::info!("{}, {}: mod list saved", g.name, g.profile());
        Ok(())
    })
}

/// Gives up the changes to the profile's mod list that aren't saved: it is as it was last saved, with the mods there are now.
/// It can be undone.
#[tauri::command(async)]
pub fn revert_mod_list(state: State, game: String, profile: Option<String>) -> Answer<GameView> {
    change_game(&state, &game, profile.as_deref(), |g| {
        let (now, _) = g.load_order()?;
        let Some(saved) = g.setup.saved_beside(g.profile(), &now) else { return Ok(()) };
        g.save_load_order(&saved)?;
        g.save_mod_list()?;
        lock(&state.histories).entry(history_of(g)).or_default().changed(now, saved);
        log::info!("{}, {}: mod list as it was saved", g.name, g.profile());
        Ok(())
    })
}

/// [`edit_order`] for what belongs to an install (a collection's): the user has nothing to save because of it.
fn settle_order(
    state: &AppState,
    name: &str,
    profile: Option<&str>,
    what: &str,
    edit: impl Fn(&mut LoadOrder) -> Result<()>,
) -> Answer<GameView> {
    change_game(state, name, profile, |game| {
        // (its mods are in the saved list as well: the view brought it in step)
        let (mut order, _) = game.load_order()?;
        game.setup.has_changes(game.profile(), &order)?;
        let before = order.clone();
        edit(&mut order)?;
        game.save_load_order(&order)?;
        game.setup.change_saved(game.profile(), &edit)?;
        if game.setup.lock_of(game.profile()).locked {
            // (a locked list's revision is whole or not at all: no step of it is undone)
            lock(&state.histories).remove(&history_of(game));
        } else {
            lock(&state.histories).entry(history_of(game)).or_default().changed(before, order);
        }
        log::info!("{}, {}: {what}", game.name, game.profile());
        Ok(())
    })
}

/// Changes the active profile's load order with `edit` and saves it (logged as `what`), then answers with the view. It can
/// be undone. Refused while the list is locked.
pub(super) fn edit_order(
    state: &AppState,
    name: &str,
    profile: Option<&str>,
    what: &str,
    edit: impl FnOnce(&ManagedGame, &mut LoadOrder) -> Result<()>,
) -> Answer<GameView> {
    mark_order(state, name, profile, what, |game, order| {
        game.setup.may_change_list(game.profile())?;
        edit(game, order)
    })
}

/// [`edit_order`] for what changes nothing the game gets: in a locked list too.
fn mark_order(
    state: &AppState,
    name: &str,
    profile: Option<&str>,
    what: &str,
    edit: impl FnOnce(&ManagedGame, &mut LoadOrder) -> Result<()>,
) -> Answer<GameView> {
    change_game(state, name, profile, |game| {
        undoable(state, game, |game| {
            let (mut order, _) = game.load_order()?;
            edit(game, &mut order)?;
            game.save_load_order(&order)
        })?;
        log::info!("{}, {}: {what}", game.name, game.profile());
        Ok(())
    })
}

/// The mod list of a game's profile: `profile` (a tab's, #29), else the one in use.
#[tauri::command(async)]
pub fn game_view(state: State, game: String, profile: Option<String>) -> Answer<GameView> {
    change_game(&state, &game, profile.as_deref(), |_| Ok(()))
}

/// Turns mods on or off (one, the ones selected, or a separator's), saved once.
#[tauri::command(async)]
pub fn set_mod_enabled(
    state: State,
    game: String,
    profile: Option<String>,
    names: Vec<String>,
    enabled: bool,
) -> Answer<GameView> {
    let what = format!("{} {}", names.join(", "), if enabled { "on" } else { "off" });
    edit_order(&state, &game, profile.as_deref(), &what, |_, o| {
        names.iter().try_for_each(|n| o.set_enabled(n, enabled))
    })
}

/// A collection's mods, as its revision has them: on, and those it no longer uses off. `instead`: the older version each of
/// some replaces (that one first). One that was installed already, and off in this list, gets its place.
#[tauri::command(async)]
pub fn settle_mods(
    state: State,
    game: String,
    profile: Option<String>,
    names: Vec<String>,
    enabled: bool,
    instead: Option<Vec<(String, String)>>,
) -> Answer<GameView> {
    let what = format!("{} {}", names.join(", "), if enabled { "on" } else { "off" });
    let instead = instead.unwrap_or_default();
    settle_order(&state, &game, profile.as_deref(), &what, |o| {
        o.take_places(&instead);
        names.iter().try_for_each(|n| o.set_enabled(n, enabled))
    })
}

/// Adds a conflict rule, or changes the rule `instead` to it (#89).
#[tauri::command(async)]
pub fn set_rule(
    state: State,
    game: String,
    profile: Option<String>,
    rule: Rule,
    instead: Option<Rule>,
) -> Answer<GameView> {
    edit_order(&state, &game, profile.as_deref(), &format!("rule: {rule}"), |_, o| {
        o.set_rule(rule.clone(), instead.as_ref());
        Ok(())
    })
}

/// Takes conflict rules out (#89).
#[tauri::command(async)]
pub fn remove_rules(state: State, game: String, profile: Option<String>, rules: Vec<Rule>) -> Answer<GameView> {
    let said: Vec<String> = rules.iter().map(ToString::to_string).collect();
    edit_order(&state, &game, profile.as_deref(), &format!("rules removed: {}", said.join("; ")), |_, o| {
        o.remove_rules(&rules);
        Ok(())
    })
}

/// Adds conflict rules, each in the place of the one about the same files (another profile's; #89).
#[tauri::command(async)]
pub fn add_rules(state: State, game: String, profile: Option<String>, rules: Vec<Rule>) -> Answer<GameView> {
    let said: Vec<String> = rules.iter().map(ToString::to_string).collect();
    edit_order(&state, &game, profile.as_deref(), &format!("rules added: {}", said.join("; ")), |_, o| {
        for rule in &rules {
            o.set_rule(rule.clone(), None);
        }
        Ok(())
    })
}

/// The conflict rules of a game's profile (#89): to take some of them into another.
#[tauri::command(async)]
pub fn profile_rules(state: State, game: String, profile: String) -> Answer<Vec<Rule>> {
    let read = || {
        let mut managed = ManagedGame::open(state.user_data()?, &game)?;
        managed.show_profile(&profile)?;
        Ok(managed.load_order()?.0.rules)
    };
    answer(read())
}

/// A conflict: mod `name` and each of `others` share `file`.
#[derive(Debug, serde::Deserialize)]
pub struct Conflict {
    name: String,
    file: String,
    others: Vec<String>,
}

/// Hides conflicts, or shows them again (`ignore` off; #84).
#[tauri::command(async)]
pub fn ignore_conflicts(
    state: State,
    game: String,
    profile: Option<String>,
    conflicts: Vec<Conflict>,
    ignore: bool,
) -> Answer<GameView> {
    // (thousands at once would be one endless line of the log)
    const NAMED: usize = 20;
    let verb = if ignore { "ignored" } else { "shown again" };
    let mut said: Vec<String> =
        conflicts.iter().take(NAMED).map(|c| format!("{} ({} and {})", c.file, c.name, c.others.join(", "))).collect();
    if conflicts.len() > NAMED {
        said.push(format!("{} more", conflicts.len() - NAMED));
    }
    mark_order(&state, &game, profile.as_deref(), &format!("conflicts {verb}: {}", said.join("; ")), |_, o| {
        for c in &conflicts {
            o.ignore_conflict(&c.file, &c.name, &c.others, ignore);
        }
        Ok(())
    })
}

/// Use This Order: the winners inside packed files that an order a tool wrote comes down to (#56).
#[tauri::command(async)]
pub fn use_tool_order(
    state: State,
    game: String,
    profile: Option<String>,
    picks: Vec<crate::tool_order::Pick>,
) -> Answer<GameView> {
    let said: Vec<String> = picks.iter().map(|p| format!("{} wins over {}", p.name, p.over.join(", "))).collect();
    let what = format!("a tool's order used: {}", said.join("; "));
    edit_order(&state, &game, profile.as_deref(), &what, |_, o| crate::tool_order::apply(o, &picks))
}

/// Renames a mod: its folder and its entry in every profile.
#[tauri::command(async)]
pub fn rename_mod(state: State, game: String, profile: Option<String>, old: String, new: String) -> Answer<GameView> {
    change_game(&state, &game, profile.as_deref(), |g| {
        g.setup.may_change_list(g.profile())?;
        let _held = crate::games::hold_index();
        let renamed = g.setup.rename_mod(&old, &new)?;
        renamed_in_histories(&state, g, &old, &renamed);
        crate::games::update::rename(&g.setup, &old, renamed.as_str())
    })
}

/// Dismisses the game update's note on a mod (#11; its menu's Dismiss Update Note).
#[tauri::command(async)]
pub fn dismiss_update_note(state: State, game: String, profile: Option<String>, name: String) -> Answer<GameView> {
    change_game(&state, &game, profile.as_deref(), |g| crate::games::update::dismiss(&g.setup, &name))
}

/// Sets what Stroma does with mods' updates (their menu's Auto Update and Ignore Updates; none: shows them).
#[tauri::command(async)]
pub fn set_mod_updates(
    state: State,
    game: String,
    profile: Option<String>,
    names: Vec<String>,
    updates: Option<crate::library::mod_info::Updates>,
) -> Answer<GameView> {
    change_game(&state, &game, profile.as_deref(), |g| {
        // (one that can't be written doesn't keep the others from it)
        let set: Vec<_> = names.iter().map(|name| g.setup.set_mod_updates(name, updates)).collect();
        set.into_iter().collect()
    })
}

/// What the user said about the file `file` that could be a mod's update: that it is, or that it is something else.
#[tauri::command(async)]
pub fn answer_update(
    state: State,
    game: String,
    profile: Option<String>,
    name: String,
    file: crate::library::mod_info::DifferentFile,
    is_update: bool,
) -> Answer<GameView> {
    let said = if is_update { Ok(file.file) } else { Err(file) };
    change_game(&state, &game, profile.as_deref(), |g| g.setup.answer_update(&name, said))
}

/// Forgets what the user said about a mod's updates (its menu's Ask Again).
#[tauri::command(async)]
pub fn ask_update_again(state: State, game: String, profile: Option<String>, name: String) -> Answer<GameView> {
    change_game(&state, &game, profile.as_deref(), |g| g.setup.ask_update_again(&name))
}

/// Marks a mod as a tool, with where its files go, or (None) as an ordinary mod again (#65).
#[tauri::command(async)]
pub fn set_mod_tool(
    state: State,
    game: String,
    profile: Option<String>,
    name: String,
    tool: Option<crate::library::mod_info::ToolFiles>,
) -> Answer<GameView> {
    change_game(&state, &game, profile.as_deref(), |g| {
        g.setup.may_change_mods(&[&name])?;
        g.setup.set_mod_tool(&name, tool)
    })
}

/// A mod's files and folders, for the mod window (none: those of the `Game Output` that `profile` plays with).
#[tauri::command]
pub async fn mod_files(
    state: State<'_>,
    game: String,
    profile: Option<String>,
    name: Option<String>,
) -> Answer<Vec<crate::library::mod_files::FileView>> {
    let setup = answer(state.game_on(&game, profile.as_deref()))?.setup;
    let list = move || name.map_or_else(|| setup.output_files(), |name| setup.mod_files(&name));
    answer(tauri::async_runtime::spawn_blocking(list).await.map_err(|e| e.to_string())?)
}

/// [`change_game`] for a change to files the game reads: refused while it runs.
pub(super) fn change_files(
    state: &AppState,
    game: &str,
    profile: Option<&str>,
    change: impl FnOnce(&mut ManagedGame) -> Result<()>,
) -> Answer<GameView> {
    change_game(state, game, profile, |g| {
        if crate::running::is_running(game) {
            let reason = "it is running: close it first".to_owned();
            return Err(Error::Refused { what: "Game", name: g.name.to_string(), reason });
        }
        let _held = crate::games::hold_index();
        change(g)
    })
}

/// [`change_files`] for the files of `mods`: refused too when a locked list uses one of them.
pub(super) fn change_mods(
    state: &AppState,
    game: &str,
    profile: Option<&str>,
    mods: &[&str],
    change: impl FnOnce(&mut ManagedGame) -> Result<()>,
) -> Answer<GameView> {
    change_files(state, game, profile, |g| {
        g.setup.may_change_mods(mods)?;
        change(g)
    })
}

/// The mods whose files lie where the game doesn't look though Stroma knows their place now (`library/put_right.rs`):
/// the interface offers to put them right.
#[tauri::command(async)]
pub fn misplaced_mods(state: State, game: String) -> Answer<Vec<String>> {
    let game = answer(state.game(&game))?;
    let apps = state.steam_apps(false);
    answer(game.setup.misplaced(judge(&apps, &game)))
}

/// What [`put_mods_right`] did.
#[derive(Serialize)]
pub struct PutRight {
    view: GameView,
    /// Those that lie right now.
    done: Vec<String>,
    /// Those that couldn't be moved, with why.
    failed: Vec<String>,
}

/// Puts these mods' files where the game looks for them.
#[tauri::command(async)]
pub fn put_mods_right(state: State, game: String, profile: Option<String>, names: Vec<String>) -> Answer<PutRight> {
    let apps = state.steam_apps(false);
    let (mut done, mut failed) = (Vec::new(), Vec::new());
    let view = change_files(&state, &game, profile.as_deref(), |g| {
        g.setup.may_change_mods(&names)?;
        for name in names {
            match g.setup.put_right(&name, judge(&apps, g)) {
                Ok(true) => done.push(name),
                Ok(false) => {}
                Err(e) => failed.push(format!("{name}: {e}")),
            }
        }
        Ok(())
    })?;
    Ok(PutRight { view, done, failed })
}

/// Hides files or folders of a mod from the game, or shows them again (the mod window's eyes).
#[tauri::command(async)]
pub fn hide_mod_files(
    state: State,
    game: String,
    profile: Option<String>,
    name: String,
    paths: Vec<String>,
    hidden: bool,
) -> Answer<GameView> {
    change_mods(&state, &game, profile.as_deref(), &[&name], |g| g.setup.hide_mod_files(&name, &paths, hidden))
}

/// Makes an empty file, or a folder, in a mod.
#[tauri::command(async)]
pub fn new_mod_file(
    state: State,
    game: String,
    profile: Option<String>,
    name: String,
    path: String,
    folder: bool,
) -> Answer<GameView> {
    change_mods(&state, &game, profile.as_deref(), &[&name], |g| g.setup.new_mod_file(&name, &path, folder))
}

/// Renames a file or folder of a mod (`to`: its new name, in its folder).
#[tauri::command(async)]
pub fn rename_mod_file(
    state: State,
    game: String,
    profile: Option<String>,
    name: String,
    path: String,
    to: String,
) -> Answer<GameView> {
    change_mods(&state, &game, profile.as_deref(), &[&name], |g| g.setup.rename_mod_file(&name, &path, &to))
}

/// Files cut or copied in a mod's window, for [`paste_mod_files`].
#[derive(serde::Deserialize)]
pub struct CutOrCopied {
    /// The mod they are of.
    source: String,
    paths: Vec<String>,
    cut: bool,
}

/// Pastes files into the folder `into` of a mod (empty: its top); those cut take the place of others there with
/// `replace`, which the interface asks about.
#[tauri::command(async)]
pub fn paste_mod_files(
    state: State,
    game: String,
    profile: Option<String>,
    name: String,
    into: String,
    files: CutOrCopied,
    replace: bool,
) -> Answer<GameView> {
    // (what is only copied leaves its mod as it is)
    let mods = if files.cut { vec![&*name, &*files.source] } else { vec![&*name] };
    change_mods(&state, &game, profile.as_deref(), &mods, |g| {
        g.setup.paste_mod_files(&name, &into, &files.source, &files.paths, files.cut, replace)
    })
}

/// The files of a mod that [`add_to_mod`] would replace with `paths`, for the interface to ask about.
#[tauri::command(async)]
pub fn replaced_in_mod(
    state: State,
    game: String,
    name: String,
    into: String,
    paths: Vec<std::path::PathBuf>,
) -> Answer<Vec<String>> {
    answer(answer(state.game(&game))?.setup.replaced_by(&name, &into, &paths))
}

/// Copies files and folders from Windows into the folder `into` of a mod (empty: its top): `beside` those there, under
/// names of their own (pasted), or in the place of those there with `replace` (dropped).
#[allow(clippy::too_many_arguments)] // (a command's arguments are its message)
#[tauri::command(async)]
pub fn add_to_mod(
    state: State,
    game: String,
    profile: Option<String>,
    name: String,
    into: String,
    paths: Vec<std::path::PathBuf>,
    beside: bool,
    replace: bool,
) -> Answer<GameView> {
    change_mods(&state, &game, profile.as_deref(), &[&name], |g| {
        g.setup.add_to_mod(&name, &into, &paths, beside, replace)
    })
}

/// The files and folders copied in Windows (its clipboard), to paste into a mod.
#[tauri::command(async)]
pub fn copied_files() -> crate::desktop::CopiedFiles {
    crate::desktop::copied_files()
}

/// Deletes files or folders of a mod, to the Recycle Bin. The interface asks first.
#[tauri::command(async)]
pub fn delete_mod_files(
    state: State,
    game: String,
    profile: Option<String>,
    name: String,
    paths: Vec<String>,
) -> Answer<GameView> {
    change_mods(&state, &game, profile.as_deref(), &[&name], |g| g.setup.delete_mod_files(&name, &paths))
}

/// Keeps the user's notes on a mod.
#[tauri::command(async)]
pub fn set_mod_notes(
    state: State,
    game: String,
    profile: Option<String>,
    name: String,
    notes: String,
) -> Answer<GameView> {
    change_game(&state, &game, profile.as_deref(), |g| g.setup.set_mod_notes(&name, &notes))
}

/// Makes an empty mod called `name`, on in the profile, above an entry of its list (none: at the end).
#[tauri::command(async)]
pub fn new_mod(
    state: State,
    game: String,
    profile: Option<String>,
    name: String,
    above: Option<EntryRef>,
) -> Answer<GameView> {
    change_files(&state, &game, profile.as_deref(), |g| {
        g.setup.may_change_list(g.profile())?;
        let made = g.setup.new_mod(&name)?;
        let listed = || {
            let (mut order, _) = g.load_order()?;
            order.set_enabled(made.as_str(), true)?;
            if above.is_some() {
                order.move_entries(&[EntryRef { name: made.to_string(), separator: false }], above.as_ref())?;
            }
            g.save_load_order(&order)
        };
        listed().inspect_err(|_| g.setup.take_back_new(&made))
    })
}

/// Moves files of `Game Output` (none: all) into a mod: an installed one, or a new one called `name` (`new`).
#[tauri::command(async)]
pub fn output_to_mod(
    state: State,
    game: String,
    profile: Option<String>,
    paths: Vec<String>,
    name: String,
    new: bool,
) -> Answer<GameView> {
    change_files(&state, &game, profile.as_deref(), |g| {
        if new {
            g.setup.may_change_list(g.profile())?;
            // (on, after every other mod: the game gets the files as it did from `Game Output`)
            let made = g.setup.output_as_mod(&paths, &name)?;
            let (mut order, _) = g.load_order()?;
            order.set_enabled(made.as_str(), true)?;
            g.save_load_order(&order)
        } else {
            g.setup.may_change_mods(&[&name])?;
            g.setup.output_into_mod(&paths, &g.setup.existing_mod(&name)?)
        }
    })
}

/// After a command failed with `message`: when the Recycle Bin refused something, whether to delete it for good is asked,
/// as VS Code does. Whether the command is to be tried again; None: it failed for another reason. `saves`: they may be among
/// it ([`sure_for_good`]).
#[tauri::command]
pub async fn delete_for_good(
    window: tauri::WebviewWindow,
    state: State<'_>,
    message: String,
    saves: bool,
) -> Answer<Option<bool>> {
    if !crate::files::is_bin_refusal(&message) {
        return Ok(None);
    }
    let sure = sure_for_good(&window, &state, message.clone(), saves).await?;
    if sure {
        crate::files::allow_for_good(&message);
    }
    Ok(Some(sure))
}

/// Whether what the Recycle Bin refused (`error`) is to be deleted for good: asked, unless the user chose "Do not ask me
/// again" (`confirm-permanent-delete`). Where `saves` may be among it that doesn't count and isn't offered: nothing
/// brings a save back.
async fn sure_for_good(window: &tauri::WebviewWindow, state: &AppState, error: String, saves: bool) -> Answer<bool> {
    use crate::question::ForGood;
    if !saves && !state.settings().confirm_permanent_delete {
        log::info!("deleted for good, unasked: {error}");
        return Ok(true);
    }
    let user = Asker::of(window);
    let asked = tauri::async_runtime::spawn_blocking(move || user.ask_for_good(&error, !saves));
    let answered = asked.await.map_err(|e| e.to_string())?;
    if answered == ForGood::Always {
        answer(super::data::stop_asking_for_good(window.app_handle(), state))?;
    }
    Ok(answered != ForGood::No)
}

/// After something was replaced: asks whether to delete for good the old versions the Recycle Bin refused (none: nothing
/// to ask). `saves`: they may be among it ([`sure_for_good`]).
#[tauri::command]
pub async fn settle_replaced(window: tauri::WebviewWindow, state: State<'_>, saves: bool) -> Answer<()> {
    let left = crate::files::left_over();
    if left.is_empty() {
        return Ok(());
    }
    let error = format!("The old version of what was replaced is still there: {}", left.join(", "));
    let sure = sure_for_good(&window, &state, error, saves).await?;
    let settled = tauri::async_runtime::spawn_blocking(move || crate::files::settle_left_over(sure));
    answer(settled.await.map_err(|e| e.to_string())?)
}

/// The files of the mod `name` that moving `paths` of `Game Output` into it would replace: asked before it does.
#[tauri::command]
pub async fn output_replaces(
    state: State<'_>,
    game: String,
    profile: Option<String>,
    paths: Vec<String>,
    name: String,
) -> Answer<Vec<String>> {
    let setup = answer(state.game_on(&game, profile.as_deref()))?.setup;
    let read = tauri::async_runtime::spawn_blocking(move || -> Result<Vec<String>> {
        setup.output_replaces(&paths, &setup.existing_mod(&name)?)
    });
    answer(read.await.map_err(|e| e.to_string())?)
}

/// The setup whose Game Output a mod's text may come from: the one `own` has of its own, else the shared one.
fn text_setup(setup: &GameSetup, own: Option<&str>) -> Result<GameSetup> {
    own.map_or_else(
        || Ok(GameSetup::at(setup.dir.clone())),
        |own| Ok(setup.with_profile(&setup.existing_profile(own)?)),
    )
}

/// Reads a mod's text file for the editor (the copy the game uses: `library/mod_texts.rs`). `profile`: the one whose own
/// Game Output counts, if it has one.
#[tauri::command]
pub async fn mod_text(
    state: State<'_>,
    game: String,
    profile: Option<String>,
    name: String,
    path: String,
) -> Answer<crate::library::mod_texts::TextView> {
    let setup = answer(state.game(&game).and_then(|game| text_setup(&game.setup, profile.as_deref())))?;
    let read = move || setup.mod_text(&name, &path);
    answer(tauri::async_runtime::spawn_blocking(read).await.map_err(|e| e.to_string())?)
}

/// Saves a mod's text file. Answers with its new stamp; none: it changed on the disk since `stamp`, and wasn't saved.
#[tauri::command(async)]
#[expect(clippy::too_many_arguments, reason = "a command's arguments are what the interface sends")]
pub fn save_mod_text(
    state: State,
    game: String,
    profile: Option<String>,
    name: String,
    path: String,
    text: String,
    encoding: crate::library::mod_texts::Encoding,
    stamp: Option<String>,
) -> Answer<Option<String>> {
    let mut saved = None;
    change_mods(&state, &game, profile.as_deref(), &[&name], |g| {
        saved =
            text_setup(&g.setup, profile.as_deref())?.save_mod_text(&name, &path, &text, encoding, stamp.as_deref())?;
        Ok(())
    })?;
    Ok(saved)
}

/// Deletes files of `Game Output` (none: all), to the Recycle Bin. The interface asks first.
#[tauri::command(async)]
pub fn delete_output(state: State, game: String, profile: Option<String>, paths: Vec<String>) -> Answer<GameView> {
    change_files(&state, &game, profile.as_deref(), |g| g.setup.delete_output(&paths))
}

/// Shows files of a mod (none: of `Game Output`) in Explorer, selected; no paths: the folder itself.
#[tauri::command]
pub async fn reveal_mod_files(
    state: State<'_>,
    game: String,
    profile: Option<String>,
    name: Option<String>,
    paths: Vec<String>,
) -> Answer<()> {
    let files = answer(state.game_on(&game, profile.as_deref()).and_then(|game| {
        let setup = game.setup;
        let dir = match name {
            Some(name) => setup.mods_dir().join(setup.existing_mod(&name)?),
            None => setup.output_dir(),
        };
        if paths.is_empty() {
            return Ok(vec![dir]);
        }
        paths.iter().map(|path| Ok(dir.join(crate::library::mod_files::inside(path)?))).collect()
    }))?;
    reveal_all(files).await
}

/// A mod's own picture, the file its `Mod.toml` names (empty: it has none, or it can't be read).
#[tauri::command]
pub async fn mod_picture(state: State<'_>, game: String, name: String) -> Answer<tauri::ipc::Response> {
    let setup = answer(state.user_data().and_then(|data| Ok(ManagedGame::open(data, &game)?.setup)))?;
    let read = tauri::async_runtime::spawn_blocking(move || {
        let name = setup.existing_mod(&name)?;
        let Some(picture) = setup.mod_info(&name).picture else { return Ok(Vec::new()) };
        let file = setup.mods_dir().join(&name).join(crate::library::mod_files::inside(&picture)?);
        std::fs::read(&file).map_err(crate::error::io("read", &file))
    });
    let bytes = read.await.map_err(|e| e.to_string())?.unwrap_or_else(|e: Error| {
        log::warn!("mod picture: {}", e.log_line());
        Vec::new()
    });
    Ok(tauri::ipc::Response::new(bytes))
}

/// The game's mods that no profile has on (Clean Up Unused Mods).
#[tauri::command]
pub fn unused_mods(state: State, game: String) -> Answer<Vec<String>> {
    let names = answer(state.game(&game).and_then(|g| g.setup.unused_mods()))?;
    Ok(names.into_iter().map(String::from).collect())
}

/// Deletes mods (to the Recycle Bin) and their entries in every profile; not while the game reads them. The interface
/// asks first.
#[tauri::command(async)]
pub fn delete_mods(state: State, game: String, profile: Option<String>, names: Vec<String>) -> Answer<GameView> {
    let mods: Vec<&str> = names.iter().map(String::as_str).collect();
    change_mods(&state, &game, profile.as_deref(), &mods, |g| g.setup.delete_mods(&names))
}

/// How far mods are that move out of the game's folder or back.
#[derive(Debug, Clone, Serialize)]
pub struct MoveStep {
    /// The mod.
    name: String,
    /// Which of how many.
    at: usize,
    of: usize,
    /// How many of its files are there.
    files: usize,
}

/// Moves mods between the game's folder and Stroma (`library/from_game.rs`). `names`: as the mod list has them; `back`: into the
/// game's folder again. `place`: where in the list they go (None: above all others, as every mod won over them). They are
/// on in every profile, as the game used them whatever the profile was, or off when the game had them off. One that can't be
/// moved doesn't keep the others: it is named in the answer.
#[tauri::command]
#[allow(clippy::too_many_arguments)] // (each is the command's own argument, as the interface sends it)
pub async fn move_game_mods(
    app: tauri::AppHandle,
    game: String,
    profile: Option<String>,
    names: Vec<String>,
    back: bool,
    place: Option<Place>,
    progress: tauri::ipc::Channel<MoveStep>,
) -> Answer<GameModsMoved> {
    tauri::async_runtime::spawn_blocking(move || {
        let state = app.state::<AppState>();
        let (mut moved, mut failed) = (Vec::new(), Vec::new());
        let view = change_files(&state, &game, profile.as_deref(), |g| {
            if back {
                g.setup.may_change_mods(&names)?;
            } else {
                g.setup.may_change_list(g.profile())?;
            }
            let folder = super::game_check::installed(&state, g, false)?.folder;
            // (one that can't be read stops it now, not once files have moved)
            g.setup.profile_names()?.iter().try_for_each(|profile| g.setup.load_order(profile).map(|_| ()))?;
            let told = |name: &str, at: usize, files: usize| {
                let of = names.len();
                let _ = progress.send(MoveStep { name: name.to_owned(), at: at + 1, of, files });
            };
            if back {
                for (at, name) in names.iter().enumerate() {
                    let mut files = 0;
                    let mut step = |_: &str| {
                        files += 1;
                        told(name, at, files);
                    };
                    match g.setup.move_to_game(&folder, name, &mut step) {
                        Ok(()) => moved.push(name.clone()),
                        Err(e) => failed.push((name.clone(), e.to_string())),
                    }
                }
                return Ok(());
            }
            let (order, _) = g.load_order()?;
            let taken: Vec<&str> = order.entries.iter().filter_map(|e| e.mod_name()).map(FolderName::as_str).collect();
            // (in the order the game takes them, whatever order they were picked in)
            let mut there = from_game::list(g.plugin(), Some(&folder), &taken);
            there.retain(|one| names.contains(&one.name));
            let gone = names.iter().filter(|name| !there.iter().any(|one| one.name == **name));
            failed.extend(gone.map(|name| (name.clone(), "it isn't in the game's folder any more".to_owned())));
            let mut on = Vec::new();
            for (at, one) in there.iter().enumerate() {
                let mut files = 0;
                let mut step = |_: &str| {
                    files += 1;
                    told(&one.name, at, files);
                };
                match g.setup.move_from_game(&folder, one, &mut step) {
                    Ok(name) => {
                        on.push(one.enabled);
                        moved.push(name.to_string());
                    }
                    Err(e) => failed.push((one.name.clone(), e.to_string())),
                }
            }
            let new: Vec<(&str, bool)> = moved.iter().map(String::as_str).zip(on).collect();
            failed.extend(take_in(g, &new, place.as_ref())?);
            Ok(())
        })?;
        Ok(GameModsMoved { view, moved, failed })
    })
    .await
    .map_err(|e| e.to_string())?
}

/// What [`move_game_mods`] did.
#[derive(Serialize)]
pub struct GameModsMoved {
    view: GameView,
    /// The mods, by the names they have now.
    moved: Vec<String>,
    /// Those that couldn't be moved, and why.
    failed: Vec<(String, String)>,
}

/// Puts the mods `new`, each on or off, together into the lists of all profiles: at `place` in the shown one's, else above
/// all others. The files are in Stroma by then, so a list that can't be written doesn't keep the others: it is in the answer.
fn take_in(game: &ManagedGame, new: &[(&str, bool)], place: Option<&Place>) -> Result<Option<(String, String)>> {
    let Some((first_new, _)) = new.first() else { return Ok(None) };
    let names: Vec<&str> = new.iter().map(|(name, _)| *name).collect();
    let put = |order: &mut LoadOrder, place: Option<&Place>| -> Result<()> {
        new.iter().try_for_each(|(name, on)| order.set_enabled(name, *on))?;
        let first = order.entries.iter().find(|e| e.mod_name().is_none_or(|name| !names.contains(&name.as_str())));
        let above = first.map(|e| EntryRef { name: e.name().to_owned(), separator: e.separator().is_some() });
        let top = Place { above, group: None, before: Vec::new() };
        order.put_at(&names, place.unwrap_or(&top), |_| None)
    };
    let mut failed = None;
    for profile in game.setup.profile_names()? {
        let is_shown = profile == *game.profile();
        let done = game.setup.load_order(&profile).and_then(|(mut order, _)| {
            put(&mut order, place.filter(|_| is_shown))?;
            game.setup.save_load_order(&profile, &order)
        });
        if let Err(e) = done {
            log::error!("{profile}: the mods from the game's folder couldn't be put into its list: {e}");
            let why = format!("its files are in Stroma, but profile {profile} has it at the end and off: {e}");
            failed.get_or_insert(((*first_new).to_owned(), why));
        }
    }
    Ok(failed)
}

/// Shows mods of the game's own folder in Explorer, selected.
#[tauri::command]
pub async fn reveal_game_mods(state: State<'_>, game: String, paths: Vec<String>) -> Answer<()> {
    let folder = answer(state.game(&game).and_then(|g| super::game_check::installed(&state, &g, false)))?.folder;
    let paths: Vec<_> = paths.into_iter().map(|path| folder.join(path)).collect();
    // (only what is in the game's folder: the paths are the interface's)
    let outside = |path: &std::path::PathBuf| {
        path.components().any(|part| part == std::path::Component::ParentDir) || !path.starts_with(&folder)
    };
    if paths.iter().any(outside) {
        return Err("That isn't in the game's folder.".to_owned());
    }
    reveal_all(paths).await
}

/// Shows mods' folders in Explorer, selected (no mods: the `Mods` folder itself).
#[tauri::command]
pub async fn reveal_mods(state: State<'_>, game: String, names: Vec<String>) -> Answer<()> {
    let dirs = answer(state.user_data().and_then(|data| {
        let setup = ManagedGame::open(data, &game)?.setup;
        if names.is_empty() {
            return Ok(vec![setup.mods_dir()]);
        }
        names.iter().map(|name| Ok(setup.mods_dir().join(setup.existing_mod(name)?))).collect()
    }))?;
    reveal_all(dirs).await
}

/// Mod `name`'s copy of the game's file `path`; no path: the mod's folder.
#[derive(Debug, serde::Deserialize)]
pub struct ModsFile {
    name: String,
    path: Option<String>,
}

/// Shows conflicts' files in Explorer (the Conflicts view's Reveal in File Explorer).
#[tauri::command]
pub async fn reveal_conflicts(
    state: State<'_>,
    game: String,
    profile: Option<String>,
    files: Vec<ModsFile>,
) -> Answer<()> {
    let files = answer((|| {
        let (setup, order) = order_of(&state, &game, profile.as_deref())?;
        let real = |ModsFile { name, path }: &ModsFile| {
            let Some(path) = path else { return Ok(setup.mods_dir().join(setup.existing_mod(name)?)) };
            crate::conflicts::source(&setup, &order, name, path)
                .ok_or_else(|| Error::NotFound { what: "file", name: format!("{name}\\{path}") })
        };
        files.iter().map(real).collect::<Result<_>>()
    })())?;
    reveal_all(files).await
}

/// Where the game's file `path` is in the folder of each of the mods `names` (Compare with).
#[tauri::command]
pub fn paths_in_mods(
    state: State,
    game: String,
    profile: Option<String>,
    names: Vec<String>,
    path: String,
) -> Answer<Vec<String>> {
    answer((|| {
        let (setup, order) = order_of(&state, &game, profile.as_deref())?;
        let inside = |name: &String| {
            crate::conflicts::path_in_mod(&setup, &order, name, &path)
                .ok_or_else(|| Error::NotFound { what: "file", name: format!("{name}\\{path}") })
        };
        names.iter().map(inside).collect()
    })())
}

/// A game's setup, and the load order of `profile` (else of the one in use).
fn order_of(
    state: &AppState,
    game: &str,
    profile: Option<&str>,
) -> Result<(crate::library::GameSetup, crate::library::load_order::LoadOrder)> {
    let mut managed = ManagedGame::open(state.user_data()?, game)?;
    if let Some(profile) = profile {
        managed.show_profile(profile)?;
    }
    let (order, _) = managed.load_order()?;
    Ok((managed.setup.clone(), order))
}

/// Puts the first mod of each pair above the second, which then wins (a collection's rules, #64).
#[tauri::command(async)]
pub fn put_mods_before(
    state: State,
    game: String,
    profile: Option<String>,
    pairs: Vec<(String, String)>,
) -> Answer<GameView> {
    let what = format!("{} mod(s) ordered as a collection asks", pairs.len());
    settle_order(&state, &game, profile.as_deref(), &what, |o| {
        o.put_before(&pairs);
        Ok(())
    })
}

/// Moves entries together above another (none: to the end).
#[tauri::command(async)]
pub fn move_entries(
    state: State,
    game: String,
    profile: Option<String>,
    entries: Vec<EntryRef>,
    above: Option<EntryRef>,
) -> Answer<GameView> {
    let place = above.as_ref().map_or("to the end".to_owned(), |above| format!("above {}", above.name));
    let names: Vec<&str> = entries.iter().map(|e| e.name.as_str()).collect();
    edit_order(&state, &game, profile.as_deref(), &format!("{} moved {place}", names.join(", ")), |_, o| {
        o.move_entries(&entries, above.as_ref())
    })
}

/// Adds a separator above an entry (none: at the end).
#[tauri::command(async)]
pub fn add_separator(
    state: State,
    game: String,
    profile: Option<String>,
    label: String,
    above: Option<EntryRef>,
) -> Answer<GameView> {
    edit_order(&state, &game, profile.as_deref(), &format!("separator {label} added"), |_, o| {
        o.add_separator(&label, o.place_above(above.as_ref())?)
    })
}

/// Renames a separator.
#[tauri::command(async)]
pub fn rename_separator(
    state: State,
    game: String,
    profile: Option<String>,
    old: String,
    new: String,
) -> Answer<GameView> {
    edit_order(&state, &game, profile.as_deref(), &format!("separator {old} renamed {new}"), |_, o| {
        o.rename_separator(&old, &new)
    })
}

/// Removes separators (their mods stay where they are).
#[tauri::command(async)]
pub fn remove_separators(state: State, game: String, profile: Option<String>, labels: Vec<String>) -> Answer<GameView> {
    edit_order(&state, &game, profile.as_deref(), &format!("separator {} removed", labels.join(", ")), |_, o| {
        labels.iter().try_for_each(|label| o.remove_separator(label))
    })
}

/// Locks the profile's mod list as it is now, or unlocks it (#147). What was changed before counts as saved, and isn't undone
/// any more.
#[tauri::command(async)]
pub fn set_list_locked(state: State, game: String, profile: Option<String>, locked: bool) -> Answer<GameView> {
    change_game(&state, &game, profile.as_deref(), |g| lock_list(&state, g, locked))
}

/// [`set_list_locked`] for the shown profile of `game`.
pub(super) fn lock_list(state: &AppState, game: &ManagedGame, locked: bool) -> Result<()> {
    if locked {
        game.save_mod_list()?;
    }
    game.setup.set_locked(game.profile(), locked)?;
    if locked {
        lock(&state.histories).remove(&history_of(game));
    }
    log::info!("{}, {}: mod list {}", game.name, game.profile(), if locked { "locked" } else { "unlocked" });
    Ok(())
}

/// The locked lists a change to the files of `names` would change, for the interface to ask first.
#[tauri::command(async)]
pub fn locked_lists_with(
    state: State,
    game: String,
    names: Vec<String>,
) -> Answer<Vec<crate::library::list_lock::Locked>> {
    answer(state.game(&game).and_then(|g| g.setup.locked_lists_with(&names)))
}

/// The user agreed to change the files of `names`, though locked lists use them: those say so from now on.
#[tauri::command(async)]
pub fn allow_mod_changes(state: State, game: String, profile: Option<String>, names: Vec<String>) -> Answer<GameView> {
    change_game(&state, &game, profile.as_deref(), |g| g.setup.allow_changes(&names))
}

/// Makes a profile the game's main one: what Launch on Home and a start outside Stroma play.
#[tauri::command(async)]
pub fn switch_profile(state: State, game: String, profile: String) -> Answer<GameView> {
    change_game(&state, &game, None, |g| g.switch_profile(&profile))
}

/// Creates a profile (empty, or a copy of another) and shows it; the main one stays.
#[tauri::command(async)]
pub fn create_profile(
    state: State,
    game: String,
    profile: Option<String>,
    name: String,
    copy_of: Option<String>,
) -> Answer<GameView> {
    change_game(&state, &game, profile.as_deref(), |g| g.create_profile(&name, copy_of.as_deref()))
}

/// Renames a profile (and keeps it active if it was).
#[tauri::command(async)]
pub fn rename_profile(
    state: State,
    game: String,
    profile: Option<String>,
    old: String,
    new: String,
) -> Answer<GameView> {
    change_game(&state, &game, profile.as_deref(), |g| {
        g.rename_profile(&old, &new)?;
        forget_history(&state, &game, &old);
        Ok(())
    })
}

/// Gives the profile `name` its own saves, settings (#74) or Game Output (#147), started as `start` says, or has it share the game's again:
/// its own kept aside, copied over the shared ones or to the Recycle Bin (`off`). Refused while the game runs. The view
/// of `profile`.
#[tauri::command(async)]
#[expect(clippy::too_many_arguments, reason = "a command's arguments are what the interface sends")]
pub fn set_own_folders(
    state: State,
    game: String,
    profile: Option<String>,
    name: String,
    kind: OwnKind,
    on: bool,
    start: Option<crate::profile_folders::Start>,
    off: Option<crate::profile_folders::Off>,
) -> Answer<GameView> {
    use crate::profile_folders::{turn_off, turn_on, Off, Start};
    change_game(&state, &game, profile.as_deref(), |g| {
        let name = g.setup.existing_profile(&name)?;
        let dir = g.setup.profile_dir(&name);
        if kind == OwnKind::Output {
            // (a run writes there)
            if let Some(busy) = crate::running::busy(&g.id.to_string(), &g.name) {
                return Err(Error::refused("Game", g.name.as_str(), format!("{busy}: switch this once it has closed")));
            }
            let _held = crate::games::hold_index();
            return if on {
                g.setup.own_output_on(&name, start.unwrap_or(Start::Empty))
            } else {
                g.setup.own_output_off(&name, off.unwrap_or(Off::Keep))
            };
        }
        let plugin = own_folders_plugin(g)?;
        if on {
            turn_on(plugin, &dir, kind, start.unwrap_or(Start::Empty))
        } else {
            turn_off(plugin, &dir, kind, off.unwrap_or(Off::Keep))
        }
    })
}

/// Copy Saves To (#74): the saves of the profile `from` (its own, or the shared ones when it has none) into the profile
/// `to`'s (or into the shared ones: `to` None), the same names replaced. Refused while the game runs.
#[tauri::command(async)]
pub fn copy_saves(
    state: State,
    game: String,
    profile: Option<String>,
    from: String,
    to: Option<String>,
) -> Answer<GameView> {
    change_game(&state, &game, profile.as_deref(), |g| {
        let plugin = own_folders_plugin(g)?;
        let dir = |name: &str| g.setup.existing_profile(name).map(|p| g.setup.profile_dir(&p));
        let (from_dir, to_dir) = (dir(&from)?, to.as_deref().map(dir).transpose()?);
        crate::profile_folders::copy_saves(plugin, &from_dir, to_dir.as_deref())?;
        log::info!("{}: saves copied from {from} to {}", g.name, to.as_deref().unwrap_or("the shared ones"));
        Ok(())
    })
}

/// The names of what copying a profile's saves or settings (`from`; `paths`: these alone) to the profile `to` (none: the
/// shared ones) would replace: asked before it does.
#[tauri::command]
pub async fn replaced_saves(
    state: State<'_>,
    game: String,
    kind: OwnKind,
    from: String,
    to: Option<String>,
    paths: Option<Vec<std::path::PathBuf>>,
) -> Answer<Vec<String>> {
    let data = answer(state.user_data())?.clone();
    // (off the window's thread: files of the same size are read whole to compare them)
    let read = tauri::async_runtime::spawn_blocking(move || -> Result<Vec<String>> {
        let g = ManagedGame::open(&data, &game)?;
        if kind == OwnKind::Output {
            return g.setup.own_output_replaces(&g.setup.existing_profile(&from)?);
            // (only ever into the shared one)
        }
        let dir = |name: &str| g.setup.existing_profile(name).map(|p| g.setup.profile_dir(&p));
        let (from, to) = (dir(&from)?, to.as_deref().map(dir).transpose()?);
        let plugin = own_folders_plugin(&g)?;
        let mut places = vec![from];
        if paths.is_some() {
            places.extend(crate::library::save_copies::sets(&g.setup)?); // (some of them may be Stroma's copies)
        }
        let mut names = Vec::new();
        for from in places {
            names.extend(crate::profile_folders::replaced(plugin, kind, &from, to.as_deref(), paths.as_deref())?);
        }
        names.sort_unstable();
        names.dedup();
        Ok(names)
    });
    answer(read.await.map_err(|e| e.to_string())?)
}

/// Open Saves Folder / Open Settings Folder (#74) / Open Game Output Folder (#147): the profile's own, or the game's shared one, in Explorer.
#[tauri::command]
pub async fn reveal_own_folder(state: State<'_>, game: String, name: String, kind: OwnKind) -> Answer<()> {
    let path = answer(state.user_data().and_then(|data| {
        let g = ManagedGame::open(data, &game)?;
        let name = g.setup.existing_profile(&name)?;
        if kind == OwnKind::Output {
            return Ok(g.setup.with_profile(&name).output_dir());
        }
        let dir = g.setup.profile_dir(&name);
        let first = crate::profile_folders::pairs(own_folders_plugin(&g)?, kind, &dir).into_iter().next();
        let first = first.ok_or_else(|| Error::not_found(kind.dir(), g.name.to_string()))?;
        Ok(if crate::profile_folders::has(&dir, kind) { first.own } else { first.real })
    }))?;
    super::launch::reveal_in_windows(path).await
}

/// The Saves view (#74): what a profile (`profile`; none: the one in use) plays of each kind its game names, its own or
/// the shared ones.
#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct SavesView {
    profile: String,
    kinds: Vec<KindItems>,
    /// What Stroma copied before a start with other mods (`save_copies`), of every profile's saves.
    copies: Vec<crate::profile_folders::Item>,
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct KindItems {
    kind: OwnKind,
    /// The profile's own (else the shared ones).
    own: bool,
    items: Vec<crate::profile_folders::Item>,
}

#[tauri::command]
pub async fn saves_view(state: State<'_>, game: String, profile: Option<String>) -> Answer<Option<SavesView>> {
    let data = answer(state.user_data())?.clone();
    let read = tauri::async_runtime::spawn_blocking(move || -> Result<Option<SavesView>> {
        let g = ManagedGame::open(&data, &game)?;
        let Ok(plugin) = own_folders_plugin(&g) else { return Ok(None) };
        let name = g.setup.existing_profile(profile.as_deref().unwrap_or(g.profile()))?;
        let dir = g.setup.profile_dir(&name);
        let kinds = OwnKind::ALL.into_iter().filter(|&k| crate::profile_folders::offered(plugin, k));
        let kinds = kinds
            .map(|kind| {
                Ok(KindItems {
                    kind,
                    own: crate::profile_folders::has(&dir, kind),
                    items: crate::profile_folders::items(plugin, &dir, kind)?,
                })
            })
            .collect::<Result<_>>()?;
        let copies = crate::library::save_copies::listed(&g.setup, plugin)?;
        Ok(Some(SavesView { profile: name.to_string(), kinds, copies }))
    });
    answer(read.await.map_err(|e| e.to_string())?)
}

/// What is different in a profile (`profile`; none: the one in use) from when each of its saves was made, by the save's
/// path; one that no run Stroma saw has written isn't among them.
#[tauri::command]
pub async fn saves_made(
    state: State<'_>,
    game: String,
    profile: Option<String>,
) -> Answer<HashMap<std::path::PathBuf, crate::library::save_notes::MadeThen>> {
    let data = answer(state.user_data())?.clone();
    let read = tauri::async_runtime::spawn_blocking(move || {
        let g = ManagedGame::open(&data, &game)?;
        let Ok(plugin) = own_folders_plugin(&g) else { return Ok(HashMap::new()) };
        let name = g.setup.existing_profile(profile.as_deref().unwrap_or(g.profile()))?;
        let mut saves = crate::profile_folders::items(plugin, &g.setup.profile_dir(&name), OwnKind::Saves)?;
        saves.extend(crate::library::save_copies::listed(&g.setup, plugin)?);
        crate::library::save_notes::made_then(&g.setup, plugin, &g.setup.load_order(&name)?.0, &saves)
    });
    answer(read.await.map_err(|e| e.to_string())?)
}

/// `files` as the Saves view lists them for the profile at `dir`, each with the folder it is copied from: the profile's, or
/// the set of Stroma's copies (`save_copies`) it is in. An error when one is neither.
fn listed_saves(
    g: &ManagedGame,
    plugin: &dyn stroma_game_api::GamePlugin,
    dir: &std::path::Path,
    files: &[SaveFile],
) -> Result<Vec<(std::path::PathBuf, crate::profile_folders::Item)>> {
    let (mut found, mut own) = (Vec::new(), Vec::new());
    for file in files {
        match crate::library::save_copies::find(&g.setup, plugin, &file.path)? {
            Some(copy) => found.push(copy),
            None => own.push((file.kind, file.path.as_path())),
        }
    }
    let own = crate::profile_folders::listed(plugin, dir, own.into_iter())?;
    found.extend(own.into_iter().map(|item| (dir.to_owned(), item)));
    // (of two with the same name the one written last is copied last, and stays)
    found.sort_by_key(|(_, item)| item.modified);
    Ok(found)
}

/// What the Saves view does with save or settings files (`files`, ones it listed for `profile`): Explorer shows them,
/// they go to the Recycle Bin (a settings file: the game writes its defaults anew), or saves are copied to another
/// profile's (`to`; none: the shared ones). Refused while the game runs, but showing them; nothing is touched when one of
/// them isn't `profile`'s.
#[tauri::command]
pub async fn save_action(
    state: State<'_>,
    game: String,
    profile: String,
    mut files: Vec<SaveFile>,
    action: SaveAction,
    to: Option<String>,
) -> Answer<()> {
    if action == SaveAction::Delete {
        files.retain(|file| file.path.exists()); // (asked again for those the Recycle Bin refused: others went before)
    }
    let data = answer(state.user_data())?.clone();
    let g = answer(ManagedGame::open(&data, &game))?;
    let items = answer((|| {
        let plugin = own_folders_plugin(&g)?;
        let dir = g.setup.profile_dir(&g.setup.existing_profile(&profile)?);
        listed_saves(&g, plugin, &dir, &files)
    })())?;
    if action == SaveAction::Reveal {
        return reveal_all(items.into_iter().map(|(_, item)| item.path).collect()).await;
    }
    answer(state.hold(&data, &g))?;
    answer(
        tauri::async_runtime::spawn_blocking(move || -> Result<()> {
            let dir = |name: &str| g.setup.existing_profile(name).map(|p| g.setup.profile_dir(&p));
            let to = to.as_deref().map(dir).transpose()?;
            match action {
                SaveAction::Delete => crate::library::save_copies::delete(&g.setup, items.iter().map(|(_, item)| item)),
                SaveAction::CopyTo => items.iter().try_for_each(|(from, item)| {
                    crate::profile_folders::copy_save(own_folders_plugin(&g)?, from, item, to.as_deref())
                }),
                SaveAction::Reveal => Ok(()),
            }
        })
        .await
        .map_err(|e| e.to_string())?,
    )
}

/// A file [`save_action`] is for.
#[derive(Debug, serde::Deserialize)]
pub struct SaveFile {
    kind: OwnKind,
    path: std::path::PathBuf,
}

/// An action of [`save_action`].
#[derive(Debug, Clone, Copy, PartialEq, Eq, serde::Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum SaveAction {
    Reveal,
    Delete,
    CopyTo,
}

/// The game's plugin, when it names folders for a profile's own saves or settings.
pub(super) fn own_folders_plugin(g: &ManagedGame) -> Result<&'static dyn stroma_game_api::GamePlugin> {
    g.plugin().filter(|p| OwnKind::ALL.into_iter().any(|kind| crate::profile_folders::offered(*p, kind))).ok_or_else(
        || Error::refused("Game", g.name.to_string(), "Stroma doesn't know where it keeps its saves and settings"),
    )
}

/// Deletes a profile; the main one with the one the user picked to take over (`main`).
#[tauri::command(async)]
pub fn delete_profile(state: State, game: String, profile: String, main: Option<String>) -> Answer<GameView> {
    change_game(&state, &game, None, |g| {
        g.delete_profile(&profile, main.as_deref())?;
        forget_history(&state, &game, &profile);
        Ok(())
    })
}

/// What an install did: the game's view afterwards, the mods installed, and the archives waiting for an
/// answer (mods with parts: which to use; mods the game would get nothing from: where their files go).
#[derive(Debug, Serialize)]
pub struct InstallReport {
    pub(super) view: GameView,
    pub(super) pending: Vec<PendingView>,
    /// The archives that couldn't be installed: one that fails doesn't keep the others out.
    pub(super) failed: Vec<Failed>,
    #[serde(flatten)]
    pub(super) changes: Changes,
}

/// An archive that couldn't be installed, and why.
#[derive(Debug, Serialize)]
pub struct Failed {
    /// Its full path.
    pub(super) file: String,
    pub(super) reason: String,
    /// The installed mod it was to replace, when that is known.
    pub(super) replaces: Option<String>,
}

/// A mod an install put in.
#[derive(Debug, Serialize)]
pub struct InstalledMod {
    pub(super) name: String,
    /// It took no other's place.
    pub(super) new: bool,
}

/// The mods an install put in, and what it changed in those it replaced.
#[derive(Debug, Default, Serialize)]
pub struct Changes {
    pub(super) installed: Vec<InstalledMod>,
    /// The mods from the same page that were named after their files then: the name before, the name now.
    #[serde(skip)]
    pub(super) siblings: Vec<(String, FolderName)>,
    /// Files hidden from the game in the mods replaced that the new ones don't have, by mod.
    pub(super) unhidden: std::collections::BTreeMap<String, Vec<String>>,
    /// The name an update's renamed file gives a mod that still carries the old file's name (#88), by mod: offered,
    /// never taken by itself.
    pub(super) renames: std::collections::BTreeMap<String, String>,
    /// The known tools the new mods brought, now among the game's.
    pub(super) tools: Vec<String>,
    /// Saved games now in the profile's own saves (#91), and those that were there already.
    pub(super) saves: Vec<String>,
    #[serde(rename = "savesThere")]
    pub(super) saves_there: Vec<String>,
    /// The new versions that went in beside the old one, which a locked list keeps (#147).
    pub(super) beside: Vec<Beside>,
    /// The archives left out, as the profile's list is locked.
    pub(super) locked: Vec<String>,
}

/// A new version (`name`) beside the one (`old`) that the locked lists of `profiles` keep.
#[derive(Debug, Serialize)]
pub struct Beside {
    pub(super) name: String,
    pub(super) old: String,
    pub(super) profiles: Vec<String>,
}

/// An archive unpacked and waiting for the user's answer (`finish_install` / `cancel_install`).
#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct PendingView {
    id: u64,
    title: String,
    version: Option<String>,
    author: Option<String>,
    description: Option<String>,
    /// The archive's full path.
    archive: String,
    /// What the install dialog asks: which of its parts to use.
    parts: Option<PartsView>,
    /// What the window that sorts its files starts with (#55); none: they don't need it.
    sort: Option<SortView>,
    /// The game gets nothing from it, and there is a program in it: a tool, most likely.
    program: bool,
    /// What its FOMOD installer asks (#61); none: it has none, or it was answered.
    fomod: Option<fomod::Question>,
    /// The installed mod it replaces, when that is known.
    replaces: Option<String>,
    /// That one has parts too: each profile chose among them already.
    had_parts: bool,
}

/// An archive's files and how they are laid out, for the user to sort.
#[derive(Debug, Serialize)]
pub struct SortView {
    files: Vec<crate::library::mod_files::FileView>,
    layout: Layout,
    look: Look,
}

/// What a layout comes to (`lay_out_install`).
#[derive(Debug, Serialize)]
pub struct Laid {
    pub(super) look: Look,
    pub(super) parts: Option<PartsView>,
}

/// An archive waiting, and the installed mod it replaces when that is known.
type Waiting = (Staged, Option<FolderName>);

/// The archives waiting for an answer, by id; a dropped one removes its staging folder.
#[derive(Default)]
pub struct PendingInstalls {
    staged: Mutex<HashMap<u64, Waiting>>,
    /// What Nexus Mods said of each (`nexus_lookup`), for `Mod.toml` and the picture.
    pub(super) found: Mutex<HashMap<u64, Found>>,
    next: AtomicU64,
}

impl PendingInstalls {
    /// Keeps an archive until it is answered; `sort`: its files are to be sorted first.
    pub(super) fn add(
        &self,
        setup: &GameSetup,
        staged: Staged,
        replaces: Option<FolderName>,
        sort: bool,
    ) -> Result<PendingView> {
        let id = self.next.fetch_add(1, Ordering::Relaxed);
        let sort = sort
            .then(|| {
                let (layout, look) = (staged.layout().clone(), staged.look().clone());
                Ok::<_, Error>(SortView { files: staged.files()?, layout, look })
            })
            .transpose()?;
        let view = PendingView {
            id,
            title: replaces.as_ref().map_or_else(|| staged.title(), ToString::to_string),
            version: staged.info.version.clone(),
            author: staged.info.author.clone(),
            description: staged.info.description.clone(),
            archive: staged.archive().display().to_string(),
            parts: parts_of(&staged),
            program: sort
                .as_ref()
                .is_some_and(|s| s.look.trouble.is_some() && s.files.iter().any(|f| is_program(&f.path))),
            fomod: staged.question(),
            sort,
            replaces: replaces.as_ref().map(ToString::to_string),
            had_parts: replaces.as_ref().is_some_and(|name| setup.mod_info(name).parts().is_some()),
        };
        lock(&self.staged).insert(id, (staged, replaces));
        Ok(view)
    }

    /// A waiting archive and what Nexus Mods said of it, taken out.
    pub(super) fn take(&self, id: u64) -> Option<(Waiting, Option<Found>)> {
        let found = lock(&self.found).remove(&id);
        lock(&self.staged).remove(&id).map(|staged| (staged, found))
    }

    /// A waiting archive's path.
    pub(super) fn archive(&self, id: u64) -> Option<std::path::PathBuf> {
        lock(&self.staged).get(&id).map(|(s, _)| s.archive().to_owned())
    }

    /// Works on a waiting archive.
    pub(super) fn with<T>(&self, id: u64, work: impl FnOnce(&mut Staged) -> Result<T>) -> Result<T> {
        let mut staged = lock(&self.staged);
        work(&mut staged.get_mut(&id).ok_or_else(|| Error::not_found("install", id.to_string()))?.0)
    }

    pub(super) fn picture_url(&self, id: u64) -> Option<String> {
        lock(&self.found).get(&id).and_then(|f| f.picture_url.clone())
    }
}

/// Whether a file at `path` is a program that is no part of an installer.
fn is_program(path: &str) -> bool {
    let path = std::path::Path::new(path);
    let stem = path.file_stem().map_or_default(|s| s.to_string_lossy().to_ascii_lowercase());
    path.extension().is_some_and(|e| e.eq_ignore_ascii_case("exe")) && !stem.starts_with("unins")
}

/// The parts of a staged mod, as every profile starts with them.
pub(super) fn parts_of(staged: &Staged) -> Option<PartsView> {
    staged.info.parts().map(|parts| PartsView::of(parts, None))
}
