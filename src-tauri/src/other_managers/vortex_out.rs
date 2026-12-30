//! Vortex's mods taken out of the game's folder (#149), as its Purge Mods does: without it, the game gets them twice, from
//! there and from Stroma. What is Vortex's is read from the lists it leaves there (`vortex.deployment.*.json`).
//!
//! No file is lost by it, and none of the game's own leaves its folder:
//! - A file goes for good only while the same one is in Vortex's own mods folder, as a file of its own.
//! - With Vortex's "move" method the one in the game's folder is the only one (a `.vortex_lnk` in the mods folder says where
//!   it went): it goes back there.
//! - One that is as Steam installed it (an update put it there since), or Stroma's own, stays.
//! - Any other, changed since or its mod gone, goes to Found Files.
//!
//! What becomes of each is decided first, before any goes. Then the mods' files go, the lists note that ([`OUT`]), and the
//! game's own come back from their `.vortex_backup`, never over a file that is there. The lists go last. So a run cut short is
//! gone on with by the next, which doesn't take a file that came back for one of a mod's.

use std::collections::{BTreeMap, HashSet};
use std::path::{Path, PathBuf};

use serde::Serialize;
use serde_json::Value;

use super::vortex::{at, text};
use crate::error::{io, Error, Result};
use crate::files::{self, literal, name_key, FolderName};
use crate::games::vanilla::move_file;

/// What Vortex adds to the name of a file of the game that one of a mod's is in the place of.
const BACKUP: &str = ".vortex_backup";
/// What it adds to a mod's file it moved into the game's folder.
const MOVED: &str = ".vortex_lnk";
/// The files it puts into the folders it makes, to know them again.
const MARKERS: [&str; 2] = ["__folder_managed_by_vortex", "__delete_if_empty"];
/// What a list's file has once the mod's one is out, and only the game's own is still to come back.
const OUT: &str = "stroma-out";

/// A list of Vortex's.
pub struct List {
    path: PathBuf,
    value: Value,
    files: Vec<Entry>,
}

/// A file Vortex put into the game's folder.
struct Entry {
    /// Its path in the game's folder.
    path: String,
    /// The same file in Vortex's mods folder.
    source: PathBuf,
    /// An earlier run took it out ([`OUT`]).
    out: bool,
}

/// What becomes of a file.
enum What {
    /// It isn't there.
    Gone,
    /// It stays: it is the game's own, or Stroma's.
    Stays,
    /// Vortex has the same one.
    Goes,
    /// It goes back to this place in Vortex's mods folder.
    Back(PathBuf),
    /// Nobody else has it.
    Found,
}

/// What came of it (paths in the game's folder).
#[derive(Debug, Default, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Out {
    /// How many files are out of the game's folder, or were gone from it already.
    pub files: usize,
    /// Those in Found Files: Vortex has no such file.
    pub found: Vec<String>,
    /// The game's own files that are back.
    pub back: Vec<String>,
    /// What couldn't be done, and why.
    pub failed: Vec<(String, String)>,
}

/// The paths of Vortex's lists in the game's `folder`, each kind of mod's where its mods go, and the first folder that
/// couldn't be read. Folders that are links aren't looked into, and Vortex's own mods folder isn't one of the game's.
pub fn find(folder: &Path) -> (Vec<PathBuf>, Option<Error>) {
    let (mut found, mut fault, mut stack) = (Vec::new(), None, vec![folder.to_owned()]);
    while let Some(dir) = stack.pop() {
        let entries = match std::fs::read_dir(literal(&dir)) {
            Ok(entries) => entries,
            Err(e) => {
                fault.get_or_insert(io("read", &dir)(e));
                continue;
            }
        };
        let (mut lists, mut inside) = (Vec::new(), Vec::new());
        let mut is_vortexs = false;
        for entry in entries.flatten() {
            let name = entry.file_name().to_string_lossy().to_lowercase();
            is_vortexs |= name == "__vortex_staging_folder";
            match entry.file_type() {
                Ok(kind) if kind.is_dir() => inside.push(dir.join(entry.file_name())),
                Ok(_) if name.starts_with("vortex.deployment.") && name.ends_with("json") => {
                    lists.push(dir.join(entry.file_name()));
                }
                _ => {}
            }
        }
        if !is_vortexs {
            found.append(&mut lists);
            stack.append(&mut inside);
        }
    }
    found.sort();
    (found, fault)
}

/// Vortex's lists in the game's `folder` that name files.
///
/// # Errors
///
/// A folder or a list can't be read, or Vortex's mods folder isn't there: what is whose isn't known then.
pub fn lists(folder: &Path) -> Result<Vec<List>> {
    let (found, fault) = find(folder);
    if let Some(e) = fault {
        return Err(e);
    }
    let read = |path: &PathBuf| List::read(path, folder).transpose();
    found.iter().filter_map(read).collect()
}

impl List {
    /// The list at `path` in the game's `folder`; none when it names no file.
    fn read(path: &Path, folder: &Path) -> Result<Option<Self>> {
        let broken = |message: String| Error::Parse { path: path.to_owned(), message };
        let bytes = std::fs::read(literal(path)).map_err(io("read", path))?;
        let bytes = bytes.strip_prefix(b"\xEF\xBB\xBF").unwrap_or(&bytes);
        let value: Value = serde_json::from_slice(bytes).map_err(|e| broken(e.to_string()))?;
        let named = at(&value, &["files"]).and_then(Value::as_array);
        let named = named.ok_or_else(|| broken("it has no list of files".into()))?;
        if named.is_empty() {
            return Ok(None);
        }
        let staging = text(&value, &["stagingPath"]).map(PathBuf::from).filter(|dir| dir.is_absolute());
        let staging = staging.ok_or_else(|| broken("it doesn't say where Vortex keeps its mods".into()))?;
        // (without it, all of the mods would look like files that only the game's folder has)
        std::fs::read_dir(&staging).map_err(io("read Vortex's mods folder", &staging))?;
        let place = path.parent().and_then(|dir| dir.strip_prefix(folder).ok()).unwrap_or(Path::new(""));
        let entry = |file: &Value| {
            // (as they are: a name may start with a space)
            let own = |key: &str| file.get(key).and_then(Value::as_str);
            let inside_mod = inside(own("relPath")?)?;
            let target = own("target").filter(|target| !target.is_empty());
            let target = target.map_or(Some(PathBuf::new()), inside)?;
            let source = staging.join(FolderName::new(own("source")?).ok()?).join(&inside_mod);
            let path = place.join(target).join(inside_mod).display().to_string();
            Some(Entry { path, source, out: file.get(OUT) == Some(&Value::Bool(true)) })
        };
        let files = named.iter().map(|file| entry(file).ok_or_else(|| broken(format!("what is meant by {file}?"))));
        let files = files.collect::<Result<Vec<_>>>()?;
        Ok(Some(Self { path: path.to_owned(), value, files }))
    }

    /// Notes that the mods' files that `out` has the keys of are out.
    fn note(&mut self, out: &HashSet<String>) -> Result<()> {
        let named = self.value.get_mut("files").and_then(Value::as_array_mut);
        for (file, entry) in named.into_iter().flatten().zip(&mut self.files) {
            if let Some(file) = file.as_object_mut().filter(|_| out.contains(&name_key(&entry.path))) {
                file.insert(OUT.into(), Value::Bool(true));
            }
        }
        self.write()
    }

    /// The list with only the files `left` has the keys of: gone without any, as after a purge of Vortex's own.
    fn keep(&mut self, left: &HashSet<String>) -> Result<()> {
        let stays: Vec<bool> = self.files.iter().map(|entry| left.contains(&name_key(&entry.path))).collect();
        if !stays.contains(&true) {
            let gone = files::missing_ok(std::fs::remove_file(literal(&self.path)));
            return gone.map(drop).map_err(io("delete", &self.path));
        }
        if let Some(named) = self.value.get_mut("files").and_then(Value::as_array_mut) {
            let mut stays = stays.iter();
            named.retain(|_| stays.next() == Some(&true));
        }
        self.write()
    }

    fn write(&self) -> Result<()> {
        let text = serde_json::to_vec_pretty(&self.value)
            .map_err(|e| Error::Parse { path: self.path.clone(), message: e.to_string() })?;
        files::write_atomic(&self.path, &text)
    }
}

/// `path` with its `/` as `\`, when it names something inside the folder it is meant in.
fn inside(path: &str) -> Option<PathBuf> {
    use std::path::Component;
    let mut clean = PathBuf::new();
    for part in Path::new(&path.replace('/', "\\")).components() {
        match part {
            Component::Normal(name) => clean.push(name),
            Component::CurDir => {}
            _ => return None,
        }
    }
    (!clean.as_os_str().is_empty()).then_some(clean)
}

/// A path the lists name, with each file of Vortex's that may be the one there.
struct Job {
    path: String,
    sources: Vec<PathBuf>,
    out: bool,
}

/// Takes what `lists` name out of the game's `folder`; what only the folder has goes into `found`, which isn't there yet.
/// `is_own`: whether the file at a path in the folder is the game's own or Stroma's. `progress`: how many are done, and of how
/// many. A file that can't go is named and stays in its list; the others go on.
///
/// # Errors
///
/// `found` has no room. Nothing has changed then.
pub fn take_out(
    folder: &Path,
    mut lists: Vec<List>,
    found: &Path,
    is_own: &dyn Fn(&str) -> bool,
    progress: &mut dyn FnMut(u64, u64),
) -> Result<Out> {
    let mut jobs: BTreeMap<String, Job> = BTreeMap::new();
    for entry in lists.iter().flat_map(|list| &list.files) {
        let new = || Job { path: entry.path.clone(), sources: Vec::new(), out: false };
        let job = jobs.entry(name_key(&entry.path)).or_insert_with(new);
        job.sources.push(entry.source.clone());
        job.out |= entry.out;
    }
    let (mut out, mut left) = (Out::default(), HashSet::new());
    let mut fail = |out: &mut Out, key: &str, path: &str, e: &Error| {
        log::warn!("{path}: {e}");
        out.failed.push((path.to_owned(), e.to_string()));
        left.insert(key.to_owned());
    };
    let total = jobs.len() as u64;
    let mut plan = Vec::new();
    for (at, (key, job)) in (0_u64..).zip(&jobs) {
        progress(at / 2, total);
        match decide(folder, job, is_own) {
            Ok(what) => plan.push((key, job, what)),
            Err(e) => fail(&mut out, key, &job.path, &e),
        }
    }
    has_room(folder, found, &plan)?;

    let mut done = Vec::new();
    for (at, (key, job, what)) in (0_u64..).zip(plan) {
        progress(u64::midpoint(total, at), total);
        match act(folder, &job.path, &what, found) {
            Ok(()) => {
                if matches!(what, What::Found) {
                    out.found.push(job.path.clone());
                }
                if !matches!(what, What::Stays) {
                    out.files += 1;
                }
                done.push((key, job));
            }
            Err(e) => fail(&mut out, key, &job.path, &e),
        }
    }
    // (noted before the first comes back: a file at such a path is the game's from then on)
    let to_restore = |job: &Job| literal(&with(&folder.join(&job.path), BACKUP)).is_file();
    if done.iter().any(|(_, job)| to_restore(job)) {
        let keys: HashSet<String> = done.iter().map(|(key, _)| (*key).clone()).collect();
        for list in &mut lists {
            if let Err(e) = list.note(&keys) {
                out.failed.push((shown(&list.path, folder), e.to_string()));
                return Ok(out);
            }
        }
    }
    for (key, job) in done {
        match restore(folder, &job.path, found) {
            Ok(Some(true)) => out.back.push(job.path.clone()),
            Ok(Some(false)) => out.found.push(format!("{}{BACKUP}", job.path)),
            Ok(None) => {}
            Err(e) => fail(&mut out, key, &job.path, &e),
        }
        tidy(&folder.join(&job.path), folder);
    }
    for list in &mut lists {
        if let Err(e) = list.keep(&left) {
            out.failed.push((shown(&list.path, folder), e.to_string()));
        }
    }
    progress(total, total);
    Ok(out)
}

fn shown(path: &Path, folder: &Path) -> String {
    path.strip_prefix(folder).unwrap_or(path).display().to_string()
}

fn has_room(folder: &Path, found: &Path, plan: &[(&String, &Job, What)]) -> Result<()> {
    use crate::user_data::placement::drive_of;
    if drive_of(folder) == drive_of(found) {
        return Ok(());
    }
    let to_found = plan.iter().filter(|(_, _, what)| matches!(what, What::Found));
    let size = |path: &Path| std::fs::metadata(literal(path)).map_or(0, |meta| meta.len());
    let needs: u64 = to_found.map(|(_, job, _)| size(&folder.join(&job.path))).sum();
    let top = found.ancestors().find(|dir| dir.is_dir()).unwrap_or(found);
    match crate::desktop::disk_space(top) {
        Some(space) if space.free < needs => {
            let (needs, free) = (needs.div_ceil(1 << 20), space.free >> 20);
            let reason =
                format!("files that only the game's folder has need {needs} MB there, and it has {free} MB free");
            Err(Error::refused("Folder", top.display().to_string(), reason))
        }
        _ => Ok(()),
    }
}

fn decide(folder: &Path, job: &Job, is_own: &dyn Fn(&str) -> bool) -> Result<What> {
    let path = folder.join(&job.path);
    let meta = files::missing_ok(std::fs::symlink_metadata(literal(&path))).map_err(io("read", &path))?;
    // (a folder of that name isn't what Vortex put there)
    let Some(meta) = meta.filter(|meta| !job.out && !meta.is_dir() && !is_folder_link(meta)) else {
        return Ok(What::Gone);
    };
    if meta.is_symlink() {
        return Ok(What::Goes); // (only the link is there)
    }
    let mut has_same = false;
    for source in &job.sources {
        has_same |= is_same(&path, source)?;
    }
    let has_backup = literal(&with(&path, BACKUP)).is_file();
    if (!has_same || !has_backup) && is_own(&job.path) {
        return Ok(What::Stays);
    }
    if has_same {
        return Ok(What::Goes);
    }
    let moved = job.sources.iter().find(|source| was_moved(&path, source));
    Ok(moved.map_or(What::Found, |source| What::Back(source.clone())))
}

#[cfg(windows)]
fn is_folder_link(meta: &std::fs::Metadata) -> bool {
    use std::os::windows::fs::FileTypeExt;
    meta.file_type().is_symlink_dir()
}
#[cfg(not(windows))]
fn is_folder_link(_: &std::fs::Metadata) -> bool {
    false
}

fn act(folder: &Path, path: &str, what: &What, found: &Path) -> Result<()> {
    let from = folder.join(path);
    match what {
        What::Gone | What::Stays => Ok(()),
        What::Goes => std::fs::remove_file(literal(&from)).map_err(io("delete", &from)),
        What::Back(source) => {
            move_file(&from, source)?;
            let mark = with(source, MOVED);
            files::missing_ok(std::fs::remove_file(literal(&mark))).map(drop).map_err(io("delete", &mark))
        }
        What::Found => move_file(&from, &found.join(path)),
    }
}

/// Brings the game's own file at `path` back (true). When one is there already, the older one goes to `found` (false).
fn restore(folder: &Path, path: &str, found: &Path) -> Result<Option<bool>> {
    let to = folder.join(path);
    let backup = with(&to, BACKUP);
    if !literal(&backup).is_file() {
        return Ok(None);
    }
    if std::fs::symlink_metadata(literal(&to)).is_ok() {
        move_file(&backup, &found.join(format!("{path}{BACKUP}")))?;
        return Ok(Some(false));
    }
    std::fs::rename(literal(&backup), literal(&to)).map_err(io("restore", &to))?;
    Ok(Some(true))
}

/// Removes the folders `path` was in that have nothing left but Vortex's marker, up to `top`.
fn tidy(path: &Path, top: &Path) {
    for dir in path.ancestors().skip(1).take_while(|dir| *dir != top && dir.starts_with(top)) {
        let Ok(entries) = std::fs::read_dir(literal(dir)) else { return };
        let there: Vec<_> = entries.flatten().map(|entry| entry.file_name()).collect();
        let is_marker = |name: &std::ffi::OsString| MARKERS.iter().any(|marker| name.eq_ignore_ascii_case(marker));
        if std::fs::symlink_metadata(literal(dir)).is_ok_and(|meta| meta.is_symlink()) || !there.iter().all(is_marker) {
            return;
        }
        for marker in there {
            if std::fs::remove_file(literal(&dir.join(marker))).is_err() {
                return;
            }
        }
        if std::fs::remove_dir(literal(dir)).is_err() {
            return;
        }
    }
}

fn with(path: &Path, ending: &str) -> PathBuf {
    let mut name = path.as_os_str().to_owned();
    name.push(ending);
    name.into()
}

fn is_missing(path: &Path) -> bool {
    matches!(std::fs::symlink_metadata(literal(path)), Err(e) if e.kind() == std::io::ErrorKind::NotFound)
}

/// Whether `source` has what `path` has, and keeps it when that one goes: a file of its own, or a hard link's other name. Not
/// one that is reached through a link, as both may be a single file then.
///
/// # Errors
///
/// `source` is there and can't be read, or the two are one file.
fn is_same(path: &Path, source: &Path) -> Result<bool> {
    let Some(meta) = files::missing_ok(std::fs::symlink_metadata(literal(source))).map_err(io("read", source))? else {
        return Ok(false);
    };
    if !meta.is_file() {
        return Ok(false);
    }
    let real = |path: &Path| std::fs::canonicalize(path).map_err(io("read", path));
    if real(path)? == real(source)? {
        let reason = "its folder is a link into Vortex's own mods folder, so there is only this one";
        return Err(Error::refused("File", source.display().to_string(), reason));
    }
    let (path, source) = (literal(path), literal(source));
    let id = crate::desktop::file_id(&source);
    Ok((id.is_some() && id == crate::desktop::file_id(&path)) || files::same_file(&path, &source))
}

fn target_of(mark: &Path) -> Option<PathBuf> {
    let mark: Value = serde_json::from_slice(&std::fs::read(literal(mark)).ok()?).ok()?;
    Some(PathBuf::from(text(&mark, &["target"])?.replace('/', "\\")))
}

/// Whether Vortex moved its `source` to `path`, and has none any more.
fn was_moved(path: &Path, source: &Path) -> bool {
    let to = target_of(&with(source, MOVED));
    is_missing(source)
        && to.is_some_and(|to| name_key(&to.display().to_string()) == name_key(&path.display().to_string()))
}

/// Whether files of the mod at `dir` are in the game's folder, where Vortex moved them, and not in `dir`.
pub fn has_moved(dir: &Path) -> Result<bool> {
    let is_out = |mark: &Path| {
        let source = mark.with_extension("");
        is_mark(mark) && is_missing(&source) && target_of(mark).is_some_and(|to| literal(&to).is_file())
    };
    Ok(files::files_in(dir)?.iter().any(|(path, _)| is_out(path)))
}

/// Whether a mod in Stroma at `dir` came in with marks in place of files, as an import did until 0.66.0.
pub fn came_in_empty(dir: &Path) -> bool {
    files::files_in(dir)
        .is_ok_and(|files| files.iter().any(|(path, _)| is_mark(path) && is_missing(&path.with_extension(""))))
}

fn is_mark(path: &Path) -> bool {
    path.to_string_lossy().to_lowercase().ends_with(MOVED)
}

#[cfg(all(test, windows))]
mod tests {
    use super::*;
    use crate::testing::files as put;

    struct Made {
        _tmp: tempfile::TempDir,
        game: PathBuf,
        staging: PathBuf,
        found: PathBuf,
    }

    /// A game with `in_game`, Vortex's mods folder with `in_staging`, and a list of `named` (path, mod) in `Data`.
    fn made(in_game: &[(&str, &str)], in_staging: &[(&str, &str)], named: &[(&str, &str)]) -> Made {
        let tmp = tempfile::tempdir().expect("a folder for the test");
        let [game, staging, found] = ["Game", "mods", "Found"].map(|name| tmp.path().join(name));
        put(&game, in_game);
        put(&staging, in_staging);
        let named: Vec<_> = named
            .iter()
            .map(|(path, source)| serde_json::json!({ "relPath": path, "source": source, "target": "", "time": 1 }))
            .collect();
        let list = serde_json::json!({ "version": 1, "instance": "i", "stagingPath": staging, "files": named });
        put(&game, &[(LIST, &list.to_string())]);
        Made { _tmp: tmp, game, staging, found }
    }

    const LIST: &str = "Data\\vortex.deployment.json";

    impl Made {
        fn out(&self) -> Out {
            self.out_but(&|_| false)
        }
        fn out_but(&self, is_own: &dyn Fn(&str) -> bool) -> Out {
            let lists = lists(&self.game).expect("its lists can be read");
            take_out(&self.game, lists, &self.found, is_own, &mut |_, _| {}).expect("there is room")
        }
        fn game(&self, path: &str) -> Option<String> {
            std::fs::read_to_string(self.game.join(path)).ok()
        }
    }

    /// Imports what a real Vortex has (its folder `STROMA_VORTEX`) into a new game at `STROMA_LIBRARY`, and takes its mods out of
    /// the game's folder it names, for a game that Stroma doesn't know.
    #[test]
    #[ignore = "takes a real Vortex's mods out"]
    fn real_vortex() {
        use crate::library::check::Judge;
        use crate::library::GameSetup;
        let var = |name: &str| PathBuf::from(std::env::var(name).unwrap());
        let game = GameSetup::at(var("STROMA_LIBRARY"));
        game.create_folders().unwrap();
        let setup = super::super::vortex::read_all(&var("STROMA_VORTEX")).unwrap().remove(0);
        let folder = setup.game_folder.clone().unwrap();
        println!("{} mods, profile {:?}, game in {}", setup.mods.len(), setup.main, folder.display());
        let turn: &'static std::sync::Mutex<()> = Box::leak(Box::default());
        let stop = std::sync::atomic::AtomicBool::new(false);
        let target = super::super::Target {
            game: &game,
            judge: Judge { plugin: None, game: Some(&folder) },
            plugin_list: Vec::new(),
            stop: &stop,
            turn: &|| turn.lock().unwrap(),
            moving: None,
        };
        let done = super::super::bring_in(&setup, &target, &[setup.main.clone().unwrap()], &mut |_, _| ()).unwrap();
        println!("{} came in, failed {:?}", done.mods.len(), done.failed);
        let named: usize = lists(&folder).unwrap().iter().map(|list| list.files.len()).sum();
        let found = var("STROMA_LIBRARY").join("Found Files");
        let out = take_out(&folder, lists(&folder).unwrap(), &found, &|_| false, &mut |_, _| ()).unwrap();
        println!(
            "{named} named, {} out, found {:?}, back {:?}, failed {:?}",
            out.files, out.found, out.back, out.failed
        );
        assert!(!super::super::vortex::is_deployed(&folder) && out.failed.is_empty() && done.failed.is_empty());
    }

    #[test]
    fn copies_and_links_go_and_the_games_own_come_back() {
        let made = made(
            &[("Data\\copy.esp", "mod"), ("Data\\copy.esp.vortex_backup", "game"), ("Data\\own.esm", "game")],
            &[("A\\copy.esp", "mod"), ("A\\meshes\\link.nif", "mesh")],
            &[("copy.esp", "A"), ("meshes\\link.nif", "A"), ("gone.esp", "A")],
        );
        std::fs::create_dir_all(made.game.join("Data\\meshes")).unwrap();
        std::fs::hard_link(made.staging.join("A\\meshes\\link.nif"), made.game.join("Data\\meshes\\link.nif")).unwrap();

        assert_eq!(made.out(), Out { files: 3, back: vec!["Data\\copy.esp".into()], ..Out::default() });
        assert_eq!(
            (made.game("Data\\copy.esp"), made.game("Data\\own.esm")),
            (Some("game".into()), Some("game".into()))
        );
        assert!(!made.game.join("Data\\meshes").exists() && !made.game.join(LIST).exists() && !made.found.exists());
        assert_eq!(std::fs::read_to_string(made.staging.join("A\\meshes\\link.nif")).unwrap(), "mesh");
        assert!(lists(&made.game).unwrap().is_empty());
    }

    #[test]
    fn what_vortex_has_no_copy_of_is_kept() {
        let made = made(
            &[("Data\\changed.ini", "mine"), ("Data\\lost.esp", "only one")],
            &[("A\\changed.ini", "mod's")],
            &[("changed.ini", "A"), ("lost.esp", "Gone")],
        );
        let out = made.out();
        assert_eq!(out.found, ["Data\\changed.ini", "Data\\lost.esp"]);
        let found = |name: &str| std::fs::read_to_string(made.found.join("Data").join(name)).unwrap();
        assert_eq!((found("changed.ini").as_str(), found("lost.esp").as_str()), ("mine", "only one"));
        assert_eq!(std::fs::read_to_string(made.staging.join("A\\changed.ini")).unwrap(), "mod's");
    }

    #[test]
    fn a_file_vortex_moved_goes_back_to_its_mod() {
        let made = made(&[("Data\\a.esp", "only one"), ("Data\\b.esp", "b")], &[], &[("a.esp", "A"), ("b.esp", "A")]);
        let mark = |target: PathBuf| serde_json::json!({ "target": target }).to_string();
        // (b's mark names another place: whose it is isn't sure)
        let marks = [
            ("A\\a.esp.vortex_lnk", mark(made.game.join("Data\\a.esp"))),
            ("A\\b.esp.vortex_lnk", mark("C:\\Elsewhere\\b.esp".into())),
        ];
        put(&made.staging, &marks.each_ref().map(|(path, content)| (*path, content.as_str())));
        assert_eq!(made.out().found, ["Data\\b.esp"]);
        assert_eq!(std::fs::read_to_string(made.staging.join("A\\a.esp")).unwrap(), "only one");
        assert!(!made.staging.join("A\\a.esp.vortex_lnk").exists());
    }

    #[test]
    fn a_file_that_cant_go_stays_in_the_list_and_the_next_run_takes_it() {
        use std::os::windows::fs::OpenOptionsExt;
        let both = [("held.dll", "A"), ("free.dll", "A")];
        let made = made(
            &[("Data\\held.dll", "h"), ("Data\\free.dll", "f")],
            &[("A\\held.dll", "h"), ("A\\free.dll", "f")],
            &both,
        );
        let held = std::fs::OpenOptions::new().read(true).share_mode(1).open(made.game.join("Data\\held.dll")).unwrap();
        let out = made.out();
        assert_eq!((out.files, out.failed.len(), out.failed[0].0.as_str()), (1, 1, "Data\\held.dll"));
        let left = lists(&made.game).unwrap();
        assert_eq!(left[0].files.iter().map(|f| f.path.as_str()).collect::<Vec<_>>(), ["Data\\held.dll"]);
        drop(held);
        assert_eq!(made.out(), Out { files: 1, ..Out::default() });
        assert!(!made.game.join(LIST).exists());
    }

    #[test]
    fn a_run_cut_short_doesnt_take_what_came_back() {
        let made = made(
            &[("Data\\a.esm", "mod's"), ("Data\\a.esm.vortex_backup", "game's")],
            &[("A\\a.esm", "mod's")],
            &[("a.esm", "A"), ("a.esm", "A")],
        );
        let mut lists = lists(&made.game).unwrap();
        // (as a run leaves it that ends right after the file came back, before the list goes)
        std::fs::remove_file(made.game.join("Data\\a.esm")).unwrap();
        lists[0].note(&HashSet::from([name_key("Data\\a.esm")])).unwrap();
        std::fs::rename(made.game.join("Data\\a.esm.vortex_backup"), made.game.join("Data\\a.esm")).unwrap();
        assert_eq!(made.out(), Out { files: 1, ..Out::default() });
        assert_eq!(made.game("Data\\a.esm").as_deref(), Some("game's"));
        assert!(!made.game.join(LIST).exists() && !made.found.exists());
    }

    #[test]
    fn a_path_named_twice_is_taken_once() {
        let made = made(
            &[("Data\\x.ini", "mine"), ("Data\\x.ini.vortex_backup", "game's")],
            &[("A\\x.ini", "a"), ("B\\x.ini", "b")],
            &[("x.ini", "A"), ("X.ini", "B")],
        );
        let out = made.out();
        assert_eq!((out.found.len(), out.back.len()), (1, 1));
        assert_eq!(std::fs::read_to_string(made.found.join("Data\\x.ini")).unwrap(), "mine");
        assert_eq!(made.game("Data\\x.ini").as_deref(), Some("game's"));
    }

    #[test]
    fn a_file_steam_updated_since_stays_and_its_old_one_is_kept() {
        let made = made(
            &[("Data\\0.paz", "new"), ("Data\\0.paz.vortex_backup", "old")],
            &[("A\\0.paz", "mod's")],
            &[("0.paz", "A")],
        );
        let out = made.out_but(&|path| path == "Data\\0.paz");
        assert_eq!(out.found, ["Data\\0.paz.vortex_backup"]);
        assert_eq!(made.game("Data\\0.paz").as_deref(), Some("new"));
        assert_eq!(std::fs::read_to_string(made.found.join("Data\\0.paz.vortex_backup")).unwrap(), "old");
    }

    #[test]
    fn folders_that_are_links_keep_their_files() {
        let link = |from: &Path, to: &Path| {
            let made =
                std::process::Command::new("cmd").args(["/C", "mklink", "/J"]).arg(from).arg(to).output().unwrap();
            assert!(made.status.success());
        };
        let made = made(
            &[],
            &[("A\\tex\\t.dds", "only one"), ("A\\m.esp", "m")],
            &[("tex\\t.dds", "A"), ("mods\\m.esp", "B")],
        );
        put(&made.staging, &[("B\\mods\\m.esp", "m")]);
        let big = made.found.with_file_name("Big");
        put(&big, &[("m.esp", "m")]);
        link(&made.game.join("Data\\tex"), &made.staging.join("A\\tex"));
        link(&made.game.join("Data\\mods"), &big);
        let out = made.out();
        assert_eq!((out.files, out.failed.len()), (1, 1), "{:?}", out.failed);
        assert_eq!(std::fs::read_to_string(made.staging.join("A\\tex\\t.dds")).unwrap(), "only one");
        assert!(made.game.join("Data\\mods").exists() && !big.join("m.esp").exists(), "the link stays");
    }

    #[test]
    fn folders_vortex_made_go_and_lists_are_found_wherever_they_are() {
        let made = made(
            &[
                ("Data\\meshes\\a\\m.nif", "m"),
                ("Data\\meshes\\a\\__folder_managed_by_vortex", ""),
                ("Data\\ x.ini", "mod's"),
                ("Data\\x.ini", "game's"),
            ],
            &[("A\\meshes\\a\\m.nif", "m"), ("A\\ x.ini", "mod's"), ("P\\p.pak", "p")],
            &[("meshes\\a\\m.nif", "A"), (" x.ini", "A")],
        );
        let deep = serde_json::json!({ "stagingPath": made.staging, "files": [{ "relPath": "p.pak", "source": "P" }] });
        put(
            &made.game,
            &[
                ("Content\\Paks\\~mods\\p.pak", "p"),
                ("Content\\Paks\\~mods\\vortex.deployment.pak.json", &deep.to_string()),
            ],
        );
        assert_eq!(made.out(), Out { files: 3, ..Out::default() });
        let left: Vec<_> =
            files::files_in(&made.game).unwrap().into_iter().map(|(path, _)| shown(&path, &made.game)).collect();
        assert_eq!(left, ["Data\\x.ini"]);
        assert_eq!(made.game("Data\\x.ini").as_deref(), Some("game's"));
        assert!(!made.game.join("Data\\meshes").exists());
    }

    #[test]
    fn a_folder_of_a_files_name_stays() {
        let made = made(&[("Data\\tools\\t.exe", "t")], &[("A\\tools", "file")], &[("tools", "A")]);
        assert_eq!(made.out(), Out { files: 1, ..Out::default() });
        assert_eq!(made.game("Data\\tools\\t.exe").as_deref(), Some("t"));
    }

    #[test]
    fn a_list_that_cant_be_trusted_stops_it_before_anything_goes() {
        let made =
            made(&[("Data\\a.esp", "a"), ("secret.txt", "s")], &[], &[("a.esp", "A"), ("..\\..\\secret.txt", "A")]);
        assert!(lists(&made.game).is_err(), "a path out of the folder");
        put(&made.game, &[(LIST, "{ half")]);
        assert!(lists(&made.game).is_err(), "broken");
        let named = |path: &str, staging: &Path| {
            serde_json::json!({ "stagingPath": staging, "files": [{ "relPath": path, "source": "A" }] }).to_string()
        };
        put(&made.game, &[(LIST, &named(".", &made.staging))]);
        assert!(lists(&made.game).is_err(), "the folder itself");
        put(&made.game, &[(LIST, &named("a.esp", &made.staging.join("gone")))]);
        assert!(lists(&made.game).is_err(), "Vortex's mods folder isn't there");
        assert_eq!(made.game("Data\\a.esp").as_deref(), Some("a"));
    }
}
