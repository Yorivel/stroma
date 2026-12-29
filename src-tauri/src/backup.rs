//! Backups of a game's setup (#39): a plain `.zip` holding the game's folder as it is in its library (its mods, its
//! profiles when asked, `Game.toml` and the rest; never its lock), with its downloads under `Downloads\` when asked,
//! wherever they are on this PC. Files are stored as they are: mods are mostly archives already, and a 100 GB backup
//! stays a copy's speed. Import puts such a `.zip` back into a library as the game's folder.
//!
//! A backup is written as `<name>.partial` beside the file asked for, read again whole, and renamed when each file in it
//! is as it was written: a bad write is told now, not when the backup is needed. So a cancelled or
//! failed one never leaves a broken `.zip` under the real name. Several games back up at once into one folder, one
//! `.zip` each, named as a single backup is ([`back_up_all`], #43).

pub mod lite;
pub mod restore;

use std::collections::HashSet;
use std::fs::File;
use std::io::{self, BufReader, BufWriter, Read, Write};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};

use zip::write::SimpleFileOptions;
use zip::{CompressionMethod, ZipArchive, ZipWriter};

use crate::error::{io as io_error, Error, Result};
use crate::files::{self, Document as _, FolderName};
use crate::games::{ManagedGame, GAME_FILE};
use crate::libraries::Library;
use crate::library::GameSetup;
use crate::user_data::UserData;

/// What goes into a backup besides the mods (which always do).
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct Include {
    pub profiles: bool,
    pub downloads: bool,
}

/// How far a backup or an import is, in bytes.
pub type Progress<'a> = &'a mut dyn FnMut(u64, u64);

/// Where a file of the `.zip` comes from.
#[derive(Debug)]
enum From {
    Disk(PathBuf),
    /// Made for the backup: its content.
    Made(Vec<u8>),
}

/// The files to copy: where each is and its name in the `.zip` (`/`-separated), with the total size. `lite`: what goes in
/// as recipes, without the files they make.
fn plan(
    data: &UserData,
    game: &ManagedGame,
    include: Include,
    lite: Option<&lite::Lite>,
) -> Result<(Vec<(From, String)>, u64)> {
    let top = game.name.to_string();
    let (downloads_dir, _) = game.downloads_dir(data);
    let own_downloads = game.setup.downloads_dir();
    let mut list = Vec::new();
    for entry in std::fs::read_dir(&game.setup.dir).map_err(io_error("read", &game.setup.dir))? {
        let path = entry.map_err(io_error("read", &game.setup.dir))?.path();
        let name = path.file_name().map_or_default(|n| n.to_string_lossy().into_owned());
        let skip = files::name_key(&name) == files::name_key(crate::games::lock::FILE)
            || (!include.profiles && crate::libraries::same_dir(&path, &game.setup.profiles_dir()))
            || crate::libraries::same_dir(&path, &own_downloads);
        if !skip {
            walk(&path, &format!("{top}/{name}"), &mut list)?;
        }
    }
    if include.downloads && downloads_dir.is_dir() {
        walk(&downloads_dir, &format!("{top}/Downloads"), &mut list)?;
    }
    let mut list: Vec<_> = list.into_iter().map(|(path, name)| (From::Disk(path), name)).collect();
    if let Some(lite) = lite {
        let made_again = |mods: &lite::Lite| -> HashSet<String> {
            let of = |m: &crate::library::recipe::Recipe| {
                let files = m.file.iter().map(|part| format!("{top}/Mods/{}/{}", m.name, part.path.replace('\\', "/")));
                files.collect::<Vec<_>>()
            };
            mods.mods.iter().flat_map(of).collect()
        };
        let left_out = made_again(lite);
        list.retain(|(_, name)| !left_out.contains(name));
        list.push((From::Made(lite.to_text(Path::new(lite::FILE))?.into_bytes()), lite::FILE.to_owned()));
    }
    let size = |from: &From| match from {
        From::Disk(path) => path.metadata().map_or(0, |m| m.len()),
        From::Made(content) => content.len() as u64,
    };
    let total = list.iter().map(|(from, _)| size(from)).sum();
    Ok((list, total))
}

/// How large a backup of `game` gets, in bytes.
pub fn size(data: &UserData, game: &ManagedGame, include: Include, lite: Option<&lite::Lite>) -> Result<u64> {
    Ok(plan(data, game, include, lite)?.1)
}

/// `path` (a file, or a folder and everything in it) as `name` in the `.zip`.
fn walk(path: &Path, name: &str, list: &mut Vec<(PathBuf, String)>) -> Result<()> {
    if path.is_dir() {
        list.push((path.to_owned(), format!("{name}/")));
        for entry in std::fs::read_dir(path).map_err(io_error("read", path))? {
            let entry = entry.map_err(io_error("read", path))?;
            walk(&entry.path(), &format!("{name}/{}", entry.file_name().to_string_lossy()), list)?;
        }
    } else {
        list.push((path.to_owned(), name.to_owned()));
    }
    Ok(())
}

/// Backs `game` up into the `.zip` at `to` (replaced if there); `lite`: as a Lite backup, with these recipes. `cancel`
/// set stops it (nothing is left behind then); `progress` is told the bytes done and to do; half of a file counts when it
/// is copied, half when it is checked. Whether it completed (false: cancelled).
pub fn back_up(
    data: &UserData,
    game: &ManagedGame,
    include: Include,
    lite: Option<&lite::Lite>,
    to: &Path,
    cancel: &AtomicBool,
    progress: Progress,
) -> Result<bool> {
    let (list, total) = plan(data, game, include, lite)?;
    write_backup(game, &list, total, to, cancel, progress)
}

/// Backs each of `games` up into `folder`, one `.zip` each named `<game> <day>.zip` (with ` (2)`... when that name
/// is taken: nothing is replaced). `progress` is told the bytes of them all. The files written, in order, and whether
/// all were (false: cancelled; the ones complete before stay). With each game, its recipes for a Lite one.
pub fn back_up_all(
    data: &UserData,
    games: &[(&ManagedGame, Option<&lite::Lite>)],
    include: Include,
    folder: &Path,
    day: &str,
    cancel: &AtomicBool,
    progress: Progress,
) -> Result<(Vec<PathBuf>, bool)> {
    let plans = games.iter().map(|(game, lite)| plan(data, game, include, *lite)).collect::<Result<Vec<_>>>()?;
    let all: u64 = plans.iter().map(|(_, total)| total).sum();
    let (mut written, mut before) = (Vec::new(), 0);
    for ((game, lite), (list, total)) in games.iter().zip(&plans) {
        let to = free_name(folder, &format!("{}{} {day}", game.name, if lite.is_some() { " Lite" } else { "" }));
        let mut told = |done: u64, _: u64| progress(before + done, all);
        if !write_backup(game, list, *total, &to, cancel, &mut told)? {
            return Ok((written, false));
        }
        written.push(to);
        before += total;
    }
    Ok((written, true))
}

/// `<stem>.zip` in `folder`, or `<stem> (2).zip`... when that is taken.
fn free_name(folder: &Path, stem: &str) -> PathBuf {
    (1..=9999)
        .map(|n| folder.join(if n == 1 { format!("{stem}.zip") } else { format!("{stem} ({n}).zip") }))
        .find(|path| !path.exists())
        .unwrap_or_else(|| folder.join(format!("{stem}.zip")))
}

/// Writes `list` (`total` bytes) as `game`'s backup at `to`, through `<to>.partial`. Whether it completed.
fn write_backup(
    game: &ManagedGame,
    list: &[(From, String)],
    total: u64,
    to: &Path,
    cancel: &AtomicBool,
    progress: Progress,
) -> Result<bool> {
    let partial = to.with_extension("zip.partial");
    let written = write_zip(list, &partial, cancel, &mut |done| progress(done / 2, total)).and_then(|whole| {
        Ok(whole && check_zip(&partial, list, cancel, &mut |done| progress(total / 2 + done.div_ceil(2), total))?)
    });
    if let Ok(true) = written {
        files::rename(&partial, to).map_err(io_error("rename", &partial))?;
        log::info!("backup: {} -> {} ({total} bytes)", game.name, to.display());
        return Ok(true);
    }
    let _ = std::fs::remove_file(&partial);
    if written.is_ok() {
        log::info!("backup: {} cancelled", game.name);
    }
    written
}

/// Writes `list` as the `.zip` at `to`; `told`: the bytes copied. Whether it completed (false: cancelled).
fn write_zip(list: &[(From, String)], to: &Path, cancel: &AtomicBool, told: &mut dyn FnMut(u64)) -> Result<bool> {
    let file = File::create(to).map_err(io_error("create", to))?;
    let mut zip = ZipWriter::new(BufWriter::new(file));
    let options = SimpleFileOptions::default().compression_method(CompressionMethod::Stored).large_file(true);
    let zip_error =
        |e: zip::result::ZipError| Error::Io { action: "write", path: to.to_owned(), source: io::Error::other(e) };
    let mut done = 0;
    let mut buffer = vec![0u8; 1 << 20];
    for (from, name) in list {
        if cancel.load(Ordering::Relaxed) {
            return Ok(false);
        }
        if name.ends_with('/') {
            zip.add_directory(name.as_str(), options).map_err(zip_error)?;
            continue;
        }
        zip.start_file(name.as_str(), options).map_err(zip_error)?;
        let (mut source, path): (Box<dyn Read>, &Path) = match from {
            From::Disk(path) => (Box::new(File::open(path).map_err(io_error("read", path))?), path),
            From::Made(content) => (Box::new(content.as_slice()), to),
        };
        loop {
            let n = source.read(&mut buffer).map_err(io_error("read", path))?;
            if n == 0 {
                break;
            }
            zip.write_all(&buffer[..n]).map_err(io_error("write", to))?;
            done += n as u64;
            told(done);
            if cancel.load(Ordering::Relaxed) {
                return Ok(false);
            }
        }
    }
    let file = zip.finish().map_err(zip_error)?.into_inner().map_err(|e| io_error("write", to)(e.into_error()))?;
    file.sync_all().map_err(io_error("write", to))?;
    Ok(true)
}

/// Reads the `.zip` just written at `path` again: each file of `list` has to be in it, and to give what its checksum says
/// (an error names the first that doesn't); `told`: the bytes read. Whether it completed (false: cancelled).
fn check_zip(path: &Path, list: &[(From, String)], cancel: &AtomicBool, told: &mut dyn FnMut(u64)) -> Result<bool> {
    let bad = |what: &str, why: String| {
        let reason = format!("{what} can't be read back as it was written ({why}). Try another drive");
        Error::refused("Backup", path.with_extension("").display().to_string(), reason)
    };
    let file = File::open(path).map_err(io_error("read", path))?;
    let mut zip = ZipArchive::new(BufReader::new(file)).map_err(|e| bad("it", e.to_string()))?;
    if zip.len() != list.len() {
        return Err(bad("it", format!("{} of {} files are in it", zip.len(), list.len())));
    }
    let mut done = 0;
    let mut buffer = vec![0u8; 1 << 20];
    for (at, (_, name)) in list.iter().enumerate() {
        let mut entry = zip.by_index(at).map_err(|e| bad(name, e.to_string()))?;
        loop {
            if cancel.load(Ordering::Relaxed) {
                return Ok(false);
            }
            // (at a file's end the reader compares the checksum)
            let n = entry.read(&mut buffer).map_err(|e| bad(name, e.to_string()))?;
            if n == 0 {
                break;
            }
            done += n as u64;
            told(done);
        }
    }
    Ok(true)
}

/// The game a backup holds: the name of its one top folder, which must have a `Game.toml`.
pub fn game_in(archive: &Path) -> Result<FolderName> {
    let bad = |message: &str| Error::Parse { path: archive.to_owned(), message: message.to_owned() };
    let zip = ZipArchive::new(BufReader::new(File::open(archive).map_err(io_error("read", archive))?))
        .map_err(|e| bad(&e.to_string()))?;
    let mut top = None;
    for name in zip.file_names() {
        let name = name.map_err(|e| bad(&e.to_string()))?;
        let first = name.split(['/', '\\']).next().unwrap_or_default();
        match &top {
            _ if name == lite::FILE => {}
            None => top = Some(first.to_owned()),
            Some(t) if t != first => return Err(bad("it isn't a Stroma backup (it holds more than one folder)")),
            Some(_) => {}
        }
    }
    let top = top.ok_or_else(|| bad("it is empty"))?;
    if zip.index_for_name(&format!("{top}/{GAME_FILE}")).is_none() {
        return Err(bad("it isn't a Stroma backup (no Game.toml)"));
    }
    FolderName::new(&top)
}

/// The game the backup `archive` holds, as its Game.toml says, and whether it had Stroma's folder DLL set up (its
/// record in `Generated\`).
///
/// # Errors
///
/// When it can't be read, or isn't a Stroma backup.
pub fn game_of(archive: &Path) -> Result<(crate::games::GameFile, bool)> {
    let top = game_in(archive)?;
    let bad = |message: String| Error::Parse { path: archive.to_owned(), message };
    let mut zip = ZipArchive::new(BufReader::new(File::open(archive).map_err(io_error("read", archive))?))
        .map_err(|e| bad(e.to_string()))?;
    let mut text = String::new();
    zip.by_name(&format!("{top}/{GAME_FILE}"))
        .map_err(|e| bad(e.to_string()))?
        .read_to_string(&mut text)
        .map_err(io_error("read", archive))?;
    let file = toml::from_str(&text).map_err(|e| bad(format!("its {GAME_FILE}: {e}")))?;
    let dll = zip.index_for_name(&format!("{top}/Generated/{}", crate::folder_dll::RECORD)).is_some();
    Ok((file, dll))
}

/// Imports the backup `archive` into `library` as the folder of the game it holds, refused when the library has a
/// folder of that name with more in it than the downloads kept when the game was removed: those stay, the backup's
/// beside them. The mods a Lite one left out wait for their files ([`restore`]). `cancel` and `progress` as for
/// [`back_up`]. The game's folder name, or None if cancelled.
pub fn import(
    archive: &Path,
    library: &Library,
    cancel: &AtomicBool,
    progress: Progress,
) -> Result<Option<FolderName>> {
    let name = game_in(archive)?;
    let lite = restore::lite_in(archive)?;
    let target = library.dir.join(name.as_str());
    let kept = target.exists();
    if kept && !crate::games::is_left_behind(&target) {
        return Err(Error::exists("Game folder", target.display().to_string()));
    }
    let partial = library.dir.join(format!("{name}.importing"));
    let _ = std::fs::remove_dir_all(&partial);
    let mut extracted = extract(archive, &partial, cancel, progress);
    if let (Ok(true), Some(lite)) = (&extracted, &lite) {
        extracted = restore::wait_for(&GameSetup::at(&partial), lite).map(|()| true);
    }
    if let Ok(true) = extracted {
        if kept {
            let joined = join(&partial, &target);
            let _ = std::fs::remove_dir_all(&partial);
            joined?;
        } else {
            files::rename(&partial, &target).map_err(io_error("rename", &partial))?;
        }
        log::info!("backup: imported {} into {}", archive.display(), library.dir.display());
        return Ok(Some(name));
    }
    let _ = std::fs::remove_dir_all(&partial);
    extracted.map(|_| None)
}

/// Moves the unpacked game `from` into `to`, the folder with its kept downloads. Those aren't touched: a download that
/// is in both stays the kept one. `Game.toml`, which makes the folder a game, goes last, and when something can't be
/// moved, what was goes back.
fn join(from: &Path, to: &Path) -> Result<()> {
    let children = |dir: &Path| -> Result<Vec<PathBuf>> {
        Ok(std::fs::read_dir(dir).map_err(io_error("read", dir))?.flatten().map(|e| e.path()).collect())
    };
    let (new, kept) = (GameSetup::at(from).downloads_dir(), GameSetup::at(to).downloads_dir());
    let mut paths = children(from)?;
    if new.is_dir() && kept.is_dir() {
        paths.retain(|path| !crate::libraries::same_dir(path, &new));
        paths.extend(children(&new)?);
    }
    paths.sort_by_key(|path| path.ends_with(GAME_FILE));
    let mut moved: Vec<(PathBuf, PathBuf)> = Vec::new();
    for path in paths {
        let target = to.join(path.strip_prefix(from).unwrap_or(&path));
        if target.exists() {
            continue;
        }
        if let Err(e) = files::rename(&path, &target) {
            for (path, target) in moved.iter().rev() {
                if let Err(e) = files::rename(target, path) {
                    log::warn!("backup: {} stays: {e}", target.display());
                }
            }
            return Err(io_error("move", &path)(e));
        }
        moved.push((path, target));
    }
    Ok(())
}

/// Unpacks `archive`'s top folder into `into` (each path checked to stay inside it).
fn extract(archive: &Path, into: &Path, cancel: &AtomicBool, progress: Progress) -> Result<bool> {
    let bad = |message: String| Error::Parse { path: archive.to_owned(), message };
    let mut zip = ZipArchive::new(BufReader::new(File::open(archive).map_err(io_error("read", archive))?))
        .map_err(|e| bad(e.to_string()))?;
    let total = (0..zip.len()).filter_map(|i| zip.by_index_raw(i).ok().map(|f| f.size())).sum();
    let mut done = 0;
    let mut buffer = vec![0u8; 1 << 20];
    for i in 0..zip.len() {
        if cancel.load(Ordering::Relaxed) {
            return Ok(false);
        }
        let mut entry = zip.by_index(i).map_err(|e| bad(e.to_string()))?;
        let inside = entry
            .enclosed_name()
            .ok_or_else(|| bad(format!("{} points outside its folder", entry.name().unwrap_or_default())))?;
        let relative: PathBuf = inside.components().skip(1).collect();
        if inside == Path::new(lite::FILE) {
            continue; // (read already)
        }
        let path = into.join(relative);
        if entry.is_dir() {
            std::fs::create_dir_all(&path).map_err(io_error("create", &path))?;
            continue;
        }
        if let Some(parent) = path.parent() {
            std::fs::create_dir_all(parent).map_err(io_error("create", parent))?;
        }
        let mut out = BufWriter::new(File::create(&path).map_err(io_error("create", &path))?);
        loop {
            let n = entry.read(&mut buffer).map_err(io_error("read", archive))?;
            if n == 0 {
                break;
            }
            out.write_all(&buffer[..n]).map_err(io_error("write", &path))?;
            done += n as u64;
            progress(done, total);
            if cancel.load(Ordering::Relaxed) {
                return Ok(false);
            }
        }
        out.flush().map_err(io_error("write", &path))?;
    }
    Ok(true)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_backup_holds_what_was_asked_and_imports_back() {
        let tmp = tempfile::tempdir().unwrap();
        let data = UserData { dir: tmp.path().join("AppData") };
        data.create_folders().unwrap();
        let library = crate::libraries::add(&data, &tmp.path().join("A")).unwrap();
        let app = crate::games::tests::steam_app(&tmp, 7, "Game");
        let added = crate::games::add_steam_game_to(&data, &library, &[app], 7).unwrap();
        let game = ManagedGame::open(&data, &added.id).unwrap();
        std::fs::create_dir_all(game.setup.mods_dir().join("A Mod")).unwrap();
        std::fs::write(game.setup.mods_dir().join("A Mod").join("a.bin"), [1u8; 3000]).unwrap();
        std::fs::create_dir_all(game.setup.downloads_dir()).unwrap();
        std::fs::write(game.setup.downloads_dir().join("a.zip"), [2u8; 10]).unwrap();
        std::fs::write(game.setup.dir.join(crate::games::lock::FILE), "").unwrap();

        let to = tmp.path().join("backup.zip");
        let mut seen = (0, 0);
        let include = Include { profiles: true, downloads: false };
        assert!(back_up(&data, &game, include, None, &to, &AtomicBool::new(false), &mut |done, total| seen =
            (done, total))
        .unwrap());
        assert!(seen.0 == seen.1 && seen.0 > 3000, "{seen:?}");
        let names: Vec<String> =
            ZipArchive::new(File::open(&to).unwrap()).unwrap().file_names().map(|n| n.unwrap().into_owned()).collect();
        assert!(names.contains(&"Game/Mods/A Mod/a.bin".to_owned()));
        assert!(names.iter().any(|n| n.starts_with("Game/Profiles/")));
        assert!(!names.iter().any(|n| n.contains("Downloads") || n.contains("Stroma.lock")), "{names:?}");
        assert!(!to.with_extension("zip.partial").exists());

        // (cancelled: nothing left)
        let stopped = tmp.path().join("stopped.zip");
        assert!(!back_up(&data, &game, include, None, &stopped, &AtomicBool::new(true), &mut |_, _| {}).unwrap());
        assert!(!stopped.exists() && !stopped.with_extension("zip.partial").exists());

        // Into another library; the same library refuses (the folder is there).
        let other = crate::libraries::add(&data, &tmp.path().join("B")).unwrap();
        assert_eq!(game_in(&to).unwrap().as_str(), "Game");
        let (file, dll) = game_of(&to).unwrap();
        assert_eq!((file.app_id, dll), (7, false), "no folder DLL set up");
        let name = import(&to, &other, &AtomicBool::new(false), &mut |_, _| {}).unwrap().unwrap();
        assert_eq!(
            std::fs::read(other.dir.join(name.as_str()).join("Mods").join("A Mod").join("a.bin")).unwrap().len(),
            3000
        );
        assert!(import(&to, &library, &AtomicBool::new(false), &mut |_, _| {}).is_err());

        // (a backup of a game with the folder DLL set up carries its record: the import asks first, #77)
        std::fs::create_dir_all(game.setup.generated_dir()).unwrap();
        std::fs::write(game.setup.generated_dir().join(crate::folder_dll::RECORD), "").unwrap();
        let with_dll = tmp.path().join("with dll.zip");
        assert!(back_up(&data, &game, include, None, &with_dll, &AtomicBool::new(false), &mut |_, _| {}).unwrap());
        assert!(game_of(&with_dll).unwrap().1);
    }

    #[test]
    fn a_backup_that_was_written_badly_is_told() {
        let tmp = tempfile::tempdir().unwrap();
        crate::testing::files(tmp.path(), &[("a.bin", "as it was written"), ("b.bin", "b")]);
        let list: Vec<_> =
            ["a.bin", "b.bin"].iter().map(|n| (From::Disk(tmp.path().join(n)), format!("Game/{n}"))).collect();
        let (to, go) = (tmp.path().join("b.zip.partial"), AtomicBool::new(false));
        assert!(write_zip(&list, &to, &go, &mut |_| {}).unwrap());
        assert!(check_zip(&to, &list, &go, &mut |_| {}).unwrap());
        let whole = std::fs::read(&to).unwrap();
        let at = whole.windows(5).position(|w| w == b"as it").unwrap();
        let mut bad = whole.clone();
        bad[at] ^= 1; // (one bit, as a failing drive has it)
        std::fs::write(&to, &bad).unwrap();
        let told = check_zip(&to, &list, &go, &mut |_| {}).unwrap_err().to_string();
        assert!(told.contains("Game/a.bin") && told.contains("read back"), "{told}");
        std::fs::write(&to, &whole[..whole.len() / 2]).unwrap();
        assert!(check_zip(&to, &list, &go, &mut |_| {}).is_err(), "cut off");
    }

    #[test]
    fn a_backup_joins_the_downloads_kept_when_its_game_was_removed() {
        let tmp = tempfile::tempdir().unwrap();
        let data = UserData { dir: tmp.path().join("AppData") };
        data.create_folders().unwrap();
        let library = crate::libraries::add(&data, &tmp.path().join("A")).unwrap();
        let app = crate::games::tests::steam_app(&tmp, 7, "Game");
        let added = crate::games::add_steam_game_to(&data, &library, &[app], 7).unwrap();
        let game = ManagedGame::open(&data, &added.id).unwrap();
        let dir = game.setup.dir.clone();
        crate::testing::files(&dir, &[("Mods\\A\\a.bin", "a"), ("Downloads\\a.zip", "old"), ("Downloads\\b.zip", "b")]);
        let to = tmp.path().join("backup.zip");
        let import = || super::import(&to, &library, &AtomicBool::new(false), &mut |_, _| {});
        let include = Include { profiles: true, downloads: true };
        assert!(back_up(&data, &game, include, None, &to, &AtomicBool::new(false), &mut |_, _| {}).unwrap());
        game.remove(&data, true, &crate::games::delete_for_good).unwrap();
        crate::testing::files(&dir, &[("Downloads\\a.zip", "kept"), ("Downloads\\c.zip", "c")]);
        std::fs::remove_file(dir.join("Downloads\\b.zip")).unwrap();

        // (something of the user's beside them: not taken over)
        std::fs::write(dir.join("notes.txt"), "mine").unwrap();
        assert!(import().is_err());
        assert!(!dir.join(GAME_FILE).exists());
        std::fs::remove_file(dir.join("notes.txt")).unwrap();

        assert_eq!(import().unwrap().unwrap().as_str(), "Game");
        let read = |path: &str| std::fs::read_to_string(dir.join(path)).unwrap();
        assert_eq!(read("Mods\\A\\a.bin"), "a");
        assert_eq!(["a.zip", "b.zip", "c.zip"].map(|f| read(&format!("Downloads\\{f}"))), ["kept", "b", "c"]);
        assert!(ManagedGame::open(&data, &added.id).is_ok());
        assert!(!library.dir.join("Game.importing").exists());
        assert!(import().is_err(), "(a game again)");
    }

    #[test]
    fn games_back_up_at_once_one_zip_each_without_replacing_any() {
        let (tmp, data, library) = crate::games::tests::setup();
        let mut games = Vec::new();
        for (app_id, name) in [(7, "Alba"), (8, "Brin")] {
            let app = crate::games::tests::steam_app(&tmp, app_id, name);
            let added = crate::games::add_steam_game_to(&data, &library, &[app], app_id).unwrap();
            let game = ManagedGame::open(&data, &added.id).unwrap();
            crate::testing::files(&game.setup.mods_dir(), &[("A Mod\\a.bin", [1u8; 2000])]);
            games.push(game);
        }
        let folder = tmp.path().join("Backups");
        std::fs::create_dir_all(&folder).unwrap();
        std::fs::write(folder.join("Alba 2026-12-19.zip"), "the user's own").unwrap();
        let mut seen = Vec::new();
        let include = Include { profiles: false, downloads: false };
        let what: Vec<_> = games.iter().map(|game| (game, None)).collect();
        let (written, all) =
            back_up_all(&data, &what, include, &folder, "2026-12-19", &AtomicBool::new(false), &mut |done, total| {
                seen.push((done, total));
            })
            .unwrap();
        assert!(all);
        assert_eq!(written, [folder.join("Alba 2026-12-19 (2).zip"), folder.join("Brin 2026-12-19.zip")]);
        assert_eq!(std::fs::read_to_string(folder.join("Alba 2026-12-19.zip")).unwrap(), "the user's own");
        let last = *seen.last().unwrap();
        assert!(last.0 == last.1 && last.1 > 4000, "one count across both: {last:?}");
        assert!(seen.windows(2).all(|w| w[0].0 <= w[1].0), "it only goes up");

        let (written, all) =
            back_up_all(&data, &what, include, &folder, "2026-12-19", &AtomicBool::new(true), &mut |_, _| {}).unwrap();
        assert!(!all && written.is_empty(), "cancelled: nothing more");
    }
}
