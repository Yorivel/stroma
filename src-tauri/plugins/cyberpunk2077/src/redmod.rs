//! Cyberpunk's `REDmod`s: folders in the game's `mods\` with an `info.json`. The game loads them only once its own tool
//! (`tools\redmod\bin\redMod.exe`, the free `REDmod` DLC) has put them together in `r6\cache\modded`, and only when it is
//! started with `-modded` (#95).
//!
//! - The tool never works in the game's folder. It gets a folder of its own ([`stage`]) with what it reads of the game and
//!   the enabled `REDmod`s, as hard links; what it makes there becomes the plugin's made files.
//! - The mod list decides. The tool refuses all mods when two have the same script or tweak file, so only the one lower in the
//!   list brings it.
//! - One mod's mistake isn't the others': the tool deletes everything when a mod can't be deployed, so that one is left out,
//!   named, and the rest deployed again.
//! - Redscript's mods play on: the game doesn't start redscript's compiler when it finds scripts in `r6\cache\modded`, so they
//!   are only put there when a `REDmod` has some. Beside those it takes `RED4ext`, which starts the compiler itself.
//! - What was made is kept by what it was made from (`Generated\REDmod\<key>\`): the same mods, order and game take no time,
//!   for the main profile's and the launched one's files alike.

use std::collections::hash_map::DefaultHasher;
use std::collections::{BTreeMap, BTreeSet, HashMap};
use std::hash::{Hash, Hasher};
use std::io::{BufRead, BufReader, Read};
use std::os::windows::process::CommandExt;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::sync::mpsc::{channel, RecvTimeoutError};
use std::sync::{Mutex, MutexGuard, TryLockError};
use std::time::{Duration, SystemTime};

use stroma_game_api::{io, subfolders, Content, Made, Making, ModFile, Progress, Result};

/// The tool, in the game's folder.
pub const TOOL: &str = r"tools\redmod\bin\redMod.exe";
/// What the tool reads of the game: single files, and folders with all in them.
const READS: [&str; 3] = [r"r6\cache\final.redscripts", r"r6\cache\tweakdb.bin", r"r6\cache\tweakdb_ep1.bin"];
const READS_ALL_OF: [&str; 2] = [r"tools\redmod\scripts", r"tools\redmod\tweaks"];
/// Redscript's compiler, and what starts it with the game also beside scripts of `REDmod`s.
const REDSCRIPT: &str = r"engine\tools\scc.exe";
const RED4EXT: &str = r"red4ext\RED4ext.dll";
/// The types the scripts are compiled against.
const TYPES: &str = r"tools\redmod\metadata.json";
/// Where the tool puts what it makes, and the game looks for it.
const MADE_IN: &str = r"r6\cache\modded";
/// The game's scripts, in its cache and among what the tool makes.
const SCRIPTS: &str = "final.redscripts";
/// The argument the game loads its `REDmod`s with.
pub const ARGUMENT: &str = "-modded";
/// What the user sees while the tool works.
const DEPLOYING: &str = "Deploying REDmods";
/// Beside what was made: what couldn't be, a line each.
const NOTES: &str = "Left out.txt";
/// How many sets of made files are kept: the main profile's and the launched one's.
const KEPT: usize = 2;
/// Changes when this module makes something else of the same mods.
const VERSION: u32 = 2;
/// The mod on Nexus Mods that corrects the DLC's scripts.
const SCRIPT_FIX: &str = "\"REDmod 2.5 Deploy Fix\" on Nexus Mods (mod 36429)";
/// `CREATE_NO_WINDOW`: the tool is a console program.
const NO_WINDOW: u32 = 0x0800_0000;

/// One deploy at a time: the main profile's and the launched one's may be asked for together, and are often the same.
static ONE_AT_A_TIME: Mutex<()> = Mutex::new(());

/// A `REDmod`.
#[derive(Debug, Clone)]
struct Redmod {
    /// Its folder in `mods\`, which is its name for the tool and the game.
    folder: String,
    /// The mod in Stroma it is from.
    from: String,
    /// That mod's place in the mod list.
    order: usize,
    /// The places of the mods the user's rules let it win over, wherever they are in the list.
    over: Vec<usize>,
    /// Its files, by their paths in its folder.
    files: Vec<(String, PathBuf)>,
}

impl Redmod {
    /// Whether it has files in its folder `kind` (`scripts`).
    fn has(&self, kind: &str) -> bool {
        self.files.iter().any(|(path, _)| is_in(path, kind))
    }
}

/// Whether `path` is in `folder`, letters' case aside.
fn is_in(path: &str, folder: &str) -> bool {
    stroma_game_api::is_under(path, folder)
}

/// The enabled mods' `REDmod`s deployed: the files the game reads, and the argument it reads them with. Nothing without any.
///
/// # Errors
/// A file can't be read or written, or the user stopped it.
pub fn make(game: &Path, files: &[ModFile], into: &Path, progress: Progress) -> Result<Making> {
    let mut mods = redmods(files);
    if mods.is_empty() {
        return Ok(Making::default());
    }
    mods.extend(in_the_game(game, &mods)?);
    mods.sort_by(|a, b| (a.order, &a.folder).cmp(&(b.order, &b.folder)));
    by_the_rules(&mut mods);
    if !game.join(TOOL).is_file() {
        let note = format!(
            "{}: not loaded. REDmods need the free \"REDmod\" DLC: install it in Steam (the game's properties, DLC).",
            names(&mods)
        );
        return Ok(Making { notes: vec![note], ..Making::default() });
    }
    let changed: Vec<&ModFile> = files.iter().filter(|f| READS_ALL_OF.iter().any(|dir| is_in(f.path, dir))).collect();
    let key = key(game, &mods, &changed)?;
    let kept = into.with_file_name("REDmod");
    let made = kept.join(&key);
    let _turn = turn(progress)?;
    if !made.join(NOTES).is_file() {
        clear_away(&kept);
        if let Some(failed) = deploy(game, mods.clone(), &changed, &made, progress)? {
            return Ok(Making { notes: vec![failed], ..Making::default() });
        }
    }
    let notes = std::fs::read_to_string(made.join(NOTES)).map_err(io("read", made.join(NOTES)))?;
    // (its time says when it was last used: `forget_old`)
    let _ = std::fs::write(made.join(NOTES), &notes);
    forget_old(&kept, &key);
    let from: Vec<String> =
        READS.iter().copied().chain([TOOL]).filter(|p| game.join(p).is_file()).map(str::to_owned).collect();
    let file = |entry: std::io::Result<std::fs::DirEntry>| {
        let entry = entry.map_err(io("read", &made))?;
        let name = entry.file_name().to_string_lossy().into_owned();
        Ok((name != NOTES).then(|| Made {
            path: format!("{MADE_IN}\\{name}"),
            content: Content::Same(entry.path()),
            from: from.clone(),
        }))
    };
    let made = std::fs::read_dir(&made).map_err(io("read", &made))?.filter_map(|e| file(e).transpose());
    let made = made.collect::<Result<Vec<_>>>()?;
    let arguments = if made.is_empty() { Vec::new() } else { vec![ARGUMENT] };
    let mut notes: Vec<String> = notes.lines().map(str::to_owned).collect();
    let is_there = |path: &str| files.iter().any(|f| f.path.eq_ignore_ascii_case(path)) || game.join(path).is_file();
    if made.iter().any(|m| m.path.ends_with(SCRIPTS)) && is_there(REDSCRIPT) && !is_there(RED4EXT) {
        let with: Vec<Redmod> = mods.into_iter().filter(|m| m.has("scripts")).collect();
        notes.push(format!(
            "redscript: its mods don't play while a REDmod with scripts is on ({}). With RED4ext both do.",
            names(&with)
        ));
    }
    Ok(Making { made, arguments, notes, ..Making::default() })
}

/// Waits until no other deploy is at work. Err: the user stopped it.
fn turn(progress: Progress) -> Result<MutexGuard<'static, ()>> {
    loop {
        match ONE_AT_A_TIME.try_lock() {
            Ok(turn) => return Ok(turn),
            Err(TryLockError::Poisoned(turn)) => return Ok(turn.into_inner()),
            Err(TryLockError::WouldBlock) => {
                progress(0.0, DEPLOYING)?;
                std::thread::sleep(Duration::from_millis(100));
            }
        }
    }
}

/// Moves each of `mods` (the mod list's order, the last wins) that a rule lets win over later ones to after the last of them.
fn by_the_rules(mods: &mut [Redmod]) {
    let wins = |a: &Redmod, b: &Redmod| a.over.contains(&b.order) && !b.over.contains(&a.order);
    // (as often as there are mods: rules that go in a circle would never end)
    for _ in 0..mods.len() {
        let next = (0..mods.len()).find_map(|at| {
            (at + 1..mods.len()).rev().find(|&later| wins(&mods[at], &mods[later])).map(|later| (at, later))
        });
        let Some((at, later)) = next else { return };
        mods[at..=later].rotate_left(1);
    }
}

/// The mods' names, for people.
fn names(mods: &[Redmod]) -> String {
    let mut each: Vec<&str> = mods.iter().map(|m| m.from.as_str()).collect();
    each.dedup();
    each.join(", ")
}

/// The `REDmod`s among the mods' `files`: each folder in `mods\` with an `info.json`.
fn redmods(files: &[ModFile]) -> Vec<Redmod> {
    let mut found: BTreeMap<String, Redmod> = BTreeMap::new();
    for file in files.iter().filter(|f| is_in(f.path, "mods")) {
        let Some((folder, path)) = file.path["mods\\".len()..].split_once('\\') else { continue };
        let redmod = found.entry(folder.to_lowercase()).or_insert_with(|| Redmod {
            folder: folder.to_owned(),
            from: String::new(),
            order: 0,
            over: Vec::new(),
            files: Vec::new(),
        });
        redmod.files.push((path.to_owned(), file.source().to_owned()));
        let winner = &file.copies[file.copies.len() - 1];
        if path.eq_ignore_ascii_case("info.json") {
            (redmod.order, redmod.from) = (winner.order + 1, winner.from.to_owned());
            redmod.over = winner.over.iter().map(|order| order + 1).collect();
            folder.clone_into(&mut redmod.folder);
        }
    }
    found.into_values().filter(|m| !m.from.is_empty()).collect()
}

/// The `REDmod`s that lie in the game's own folder, put there without Stroma: deployed too, below the mod list's, as the
/// game wouldn't load them otherwise. Not those the mod list has as well.
fn in_the_game(game: &Path, listed: &[Redmod]) -> Result<Vec<Redmod>> {
    let mut found = Vec::new();
    for folder in subfolders(&game.join("mods"))? {
        let dir = game.join("mods").join(&folder);
        if dir.join("info.json").is_file() && !listed.iter().any(|m| m.folder.to_lowercase() == folder.to_lowercase()) {
            let files = files_in(&dir)?.into_iter().map(|path| (path.clone(), dir.join(&path))).collect();
            found.push(Redmod {
                from: format!("{folder} (in the game's folder)"),
                folder,
                order: 0,
                over: Vec::new(),
                files,
            });
        }
    }
    Ok(found)
}

/// The files in `dir` and its folders, by their paths in it, sorted; none when it is missing.
fn files_in(dir: &Path) -> Result<Vec<String>> {
    let (mut files, mut folders) = (Vec::new(), vec![String::new()]);
    while let Some(folder) = folders.pop() {
        let here = dir.join(&folder);
        let entries = match std::fs::read_dir(&here) {
            Ok(entries) => entries,
            Err(e) if e.kind() == std::io::ErrorKind::NotFound && folder.is_empty() => break,
            Err(e) => return Err(io("read", here)(e)),
        };
        for entry in entries {
            let entry = entry.map_err(io("read", &here))?;
            let name = entry.file_name().to_string_lossy().into_owned();
            let path = if folder.is_empty() { name } else { format!("{folder}\\{name}") };
            if entry.file_type().map_err(io("read", entry.path()))?.is_dir() {
                folders.push(path);
            } else {
                files.push(path);
            }
        }
    }
    files.sort_unstable();
    Ok(files)
}

/// What is made of `mods` with the game as it is, in short: the name of its folder.
fn key(game: &Path, mods: &[Redmod], changed: &[&ModFile]) -> Result<String> {
    let mut hash = DefaultHasher::new();
    let stamp = |path: &Path, hash: &mut DefaultHasher| -> Result<()> {
        let meta = std::fs::metadata(path).map_err(io("read", path))?;
        meta.len().hash(hash);
        meta.modified().ok().hash(hash);
        Ok(())
    };
    VERSION.hash(&mut hash);
    for path in READS.iter().chain([&TOOL, &TYPES]) {
        let file = game.join(path);
        file.is_file().hash(&mut hash);
        if file.is_file() {
            stamp(&file, &mut hash)?;
        }
    }
    for dir in READS_ALL_OF {
        for path in files_in(&game.join(dir))? {
            path.hash(&mut hash);
            stamp(&game.join(dir).join(&path), &mut hash)?;
        }
    }
    for file in changed {
        file.path.hash(&mut hash);
        stamp(file.source(), &mut hash)?;
    }
    for redmod in mods {
        (&redmod.folder, &redmod.from, redmod.files.len()).hash(&mut hash);
        for (path, source) in &redmod.files {
            path.hash(&mut hash);
            stamp(source, &mut hash)?;
        }
    }
    Ok(format!("{:016x}", hash.finish()))
}

/// Deploys `mods` (the highest in the list first) into the folder `made`, there once all is in it. A mod that can't be is
/// left out and noted. When the tool fails without a word on what is wrong (out of memory, ended from outside), nothing is
/// kept, so the next launch tries again: the answer is that, in words for the user.
fn deploy(
    game: &Path,
    mut mods: Vec<Redmod>,
    changed: &[&ModFile],
    made: &Path,
    progress: Progress,
) -> Result<Option<String>> {
    let work = Work::new(made)?;
    let mut notes = Vec::new();
    while !mods.is_empty() {
        let stage = work.0.join("Stage");
        remove(&stage)?;
        self::stage(game, &mods, changed, &stage)?;
        let said = run(game, &stage, progress)?;
        let Err(said) = said else {
            if !mods.iter().any(|m| m.has("scripts")) {
                // (the game's own, unchanged)
                let scripts = stage.join(MADE_IN).join(SCRIPTS);
                if scripts.is_file() {
                    std::fs::remove_file(&scripts).map_err(io("remove", &scripts))?;
                }
            }
            std::fs::rename(stage.join(MADE_IN), work.0.join("Made")).map_err(io("move", stage.join(MADE_IN)))?;
            break;
        };
        let Some(blamed) = blamed(&mods, &said) else {
            let last = said.lines().rfind(|line| !line.trim().is_empty()).unwrap_or_default();
            let names = names(&mods);
            return Ok(Some(format!("{names}: not loaded this time. The game's REDmod tool failed: {}", last.trim())));
        };
        for (at, why) in blamed.into_iter().rev() {
            notes.push(format!("{}: not loaded. {why}", mods.remove(at).from));
        }
    }
    let done = work.0.join("Made");
    std::fs::create_dir_all(&done).map_err(io("create", &done))?;
    std::fs::write(done.join(NOTES), notes.join("\n")).map_err(io("write", done.join(NOTES)))?;
    remove(made)?;
    std::fs::rename(&done, made).map_err(io("move", &done))?;
    Ok(None)
}

/// A folder to work in beside the made files', gone when the work ends, however it does.
struct Work(PathBuf);

impl Work {
    fn new(made: &Path) -> Result<Self> {
        let dir = made.with_extension(format!("{}.work", std::process::id()));
        remove(&dir)?;
        std::fs::create_dir_all(&dir).map_err(io("create", &dir))?;
        Ok(Self(dir))
    }
}

impl Drop for Work {
    fn drop(&mut self) {
        let _ = remove(&self.0);
    }
}

/// Removes the folder `dir`, if it is there.
fn remove(dir: &Path) -> Result<()> {
    match std::fs::remove_dir_all(dir) {
        Err(e) if e.kind() != std::io::ErrorKind::NotFound => Err(io("remove", dir)(e)),
        _ => Ok(()),
    }
}

/// Removes what work that was cut short (a power cut) left in `kept`; not what another Stroma may be at.
fn clear_away(kept: &Path) {
    let day = Duration::from_hours(24);
    for name in subfolders(kept).unwrap_or_default() {
        let dir = kept.join(&name);
        let age = std::fs::metadata(&dir).and_then(|m| m.modified()).ok().and_then(|at| at.elapsed().ok());
        if dir.extension().is_some_and(|e| e == "work") && age.is_some_and(|age| age > day) {
            let _ = remove(&dir);
        }
    }
}

/// Removes the made files not used lately: all but the last [`KEPT`], `key`'s among them. (Stroma's files of the profiles
/// are hard links to them: those stay.)
fn forget_old(kept: &Path, key: &str) {
    let used = |name: &String| std::fs::metadata(kept.join(name).join(NOTES)).and_then(|m| m.modified()).ok();
    let mut sets: Vec<(SystemTime, String)> = subfolders(kept)
        .unwrap_or_default()
        .into_iter()
        .filter(|name| name != key)
        .filter_map(|name| Some((used(&name)?, name)))
        .collect();
    sets.sort_unstable_by(|a, b| b.cmp(a));
    for (_, name) in sets.iter().skip(KEPT - 1) {
        let _ = remove(&kept.join(name));
    }
}

/// `from` at `to` as well, without a copy where the drive allows it.
fn link(from: &Path, to: &Path) -> Result<()> {
    let dir = to.parent().unwrap_or(to);
    std::fs::create_dir_all(dir).map_err(io("create", dir))?;
    std::fs::hard_link(from, to).or_else(|_| std::fs::copy(from, to).map(drop)).map_err(io("copy", from))
}

/// Lays out in `stage` what the tool reads, as it is in the game's folder: the game's own scripts and data (with the mods'
/// `changed` files in their place, as mods that correct the DLC's scripts bring them), `mods`, and the list of them.
fn stage(game: &Path, mods: &[Redmod], changed: &[&ModFile], stage: &Path) -> Result<()> {
    // (the tool can't put tweaks there unless the folder exists)
    let modded = stage.join(MADE_IN);
    std::fs::create_dir_all(&modded).map_err(io("create", &modded))?;
    let temp = stage.join("temp");
    std::fs::create_dir_all(&temp).map_err(io("create", &temp))?;
    for path in READS.iter().filter(|path| game.join(path).is_file()) {
        link(&game.join(path), &stage.join(path))?;
    }
    let replaced: BTreeSet<String> = changed.iter().map(|f| f.path.to_lowercase()).collect();
    for dir in READS_ALL_OF {
        for path in files_in(&game.join(dir))? {
            let path = format!("{dir}\\{path}");
            if !replaced.contains(&path.to_lowercase()) {
                link(&game.join(&path), &stage.join(&path))?;
            }
        }
    }
    for file in changed {
        link(file.source(), &stage.join(file.path))?;
    }
    // (two mods' files of one name: the tool would refuse them all)
    let is_shared = |path: &str| is_in(path, "scripts") || is_in(path, "tweaks");
    let mut winner = HashMap::new();
    for (at, redmod) in mods.iter().enumerate() {
        winner
            .extend(redmod.files.iter().filter(|(path, _)| is_shared(path)).map(|(path, _)| (path.to_lowercase(), at)));
    }
    for (at, redmod) in mods.iter().enumerate() {
        let dir = stage.join("mods").join(&redmod.folder);
        for (path, source) in &redmod.files {
            if winner.get(&path.to_lowercase()).is_none_or(|&winner| winner == at) {
                link(source, &dir.join(path))?;
            }
        }
    }
    let mut list = String::new();
    for redmod in in_the_tools_order(mods) {
        list.push_str(&redmod.folder);
        list.push_str("\r\n");
    }
    let file = stage.join("list.txt");
    std::fs::write(&file, list).map_err(io("write", &file))
}

/// `mods` as the tool and the game take them: what is first wins, so the last of the mod list comes first.
fn in_the_tools_order(mods: &[Redmod]) -> impl Iterator<Item = &Redmod> {
    mods.iter().rev()
}

/// Runs the tool in `stage`. Err: what it said, when it failed.
fn run(game: &Path, stage: &Path, progress: Progress) -> Result<std::result::Result<(), String>> {
    let tool = game.join(TOOL);
    let argument = |name: &str, path: &Path| {
        let mut argument = std::ffi::OsString::from(name);
        argument.push(path);
        argument
    };
    // (its folder is `.`: given a path with letters outside ASCII, the tool takes the game's folder instead)
    let mut child = Command::new(&tool)
        .args(["deploy", "-root=.", "-reportProgress"])
        .arg(argument("-rttiSchemaPath=", &game.join(TYPES)))
        .arg(argument("-modlist=", &stage.join("list.txt")))
        .current_dir(stage)
        .env("TEMP", stage.join("temp"))
        .env("TMP", stage.join("temp"))
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .creation_flags(NO_WINDOW)
        .spawn()
        .map_err(io("start", &tool))?;
    let (lines, heard) = channel();
    let listen = |from: Option<Box<dyn Read + Send>>| {
        let lines = lines.clone();
        std::thread::spawn(move || {
            for line in
                from.into_iter().flat_map(|from| BufReader::new(from).split(b'\n')).map_while(std::io::Result::ok)
            {
                let _ = lines.send(String::from_utf8_lossy(&line).trim_end().to_owned());
            }
        });
    };
    listen(child.stdout.take().map(|out| Box::new(out) as Box<dyn Read + Send>));
    listen(child.stderr.take().map(|out| Box::new(out) as Box<dyn Read + Send>));
    drop(lines);
    let (mut said, mut done) = (String::new(), 0.0);
    loop {
        match heard.recv_timeout(Duration::from_millis(200)) {
            Ok(line) => {
                done = how_far(&line).unwrap_or(done);
                said.push_str(&line);
                said.push('\n');
            }
            Err(RecvTimeoutError::Timeout) => {}
            Err(RecvTimeoutError::Disconnected) => break,
        }
        if let Err(stopped) = progress(done, DEPLOYING) {
            let _ = child.kill();
            let _ = child.wait();
            return Err(stopped);
        }
    }
    let ended = child.wait().map_err(io("wait for", &tool))?;
    // (all of it or nothing: the game would crash on a file half written)
    let is_made = stage.join(MADE_IN).join("mods.json").is_file();
    if ended.success() && is_made {
        return Ok(Ok(()));
    }
    if said.trim().is_empty() {
        said = format!("redMod.exe ended with {ended}");
    }
    Ok(Err(said))
}

/// How far the tool is, when `line` says so (`[DEPLOY] Stage 3/10 - TweakDB Compilation`).
fn how_far(line: &str) -> Option<f32> {
    let (done, all) = line.split_once("] Stage ")?.1.split(' ').next()?.split_once('/')?;
    let (done, all): (f32, f32) = (done.parse().ok()?, all.parse().ok()?);
    (all > 0.0).then(|| ((done - 1.0) / all).clamp(0.0, 1.0))
}

/// Which of `mods` (their places in it, in order) the tool failed for, as it `said`, and why, in words for the user.
/// None when it doesn't tell; never an empty list.
fn blamed(mods: &[Redmod], said: &str) -> Option<Vec<(usize, String)>> {
    let errors: Vec<&str> = said.lines().filter(|l| !l.contains("][Info]") && !l.contains("][Warning]")).collect();
    let lower = errors.join("\n").to_lowercase();
    // (its own words, without its time stamp and where the file lay)
    let plain = |line: &str| line.rsplit("[Error]").next().unwrap_or(line).trim().to_owned();
    // (each error is the file's path, then what is wrong in it, a line each)
    let of_file = |line: &str| {
        let line = line.to_lowercase();
        mods.iter().position(|m| line.contains(&format!("\\mods\\{}\\", m.folder.to_lowercase())))
    };
    let mut named: BTreeMap<usize, (String, Vec<String>)> = BTreeMap::new();
    let mut at = None;
    for line in &errors {
        if let Some(of) = of_file(line) {
            let its = format!("\\mods\\{}\\", mods[of].folder);
            let from = line.to_lowercase().find(&its.to_lowercase()).map_or(0, |from| from + its.len());
            named.entry(of).or_insert_with(|| {
                (line.get(from..).unwrap_or_default().trim_end_matches([':', '\'']).to_owned(), Vec::new())
            });
            at = Some(of);
        } else if let Some((_, wrong)) = at.and_then(|of| named.get_mut(&of)) {
            wrong.push(plain(line));
        }
    }
    let twice = |wrong: &[String]| wrong.iter().any(|l| l.contains("Duplicated"));
    // (what is in there twice may be another mod's: only the lowest of those goes, and the rest are tried again. A mod with
    // a mistake of its own goes first, as the tool doesn't look at the others' then)
    let own: Vec<usize> = named.iter().filter(|(_, (_, wrong))| !twice(wrong)).map(|(&of, _)| of).collect();
    let which = if own.is_empty() { named.keys().next().copied().into_iter().collect() } else { own };
    if !which.is_empty() {
        let why = |of: usize| {
            let (file, wrong) = &named[&of];
            format!(
                "The game's REDmod tool stopped at its {file}: {}",
                wrong.iter().find(|l| l.starts_with("Line ")).or(wrong.first()).map_or("", String::as_str)
            )
        };
        return Some(which.into_iter().map(|of| (of, why(of))).collect());
    }
    let of_kind = |kind: &str| (0..mods.len()).filter(|&at| mods[at].has(kind)).collect::<Vec<_>>();
    let last = errors.iter().map(|l| plain(l)).find(|l| !l.is_empty()).unwrap_or_default();
    let (which, why) = if lower.contains("imported classes") || lower.contains("inkcompoundref") {
        let why = format!(
            "It has scripts, and the REDmod DLC's own scripts can't be compiled since version 2.5 of the game: \
             {SCRIPT_FIX} corrects them."
        );
        (of_kind("scripts"), why)
    } else if lower.contains("script compilation has failed") {
        (of_kind("scripts"), format!("The game's REDmod tool couldn't compile the scripts: {last}"))
    } else if lower.contains("tweakdb compilation has failed") {
        (of_kind("tweaks"), format!("The game's REDmod tool couldn't compile the tweaks: {last}"))
    } else {
        return None;
    };
    (!which.is_empty()).then(|| which.into_iter().map(|at| (at, why.clone())).collect())
}

#[cfg(test)]
mod tests {
    use super::*;
    use stroma_game_api::ModCopy;

    fn write(dir: &Path, files: &[(&str, &str)]) {
        for (path, text) in files {
            let path = dir.join(path);
            std::fs::create_dir_all(path.parent().unwrap()).unwrap();
            std::fs::write(path, text).unwrap();
        }
    }

    /// A path and each mod's file there.
    type Given = (String, Vec<(usize, &'static str, PathBuf)>);

    /// What Stroma gives for the mods in `dir` (their names in the mod list's order).
    fn given(dir: &Path, mods: &[&'static str]) -> Vec<Given> {
        let mut paths: BTreeMap<String, Vec<(usize, &'static str, PathBuf)>> = BTreeMap::new();
        for (order, name) in mods.iter().copied().enumerate() {
            for path in files_in(&dir.join(name)).unwrap() {
                let source = dir.join(name).join(&path);
                paths.entry(path).or_default().push((order, name, source));
            }
        }
        paths.into_iter().collect()
    }

    fn files(given: &[Given]) -> Vec<ModFile<'_>> {
        let copy = |(order, from, source): &(usize, &'static str, PathBuf)| ModCopy {
            order: *order,
            from,
            source: source.clone(),
            over: &[],
        };
        given.iter().map(|(path, copies)| ModFile { path, copies: copies.iter().map(copy).collect() }).collect()
    }

    fn redmod(folder: &str, order: usize, paths: &[&str]) -> Redmod {
        let files = paths.iter().map(|p| ((*p).to_owned(), PathBuf::new())).collect();
        Redmod { folder: folder.into(), from: format!("{folder} mod"), order, over: Vec::new(), files }
    }

    const GAME: [(&str, &str); 6] = [
        (r"r6\cache\final.redscripts", "scripts"),
        (r"r6\cache\tweakdb.bin", "tweaks"),
        (r"tools\redmod\metadata.json", "{}"),
        (r"tools\redmod\scripts\a.script", "the DLC's"),
        (r"tools\redmod\tweaks\a.tweak", "the DLC's"),
        (r"mods\By Hand\info.json", "{}"),
    ];

    #[test]
    fn redmods_are_folders_in_mods_with_an_info_json() {
        let tmp = tempfile::tempdir().unwrap();
        write(
            tmp.path(),
            &[
                (r"One\mods\Sounds\info.json", "{}"),
                (r"One\mods\Sounds\customSounds\a.wav", ""),
                (r"One\mods\No Info\a.archive", ""),
                (r"One\archive\pc\mod\a.archive", ""),
                (r"Two\Mods\SOUNDS\customsounds\a.wav", "its own"),
            ],
        );
        let given = given(tmp.path(), &["One", "Two"]);
        let found = redmods(&files(&given));
        assert_eq!(found.iter().map(|m| (m.folder.as_str(), m.from.as_str())).collect::<Vec<_>>(), [("Sounds", "One")]);
    }

    #[test]
    fn no_redmod_makes_nothing_and_without_the_dlc_it_is_said() {
        let tmp = tempfile::tempdir().unwrap();
        let (game, into) = (tmp.path().join("Game"), tmp.path().join("Generated\\Files"));
        write(tmp.path(), &[(r"Mods\One\bin\x64\a.dll", ""), (r"Mods\Two\mods\Two\info.json", "{}")]);
        let made = |mods: &[&'static str]| {
            let given = given(&tmp.path().join("Mods"), mods);
            make(&game, &files(&given), &into, &|_, _| Ok(())).unwrap()
        };
        assert_eq!(made(&["One"]), Making::default());
        let without = made(&["One", "Two"]);
        assert!(without.made.is_empty() && without.arguments.is_empty());
        assert!(without.notes[0].starts_with("Two: not loaded.") && without.notes[0].contains("DLC"), "{without:?}");
    }

    #[test]
    fn the_stage_has_one_of_each_file_and_the_list_from_the_last_up() {
        let tmp = tempfile::tempdir().unwrap();
        let game = tmp.path().join("Game");
        write(&game, &GAME);
        write(
            &tmp.path().join("Mods"),
            &[
                (r"Low\mods\Low\info.json", "{}"),
                (r"Low\mods\Low\tweaks\same.tweak", "low"),
                (r"Low\mods\Low\tweaks\own.tweak", "low"),
                (r"Low\mods\Low\archives\same.archive", "low"),
                (r"High\mods\Høgh\info.json", "{}"),
                (r"High\mods\Høgh\tweaks\Same.tweak", "high"),
                (r"High\mods\Høgh\archives\same.archive", "high"),
                (r"High\tools\redmod\scripts\A.script", "corrected"),
            ],
        );
        let given = given(&tmp.path().join("Mods"), &["Low", "High"]);
        let files = files(&given);
        let mut mods = redmods(&files);
        mods.extend(in_the_game(&game, &mods).unwrap());
        mods.sort_by_key(|m| m.order);
        let changed: Vec<&ModFile> = files.iter().filter(|f| is_in(f.path, "tools")).collect();
        let stage = tmp.path().join("Stage");
        super::stage(&game, &mods, &changed, &stage).unwrap();
        let read = |path: &str| std::fs::read_to_string(stage.join(path)).ok();
        assert_eq!(read("list.txt").unwrap(), "Høgh\r\nLow\r\nBy Hand\r\n");
        assert_eq!(read(r"mods\Low\tweaks\same.tweak"), None, "the tool refuses all when two have it");
        assert_eq!(read(r"mods\Høgh\tweaks\Same.tweak").unwrap(), "high");
        assert_eq!(read(r"mods\Low\tweaks\own.tweak").unwrap(), "low");
        assert_eq!(read(r"mods\Low\archives\same.archive").unwrap(), "low", "archives are the game's to order");
        assert_eq!(read(r"tools\redmod\scripts\a.script").unwrap(), "corrected");
        assert!(stage.join(MADE_IN).is_dir(), "the tool doesn't make it itself");

        let first = key(&game, &mods, &changed).unwrap();
        assert_eq!(first, key(&game, &mods, &changed).unwrap());
        assert_ne!(first, key(&game, &mods, &[]).unwrap());
        mods.swap(1, 2);
        assert_ne!(first, key(&game, &mods, &changed).unwrap(), "the order counts");
    }

    #[test]
    fn the_mod_the_tool_stopped_at_is_blamed_alone() {
        let mods = [
            redmod("A", 1, &["tweaks\\a.tweak"]),
            redmod("B", 2, &["scripts\\b.script"]),
            redmod("C", 3, &["archives\\c.archive", "tweaks\\c.tweak"]),
        ];
        let blamed = |said: &str| super::blamed(&mods, said).unwrap_or_default();
        let which = |said: &str| blamed(said).into_iter().map(|(at, _)| at).collect::<Vec<_>>();
        let error = "[2026.12.26 10:23:03][REDMod][Error] ";
        let parsing = format!(
            "[x][REDMod][Info] in \\mods\\B\\x\n{error}Tweak compiler errors:\n{error}C:\\x\\mods\\C\\tweaks\\c.tweak:\n\
             {error}\tLine 2: Error while parsing file.\n{error}ERROR: TweakDB compilation has failed!"
        );
        assert_eq!(which(&parsing), [2]);
        let with_twice =
            format!("{error}C:\\x\\mods\\A\\tweaks\\a.tweak:\n{error}\tLine 4: Duplicated group 'X'\n{parsing}");
        assert_eq!(which(&with_twice), [2], "a mistake of its own comes first");
        let (_, why) = &blamed(&parsing)[0];
        assert_eq!(why, "The game's REDmod tool stopped at its tweaks\\c.tweak: Line 2: Error while parsing file.");
        // (as the tool says it for a file of a mod whose name it quotes first)
        let quoted = format!(
            "{error}Can't compile 'C:\\x\\mods\\C\\tweaks\\c.tweak':\n{error}Tweak compiler errors:\n\
             {error}C:\\x\\mods\\C\\tweaks\\c.tweak:\n{error}\tLine 2: Error while parsing file."
        );
        assert_eq!(blamed(&quoted)[0].1, *why);
        // (the same group in two mods, maybe: the one lower in the list stays)
        let twice = "C:\\x\\mods\\A\\tweaks\\a.tweak:\nLine 4: Duplicated group 'X'\nC:\\x\\mods\\C\\tweaks\\c.tweak:\nLine 4: Duplicated group 'X'";
        assert_eq!(which(twice), [0]);
        let dlc = format!(
            "{error}ScriptCompiler: ERROR: Imported classes (like 'ISerializable') must derive from something."
        );
        assert_eq!(which(&dlc), [1]);
        assert!(blamed(&dlc)[0].1.contains("36429"));
        assert_eq!(which(&format!("{error}ERROR: TweakDB compilation has failed!")), [0, 2]);
        assert_eq!(super::blamed(&mods, "redMod.exe ended with exit code: 0x80000003"), None, "no mod's fault");
        assert_eq!(super::blamed(&mods[..1], &dlc), None, "none has scripts");
    }

    #[test]
    fn a_rule_counts_before_the_places_in_the_list() {
        let of = |rules: &[(usize, usize)]| {
            let mut mods: Vec<Redmod> = (1..=4).map(|n| redmod(&n.to_string(), n, &[])).collect();
            for (winner, loser) in rules {
                mods[winner - 1].over.push(*loser);
            }
            by_the_rules(&mut mods);
            mods.iter().map(|m| m.folder.as_str()).collect::<String>()
        };
        assert_eq!(of(&[]), "1234");
        assert_eq!(of(&[(1, 3)]), "2314");
        assert_eq!(of(&[(1, 2), (2, 3)]), "3214");
        assert_eq!(of(&[(4, 1)]), "1234", "it does already");
        assert_eq!(of(&[(1, 2), (2, 1)]), "1234", "against each other: the list");
        assert_eq!(of(&[(1, 2), (2, 3), (3, 1)]).len(), 4, "in a circle: it ends");
    }

    #[test]
    fn a_tool_that_fails_without_a_reason_is_tried_again() {
        let tmp = tempfile::tempdir().unwrap();
        let game = tmp.path().join("Game");
        write(&game, &GAME[..5]);
        // (a program that ends with an error and says nothing of mods)
        let tool = game.join(TOOL);
        std::fs::create_dir_all(tool.parent().unwrap()).unwrap();
        std::fs::copy(r"C:\Windows\System32\where.exe", &tool).unwrap();
        write(&tmp.path().join("Mods"), &[(r"One\mods\One\info.json", "{}")]);
        let given = given(&tmp.path().join("Mods"), &["One"]);
        let making = make(&game, &files(&given), &tmp.path().join("Generated\\Files"), &|_, _| Ok(())).unwrap();
        assert!(making.made.is_empty() && making.arguments.is_empty());
        assert!(making.notes[0].starts_with("One: not loaded this time."), "{making:?}");
        assert_eq!(subfolders(&tmp.path().join(r"Generated\REDmod")).unwrap(), [""; 0], "nothing is kept of it");
    }

    #[test]
    fn how_far_the_tool_is_is_read_from_its_lines() {
        assert_eq!(how_far("[x][REDMod][Info] [DEPLOY] Stage 1/10 - Initialization"), Some(0.0));
        assert_eq!(how_far("[x][REDMod][Info] [DEPLOY] Stage 6/10 - TweakDB Flattening"), Some(0.5));
        assert_eq!(how_far("[x][REDMod][Info] Needs deployment: true"), None);
    }

    /// `STROMA_CYBERPUNK`: the game's folder; `STROMA_REDMODS`: a folder of mods, which are given in their names' order.
    #[test]
    #[ignore = "runs the game's own tool"]
    fn real_redmods() {
        let of = |name: &str| PathBuf::from(std::env::var(name).unwrap());
        let (game, mods) = (of("STROMA_CYBERPUNK"), of("STROMA_REDMODS"));
        let names: Vec<&'static str> =
            subfolders(&mods).unwrap().into_iter().map(|name| &*Box::leak(name.into_boxed_str())).collect();
        let given = given(&mods, &names);
        let tmp = tempfile::tempdir().unwrap();
        for into in ["Gemächt\\Files", "Gemächt\\Launch Files"] {
            let start = std::time::Instant::now();
            let told = Mutex::new(Vec::new());
            let progress = |done: f32, _: &str| {
                told.lock().unwrap().push(done);
                Ok(())
            };
            let made = make(&game, &files(&given), &tmp.path().join(into), &progress).unwrap();
            let paths: Vec<_> = made.made.iter().map(|m| m.path.as_str()).collect();
            println!("{:?}: {paths:?} {:?}\n{}", start.elapsed(), made.arguments, made.notes.join("\n"));
            println!(
                "{:?}",
                std::fs::read_dir(tmp.path().join("Gemächt\\REDmod"))
                    .unwrap()
                    .flatten()
                    .map(|e| e.file_name())
                    .collect::<Vec<_>>()
            );
            told.lock().unwrap().dedup();
            println!("told {:?}", told.lock().unwrap());
        }
    }
}
