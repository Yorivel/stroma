//! Before Stroma goes, the saves that profiles have of their own are offered to the games (#127): without Stroma a game
//! only finds its own. The user is told which there are, and what a save made with mods is worth without them.

use std::path::PathBuf;

use crate::desktop::DialogKind;
use crate::error::{Error, Result};
use crate::files::FolderName;
use crate::games::ManagedGame;
use crate::library::load_order::LoadOrder;
use crate::library::save_notes;
use crate::library::saves_back::{self, Copied};
use crate::profile_folders::{has, items, Kind};
use crate::question::Asker;

/// A profile with saves of its own.
pub struct Own {
    game: ManagedGame,
    /// None: the game's profiles can't be read ([`Own::unread`]), so nobody knows which have some.
    profile: Option<FolderName>,
    /// Why its saves can't be read now. They are offered like the others: copying tries again, and says it when it fails.
    unread: Option<String>,
    /// How many, and when the newest was written (in seconds since 1970).
    saves: usize,
    newest: u64,
    /// Of these, how many were made with mods, and of how many nobody knows.
    with_mods: usize,
    unknown: usize,
}

impl Own {
    fn unread(game: &ManagedGame, profile: Option<FolderName>, why: &Error) -> Self {
        log::warn!("the saves of {} ({}) can't be read: {why}", quoted(profile.as_ref()), game.name);
        let unread = Some(why.to_string());
        Self { game: game.clone(), profile, unread, saves: 0, newest: 0, with_mods: 0, unknown: 0 }
    }

    /// The profiles to copy from, read anew.
    fn profiles(&self) -> Result<Vec<FolderName>> {
        if let Some(profile) = &self.profile {
            return Ok(vec![profile.clone()]);
        }
        let setup = &self.game.setup;
        Ok(setup.profile_names()?.into_iter().filter(|name| has(&setup.profile_dir(name), Kind::Saves)).collect())
    }
}

/// `'Default'`, or words for all of a game's.
fn quoted(profile: Option<&FolderName>) -> String {
    profile.map_or_else(|| "its profiles".to_owned(), |name| format!("'{name}'"))
}

/// The profiles of `games` that play with saves of their own and have some, or may have: those that can't be read too.
pub fn of(games: Vec<ManagedGame>) -> Vec<Own> {
    let apps = crate::games::steam::installed_apps();
    let mut all = Vec::new();
    for game in games {
        let profiles = match game.setup.profile_names() {
            Ok(profiles) => profiles,
            Err(e) => {
                all.push(Own::unread(&game, None, &e));
                continue;
            }
        };
        for profile in profiles {
            let folder = apps.iter().find(|app| game.steam_app_id() == Some(app.app_id)).map(|app| app.folder.clone());
            match own_of(&game, &profile, folder) {
                Ok(own) => all.extend(own),
                Err(e) => all.push(Own::unread(&game, Some(profile), &e)),
            }
        }
    }
    all
}

fn own_of(game: &ManagedGame, profile: &FolderName, folder: Option<PathBuf>) -> Result<Option<Own>> {
    let dir = game.setup.profile_dir(profile);
    let Some(plugin) = game.plugin().filter(|_| has(&dir, Kind::Saves)) else { return Ok(None) };
    let saves = items(plugin, &dir, Kind::Saves)?;
    if saves.is_empty() {
        return Ok(None);
    }
    // (only how many mods there were is asked, so no list is read, and none brought in step: Cancel leaves all as it was)
    let noted = save_notes::made_then(&game.setup, plugin, &LoadOrder::default(), &saves).unwrap_or_default();
    let plugins = plugin.plugin_files().zip(folder);
    let (mut with_mods, mut unknown) = (0, 0);
    for save in &saves {
        let by_plugins = || {
            let (files, folder) = plugins.as_ref()?;
            let named = crate::plugin_saves::read(files.saves?, &save.path).ok()?;
            Some(crate::plugin_files::any_of_mods(files, folder, &named))
        };
        match noted.get(&save.path).map(|then| then.mods > 0).filter(|with| *with).or_else(by_plugins) {
            Some(true) => with_mods += 1,
            Some(false) => {}
            None if noted.contains_key(&save.path) => {}
            None => unknown += 1,
        }
    }
    let newest = saves.iter().filter_map(|save| save.modified).max().unwrap_or(0);
    let (game, profile, saves) = (game.clone(), Some(profile.clone()), saves.len());
    Ok(Some(Own { game, profile, unread: None, saves, newest, with_mods, unknown }))
}

/// What the user wants done with them.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Wanted {
    Copy,
    Leave,
}

/// Asks about the saves of `all` and copies them if the user wants it: what [`copy`] answers.
pub fn offer(user: &Asker, all: &[Own]) -> Option<Vec<PathBuf>> {
    match ask(user, all)? {
        Wanted::Copy => copy(user, all),
        Wanted::Leave => Some(Vec::new()),
    }
}

/// Asks whether to copy the saves of `all` to the games; None: cancelled.
pub fn ask(user: &Asker, all: &[Own]) -> Option<Wanted> {
    if all.is_empty() {
        return Some(Wanted::Leave);
    }
    let detail = detail(all, crate::clock::now());
    let buttons = ["&Copy Them to the Game", "&Leave Them"];
    let chosen = user.ask(DialogKind::Info, "Copy your profiles' own saves to the game?", &detail, &buttons, Some(0));
    chosen.map(|button| if button == 0 { Wanted::Copy } else { Wanted::Leave })
}

fn detail(all: &[Own], now: u64) -> String {
    let ago = |own: &Own| match now.saturating_sub(own.newest) / (24 * 60 * 60) {
        0 => "from the last day".to_owned(),
        1 => "a day old".to_owned(),
        n => format!("{n} days old"),
    };
    let line = |own: &Own| {
        let saves = match (&own.unread, own.saves) {
            (Some(why), _) => format!("can't be read now ({why})"),
            (None, 1) => format!("1 save, {}", ago(own)),
            (None, n) => format!("{n} saves, the newest {}", ago(own)),
        };
        format!("{}, {}: {saves}", own.game.name, quoted(own.profile.as_ref()))
    };
    let lines: Vec<String> = all.iter().map(line).collect();
    format!(
        "Without Stroma, a game doesn't find the saves that a profile has of its own:\n\n{}\n\nThe copies go beside the \
         saves the game has already, and none of those is replaced.{}",
        lines.join("\n"),
        warning(all)
    )
}

/// What saves made with mods are worth without them, after a blank line; nothing when none was.
fn warning(all: &[Own]) -> String {
    let sum = |of: fn(&Own) -> usize| all.iter().map(of).sum::<usize>();
    let (saves, with_mods, unknown) = (sum(|o| o.saves), sum(|o| o.with_mods), sum(|o| o.unknown));
    let which = match (with_mods, unknown) {
        (0, 0) => return String::new(),
        (n, 0) if n == saves && n == 1 => "This save was made with mods.".to_owned(),
        (n, 0) if n == saves => "These saves were made with mods.".to_owned(),
        (0, _) => "Some of these saves may have been made with mods.".to_owned(),
        (n, 0) => format!("{n} of these {saves} saves were made with mods."),
        (n, _) => format!("At least {n} of these {saves} saves were made with mods."),
    };
    let by_plugins = all.iter().find(|own| own.game.plugin().and_then(|p| p.plugin_files()).is_some());
    let plugins = by_plugins.map_or_default(|own| {
        format!(
            " In {}, what came from a missing mod is gone from the save, and saving again makes that permanent: keep the \
             original, or start a new game when you play without mods.",
            own.game.name
        )
    });
    format!("\n\n{which} Without the mods, a save may not load, or things may be missing or broken in it.{plugins}")
}

/// Copies the saves of `all` to the games. Each game is asked about once more while it runs. Answers with the folders of
/// those games whose saves aren't all copied, by the user's word or by a fault they were told; None: cancelled.
pub fn copy(user: &Asker, all: &[Own]) -> Option<Vec<PathBuf>> {
    let mut left = Vec::new();
    let mut aside: Vec<(PathBuf, Vec<String>)> = Vec::new();
    for own in all {
        let Some(plugin) = own.game.plugin() else { continue };
        let what = format!("the saves of {} to {}", quoted(own.profile.as_ref()), own.game.name);
        let beside = crate::desktop::known_folder("%DOCUMENTS%").unwrap_or_default().join("Saves from Stroma");
        let beside = beside.join(own.game.name.as_str());
        let copy_all = || -> Result<Vec<(PathBuf, Vec<String>)>> {
            let copy_one = |profile: FolderName| {
                let beside = beside.join(profile.as_str());
                let Copied { aside, .. } = saves_back::copy(plugin, &own.game.setup.profile_dir(&profile), &beside)?;
                Ok((beside, aside))
            };
            own.profiles()?.into_iter().map(copy_one).collect()
        };
        loop {
            let done = if own.game.steam_app_id().is_some_and(crate::running::steam_runs) {
                Err(format!("{} is running. Close it first.", own.game.name))
            } else {
                copy_all().map_err(|e| e.to_string())
            };
            let why = match done {
                Ok(copied) => {
                    aside.extend(copied.into_iter().filter(|(_, names)| !names.is_empty()));
                    break;
                }
                Err(why) => why,
            };
            let message = format!("Couldn't copy {what}.");
            let detail =
                format!("{why}\n\nIf you leave them, they stay in the profile, and Stroma keeps this game's folder.");
            match user.ask(DialogKind::Warning, &message, &detail, &["&Try Again", "&Leave Them"], Some(0)) {
                Some(0) => {}
                Some(_) => {
                    left.push(own.game.setup.dir.clone());
                    break;
                }
                None => return None,
            }
        }
    }
    if !aside.is_empty() {
        let lines = aside.iter().map(|(dir, names)| format!("{}\n{}", dir.display(), names.join(", ")));
        user.tell(
            DialogKind::Info,
            "Some files are in a folder of their own.",
            &format!(
                "The game has others of the same names, and those stay. To play with these instead, put them in their place \
                 yourself:\n\n{}",
                lines.collect::<Vec<_>>().join("\n\n")
            ),
        );
    }
    Some(left)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::user_data::UserData;

    const DAY: u64 = 24 * 60 * 60;

    #[test]
    fn the_question_names_the_saves_and_what_mods_mean_for_them() {
        let tmp = tempfile::tempdir().unwrap();
        let data = UserData { dir: tmp.path().join("AppData") };
        data.create_folders().unwrap();
        let library = crate::libraries::add(&data, &tmp.path().join("A")).unwrap();
        let open = |app: u32, name: &str| {
            let app = crate::games::tests::steam_app(&tmp, app, name);
            let id = app.app_id;
            let added = crate::games::add_steam_game_to(&data, &library, &[app], id).unwrap();
            ManagedGame::open(&data, &added.id).unwrap()
        };
        let own = |game: &ManagedGame, saves, with_mods, unknown| Own {
            game: game.clone(),
            profile: Some(FolderName::new("Default").unwrap()),
            unread: None,
            saves,
            newest: 10 * DAY,
            with_mods,
            unknown,
        };
        let (skyrim, plain) = (open(489_830, "Skyrim"), open(7, "Game"));
        let text = detail(&[own(&skyrim, 14, 12, 0), own(&plain, 1, 0, 0)], 13 * DAY);
        let expected = [
            format!(
                "{}, 'Default': 14 saves, the newest 3 days old\n{}, 'Default': 1 save, 3 d",
                skyrim.name, plain.name
            ),
            "12 of these 15 saves were made with mods.".to_owned(),
            format!("In {}, what came from a missing mod is gone from the save", skyrim.name),
        ];
        for part in expected {
            assert!(text.contains(&part), "{part}\n---\n{text}");
        }

        // (saves that can't be read are named, not left out: the only copy may be there)
        assert!(of(vec![plain.clone()]).is_empty(), "no saves of its own");
        let profiles = plain.setup.profiles_dir();
        std::fs::remove_dir_all(&profiles).unwrap();
        std::fs::write(&profiles, "no folder").unwrap();
        let unread = of(vec![plain.clone()]);
        assert_eq!(unread.len(), 1);
        assert!(unread[0].profiles().is_err(), "copying them says why");
        let named = format!("{}, its profiles: can't be read now (", plain.name);
        assert!(detail(&unread, 0).contains(&named), "{}", detail(&unread, 0));

        assert_eq!(warning(&[own(&plain, 3, 0, 0)]), "", "nothing to warn of");
        assert!(warning(&[own(&plain, 3, 0, 2)]).contains("may have been made with mods"));
        assert!(warning(&[own(&plain, 3, 1, 2)]).contains("At least 1 of these 3"));
        assert!(warning(&[own(&plain, 1, 1, 0)]).contains("This save was made with mods."));
        assert!(!warning(&[own(&plain, 1, 1, 0)]).contains("permanent"), "only where it is known");
    }
}
