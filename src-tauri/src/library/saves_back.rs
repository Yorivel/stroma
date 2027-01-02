//! A profile's own saves put among those the game reads without Stroma (#127), for when Stroma goes. Copied, never
//! moved, and nothing of the game's is replaced: a save whose name is taken there gets the next free one. Where the names
//! have a meaning Stroma doesn't know (the game's own records beside its saves, a game whose saves it can't tell), the
//! second one goes into a folder aside, for the user to choose.

use std::path::{Path, PathBuf};

use stroma_game_api::GamePlugin;

use super::downloaded_saves::{same, Found};
use crate::error::{io, Error, Result};
use crate::files;
use crate::profile_folders::{own_items, Item, Kind};

/// Where a save is copied to before it gets its place, in the game's save folder.
const ADDING: &str = "Stroma.adding";

/// What came of it.
#[derive(Debug, Default, PartialEq, Eq)]
pub struct Copied {
    /// How many the game has now that it hadn't.
    pub new: usize,
    /// Those it had already, just so.
    pub there: usize,
    /// The names of those in the folder aside.
    pub aside: Vec<String>,
}

/// Copies the own saves of the profile at `profile` to the game's; those that can't go there to `aside`.
///
/// # Errors
///
/// A file can't be read, copied, or isn't the same as it is read again. Those before it are copied.
pub fn copy(plugin: &dyn GamePlugin, profile: &Path, aside: &Path) -> Result<Copied> {
    let form = plugin.profile_folders().save;
    let mut copied = Copied::default();
    for (place, items) in own_items(plugin, profile, Kind::Saves)? {
        // (a place that is a file itself: its name is the game's)
        let into = if place.file { place.real.parent().unwrap_or(&place.real) } else { &place.real };
        let from = if place.file { place.own.parent().unwrap_or(&place.own) } else { &place.own };
        files::create_dirs(Some(into))?;
        let adding = into.join(ADDING);
        let done = items.iter().try_for_each(|item| match form.and_then(|form| Found::of(form, item)) {
            Some(save) => {
                let (name, new) = save.add(from, into, &adding)?;
                check(save.is(from, into, &name)?, item)?;
                *if new { &mut copied.new } else { &mut copied.there } += 1;
                Ok(())
            }
            None => copy_named(item, into, aside, &mut copied),
        });
        if let Err(e) = files::missing_ok(std::fs::remove_dir_all(&adding)) {
            log::warn!("{}", io("remove", &adding)(e));
        }
        done?;
    }
    Ok(copied)
}

/// Copies `item`, whose name has to stay: into `into` when that has none of the name, else to `aside`. What is there from
/// another account's folder, or from an earlier time, stays too: the next one's name gets a number.
fn copy_named(item: &Item, into: &Path, aside: &Path, copied: &mut Copied) -> Result<()> {
    for path in item.paths() {
        let name = path.file_name().unwrap_or_default();
        let to = into.join(name);
        if same(path, &to)? {
            copied.there += 1;
            continue;
        }
        let is_free = is_free_at(&to);
        let to = if is_free { to } else { place_aside(path, aside)? };
        files::copy_in_place_of(path, &to)?;
        check(same(path, &to)?, item)?;
        if is_free {
            copied.new += 1;
        } else {
            copied.aside.push(to.file_name().unwrap_or_default().to_string_lossy().into_owned());
        }
    }
    Ok(())
}

fn is_free_at(path: &Path) -> bool {
    std::fs::symlink_metadata(path).is_err()
}

/// Where `path` goes in `aside`: by its name, with a number when another one has it. One that is there just so is its place.
fn place_aside(path: &Path, aside: &Path) -> Result<PathBuf> {
    let part = |part: Option<&std::ffi::OsStr>| part.unwrap_or_default().to_string_lossy().into_owned();
    let ending = path.extension().map_or_default(|ending| format!(".{}", ending.to_string_lossy()));
    let mut to = aside.join(part(path.file_name()));
    let mut number = 1_u32;
    while !is_free_at(&to) && !same(path, &to)? {
        number = number.saturating_add(1);
        to = aside.join(format!("{} ({number}){ending}", part(path.file_stem())));
    }
    Ok(to)
}

fn check(is_same: bool, item: &Item) -> Result<()> {
    if is_same {
        return Ok(());
    }
    Err(Error::refused("Save", item.name.clone(), "its copy isn't the same when it is read again"))
}

#[cfg(all(test, windows))]
mod tests {
    use stroma_game_api::{ProfileFolders, SaveForm};

    use super::*;
    use crate::testing::{files, keeps_under_local, Keeps};

    fn read(path: &Path) -> String {
        std::fs::read_to_string(path).expect("(it is there)")
    }

    /// A game with the saves `shared` and a profile with `own`, both kept in the form `save`.
    fn game(dir: &Path, save: Option<SaveForm>, shared: &[(&str, &str)], own: &[(&str, &str)]) -> Option<Keeps> {
        let game = keeps_under_local(dir)?;
        files(&dir.join("Saves"), shared);
        files(&dir.join("P\\Saves\\Saves"), own);
        Some(Keeps(ProfileFolders { save, ..game.0 }))
    }

    #[test]
    fn a_profiles_saves_join_the_games_and_replace_none() {
        let tmp = tempfile::tempdir().unwrap();
        let (dir, form) = (tmp.path(), SaveForm::Files(&[".ess", ".skse"]));
        let own = [("1.ess", "mine"), ("1.skse", "m"), ("2.ess", "same"), ("3.ess", "three"), ("list.dat", "mine")];
        let shared = [("1.ess", "theirs"), ("1.skse", "t"), ("2.ess", "same"), ("list.dat", "theirs")];
        let Some(game) = game(dir, Some(form), &shared, &own) else { return };
        let (profile, saves, aside) = (dir.join("P"), dir.join("Saves"), dir.join("Aside"));

        let copied = copy(&game, &profile, &aside).unwrap();
        assert_eq!(copied, Copied { new: 2, there: 1, aside: vec!["list.dat".into()] });
        let of_two = |name: &str| (read(&saves.join(format!("{name}.ess"))), read(&saves.join(format!("{name}.skse"))));
        assert_eq!((of_two("1"), of_two("1 (2)")), (("theirs".into(), "t".into()), ("mine".into(), "m".into())));
        assert_eq!((read(&saves.join("3.ess")), read(&saves.join("list.dat"))), ("three".into(), "theirs".into()));
        assert_eq!(read(&aside.join("list.dat")), "mine");
        assert!(
            own.iter().all(|(name, content)| read(&profile.join("Saves\\Saves").join(name)) == *content),
            "copied only"
        );
        assert!(!saves.join(ADDING).exists());
        // (again, as after Try Again: nothing comes twice)
        assert_eq!(copy(&game, &profile, &aside).unwrap(), Copied { new: 0, there: 3, aside: vec!["list.dat".into()] });
        assert!(!saves.join("1 (3).ess").exists());
    }

    #[test]
    fn a_copy_that_breaks_off_leaves_no_half_save() {
        use std::os::windows::fs::OpenOptionsExt;
        let tmp = tempfile::tempdir().unwrap();
        let (dir, form) = (tmp.path(), SaveForm::Files(&[".ess", ".skse"]));
        let own = [("1.ess", "one"), ("2.ess", "two"), ("2.skse", "t")];
        let Some(game) = game(dir, Some(form), &[], &own) else { return };
        let (profile, saves) = (dir.join("P"), dir.join("Saves"));
        // (as on a full drive: one of the files of a save can't be copied)
        let held =
            std::fs::OpenOptions::new().read(true).share_mode(0).open(profile.join("Saves\\Saves\\2.skse")).unwrap();
        assert!(copy(&game, &profile, &dir.join("Aside")).is_err());
        assert!(!saves.join("2.ess").exists() && !saves.join("2.skse").exists() && !saves.join(ADDING).exists());
        drop(held);
        copy(&game, &profile, &dir.join("Aside")).unwrap();
        let names = std::fs::read_dir(&saves).unwrap().map(|entry| entry.unwrap().file_name().into_string().unwrap());
        assert_eq!(names.collect::<std::collections::BTreeSet<_>>().len(), 3, "each once");
    }

    #[test]
    fn what_goes_aside_replaces_nothing_there() {
        let tmp = tempfile::tempdir().unwrap();
        let (own, shared) = ([("list.dat", "mine")], [("list.dat", "theirs")]);
        let Some(game) = game(tmp.path(), Some(SaveForm::Files(&[".ess"])), &shared, &own) else { return };
        let (profile, aside) = (tmp.path().join("P"), tmp.path().join("Aside"));
        // (as another account's file of the name leaves it)
        files(&aside, &[("list.dat", "the other account's")]);
        for _ in 0..2 {
            assert_eq!(copy(&game, &profile, &aside).unwrap().aside, ["list (2).dat"]);
        }
        assert_eq!(read(&aside.join("list.dat")), "the other account's");
        assert_eq!(read(&aside.join("list (2).dat")), "mine");
        assert!(!aside.join("list (3).dat").exists());
    }

    #[test]
    fn a_slot_that_is_taken_gets_the_next_and_unknown_saves_go_aside() {
        let tmp = tempfile::tempdir().unwrap();
        let form = SaveForm::Folder { with: "save.save", unnamed: "slot100" };
        let (shared, own) = ([("slot1\\save.save", "theirs")], [("slot1\\save.save", "mine"), ("slot1\\l.save", "l")]);
        let Some(slots) = game(tmp.path(), Some(form), &shared, &own) else { return };
        let (profile, saves, aside) = (tmp.path().join("P"), tmp.path().join("Saves"), tmp.path().join("Aside"));
        assert_eq!(copy(&slots, &profile, &aside).unwrap(), Copied { new: 1, ..Copied::default() });
        assert_eq!(
            (read(&saves.join("slot2\\save.save")), read(&saves.join("slot2\\l.save"))),
            ("mine".into(), "l".into())
        );

        let unknown = Keeps(ProfileFolders { save: None, ..slots.0 });
        files(&saves, &[("slot1\\save.save", "theirs")]);
        assert_eq!(
            copy(&unknown, &profile, &aside).unwrap(),
            Copied { aside: vec!["slot1".into()], ..Copied::default() }
        );
        assert_eq!(
            (read(&saves.join("slot1\\save.save")), read(&aside.join("slot1\\save.save"))),
            ("theirs".into(), "mine".into())
        );
    }
}
