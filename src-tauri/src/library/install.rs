//! Installing a mod from an archive (#5), in two parts:
//!
//! 1. [`GameSetup::stage`]: the archive is unpacked into its own staging folder next to `Mods\` (same drive, so the
//!    finished mod moves into place whole). Of its files the mod is laid out beside them (as hard links, so it takes no
//!    room and can be done again: [`Staged::lay_out`]): the folder they start in is found, or the user's [`Layout`] is
//!    followed, and the game's plugin has its turn (`GamePlugin::prepare`: DMM's format for Crimson Desert). The result
//!    ([`Staged`]) knows the mod's name and facts, and what the game gets from it ([`Staged::look`], #55).
//! 2. [`GameSetup::finish`]: `Mod.toml` written and the folder moved to `Mods\<name>\`. A staged mod that isn't
//!    finished (a question cancelled, an error) is removed with its staging folder.
//!
//! The archive itself stays where it is; `Mod.toml` records where it came from. Load orders pick the new folder up as
//! they read it: at the bottom, off (`LoadOrder::sync`).
//!
//! zip and 7z archives are unpacked by Stroma itself (the `zip` and `sevenz-rust2` crates), rar archives by 7-Zip
//! (fetched into `%APPDATA%\Stroma\Tools\`, `tools.rs`). A mod with parts (a DMM pack's modules, variants) is
//! installed whole, each part in its folder; which parts each profile uses is kept in its load order. An archive with a
//! FOMOD installer (`fomod.rs`) is laid out by its answers instead: the earlier version's, when they still fit, or the
//! user's in the install dialog.

use std::collections::{BTreeMap, BTreeSet, HashMap, HashSet};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::{LazyLock, Mutex};

use crate::error::{io, Error, Result};
use crate::files::{self, Document, FolderName};
use crate::library::check::{Judge, Kind, Look, Trouble};
use crate::library::downloaded_saves;
use crate::library::fomod::{self, FileState, Guess, Installer};
use crate::library::layout::Layout;
use crate::library::mod_files::{self, FileView};
use crate::library::mod_info::{self, ModInfo, UpdateAnswers};
use crate::library::GameSetup;

use stroma_game_api::{is_document, GamePlugin, KnownTool};

/// The archive types Stroma installs (their extensions, lower case), for the file picker and dropped files.
pub const ARCHIVES: &[&str] = &["zip", "7z", "rar"];

/// What unpacking an archive takes.
#[derive(Clone, Copy, Default)]
pub struct Unpacker<'a> {
    /// 7-Zip's `7z.exe`, for the archives that need it ([`needs_seven_zip`]).
    pub seven_zip: Option<&'a Path>,
    /// Set to stop it: it then fails, and the caller drops what is there.
    pub stop: Option<&'a AtomicBool>,
    /// Told how far it is, 0 to 1 (not by 7-Zip).
    pub told: Option<&'a dyn Fn(f32)>,
}

impl Unpacker<'_> {
    /// Whether it can unpack the archive at `path`.
    fn reads(&self, path: &str) -> bool {
        self.seven_zip.is_some() || !needs_seven_zip(Path::new(path))
    }
}

/// An archive unpacked and prepared, waiting to go into `Mods\` ([`GameSetup::finish`]). Dropped unfinished, its
/// staging folder is removed.
#[derive(Debug)]
pub struct Staged {
    /// Its own staging folder: the archive's files in [`ALL`], the mod laid out of them in [`LAID`].
    staging: PathBuf,
    /// The archive (or the installed mod's folder, when its archive is gone).
    archive: PathBuf,
    /// How its files are laid out now, and how Stroma does it by itself.
    layout: Layout,
    own: Layout,
    /// What the game gets from it so.
    look: Look,
    /// What is known of the mod but for what the archive itself says.
    known: ModInfo,
    /// The mod's title, when the archive names it (DMM's metadata).
    title: Option<String>,
    /// Its Nexus page's name, when known (it spells the archive's own name out: [`mod_name`]).
    pub page_name: Option<String>,
    /// What is known of the mod so far (`Mod.toml` to be).
    pub info: ModInfo,
    /// Its FOMOD installer, when it has one; whether it was answered; the answers the mod it replaces was given.
    fomod: Option<Installer>,
    answered: bool,
    kept: Vec<fomod::Answer>,
    /// Files of the installed mod it replaces that go along, each with its path in this one ([`Staged::made_tool`]).
    along: Vec<(PathBuf, String)>,
}

impl Staged {
    /// Whether it is made of the installed mod's own files, as its archive is gone: what the user changed is in them.
    pub fn is_the_mod_itself(&self) -> bool {
        self.archive.is_dir()
    }

    /// Whether it is the version of the mod that is installed as `name`: the same file of its Nexus page, or the same
    /// archive.
    pub fn same_as(&self, installed: &ModInfo) -> bool {
        match (self.info.nexus_file_id, installed.nexus_file_id) {
            (Some(new), Some(old)) => new == old,
            _ => self.info.source.is_some() && self.info.source == installed.source,
        }
    }

    /// Where its files are until it is in place.
    pub fn root(&self) -> PathBuf {
        self.staging.join(LAID)
    }

    /// Where the archive's files are.
    pub(super) fn all(&self) -> PathBuf {
        self.staging.join(ALL)
    }

    /// The saved games it holds, when there is nothing else in it but documents (`form`: what the game's saves look like).
    pub fn saves(&self, form: Option<stroma_game_api::SaveForm>) -> Result<Vec<downloaded_saves::Found>> {
        match form.filter(|_| self.look.trouble.is_some() && self.archive.is_file()) {
            Some(form) => Ok(downloaded_saves::only(form, &self.files()?)),
            None => Ok(Vec::new()),
        }
    }

    /// Puts the saves `found` in it into the own saves of the profile at `profile`.
    pub fn add_saves(
        &self,
        plugin: &dyn stroma_game_api::GamePlugin,
        profile: &Path,
        found: &[downloaded_saves::Found],
    ) -> Result<downloaded_saves::Added> {
        downloaded_saves::add(plugin, profile, &self.all(), found)
    }

    /// The archive's files and folders, for the user to sort.
    pub fn files(&self) -> Result<Vec<FileView>> {
        mod_files::list(&self.all(), &[])
    }

    /// How they are laid out now.
    pub fn layout(&self) -> &Layout {
        &self.layout
    }

    /// What the game gets from the mod so.
    pub fn look(&self) -> &Look {
        &self.look
    }

    /// Lays the mod out of the archive's files by `layout`, and has the game's plugin do its part. What the game gets
    /// from it, and what the archive says about itself, is new then.
    pub fn lay_out(&mut self, layout: &Layout, judge: Judge) -> Result<()> {
        self.put_in_place(layout)?;
        self.prepare(judge, |me| me.put_in_place(layout))?;
        // (one of an installed mod's own files says nothing about the next version's archive)
        if self.archive.is_file() {
            self.info.layout = (*layout != self.own).then(|| layout.kept(only_entry(&self.all()).as_deref()));
        }
        self.layout = layout.clone();
        Ok(())
    }

    /// Makes it a tool that runs from its own folder: its files as the archive has them, from the folder `top` (None: as they
    /// are laid out), or as its installer was answered; none put where the game would look for it.
    pub fn keep_as_tool(&mut self, top: Option<String>) -> Result<()> {
        if let Some(plan) = self.planned()? {
            self.link(plan)?;
        } else {
            let layout = top.map_or_else(|| self.layout.clone(), Layout::of);
            self.put_in_place(&layout)?;
            self.layout = layout;
        }
        self.info.set_parts(None);
        self.info.tool = Some(mod_info::ToolFiles::Own);
        Ok(())
    }

    /// The installed mod `name` as a tool that runs from its own folder, with its files as its archive has them; None when
    /// they are so already, its archive is gone, or an installer chose them. What the tool wrote into its folder or changed
    /// there goes along. `known`: the game's tools.
    pub fn made_tool(mut self, setup: &GameSetup, name: &FolderName, known: &[KnownTool]) -> Result<Option<Self>> {
        let info = setup.mod_info(name);
        if self.question().is_some() || self.info.source.is_none() || !info.fomod.is_empty() {
            return Ok(None);
        }
        let laid = |me: &Self| -> Result<Vec<String>> {
            let files = mod_files::list(&me.root(), &[mod_info::FILE.to_owned()])?;
            Ok(files.into_iter().filter(|f| !f.dir).map(|f| f.path).collect())
        };
        let for_the_game = laid(&self)?;
        let top = super::tools::own_folder(known, &self.files()?);
        self.keep_as_tool(top)?;
        let own = laid(&self)?;
        let installed: Vec<FileView> = setup.mod_files(name)?.into_iter().filter(|f| !f.dir).collect();
        let there: BTreeSet<String> =
            installed.iter().map(|f| files::name_key(&mod_files::shown_path(&f.path))).collect();
        // (what the user moved or deleted themselves is no reason)
        let users = |path: &str| {
            let (path, mut moved) = (files::name_key(path), info.moved.iter().map(|m| files::name_key(&m.from)));
            moved.any(|from| path.strip_prefix(&*from).is_some_and(|rest| rest.is_empty() || rest.starts_with('\\')))
        };
        if own.iter().all(|path| there.contains(&files::name_key(path)) || users(path)) {
            return Ok(None);
        }
        let dir = setup.mods_dir().join(name);
        // (what is recorded as the user's own change is kept with the record)
        for file in installed.iter().filter(|f| f.change.is_none()) {
            let (from, to) = (dir.join(&file.path), own_place(&mod_files::shown_path(&file.path), &for_the_game, &own));
            if !files::same_file(&from, &self.root().join(&to)) {
                self.along.push((from, to));
            }
        }
        Ok(Some(self))
    }

    /// Has the game's plugin do its part on the mod as it is laid out (`again` lays it out anew, when the plugin
    /// stopped half way), and sees what the game gets from it.
    fn prepare(&mut self, judge: Judge, again: impl Fn(&Self) -> Result<()>) -> Result<()> {
        let prepared = judge.plugin.map(|p| p.prepare(&self.root())).transpose();
        let (meta, refused) = match prepared {
            Ok(meta) => (meta.unwrap_or_default(), None),
            Err(e @ stroma_game_api::Error::Refused { .. }) => {
                again(self)?; // (it may have stopped half way)
                (stroma_game_api::Prepared::default(), Some(format!("{e}.")))
            }
            Err(e) => return Err(e.into()),
        };
        self.title = meta.title;
        self.info = self.known.clone();
        // (the Nexus file's version first: authors often leave an old one in their own files)
        self.info.version = self.info.version.take().or(meta.version);
        let first =
            |own: Option<String>, known: Option<String>| if meta.unsure { known.or(own) } else { own.or(known) };
        self.info.author = first(meta.author, self.info.author.take());
        self.info.description = first(meta.description, self.info.description.take());
        self.info.needs_dlc = meta.needs_dlc;
        self.info.relations = meta.relations;
        self.info.set_parts(meta.parts);
        self.look = match refused {
            Some(why) => Look { used: 0, some: Vec::new(), trouble: Some(Trouble { kind: Kind::Broken, why }) },
            None => judge.look(&self.root(), &self.info),
        };
        Ok(())
    }

    /// Links the archive's files to where `layout` has them, in a folder of their own.
    fn put_in_place(&self, layout: &Layout) -> Result<()> {
        let mut links: BTreeMap<String, (String, String)> = BTreeMap::new();
        for file in self.files()?.into_iter().filter(|f| !f.dir) {
            let Some(path) = layout.place(&file.path) else { continue };
            if links.insert(files::name_key(&path), (file.path, path.clone())).is_some() {
                return Err(Error::exists("file", path));
            }
        }
        self.link(links.into_values())
    }

    /// Links the archive's files (their paths there) to their paths in the mod, in a folder of their own.
    fn link(&self, pairs: impl IntoIterator<Item = (String, String)>) -> Result<()> {
        let (all, root) = (self.all(), self.root());
        if root.exists() {
            std::fs::remove_dir_all(&root).map_err(io("clear", &root))?;
        }
        std::fs::create_dir_all(&root).map_err(io("create", &root))?;
        let links = pairs
            .into_iter()
            .map(|(from, to)| Ok((all.join(mod_files::inside(&from)?), root.join(mod_files::inside(&to)?))))
            .collect::<Result<Vec<(PathBuf, PathBuf)>>>()?;
        files::create_dirs(links.iter().filter_map(|(_, to)| to.parent()).collect::<BTreeSet<_>>())?;
        // (thousands of files in some mods: several at once, as each waits for the virus scanner)
        std::thread::scope(|scope| {
            let each = links.len().div_ceil(LINKERS).max(1);
            let link = |part: &[(PathBuf, PathBuf)]| part.iter().try_for_each(|(from, to)| files::stand_in(from, to));
            let parts: Vec<_> = links.chunks(each).map(|part| scope.spawn(move || link(part))).collect();
            parts.into_iter().try_for_each(|p| p.join().unwrap_or_else(|panic| std::panic::resume_unwind(panic)))
        })
    }

    /// Lays it out as Stroma finds it: from the folder its files start in. When the game gets nothing from it so, from
    /// the one folder in there (a leftover wrapper, a folder too many), or the one archive, and on inwards; with
    /// `several`, archives side by side become folders, for the plugin to find the mod's variants or modules in (#92).
    /// When that doesn't help either, as at first.
    fn lay_out_itself(&mut self, judge: Judge, unpacker: Unpacker, several: bool) -> Result<()> {
        let first = content_root(&self.all(), judge);
        let mut root = first.clone();
        loop {
            self.own = Layout::of(root.clone());
            self.lay_out(&self.own.clone(), judge)?;
            if self.look.trouble.is_none() {
                return Ok(());
            }
            let Some(next) = self.only_one_inside(&root, unpacker)? else { break };
            root = next;
        }
        if several && self.unpack_side_by_side(&root, judge, unpacker)? {
            self.lay_out(&self.own.clone(), judge)?;
            if self.look.trouble.is_none() {
                return Ok(());
            }
        }
        self.own = Layout::of(first.clone());
        if root == first {
            Ok(())
        } else {
            self.lay_out(&self.own.clone(), judge)
        }
    }

    /// The only folder in the archive's folder `root`, whatever files are beside it; without one, the only archive in
    /// it, unpacked.
    fn only_one_inside(&self, root: &str, unpacker: Unpacker) -> Result<Option<String>> {
        let (dirs, archives) = self.folders_and_archives(root)?;
        Ok(match (&dirs[..], &archives[..]) {
            ([only], _) => Some(only.clone()),
            ([], [only]) if unpacker.reads(only) => {
                self.unpack_inside(only, unpacker)?;
                Some(only.clone())
            }
            _ => None,
        })
    }

    /// The paths of the folders and of the archives right in the archive's folder `root`.
    fn folders_and_archives(&self, root: &str) -> Result<(Vec<String>, Vec<String>)> {
        let inside = |f: &FileView| f.path.rsplit_once('\\').map_or("", |(dir, _)| dir) == root;
        let here = self.files()?.into_iter().filter(inside);
        let (dirs, plain): (Vec<_>, Vec<_>) = here.partition(|f| f.dir);
        let paths = |files: Vec<FileView>| files.into_iter().map(|f| f.path);
        Ok((paths(dirs).collect(), paths(plain).filter(|p| is_archive(Path::new(p))).collect()))
    }

    /// Unpacks the archives side by side in the archive's folder `root`, when there are several and no folder: each into
    /// a folder named after it, without the wrapper it may have. Whether it did.
    fn unpack_side_by_side(&self, root: &str, judge: Judge, unpacker: Unpacker) -> Result<bool> {
        let (dirs, archives) = self.folders_and_archives(root)?;
        if !dirs.is_empty() || archives.len() < 2 || !archives.iter().all(|a| unpacker.reads(a)) {
            return Ok(false);
        }
        for path in archives {
            self.unpack_inside(&path, unpacker)?;
            let folder = self.all().join(mod_files::inside(&path)?);
            // (a folder of the game's own, `ui`, isn't one: the game uses what is in there)
            let wrapper = content_root(&folder, judge);
            if !wrapper.is_empty() && judge.look(&folder, &ModInfo::default()).trouble.is_some() {
                let into = self.staging.join("Unpacking");
                files::rename(&folder.join(&wrapper), &into).map_err(io("move", folder.join(&wrapper)))?;
                std::fs::remove_dir(&folder).map_err(io("remove", &folder))?;
                files::rename(&into, &folder).map_err(io("move into place", &folder))?;
            }
            // (Windows takes no name that ends in a dot or a space)
            let name = folder.file_stem().unwrap_or_default().to_string_lossy();
            let named = folder.with_file_name(name.trim_end_matches(['.', ' ']));
            if named.parent() == folder.parent() && !named.exists() {
                files::rename(&folder, &named).map_err(io("rename", &folder))?;
            }
        }
        Ok(true)
    }

    /// Unpacks the archive at `path` among the archive's files: a folder of its name takes its place. Nothing when there
    /// is a folder already.
    pub fn unpack_inside(&self, path: &str, unpacker: Unpacker) -> Result<()> {
        let archive = self.all().join(mod_files::inside(path)?);
        if !archive.is_file() || !is_archive(&archive) {
            return Ok(());
        }
        let into = self.staging.join("Unpacking");
        std::fs::create_dir_all(&into).map_err(io("create", &into))?;
        unpack(&archive, &into, unpacker)?;
        std::fs::remove_file(&archive).map_err(io("remove", &archive))?;
        files::rename(&into, &archive).map_err(io("move into place", &archive))
    }

    /// Lays it out as the user sorted an earlier version (`kept`), when this one is like it, else as Stroma finds it.
    fn sort(&mut self, kept: Option<&Layout>, judge: Judge, unpacker: Unpacker) -> Result<()> {
        if let Some(kept) = kept {
            // (what the user picked may be in one of several archives, by the archive's name)
            self.lay_out_itself(judge, unpacker, false)?;
            if self.lay_out_as_before(kept, judge, unpacker)? {
                return Ok(());
            }
        }
        self.lay_out_itself(judge, unpacker, true)?;
        if let Some(kept) = kept {
            self.lay_out_as_before(kept, judge, unpacker)?;
        }
        Ok(())
    }

    /// Lays it out as the user did an earlier version (`kept`, from its `Mod.toml`), when this one has the folders and
    /// files for it. Whether it has.
    fn lay_out_as_before(&mut self, kept: &Layout, judge: Judge, unpacker: Unpacker) -> Result<bool> {
        let all = self.all();
        let Some(layout) = kept.of_kept(only_entry(&all).as_deref()) else { return Ok(false) };
        for path in layout.paths() {
            // (what is in an archive inside the archive)
            for (end, _) in path.match_indices('\\').chain([(path.len(), "")]) {
                if !path.is_empty() && unpacker.reads(&path[..end]) {
                    self.unpack_inside(&path[..end], unpacker)?;
                }
            }
        }
        if !all.join(&layout.root).is_dir() || layout.moved.iter().any(|m| !all.join(&m.from).exists()) {
            return Ok(false);
        }
        self.lay_out(&layout, judge)?;
        Ok(true)
    }

    /// Reads the archive's FOMOD installer, when it has one: whether it has. One that can't be read is logged, and the
    /// archive installs as one without.
    fn read_fomod(&mut self) -> Result<bool> {
        let paths: Vec<String> = self.files()?.into_iter().filter(|f| !f.dir).map(|f| f.path).collect();
        match Installer::find(&self.all(), &paths) {
            Some(Ok(installer)) => self.fomod = Some(installer),
            Some(Err(e)) => log::warn!("{e}: the archive's installer is left out"),
            None => {}
        }
        Ok(self.fomod.is_some())
    }

    /// Answers its installer with `given` (a collection's choices, #64) unless the mod it replaces was given answers
    /// of its own: before [`Staged::fomod_ready`], which installs without asking when they fit.
    pub fn answer_with(&mut self, given: &[fomod::Answer]) {
        if self.kept.is_empty() {
            self.kept = given.to_vec();
        }
    }

    /// Tells its installer what the files it asks about are in the game (`state`), then lays it out without asking
    /// when it can: when the installer asks nothing, or the mod it replaces was given answers that still fit.
    pub fn fomod_ready(&mut self, state: impl Fn(&str) -> FileState, judge: Judge) -> Result<()> {
        let Some(installer) = &mut self.fomod else { return Ok(()) };
        installer.set_files(state);
        if !installer.asks() || (!self.kept.is_empty() && installer.fits(&self.kept)) {
            self.answer_fomod(&self.kept.clone(), judge)?;
        }
        Ok(())
    }

    /// The answers of its installer that install the files of the mod folder `there` (`files`: each as the game sees it,
    /// with its path on the disk), which came from this archive by other means (#121). None: it has no installer, or that
    /// asks nothing.
    pub fn guess_fomod(
        &self,
        there: &Path,
        files: &[(String, String)],
        judge: Judge,
        stop: &AtomicBool,
    ) -> Result<Option<Guess>> {
        let Some(installer) = self.fomod.as_ref().filter(|i| i.asks()) else { return Ok(None) };
        let all = self.all();
        let paths: Vec<String> = self.files()?.into_iter().filter(|f| !f.dir).map(|f| f.path).collect();
        let on_disk: HashMap<String, &str> =
            files.iter().map(|(shown, path)| (files::name_key(shown), path.as_str())).collect();
        // (each pair is read once, however many answers it is tried for)
        let compared = std::cell::RefCell::new(HashMap::new());
        let guess = |start: &str| {
            let same = |from: &str, to: &str| {
                let path = *on_disk.get(&files::name_key(&super::layout::join(start, to)))?;
                let pair = (from.to_owned(), path.to_owned());
                let known = compared.borrow().get(&pair).copied();
                Some(known.unwrap_or_else(|| {
                    let same = super::archive_check::same_content(&all.join(from), &there.join(path)).unwrap_or(false);
                    compared.borrow_mut().insert(pair, same);
                    same
                }))
            };
            installer.guess(&paths, &same, files.len(), &|| stop.load(Ordering::Relaxed))
        };
        // (its paths may be in the folder the game's mods start in, though none of them says so: `answer_fomod`)
        let start = judge.plugin.and_then(GamePlugin::mods_start_in);
        Ok(Some(match (guess(""), start) {
            (Guess::None, Some(start)) => guess(start),
            (plain, _) => plain,
        }))
    }

    /// What its installer asks, while it is unanswered (it starts from the answers the mod it replaces was given).
    pub fn question(&self) -> Option<fomod::Question> {
        self.fomod.as_ref().filter(|_| !self.answered).map(|i| i.question(&self.kept))
    }

    /// Asks its installer's questions again, though the earlier answers fit (Change Options...); whether it has one.
    pub fn ask_again(&mut self) -> bool {
        self.answered = false;
        self.fomod.as_ref().is_some_and(Installer::asks)
    }

    /// The installer's steps for `answers`.
    pub fn fomod_state(&self, answers: &[fomod::Answer]) -> Result<fomod::State> {
        let installer =
            self.fomod.as_ref().ok_or_else(|| Error::refused("Mod", self.title(), "it has no installer"))?;
        Ok(installer.state(answers))
    }

    /// Everything its installer offers, chosen: of the groups that take one, the last.
    #[cfg(test)]
    pub fn everything(&self) -> Vec<fomod::Answer> {
        let mut answers: Vec<fomod::Answer> = Vec::new();
        for _ in 0..20 {
            let state = self.fomod_state(&answers).unwrap();
            let groups = state.steps.iter().flat_map(|step| step.groups.iter().map(move |group| (step, group)));
            let all: Vec<fomod::Answer> = groups
                .map(|(step, group)| {
                    let mut chosen: Vec<String> = group.options.iter().map(|o| o.name.clone()).collect();
                    if matches!(group.kind, fomod::GroupKind::ExactlyOne | fomod::GroupKind::AtMostOne) {
                        chosen.drain(..chosen.len().saturating_sub(1));
                    }
                    fomod::Answer { step: step.name.clone(), group: group.name.clone(), chosen }
                })
                .collect();
            if all == answers {
                break;
            }
            answers = all; // (they can show more steps)
        }
        answers
    }

    /// What its installer names and the archive doesn't have.
    #[cfg(test)]
    pub fn unfound(&self) -> Vec<String> {
        let paths: Vec<String> = self.files().unwrap().into_iter().map(|f| f.path).collect();
        self.fomod.as_ref().map_or_default(|i| i.unfound(&paths))
    }

    /// A picture of its installer's (a path in the archive): the file's bytes.
    pub fn fomod_image(&self, path: &str) -> Result<Vec<u8>> {
        let file = self.all().join(mod_files::inside(path)?);
        std::fs::read(&file).map_err(io("read", &file))
    }

    /// Where its files go as its installer was answered; None: it has none, or wasn't.
    fn planned(&self) -> Result<Option<Vec<(String, String)>>> {
        let Some(installer) = self.fomod.as_ref().filter(|_| self.answered) else { return Ok(None) };
        let paths: Vec<String> = self.files()?.into_iter().filter(|f| !f.dir).map(|f| f.path).collect();
        Ok(Some(installer.plan(&self.info.fomod, &paths)))
    }

    /// Lays it out by its installer's `answers` (as they hold: [`Installer::state`]), which `Mod.toml` keeps.
    pub fn answer_fomod(&mut self, answers: &[fomod::Answer], judge: Judge) -> Result<()> {
        let installer = self.fomod.clone().ok_or_else(|| Error::refused("Mod", self.title(), "it has no installer"))?;
        let answers = installer.state(answers).answers;
        let paths: Vec<String> = self.files()?.into_iter().filter(|f| !f.dir).map(|f| f.path).collect();
        let plan = installer.plan(&answers, &paths);
        self.link(plan.clone())?;
        self.prepare(judge, |me| me.link(plan.clone()))?;
        // (its paths are in the folder the game's mods start in, also when none of them says so: `ParticleLights\a.ini`)
        if let Some(start) = judge.plugin.and_then(GamePlugin::mods_start_in).filter(|_| self.look.used == 0) {
            let inside = plan.iter().map(|(from, to)| {
                let to = if is_document(to) { to.clone() } else { format!("{start}\\{to}") };
                (from.clone(), to)
            });
            let inside: Vec<(String, String)> = inside.collect();
            self.link(inside.clone())?;
            self.prepare(judge, |me| me.link(inside.clone()))?;
            if self.look.used == 0 {
                self.link(plan.clone())?;
                self.prepare(judge, |me| me.link(plan.clone()))?;
            }
        }
        let about = installer.about;
        self.info.author = self.info.author.take().or(about.author);
        self.info.version = self.info.version.take().or(about.version);
        self.info.description = self.info.description.take().or(about.description);
        self.info.layout = None;
        self.info.fomod = answers;
        self.answered = true;
        Ok(())
    }

    /// The mod's name: its title, else the archive's ([`mod_name`]).
    pub fn name(&self) -> Result<FolderName> {
        match self.title.as_deref().map(FolderName::new) {
            Some(Ok(name)) => Ok(name),
            _ => mod_name(&self.archive, self.page_name.as_deref()),
        }
    }

    /// Its title as the archive gives it, else its name.
    pub fn title(&self) -> String {
        self.title.clone().unwrap_or_else(|| self.name().map_or_default(String::from))
    }

    /// The archive it comes from.
    pub fn archive(&self) -> &Path {
        &self.archive
    }

    /// Puts a file of Stroma's next to where `Mod.toml` will be (the mod's picture).
    pub fn add_file(&self, name: &str, bytes: &[u8]) -> Result<()> {
        let path = self.root().join(name);
        std::fs::write(&path, bytes).map_err(io("write", &path))
    }
}

impl Drop for Staged {
    fn drop(&mut self) {
        if self.staging.exists() {
            if let Err(e) = std::fs::remove_dir_all(&self.staging) {
                log::warn!("{}", io("clear", &self.staging)(e));
            }
        }
    }
}

/// In a staging folder: everything in the archive, and the mod laid out of it.
const ALL: &str = "Archive";
const LAID: &str = "Mod";

/// How many files are put in their places at once.
const LINKERS: usize = 8;

/// Numbers staging folders apart within a run (several archives can be staged at once).
static STAGED: AtomicU64 = AtomicU64::new(0);

/// Tells this run's staging folders from an earlier run's.
static RUN: LazyLock<u64> = LazyLock::new(crate::clock::now);

/// The games' staging folders cleared of an earlier run's leftovers in this one.
static CLEARED: Mutex<Vec<PathBuf>> = Mutex::new(Vec::new());

/// Whether Stroma can install `path` (by its extension).
pub fn is_archive(path: &Path) -> bool {
    extension(path).is_some_and(|e| ARCHIVES.contains(&e.as_str()))
}

/// What a file that isn't an archive Stroma installs gets told: ".zip, .7z and .rar archives".
pub fn archives_named() -> String {
    let named: Vec<String> = ARCHIVES.iter().map(|e| format!(".{e}")).collect();
    match named.split_last() {
        Some((last, [])) => format!("{last} archives"),
        Some((last, rest)) => format!("{} and {last} archives", rest.join(", ")),
        None => String::new(),
    }
}

/// Whether unpacking `path` takes 7-Zip (a rar archive), by what is in it where it can be read, else by its name.
pub fn needs_seven_zip(path: &Path) -> bool {
    Format::of(path, path) == Format::Rar
}

/// What an archive is packed as.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Format {
    Zip,
    SevenZip,
    Rar,
}

impl Format {
    /// By how the file at `path` begins, as 7-Zip goes by it: some authors name a rar archive ".zip". Else by the ending of
    /// `named` (it can't be read, or a zip archive has something before it).
    fn of(path: &Path, named: &Path) -> Self {
        let mut start = [0; 6];
        // (a path inside an archive is only a name)
        let read = path.is_absolute()
            && std::fs::File::open(path).is_ok_and(|mut file| std::io::Read::read_exact(&mut file, &mut start).is_ok());
        match &start {
            b"Rar!\x1a\x07" if read => Self::Rar,
            b"7z\xbc\xaf\x27\x1c" if read => Self::SevenZip,
            [b'P', b'K', 3, 4, ..] if read => Self::Zip,
            _ => match extension(named).as_deref() {
                Some("rar") => Self::Rar,
                Some("7z") => Self::SevenZip,
                _ => Self::Zip,
            },
        }
    }
}

/// Whether a zip or 7z archive has one inside that only 7-Zip unpacks.
pub fn holds_one_for_seven_zip(path: &Path) -> bool {
    let is_one = |name: &str| needs_seven_zip(Path::new(name));
    match Format::of(path, path) {
        Format::Zip => std::fs::File::open(path)
            .ok()
            .and_then(|file| zip::ZipArchive::new(file).ok())
            .is_some_and(|zip| zip.file_names().flatten().any(|name| is_one(&name))),
        Format::SevenZip => sevenz_rust2::Archive::open(path).is_ok_and(|a| a.files.iter().any(|f| is_one(f.name()))),
        Format::Rar => false,
    }
}

fn extension(path: &Path) -> Option<String> {
    path.extension().and_then(|e| e.to_str()).map(str::to_ascii_lowercase)
}

/// The mod's name for an archive: its file name without the extension, what Nexus adds to a download's name (the
/// page's id, the version, the date, a key) and the version its author wrote in it; spelt as its Nexus page (`page`)
/// when that is the same name (`WaypointRoute 1.2.10 3931 ...` is "Waypoint Route"). A page's several files keep names
/// of their own.
pub fn mod_name(archive: &Path, page: Option<&str>) -> Result<FolderName> {
    let stem = archive.file_stem().map_or_default(|s| s.to_string_lossy().into_owned());
    let found = crate::nexus::lookup::offline(archive);
    let (own, version) = found.map_or((None, None), |f| (f.file_name, f.file_version));
    // Some authors name the file on its page with the ending too ("mod_settings_v0.2.21.zip").
    let own = own.as_deref().unwrap_or(&stem);
    let own = own
        .rsplit_once('.')
        .filter(|(_, e)| ARCHIVES.iter().any(|a| a.eq_ignore_ascii_case(e)))
        .map_or(own, |(n, _)| n);
    let name = without_version(own, version.as_deref());
    let letters = |s: &str| s.chars().filter(|c| c.is_alphanumeric()).flat_map(char::to_lowercase).collect::<String>();
    page.filter(|page| letters(page) == letters(&name))
        .and_then(|page| FolderName::new(page).ok())
        .map_or_else(|| FolderName::new(&name).or_else(|_| FolderName::new(&stem)), Ok)
}

/// `name` without its file's `version`, wherever it stands, or a version at its end ("Cool Mod-1.0", "Cool Mod v1.2";
/// "for 6.00.01" and "Game version 2.51" are the game's, and stay).
fn without_version(name: &str, version: Option<&str>) -> String {
    fn number(word: &str) -> Option<&str> {
        let n = word.trim_start_matches(['v', 'V']);
        let dotted = n.contains('.') && n.split('.').all(|p| p.starts_with(|c: char| c.is_ascii_digit()));
        (dotted && n.chars().all(|c| c.is_ascii_alphanumeric() || c == '.')).then(|| n.trim_end_matches(".0"))
    }
    let version = version.map(|v| v.trim_start_matches(['v', 'V']).trim_end_matches(".0"));
    let mut words: Vec<&str> =
        name.split_whitespace().filter(|w| number(w).is_none_or(|n| Some(n) != version)).collect();
    if let [.., before, last] = words[..] {
        if number(last).is_some() && !["for", "version"].iter().any(|w| before.eq_ignore_ascii_case(w)) {
            words.pop();
        }
    }
    let name = words.join(" ");
    match name.rsplit_once(['-', '_']) {
        Some((rest, end)) if number(end).is_some() && !rest.trim().is_empty() => rest.trim_end().to_owned(),
        _ => name.trim_end_matches([' ', '-', '_']).to_owned(),
    }
}

/// The name Stroma gives a mod of Nexus page `page`: the page's name; when other files of the page are installed too
/// (`several`), the file's own name after a dash (`file`: [`mod_name`] without the page), less the words the page's
/// name starts it with (`DamiElf - Complete Elven Makeover - 01 - Body`, not `... - DamiElf - 01 - Body`).
pub fn page_mod_name(page: &str, file: &FolderName, several: bool) -> FolderName {
    let bare = files::to_folder_name(page, file.as_str());
    if !several {
        return bare;
    }
    let mut rest = file.as_str();
    for word in page.split(|c: char| !c.is_alphanumeric()).filter(|w| !w.is_empty()) {
        let trimmed = rest.trim_start_matches(|c: char| !c.is_alphanumeric());
        let end = trimmed.find(|c: char| !c.is_alphanumeric()).unwrap_or(trimmed.len());
        if !trimmed[..end].eq_ignore_ascii_case(word) {
            break;
        }
        rest = &trimmed[end..];
    }
    let rest = rest.trim_start_matches(|c: char| c.is_whitespace() || matches!(c, '-' | '_' | '.' | ','));
    let letters = |s: &str| s.chars().filter(|c| c.is_alphanumeric()).flat_map(char::to_lowercase).collect::<String>();
    if rest.is_empty() || letters(rest) == letters(page) {
        return bare;
    }
    files::to_folder_name(&format!("{bare} - {rest}"), file.as_str())
}

/// The names Stroma may have given a mod installed from `source` (of Nexus page `page`), by this or an earlier
/// rule: a mod still named so was never renamed by the user.
fn given_names(source: &Path, page: Option<&str>) -> Vec<FolderName> {
    let Ok(file) = mod_name(source, None) else { return Vec::new() };
    let mut names = vec![file.clone()];
    if let Some(page) = page {
        names.extend(mod_name(source, Some(page)));
        names.extend([page_mod_name(page, &file, false), page_mod_name(page, &file, true)]);
    }
    names
}

/// The name a staged mod is installed under ([`GameSetup::name_for`]), and the other mods of its page to rename so
/// that each says which file it is.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Named {
    pub name: FolderName,
    /// (old, new) names.
    pub siblings: Vec<(FolderName, FolderName)>,
}

impl GameSetup {
    /// The name `staged` is installed under: its title when its archive gives one (DMM's metadata); else, its Nexus
    /// page's name known, [`page_mod_name`], the file's after a dash when another file of the page is installed (which
    /// then says its file too, while it carries the page's bare name); else the file's own name. `replacing`: the mod
    /// it takes the place of (not another file of the page).
    ///
    /// # Errors
    ///
    /// When the mods can't be listed, or no name can be made of the archive's.
    pub fn name_for(&self, staged: &Staged, replacing: Option<&FolderName>) -> Result<Named> {
        let (Some(id), Some(page), None) = (staged.info.nexus_id, staged.page_name.as_deref(), &staged.title) else {
            return Ok(Named { name: staged.name()?, siblings: Vec::new() });
        };
        let file = mod_name(&staged.archive, None)?;
        let others: Vec<(FolderName, ModInfo)> = self
            .mod_names()?
            .into_iter()
            .filter(|m| Some(m) != replacing)
            .map(|m| {
                let info = self.mod_info(&m);
                (m, info)
            })
            .filter(|(_, info)| info.nexus_id == Some(id) && !staged.same_as(info))
            .collect();
        let siblings = others
            .iter()
            .filter_map(|(m, info)| {
                let theirs = mod_name(Path::new(info.source.as_deref()?), None).ok()?;
                files::same_name(m, &page_mod_name(page, &theirs, false))
                    .then(|| (m.clone(), page_mod_name(page, &theirs, true)))
            })
            .collect();
        Ok(Named { name: page_mod_name(page, &file, !others.is_empty()), siblings })
    }

    /// The renames that give the installed mods their Nexus pages' names (`pages`: the names by page id), as new
    /// installs get them: only mods still named as Stroma named them, and only to names no other mod has.
    ///
    /// # Errors
    ///
    /// When the mods can't be listed.
    pub fn page_renames(&self, pages: &BTreeMap<u64, String>) -> Result<Vec<(FolderName, FolderName)>> {
        let mods: Vec<(FolderName, ModInfo)> = self
            .mod_names()?
            .into_iter()
            .map(|m| {
                let info = self.mod_info(&m);
                (m, info)
            })
            .collect();
        let mut renames: Vec<(FolderName, FolderName)> = Vec::new();
        for (name, info) in &mods {
            let (Some(id), Some(source)) = (info.nexus_id, info.source.as_deref()) else { continue };
            let Some(page) = pages.get(&id) else { continue };
            let source = Path::new(source);
            if !given_names(source, Some(page)).iter().any(|g| files::same_name(g, name)) {
                continue;
            }
            let Ok(file) = mod_name(source, None) else { continue };
            let several = mods.iter().any(|(m, i)| m != name && i.nexus_id == Some(id));
            let wanted = page_mod_name(page, &file, several);
            let taken = mods.iter().any(|(m, _)| m != name && files::same_name(m, &wanted))
                || renames.iter().any(|(_, n)| files::same_name(n, &wanted));
            if !files::same_name(&wanted, name) && !taken {
                renames.push((name.clone(), wanted));
            }
        }
        Ok(renames)
    }

    /// Whether a mod of that name is installed.
    pub fn has_mod(&self, name: &FolderName) -> bool {
        self.mods_dir().join(name).is_dir()
    }

    /// The installed mod that came from `staged`'s archive or its file on Nexus Mods, or from another version of the same
    /// file of its page (whatever it is called by now).
    pub fn same_download(&self, staged: &Staged) -> Result<Option<FolderName>> {
        let own = |archive: &Path| mod_name(archive, None).ok().map(|n| files::name_key(&n));
        let name = own(&staged.archive);
        Ok(self.mod_names()?.into_iter().find(|installed| {
            let info = self.mod_info(installed);
            if info.nexus_id == staged.info.nexus_id && staged.same_as(&info) {
                return true; // (its archive may be gone)
            }
            let Some(source) = info.source.as_deref().map(Path::new) else { return false };
            source.as_os_str().eq_ignore_ascii_case(&staged.archive)
                || info.nexus_id.is_some() && info.nexus_id == staged.info.nexus_id && own(source) == name
        }))
    }

    /// The installed mod of `staged`'s Nexus page that `staged` looks like another version of, though its file is called
    /// something else (#159): at least half of the files of either are in both, by their paths. The one with the most. A
    /// variant looks the same, so the user is asked; a patch has only a few of the mod's files. Mods with parts, and what
    /// the interface has just put in (`besides`), aren't compared.
    ///
    /// # Errors
    ///
    /// When the mods or `staged`'s files can't be listed.
    pub fn looks_like(&self, staged: &Staged, besides: &[&str]) -> Result<Option<FolderName>> {
        if staged.info.nexus_id.is_none() || staged.info.parts().is_some() {
            return Ok(None);
        }
        let paths = |files: Vec<FileView>| -> HashSet<String> {
            files.into_iter().filter(|f| !f.dir).map(|f| files::name_key(&mod_files::shown_path(&f.path))).collect()
        };
        let skip = [Some(mod_info::FILE.to_owned()), staged.info.picture.clone()];
        let new = paths(mod_files::list(&staged.root(), &skip.into_iter().flatten().collect::<Vec<_>>())?);
        let shared = |name: &FolderName| {
            let info = self.mod_info(name);
            if info.nexus_id != staged.info.nexus_id || info.parts().is_some() || besides.contains(&name.as_str()) {
                return None;
            }
            let old = paths(self.mod_files(name).ok()?);
            let both = new.intersection(&old).count();
            (both > 0 && both * 2 >= new.len().max(old.len())).then_some(both)
        };
        let names = self.mod_names()?.into_iter().filter_map(|name| Some((shared(&name)?, name)));
        Ok(names.max_by_key(|(both, _)| *both).map(|(_, name)| name))
    }

    /// The name `staged` gives the installed mod `name` it replaces, when it differs (#88: its file was renamed
    /// upstream, or the mod still has a name of an earlier rule): only while the mod still carries a name Stroma gave
    /// it, so a name the user chose is never offered away.
    pub fn renamed_upstream(&self, staged: &Staged, name: &FolderName) -> Option<String> {
        let old = self.mod_info(name).source?;
        let given = given_names(Path::new(&old), staged.page_name.as_deref());
        if !given.iter().any(|g| files::same_name(g, name)) {
            return None;
        }
        let now = self.name_for(staged, Some(name)).ok()?.name;
        (!files::same_name(&now, name)).then(|| now.to_string())
    }

    /// `name`, or the first of "<name> (2)", "<name> (3)", ... that no mod has yet (Keep Both).
    pub fn free_mod_name(&self, name: &FolderName) -> Result<FolderName> {
        if !self.has_mod(name) {
            return Ok(name.clone());
        }
        let mut n = 2;
        loop {
            let candidate = FolderName::new(&format!("{name} ({n})"))?;
            if !self.has_mod(&candidate) {
                return Ok(candidate);
            }
            n += 1;
        }
    }

    /// `.installing\`: where archives are unpacked before they go into `Mods\` (a run's leftovers are cleared at
    /// its next install).
    fn staging_dir(&self) -> PathBuf {
        self.dir.join(".installing")
    }

    /// Unpacks `archive` and lays the mod in it out (see the module notes). `of`: the installed mod it is a version of, when that is known; its
    /// files are sorted as that one's were.
    pub fn stage(&self, archive: &Path, judge: Judge, unpacker: Unpacker, of: Option<&FolderName>) -> Result<Staged> {
        let known = ModInfo { source: Some(archive.display().to_string()), ..ModInfo::default() };
        let mut staged = self.staging_for(archive, known)?;
        // (what the download's notes or name say of its Nexus page; the install dialog may ask Nexus itself)
        if let Some(found) = crate::nexus::lookup::offline(archive) {
            staged.known.nexus_id = Some(found.mod_id);
            staged.known.nexus_file_id = found.file_id;
            staged.known.version = found.file_version;
            staged.page_name = found.mod_name;
        }
        staged.info = staged.known.clone();
        unpack(archive, &staged.all(), unpacker)?;
        if std::fs::read_dir(staged.all()).map_err(io("read", staged.all()))?.next().is_none() {
            return Err(Error::Refused { what: "Archive", name: String::new(), reason: "it holds no files".into() });
        }
        let same = if of.is_none() { self.same_download(&staged)? } else { None };
        let before = of.or(same.as_ref()).map(|name| self.mod_info(name));
        if staged.read_fomod()? {
            // (laid out once the game's files are known, `Staged::fomod_ready`, or the user has answered)
            staged.kept = before.map_or_default(|info| info.fomod);
        } else {
            staged.sort(before.and_then(|info| info.layout).as_ref(), judge, unpacker)?;
        }
        Ok(staged)
    }

    /// Copies the files of a mod another mod manager has in `dir`, and lays the mod out: as they are, as they are where
    /// that game gets them from, or else as an archive's. `known`: what is known of it; `copied` is told the bytes.
    /// `all_in`: the game's folder that manager puts every file of a mod into, so there is nothing to find out.
    pub fn stage_folder(
        &self,
        dir: &Path,
        known: ModInfo,
        all_in: Option<&str>,
        judge: Judge,
        stop: &AtomicBool,
        copied: &mut dyn FnMut(u64),
    ) -> Result<Staged> {
        self.stage_with(dir, known, all_in, judge, stop, &mut |to| files::copy_dir_with(dir, to, stop, copied))
    }

    /// [`Self::stage_folder`] with the files brought by `bring`, into the folder it is told; false from it: `stop` was set.
    pub fn stage_with(
        &self,
        dir: &Path,
        known: ModInfo,
        all_in: Option<&str>,
        judge: Judge,
        stop: &AtomicBool,
        bring: &mut dyn FnMut(&Path) -> Result<bool>,
    ) -> Result<Staged> {
        let staged = self.staging_for(dir, known)?;
        if !bring(&staged.all())? {
            return Err(Error::Stopped);
        }
        Self::sorted_as_is(staged, all_in, judge, Unpacker { stop: Some(stop), ..Unpacker::default() })
    }

    /// [`Self::stage_folder`] for a folder that is removed once the mod is in: where the drive can, its files get a second
    /// name instead of a copy (gigabytes, for a large list's distant land). Until then the folder stays whole.
    pub fn stage_own_folder(&self, dir: &Path, judge: Judge) -> Result<Staged> {
        let staged = self.staging_for(dir, ModInfo::default())?;
        for (path, _) in files::files_in(dir)? {
            files::stand_in(&path, &staged.all().join(path.strip_prefix(dir).unwrap_or(&path)))?;
        }
        Self::sorted_as_is(staged, None, judge, Unpacker::default())
    }

    /// Lays out what [`Self::stage_folder`] brought.
    fn sorted_as_is(mut staged: Staged, all_in: Option<&str>, judge: Judge, unpacker: Unpacker) -> Result<Staged> {
        for own in super::meta_ini::OF_MANAGERS {
            let own = staged.all().join(own);
            files::missing_ok(std::fs::remove_file(&own)).map_err(io("remove", &own))?;
        }
        staged.lay_out(&all_in.map_or_else(Layout::default, Layout::all_in), judge)?;
        if staged.look.trouble.is_some() && all_in.is_none() {
            // (archives side by side stay as they are: an import asks nothing, so nobody could pick one)
            staged.lay_out_itself(judge, unpacker, false)?;
        }
        Ok(staged)
    }

    /// The installed mod `name`, ready to have its files sorted again: those of its archive, or its own where that is
    /// gone.
    pub fn stage_again(&self, name: &FolderName, judge: Judge, unpacker: Unpacker) -> Result<Staged> {
        let info = self.mod_info(name);
        let known = ModInfo {
            parts: None,
            part: Vec::new(),
            edited: Vec::new(),
            moved: Vec::new(),
            fomod: Vec::new(),
            ..info.clone()
        };
        let source = info.source.as_deref().map(Path::new).filter(|a| a.is_file() && is_archive(a));
        let Some(archive) = source else {
            if info.parts().is_some() {
                let reason = "the archive it was installed from is gone, and its parts can only be sorted from that";
                return Err(Error::refused("Mod", name.as_str(), reason));
            }
            let mut staged = self.staging_for(&self.mods_dir().join(name), known)?;
            for file in self.mod_files(name)?.iter().filter(|f| !f.dir) {
                let to = staged.all().join(&file.path);
                files::create_dirs(to.parent())?;
                std::fs::copy(staged.archive.join(&file.path), &to).map_err(io("copy", &to))?;
            }
            staged.own = Layout::default();
            staged.lay_out(&Layout::default(), judge)?;
            return Ok(staged);
        };
        let mut staged = self.staging_for(archive, ModInfo { layout: None, ..known })?;
        unpack(archive, &staged.all(), unpacker)?;
        staged.sort(info.layout.as_ref(), judge, unpacker)?;
        Ok(staged)
    }

    /// A free name in [`Self::staging_dir`], which is cleared of an earlier run's first.
    pub fn staging_place(&self) -> PathBuf {
        let n = STAGED.fetch_add(1, Ordering::Relaxed);
        let mut cleared = CLEARED.lock().unwrap_or_else(std::sync::PoisonError::into_inner);
        if !cleared.contains(&self.staging_dir()) {
            // (what an earlier run left: closed or crashed mid-install. Whatever can't be cleared is in nobody's way)
            if let Err(e) = files::missing_ok(std::fs::remove_dir_all(self.staging_dir())) {
                log::warn!("{} couldn't be cleared: {e}", self.staging_dir().display());
            }
            cleared.push(self.staging_dir());
        }
        drop(cleared);
        self.staging_dir().join(format!("{}-{n}", *RUN))
    }

    /// A staging folder of its own for `archive`, with nothing in it yet.
    pub(super) fn staging_for(&self, archive: &Path, known: ModInfo) -> Result<Staged> {
        let staged = Staged {
            staging: self.staging_place(),
            archive: archive.to_owned(),
            layout: Layout::default(),
            own: Layout::default(),
            look: Look { used: 0, some: Vec::new(), trouble: None },
            title: None,
            page_name: None,
            info: known.clone(),
            known,
            fomod: None,
            answered: false,
            kept: Vec::new(),
            along: Vec::new(),
        };
        files::create_dirs([staged.all()])?;
        Ok(staged)
    }

    /// Puts a staged mod into `Mods\` as `name`, with its `Mod.toml`. An installed mod of that name is replaced (it
    /// goes to the Recycle Bin once the new one is in; its place in the load orders and whether it is on stay, as they are kept by name, and
    /// its update choice, the user's notes, whether it is a tool and ignored requirements, the files hidden from the game; with
    /// `keep_changes` what the user changed in its files too). Answers with the hidden files the new one doesn't have.
    pub fn finish(&self, staged: Staged, name: &FolderName, keep_changes: bool) -> Result<Vec<String>> {
        self.finish_beside(staged, name, name, keep_changes)
    }

    /// [`GameSetup::finish`] with what the installed mod `was` has kept (its notes, the user's changes) in the mod `name`:
    /// under another name, `was` stays as it is.
    pub fn finish_beside(
        &self,
        staged: Staged,
        was: &FolderName,
        name: &FolderName,
        keep_changes: bool,
    ) -> Result<Vec<String>> {
        let replaces = self.has_mod(was);
        let old = if replaces { self.mod_info_to_change(was)? } else { ModInfo::default() };
        let root = staged.root();
        let (moved, edited) = if replaces && staged.is_the_mod_itself() {
            self.keep_changes(was, &root)
        } else if replaces && keep_changes {
            self.carry_changes(was, &root)?
        } else {
            Default::default()
        };
        for (from, to) in &staged.along {
            let to = root.join(mod_files::inside(to)?);
            files::create_dirs(to.parent())?;
            // (the one there is the archive's own file by another name: never written into)
            files::missing_ok(std::fs::remove_file(&to)).map_err(io("replace", &to))?;
            std::fs::copy(from, &to).map_err(io("copy", from))?;
        }
        // (its requirements too, until its page is read again: the same page lists the same, mostly)
        let kept = ModInfo {
            updates: old.updates,
            notes: old.notes.or_else(|| staged.info.notes.clone()),
            imported_from: old.imported_from.or_else(|| staged.info.imported_from.clone()),
            tool: staged.info.tool.or(old.tool),
            page: staged.info.page.clone().or(old.page),
            from_game: if staged.info.from_game.is_empty() { old.from_game } else { staged.info.from_game.clone() },
            ignored_requirements: old.ignored_requirements,
            ignored_relations: old.ignored_relations,
            update_answers: UpdateAnswers {
                // (the same file again: its update is still to come)
                update: old.update_answers.update.filter(|_| old.nexus_file_id == staged.info.nexus_file_id),
                different: old.update_answers.different,
            },
            requirement: old.requirement,
            merged: if staged.is_the_mod_itself() { old.merged } else { Vec::new() },
            edited,
            moved,
            ..staged.info.clone()
        };
        let info = ModInfo { installed: Some(now()), ..kept };
        info.write(&root.join(mod_info::FILE))?;
        let (before, target) = (self.mods_dir().join(was), self.mods_dir().join(name));
        if let Some(picture) = info.picture.filter(|p| before.join(p).is_file() && !root.join(p).exists()) {
            std::fs::copy(before.join(&picture), root.join(&picture)).map_err(io("copy", before.join(&picture)))?;
        }
        let gone = if before.exists() { super::mod_files::hide_again(&before, &root)? } else { Vec::new() };
        let moved = files::replace_dir(&root, &target, &self.replaced_dir());
        drop(staged); // (its staging folder goes; the mod itself has moved out of it)
        moved.map(|()| gone)
    }
}

/// Where the file at `path` of an installed tool goes when its files, laid out `for_the_game` so far, are where the tool has
/// its `own`: to the one it is, else along with those beside it (its settings stay beside the program).
fn own_place(path: &str, for_the_game: &[String], own: &[String]) -> String {
    let is = |other: &&String| files::same_name(other, path);
    if let Some(same) = own.iter().find(is) {
        return same.clone();
    }
    let split = |path: &str| path.rsplit_once('\\').map_or_else(Default::default, |(dir, _)| dir.to_owned());
    let name = |path: &str| path.rsplit('\\').next().unwrap_or_default().to_lowercase();
    // (of several with its name the one whose folders are most like its own)
    let alike = |a: &str, b: &str| {
        let (a, b) = (a.to_lowercase(), b.to_lowercase());
        a.rsplit('\\').zip(b.rsplit('\\')).take_while(|(a, b)| a == b).count()
    };
    let now = |of: &str| own.iter().filter(|o| name(o) == name(of)).max_by_key(|o| alike(o, of));
    if let Some(now) = for_the_game.iter().find(is).and_then(|of| now(of)) {
        return now.clone();
    }
    let dirs = path.match_indices('\\').map(|(at, _)| &path[..at]).rev().chain([""]);
    for dir in dirs {
        let beside = for_the_game.iter().filter(|of| files::same_name(&split(of), dir));
        let to: BTreeSet<String> = beside.filter_map(|of| now(of)).map(|now| split(now)).collect();
        if let (Some(to), 1) = (to.first(), to.len()) {
            let rest = path[dir.len()..].trim_start_matches('\\');
            let to = if to.is_empty() { rest.to_owned() } else { format!("{to}\\{rest}") };
            return if own.iter().any(|o| files::same_name(o, &to)) { path.to_owned() } else { to };
        }
    }
    path.to_owned()
}

/// Unpacks an archive into `into`, by its type. (Both crates and 7-Zip keep every entry inside `into`: names that
/// would leave it, `..`, a drive or an alternate data stream, are refused or made safe.)
pub(super) fn unpack(archive: &Path, into: &Path, unpacker: Unpacker) -> Result<()> {
    unpack_as(archive, archive, into, unpacker)
}

/// [`unpack`] for an archive that may have another name by now: `named` has the ending it came with.
pub(super) fn unpack_as(archive: &Path, named: &Path, into: &Path, unpacker: Unpacker) -> Result<()> {
    let format = Format::of(archive, named);
    if format == Format::Rar {
        let seven_zip = unpacker.seven_zip.ok_or_else(|| Error::seven_zip("unpacking", "it isn't set up"))?;
        return crate::tools::extract(seven_zip, archive, into, unpacker.stop);
    }
    // (what Windows refuses, as on a full drive, says nothing against the archive)
    let refused = |e: &std::io::Error| {
        let source = std::io::Error::from_raw_os_error(e.raw_os_error()?);
        Some(Error::Io { action: "unpack", path: archive.to_owned(), source })
    };
    let bad = |message: String| Error::Parse { path: archive.to_owned(), message };
    let file = std::fs::File::open(archive).map_err(io("open", archive))?;
    let size = file.metadata().map_or(0, |m| m.len());
    let file = Watched { file, size, read: 0, unpacker };
    match format {
        Format::SevenZip => sevenz_rust2::decompress(file, into).map_err(|e| {
            use sevenz_rust2::Error::{FileOpen, Io};
            let known = if let Io(source, _) | FileOpen(source, _) = &e { refused(source) } else { None };
            known.unwrap_or_else(|| bad(e.to_string()))
        }),
        _ => zip::ZipArchive::new(file).and_then(|mut zip| zip.extract(into)).map_err(|e| {
            let known = if let zip::result::ZipError::Io(source) = &e { refused(source) } else { None };
            known.unwrap_or_else(|| bad(e.to_string()))
        }),
    }
}

/// An archive being read: tells how much of it was, and fails once it is to stop, which ends the unpacking.
struct Watched<'a> {
    file: std::fs::File,
    size: u64,
    read: u64,
    unpacker: Unpacker<'a>,
}

impl std::io::Read for Watched<'_> {
    #[allow(clippy::cast_precision_loss)] // (a share)
    fn read(&mut self, buf: &mut [u8]) -> std::io::Result<usize> {
        if self.unpacker.stop.is_some_and(|stop| stop.load(Ordering::Relaxed)) {
            return Err(std::io::Error::other("cancelled"));
        }
        let n = self.file.read(buf)?;
        self.read += n as u64;
        if let (Some(told), true) = (self.unpacker.told, self.size > 0) {
            // (its list of files is read more than once)
            told((self.read as f32 / self.size as f32).min(1.0));
        }
        Ok(n)
    }
}

impl std::io::Seek for Watched<'_> {
    fn seek(&mut self, to: std::io::SeekFrom) -> std::io::Result<u64> {
        self.file.seek(to)
    }
}

/// The name of the only thing in `dir`; None when there are more, or none.
fn only_entry(dir: &Path) -> Option<String> {
    let mut entries = std::fs::read_dir(dir).ok()?;
    let only = entries.next()?.ok()?;
    entries.next().is_none().then(|| only.file_name().to_string_lossy().into_owned())
}

/// Where the mod's files start in `all`, an unpacked archive: at its top, or in the one folder it holds when that is all there is (most
/// archives wrap their files in a folder named after the mod), unless that folder is content itself.
fn content_root(all: &Path, judge: Judge) -> String {
    let content = |name: &String| judge.plugin.is_some_and(|p| p.is_content(name) || p.is_whole(&all.join(name)));
    only_entry(all).filter(|only| all.join(only).is_dir() && !content(only)).unwrap_or_default()
}

/// Now, in UTC, as Mod.toml's `installed` takes it.
pub(crate) fn now() -> toml::value::Datetime {
    let secs = crate::clock::now();
    let (days, rest) = (secs / 86_400, secs % 86_400);
    // (days since 1970-01-01 to a civil date: Howard Hinnant's algorithm)
    let z = days.cast_signed() + 719_468;
    let era = z.div_euclid(146_097);
    let doe = z.rem_euclid(146_097);
    let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let day = doy - (153 * mp + 2) / 5 + 1;
    let month = if mp < 10 { mp + 3 } else { mp - 9 };
    let year = yoe + era * 400 + i64::from(month <= 2);
    format!("{year:04}-{month:02}-{day:02}T{:02}:{:02}:{:02}Z", rest / 3600, rest / 60 % 60, rest % 60)
        .parse()
        .expect("(a well-formed date)")
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::Write;

    const CRIMSON: Judge = Judge { plugin: Some(&stroma_crimson_desert::PLUGIN), game: None };

    #[test]
    fn an_archive_never_writes_outside_its_folder() {
        let tmp = tempfile::tempdir().unwrap();
        let archive = tmp.path().join("evil.zip");
        let outside = tmp.path().join("outside.txt");
        let absolute = outside.to_string_lossy().replace('\\', "/");
        zip_with(
            &archive,
            &[("../outside.txt", "x"), ("a/../../outside.txt", "x"), (&absolute, "x"), ("ok.txt", "fine")],
        );
        let into = tmp.path().join("into");
        std::fs::create_dir(&into).unwrap();
        // (refused or made safe, as long as nothing lands outside)
        let _ = unpack(&archive, &into, Unpacker::default());
        assert!(!outside.exists());
        let mut left = vec![];
        for e in walkdir(tmp.path()) {
            if !e.starts_with(&into) && e != archive && e != into {
                left.push(e);
            }
        }
        assert!(left.is_empty(), "written outside: {left:?}");
    }

    fn walkdir(dir: &Path) -> Vec<PathBuf> {
        let mut out = vec![];
        for e in std::fs::read_dir(dir).unwrap().flatten() {
            let p = e.path();
            if p.is_dir() {
                out.extend(walkdir(&p));
            }
            out.push(p);
        }
        out
    }

    /// A zip at `path` holding `entries` (name, content; a name ending in / is a folder).
    fn zip_with(path: &Path, entries: &[(&str, &str)]) {
        let mut zip = zip::ZipWriter::new(std::fs::File::create(path).unwrap());
        for (name, content) in entries {
            if name.ends_with('/') {
                zip.add_directory(*name, zip::write::SimpleFileOptions::default()).unwrap();
            } else {
                zip.start_file(*name, zip::write::SimpleFileOptions::default()).unwrap();
                zip.write_all(content.as_bytes()).unwrap();
            }
        }
        zip.finish().unwrap();
    }

    /// Stages and finishes `archive` as `name` (plain format).
    fn install(lib: &GameSetup, archive: &Path, name: &FolderName) -> Result<()> {
        let staged = lib.stage(archive, Judge::default(), Unpacker::default(), None)?;
        lib.finish(staged, name, true).map(|_| ())
    }

    fn library() -> (tempfile::TempDir, GameSetup) {
        let dir = tempfile::tempdir().unwrap();
        let lib = GameSetup::at(dir.path().join("Game"));
        lib.create_folders().unwrap();
        (dir, lib)
    }

    #[test]
    fn a_zip_packed_another_way_is_read_too() {
        let (dir, lib) = library();
        let methods = [zip::CompressionMethod::Bzip2, zip::CompressionMethod::Xz, zip::CompressionMethod::Ppmd];
        for (n, method) in methods.into_iter().enumerate() {
            let archive = dir.path().join(format!("Mod {n}.zip"));
            let mut zip = zip::ZipWriter::new(std::fs::File::create(&archive).unwrap());
            zip.start_file("a.txt", zip::write::SimpleFileOptions::default().compression_method(method)).unwrap();
            zip.write_all(b"the same text, the same text").unwrap();
            zip.finish().unwrap();
            let name = mod_name(&archive, None).unwrap();
            install(&lib, &archive, &name).unwrap();
            let text = std::fs::read_to_string(lib.mods_dir().join(name).join("a.txt")).unwrap();
            assert_eq!(text, "the same text, the same text", "{method}");
        }
    }

    #[test]
    fn unwraps_one_folder_and_records_the_source() {
        let (dir, lib) = library();
        let archive = dir.path().join("Cool Mod-1.0.zip");
        zip_with(&archive, &[("Cool Mod/", ""), ("Cool Mod/a.txt", "a"), ("Cool Mod/sub/b.txt", "b")]);
        let name = mod_name(&archive, None).unwrap();
        assert_eq!(name.as_str(), "Cool Mod");
        install(&lib, &archive, &name).unwrap();
        let mod_dir = lib.mods_dir().join("Cool Mod");
        assert_eq!(std::fs::read_to_string(mod_dir.join("a.txt")).unwrap(), "a");
        assert!(mod_dir.join("sub").join("b.txt").is_file());
        let info = lib.mod_info(&name);
        assert_eq!(info.source.as_deref(), Some(archive.display().to_string().as_str()));
        assert!(info.installed.is_some());
        assert_eq!(std::fs::read_dir(lib.dir.join(".installing")).unwrap().count(), 0, "staging cleared");
        assert!(archive.is_file(), "the archive stays where it was");
    }

    #[test]
    fn keeps_the_games_content_folders_and_loose_files() {
        let (dir, lib) = library();
        let asi = dir.path().join("asi.zip");
        zip_with(&asi, &[("bin64/x.asi", "x")]);
        // (the game's plugin names its content folders: alone in an archive, one stays)
        let staged = lib.stage(&asi, CRIMSON, Unpacker::default(), None).unwrap();
        lib.finish(staged, &mod_name(&asi, None).unwrap(), true).unwrap();
        assert!(lib.mods_dir().join("asi").join("bin64").join("x.asi").is_file());
        // (without a plugin, a folder alone is a wrapper)
        install(&lib, &asi, &FolderName::new("plain").unwrap()).unwrap();
        assert!(lib.mods_dir().join("plain").join("x.asi").is_file());
        let loose = dir.path().join("loose.zip");
        zip_with(&loose, &[("a.txt", "a"), ("b/c.txt", "c")]);
        install(&lib, &loose, &mod_name(&loose, None).unwrap()).unwrap();
        assert!(lib.mods_dir().join("loose").join("a.txt").is_file());
    }

    #[test]
    fn offers_the_new_name_of_a_renamed_file_only_for_the_name_stroma_gave() {
        let (dir, lib) = library();
        let old = dir.path().join("Muscle Shading-12-1-0-1700000000.zip");
        zip_with(&old, &[("a.txt", "a")]);
        let name = mod_name(&old, None).unwrap();
        install(&lib, &old, &name).unwrap();
        let renamed = dir.path().join("Muscle Shading Redux-12-1-1-1700000100.zip");
        zip_with(&renamed, &[("a.txt", "b")]);
        let staged = lib.stage(&renamed, Judge::default(), Unpacker::default(), None).unwrap();
        assert_eq!(lib.renamed_upstream(&staged, &name).as_deref(), Some("Muscle Shading Redux"));
        // (the same file's next version, or a name the user chose: nothing to offer)
        let same = dir.path().join("Muscle Shading-12-1-2-1700000200.zip");
        zip_with(&same, &[("a.txt", "c")]);
        assert_eq!(
            lib.renamed_upstream(&lib.stage(&same, Judge::default(), Unpacker::default(), None).unwrap(), &name),
            None
        );
        let own = lib.rename_mod(name.as_str(), "My Shading").unwrap();
        assert_eq!(lib.renamed_upstream(&staged, &own), None);
    }

    #[test]
    fn names_a_mod_after_its_page_and_its_file_when_the_page_has_more() {
        let name = |page, file, several| page_mod_name(page, &FolderName::new(file).unwrap(), several).to_string();
        assert_eq!(name("HD Dryads", "Main File", false), "HD Dryads");
        assert_eq!(
            name("Movie Upscale Project (4K)", "4K Game Movies", true),
            "Movie Upscale Project (4K) - 4K Game Movies"
        );
        // (a file named after its page loses those words; one that is only the page's name stays the page's)
        assert_eq!(
            name("DamiElf - Complete Elven Makeover", "DamiElf - Complete Elven Makeover - 01 - Body", true),
            "DamiElf - Complete Elven Makeover - 01 - Body"
        );
        assert_eq!(name("Celina and Julian Fix", "Celina and Julian Fix", true), "Celina and Julian Fix");
    }

    #[test]
    fn offers_page_names_only_to_mods_named_after_their_files() {
        let (dir, lib) = library();
        let put = |file: &str, id: u64| {
            let archive = dir.path().join(file);
            zip_with(&archive, &[("a.txt", file)]);
            let name = mod_name(&archive, None).unwrap();
            install(&lib, &archive, &name).unwrap();
            lib.edit_mod_info(name.as_str(), |info| {
                info.nexus_id = Some(id);
                info.source = Some(archive.to_string_lossy().into_owned());
            })
            .unwrap();
            name
        };
        put("Main File-999-1-0-1700000000.zip", 999);
        put("4K Game Movies-989-1-0-1700000000.zip", 989);
        put("4K Intro and Outro Package-989-1-0-1700000000.zip", 989);
        let triss = put("Triss-1257-1-0-1700000000.zip", 1257);
        lib.rename_mod(triss.as_str(), "My Triss").unwrap();
        let pages = BTreeMap::from([
            (999, "No More Radioactive Wheat".to_owned()),
            (989, "Movie Upscale Project (4K)".to_owned()),
            (1257, "Triss Merigold - Model Port".to_owned()),
        ]);
        let renames: Vec<(String, String)> =
            lib.page_renames(&pages).unwrap().into_iter().map(|(a, b)| (a.to_string(), b.to_string())).collect();
        assert_eq!(
            renames,
            [
                ("4K Game Movies".to_owned(), "Movie Upscale Project (4K) - 4K Game Movies".to_owned()),
                (
                    "4K Intro and Outro Package".to_owned(),
                    "Movie Upscale Project (4K) - 4K Intro and Outro Package".to_owned()
                ),
                ("Main File".to_owned(), "No More Radioactive Wheat".to_owned()),
            ]
        );
    }

    #[test]
    fn replaces_and_keeps_both() {
        let (dir, lib) = library();
        let archive = dir.path().join("m.zip");
        zip_with(&archive, &[("new.txt", "new")]);
        let name = mod_name(&archive, None).unwrap();
        std::fs::create_dir_all(lib.mods_dir().join("m")).unwrap();
        std::fs::write(lib.mods_dir().join("m").join("old.txt"), "old").unwrap();
        assert_eq!(lib.free_mod_name(&name).unwrap().as_str(), "m (2)");
        lib.set_mod_updates("m", Some(crate::library::mod_info::Updates::Ignore)).unwrap();
        let other = mod_info::DifferentFile { file: 7, group: None, date: 5, installed_offered: true };
        lib.edit_mod_info("m", |info| {
            info.nexus_file_id = Some(1);
            info.update_answers = UpdateAnswers { update: Some(2), different: vec![other.clone()] };
        })
        .unwrap();
        install(&lib, &archive, &name).unwrap();
        assert!(!lib.mods_dir().join("m").join("old.txt").exists());
        assert!(lib.mods_dir().join("m").join("new.txt").is_file());
        // (an update keeps what the mod does with its updates)
        assert_eq!(lib.mod_info(&name).updates, Some(crate::library::mod_info::Updates::Ignore));
        // (and which files aren't its update; the one that is has been put in)
        assert_eq!(lib.mod_info(&name).update_answers, UpdateAnswers { update: None, different: vec![other] });
    }

    #[test]
    fn unpacking_says_how_far_it_is_and_stops_when_told() {
        let (dir, lib) = library();
        let archive = dir.path().join("Big.zip");
        let text = "x".repeat(200_000);
        zip_with(&archive, &[("a.txt", &text), ("b.txt", &text)]);
        let far = std::cell::Cell::new(0.0_f32);
        let told = |now: f32| far.set(far.get().max(now));
        let unpacker = Unpacker { told: Some(&told), ..Unpacker::default() };
        assert!(lib.stage(&archive, Judge::default(), unpacker, None).is_ok());
        assert!(far.get() > 0.5, "{}", far.get());

        let stop = AtomicBool::new(true);
        let unpacker = Unpacker { stop: Some(&stop), ..Unpacker::default() };
        assert!(lib.stage(&archive, Judge::default(), unpacker, None).is_err());
        assert_eq!(std::fs::read_dir(lib.staging_dir()).unwrap().count(), 0, "what was unpacked is gone");
    }

    #[test]
    fn refuses_empty_and_broken_archives() {
        let (dir, lib) = library();
        let empty = dir.path().join("empty.zip");
        zip_with(&empty, &[]);
        assert!(install(&lib, &empty, &mod_name(&empty, None).unwrap()).is_err());
        let broken = dir.path().join("broken.zip");
        std::fs::write(&broken, "not a zip").unwrap();
        assert!(install(&lib, &broken, &mod_name(&broken, None).unwrap()).is_err());
        let rar = dir.path().join("Mod.rar");
        std::fs::write(&rar, "Rar!").unwrap();
        let e = install(&lib, &rar, &mod_name(&rar, None).unwrap()).unwrap_err();
        assert_eq!(e.to_string(), "7-Zip, unpacking: it isn't set up");
        assert!(!lib.has_mod(&mod_name(&broken, None).unwrap()));
    }

    #[test]
    fn knows_its_archives() {
        assert!(is_archive(Path::new("a.ZIP")));
        assert!(is_archive(Path::new("a.7z")));
        assert!(!is_archive(Path::new("a.txt")));
        assert!(is_archive(Path::new("a.rar")));
        assert_eq!(archives_named(), ".zip, .7z and .rar archives");
    }

    #[test]
    fn names_are_the_mods_without_what_nexus_adds() {
        let named = |file: &str, page: Option<&str>| mod_name(Path::new(file), page).unwrap().to_string();
        let way = "WaypointRoute 1.2.10 3931 1.2.10 2026-11-13T14-11Z bJyGDfUf5.zip";
        assert_eq!(named(way, None), "WaypointRoute");
        assert_eq!(named(way, Some("Waypoint Route")), "Waypoint Route");
        let body = "1_DamiElf - 01 - Body 3364 2.4.3 2026-11-07T01-34Z LVZD4oP7W.zip";
        assert_eq!(named(body, Some("DamiElf - Complete Elven Makeover")), "DamiElf - 01 - Body");
        for (file, name) in [
            (
                "Crimson Collection 1.3.1 - (everything included) 4190 1.3.1 2026-11-13T11-50Z F6Vo1vlvR.zip",
                "Crimson Collection - (everything included)",
            ),
            ("True Double Jump 1.0 4162 1 2026-11-08T22-00Z QnWuyN2Sq.zip", "True Double Jump"),
            ("Auto Mount for 6.00.01 4553 1.0.5 2026-12-01T11-24Z yz2XUgZbq.zip", "Auto Mount for 6.00.01"),
            ("CET 1.39.2 - Game version 2.51 107 1.39.2 2026-12-17T01-49Z ebPkbzBXl.zip", "CET - Game version 2.51"),
            ("Clean Death-495-1-4-1779441223.zip", "Clean Death"),
            ("Cool_Mod_v1.2b.zip", "Cool_Mod"),
            ("mod_settings_v0.2.21.zip-4885-0-2-21-1752938049.zip", "mod_settings"),
            ("Witcher 3.zip", "Witcher 3"),
            ("1.0.zip", "1.0"),
        ] {
            assert_eq!(named(file, None), name);
        }
    }

    #[test]
    fn knows_a_mod_of_another_version_of_the_same_file() {
        let (dir, lib) = library();
        let archive = |file: &str| {
            let path = dir.path().join(file);
            zip_with(&path, &[("a.txt", "a")]);
            path
        };
        let old = archive("Way 1.0 3931 1.0 2026-11-13T14-11Z bJyGDfUf5.zip");
        install(&lib, &old, &FolderName::new("My Way").unwrap()).unwrap();
        let found = |path: &Path| {
            lib.same_download(&lib.stage(path, Judge::default(), Unpacker::default(), None).unwrap()).unwrap()
        };
        assert_eq!(found(&old).as_deref(), Some("My Way"));
        let new = archive("Way 1.1 3931 1.1 2026-11-14T14-11Z cJyGDfUf5.zip");
        assert_eq!(found(&new).as_deref(), Some("My Way"));
        let other = archive("Way Extras 3931 1.1 2026-11-14T14-11Z dJyGDfUf5.zip");
        assert_eq!(found(&other), None, "another file of the page");
    }

    #[test]
    fn knows_a_mod_whose_file_is_the_same_on_its_page() {
        let (dir, lib) = library();
        let staged = |file: &str, id: u64| {
            let path = dir.path().join(file);
            zip_with(&path, &[("a.txt", "a")]);
            let mut staged = lib.stage(&path, Judge::default(), Unpacker::default(), None).unwrap();
            (staged.info.nexus_id, staged.info.nexus_file_id) = (Some(39), Some(id));
            staged
        };
        let old = FolderName::new("My Way").unwrap();
        lib.finish(staged("Way.zip", 7), &old, true).unwrap();
        // (downloaded again under another name, or its archive isn't known any more)
        assert_eq!(lib.same_download(&staged("Way Again.zip", 7)).unwrap().as_ref(), Some(&old));
        assert_eq!(lib.same_download(&staged("Other.zip", 8)).unwrap(), None);
    }

    #[test]
    fn knows_a_new_version_under_another_name_by_its_files() {
        let (dir, lib) = library();
        let staged = |file: &str, page: Option<u64>, files: &[&str]| {
            let path = dir.path().join(file);
            zip_with(&path, &files.iter().map(|f| (*f, "x")).collect::<Vec<_>>());
            let mut staged = lib.stage(&path, Judge::default(), Unpacker::default(), None).unwrap();
            staged.info.nexus_id = page;
            staged
        };
        let old = FolderName::new("Fur 7").unwrap();
        lib.finish(
            staged("Fur 7.zip", Some(39), &["modFur/a.ws", "modFur/b.ws", "modFur/c.ws", "bin/x.txt"]),
            &old,
            true,
        )
        .unwrap();
        let next = staged("Better Fur 8.zip", Some(39), &["modfur/A.ws", "modFur/b.ws", "modFur/d.ws", "bin/x.txt"]);
        assert_eq!(lib.looks_like(&next, &[]).unwrap().as_ref(), Some(&old));
        assert_eq!(lib.looks_like(&next, &["Fur 7"]).unwrap(), None, "just put in beside it");
        let looks = |page, files: &[&str]| lib.looks_like(&staged("Other.zip", page, files), &[]).unwrap();
        assert_eq!(looks(Some(40), &["modFur/a.ws", "modFur/b.ws", "modFur/c.ws", "bin/x.txt"]), None, "another page");
        assert_eq!(looks(None, &["modFur/a.ws", "modFur/b.ws", "modFur/c.ws", "bin/x.txt"]), None, "no page");
        assert_eq!(looks(Some(39), &["modFur/a.ws", "bin/y.txt"]), None, "a patch for it");
        assert_eq!(looks(Some(39), &["modFurShort/a.ws", "bin/z.txt"]), None, "files of its own");
    }

    #[test]
    fn a_version_beside_the_old_one_has_what_that_one_kept_and_leaves_it() {
        let (dir, lib) = library();
        let name = FolderName::new("Lamp").unwrap();
        let of = |version: &str| {
            let archive = dir.path().join(format!("Lamp {version}.zip"));
            zip_with(&archive, &[("a.txt", version), ("b.txt", version)]);
            archive
        };
        install(&lib, &of("1"), &name).unwrap();
        lib.set_mod_notes("Lamp", "mine").unwrap();
        lib.hide_mod_files("Lamp", &["b.txt".into()], true).unwrap();
        let staged = lib.stage(&of("2"), Judge::default(), Unpacker::default(), None).unwrap();
        let new = lib.free_mod_name(&name).unwrap();
        lib.finish_beside(staged, &name, &new, true).unwrap();
        let text = |name: &FolderName| std::fs::read_to_string(lib.mods_dir().join(name).join("a.txt")).unwrap();
        assert_eq!((text(&name), text(&new)), ("1".into(), "2".into()));
        assert_eq!(lib.mod_info(&new).notes.as_deref(), Some("mine"));
        assert!(lib.mod_files("Lamp (2)").unwrap().iter().any(|f| f.hidden));
        assert_eq!(lib.mod_info(&name).notes.as_deref(), Some("mine"));
    }

    #[test]
    fn installs_7z() {
        let (dir, lib) = library();
        let content = dir.path().join("content");
        std::fs::create_dir_all(content.join("Seven").join("files")).unwrap();
        std::fs::write(content.join("Seven").join("files").join("a.txt"), "a").unwrap();
        let archive = dir.path().join("Seven.7z");
        sevenz_rust2::compress_to_path(content.join("Seven"), &archive).unwrap();
        install(&lib, &archive, &mod_name(&archive, None).unwrap()).unwrap();
        // (a folder alone in the archive is a wrapper without a game plugin naming it content)
        assert_eq!(std::fs::read_to_string(lib.mods_dir().join("Seven").join("a.txt")).unwrap(), "a");
    }

    #[test]
    fn dmm_mods_are_flattened_and_named_by_their_title() {
        let (dir, lib) = library();
        let archive = dir.path().join("Smaller Crosshair 4100 1.2 2026-11-01T00-00Z abc.zip");
        zip_with(
            &archive,
            &[
                ("Smaller Crosshair/manifest.json", r#"{"title":"Smaller Crosshair","version":"1.2","author":"A"}"#),
                ("Smaller Crosshair/files/0012/ui/crosshair.css", "css"),
            ],
        );
        let staged = lib.stage(&archive, CRIMSON, Unpacker::default(), None).unwrap();
        let name = staged.name().unwrap();
        assert_eq!(name.as_str(), "Smaller Crosshair");
        lib.finish(staged, &name, true).unwrap();
        let mod_dir = lib.mods_dir().join("Smaller Crosshair");
        assert!(mod_dir.join("ui").join("crosshair.css").is_file());
        assert!(!mod_dir.join("manifest.json").exists() && !mod_dir.join("files").exists());
        let info = lib.mod_info(&name);
        assert_eq!((info.version.as_deref(), info.author.as_deref()), (Some("1.2"), Some("A")));
    }

    #[test]
    fn a_tools_files_stay_as_its_archive_has_them() {
        let (tmp, lib) = library();
        let files =
            [("Tool 1\\Tool.exe", ""), ("Tool 1\\ui\\x.css", ""), ("Tool 1\\meta\\1.paz", ""), ("note.txt", "")];
        let mut staged = stage(&lib, tmp.path(), "tool.zip", &files);
        staged.keep_as_tool(Some("Tool 1".into())).unwrap();
        assert_eq!(laid(&staged), [r"meta\1.paz", "Tool.exe", r"ui\x.css"]);
        assert_eq!((staged.info.tool, staged.info.layout.is_none()), (Some(mod_info::ToolFiles::Own), true));
        let name = FolderName::new("Tool").unwrap();
        lib.finish(staged, &name, false).unwrap();
        assert_eq!(lib.mod_info(&name).tool, Some(mod_info::ToolFiles::Own));
    }

    const FOMOD: &str = r#"<config><moduleName>M</moduleName><requiredInstallFiles>
        <folder source="00" destination="" /></requiredInstallFiles></config>"#;

    #[test]
    fn a_tool_mod_can_leave_the_game_and_keeps_its_installers_choice() {
        let (tmp, lib) = library();
        let name = FolderName::new("Tool").unwrap();
        let of_the_game = |lib: &GameSetup| {
            let mut staged = stage(lib, tmp.path(), "tool.zip", &[("Tool.exe", ""), ("ui/x.css", "")]);
            staged.info.tool = Some(mod_info::ToolFiles::Game);
            lib.finish(staged, &name, false).unwrap();
        };
        of_the_game(&lib);
        let mut staged =
            stage(&lib, tmp.path(), "f.zip", &[("fomod/ModuleConfig.xml", FOMOD), ("00/T.exe", ""), ("01/T.exe", "")]);
        staged.fomod_ready(|_| FileState::Missing, CRIMSON).unwrap();
        staged.keep_as_tool(Some("01".into())).unwrap();
        assert_eq!(laid(&staged), ["T.exe"], "what the installer chose, not the archive");
        lib.finish(staged, &name, false).unwrap();
        assert_eq!(lib.mod_info(&name).tool, Some(mod_info::ToolFiles::Own));
    }

    #[test]
    fn a_mod_made_a_tool_gets_its_archives_own_folders_back() {
        let (tmp, lib) = library();
        let night_city = Judge { plugin: crate::plugins::for_steam(1_091_500), game: None };
        let archive = tmp.path().join("Tool.zip");
        zip_with(&archive, &[("Tool.exe", ""), ("sample.archive", "")]);
        let staged = lib.stage(&archive, night_city, Unpacker::default(), None).unwrap();
        assert_eq!(laid(&staged), [r"archive\pc\mod\sample.archive", "Tool.exe"], "for the game");
        let name = FolderName::new("Tool").unwrap();
        lib.finish(staged, &name, false).unwrap();
        let again =
            || lib.stage_again(&name, night_city, Unpacker::default()).unwrap().made_tool(&lib, &name, &[]).unwrap();
        let staged = again().unwrap();
        assert_eq!(laid(&staged), ["sample.archive", "Tool.exe"]);
        lib.finish(staged, &name, false).unwrap();
        assert_eq!(lib.mod_info(&name).tool, Some(mod_info::ToolFiles::Own));
        assert!(again().is_none(), "nothing left to do");
        let dir = lib.mods_dir().join(&name);
        crate::testing::files(&dir, &[("Tool.ini", "written by it")]);
        assert!(again().is_none(), "what the tool wrote is no reason");
        std::fs::remove_file(&archive).unwrap();
        assert!(again().is_none(), "(its archive is gone)");
    }

    #[test]
    fn what_a_tool_wrote_goes_along_when_it_gets_its_own_folders() {
        let (tmp, lib) = library();
        let night_city = Judge { plugin: crate::plugins::for_steam(1_091_500), game: None };
        let archive = tmp.path().join("Tool.zip");
        zip_with(&archive, &[("Tool.exe", "exe"), ("Tool.ini", "as it came"), ("sample.archive", "s")]);
        let name = FolderName::new("Tool").unwrap();
        let staged = lib.stage(&archive, night_city, Unpacker::default(), None).unwrap();
        lib.finish(staged, &name, false).unwrap();
        let dir = lib.mods_dir().join(&name);
        crate::testing::files(&dir, &[("Tool.ini", "as I like it"), ("Output\\made.txt", "made")]);
        crate::testing::files(&dir, &[(r"archive\pc\mod\sample.archive", "changed")]);

        let staged = lib.stage_again(&name, night_city, Unpacker::default()).unwrap();
        let mut staged = staged.made_tool(&lib, &name, &[]).unwrap().unwrap();
        staged.keep_as_tool(None).unwrap(); // (as the install does once more)
        lib.finish(staged, &name, true).unwrap();
        let read = |path: &str| std::fs::read_to_string(dir.join(path)).unwrap();
        assert_eq!((read("Tool.ini"), read("Output\\made.txt")), ("as I like it".into(), "made".into()));
        assert_eq!((read("sample.archive"), read("Tool.exe")), ("changed".into(), "exe".into()));
        assert!(!dir.join("archive").exists());
    }

    #[test]
    fn a_tools_file_goes_where_those_beside_it_go() {
        let all = |paths: &[&str]| paths.iter().map(|p| (*p).to_owned()).collect::<Vec<_>>();
        let game = all(&[r"bin\Tool\T.exe", r"bin\Tool\d\a.ini", r"data\x.pak", "r.txt"]);
        let own = all(&["T.exe", r"d\a.ini", "x.pak", "r.txt"]);
        let place = |path: &str| own_place(path, &game, &own);
        assert_eq!(place(r"BIN\tool\T.exe"), "T.exe");
        assert_eq!(place(r"bin\Tool\T.ini"), "T.ini", "beside the program");
        assert_eq!(place(r"bin\Tool\d\new\b.ini"), r"d\new\b.ini");
        assert_eq!(place(r"bin\Tool\r.txt"), r"bin\Tool\r.txt", "never over another file");
        assert_eq!(place(r"logs\l.txt"), r"logs\l.txt");
    }

    #[test]
    fn what_an_installer_chose_isnt_taken_from_a_tool() {
        let (tmp, lib) = library();
        let name = FolderName::new("Tool").unwrap();
        let mut staged =
            stage(&lib, tmp.path(), "f.zip", &[("fomod/ModuleConfig.xml", FOMOD), ("00/T.exe", ""), ("01/T.exe", "")]);
        staged.fomod_ready(|_| FileState::Missing, CRIMSON).unwrap();
        staged.info.fomod = vec![fomod::Answer { step: "s".into(), group: "g".into(), chosen: vec!["c".into()] }];
        lib.finish(staged, &name, false).unwrap();
        let again = lib.stage_again(&name, CRIMSON, Unpacker::default()).unwrap();
        assert!(again.made_tool(&lib, &name, &[]).unwrap().is_none());
    }

    #[test]
    fn an_installers_files_go_where_the_games_mods_start() {
        let (tmp, lib) = library();
        let skyrim = Judge { plugin: crate::plugins::for_steam(489_830), game: None };
        let laid_out = |files: &[(&str, &str)]| {
            let archive = tmp.path().join("f.zip");
            zip_with(&archive, &[&[("fomod/ModuleConfig.xml", FOMOD)], files].concat());
            let mut staged = lib.stage(&archive, skyrim, Unpacker::default(), None).unwrap();
            staged.fomod_ready(|_| FileState::Missing, skyrim).unwrap();
            laid(&staged)
        };
        assert_eq!(
            laid_out(&[("00/ParticleLights/lamp.ini", ""), ("00/r.txt", "")]),
            [r"Data\ParticleLights\lamp.ini", "r.txt"]
        );
        assert_eq!(laid_out(&[("00/Data/Lamps/a.ini", "")]), [r"Data\Lamps\a.ini"]);
        assert_eq!(laid_out(&[("00/meshes/a.nif", ""), ("00/Lamps/a.ini", "")]).len(), 2);
    }

    #[test]
    fn an_unfinished_stage_is_removed() {
        let (dir, lib) = library();
        let archive = dir.path().join("m.zip");
        zip_with(&archive, &[("a.txt", "a")]);
        let staged = lib.stage(&archive, Judge::default(), Unpacker::default(), None).unwrap();
        assert_eq!(std::fs::read_dir(lib.dir.join(".installing")).unwrap().count(), 1);
        drop(staged);
        assert_eq!(std::fs::read_dir(lib.dir.join(".installing")).unwrap().count(), 0);
    }

    /// Stages a Crimson Desert archive of `entries` named `file`.
    fn stage(lib: &GameSetup, dir: &Path, file: &str, entries: &[(&str, &str)]) -> Staged {
        let archive = dir.join(file);
        zip_with(&archive, entries);
        lib.stage(&archive, CRIMSON, Unpacker::default(), None).unwrap()
    }

    /// The mod's files as laid out now.
    fn laid(staged: &Staged) -> Vec<String> {
        let list = mod_files::list(&staged.root(), &[]).unwrap();
        list.into_iter().filter(|f| !f.dir).map(|f| f.path).collect()
    }

    #[test]
    fn folders_too_many_and_an_archive_inside_are_seen_through() {
        let (dir, lib) = library();
        let deep = [("Cool/README.txt", ""), ("Cool/Root/bin64/x.asi", "x")];
        assert_eq!(laid(&stage(&lib, dir.path(), "deep.zip", &deep)), ["bin64\\x.asi"]);
        // (the game's own folder is no wrapper, unless the game gets nothing from it so)
        assert_eq!(laid(&stage(&lib, dir.path(), "own.zip", &[("ui/x.css", "x")])), ["ui\\x.css"]);
        let named = [("UI/bin64/x.asi", "x"), ("UI/readme.txt", "")];
        assert_eq!(laid(&stage(&lib, dir.path(), "named.zip", &named)), ["bin64\\x.asi", "readme.txt"]);

        let inner = dir.path().join("Inner.zip");
        zip_with(&inner, &[("Inner/ui/x.css", "x")]);
        let outer = dir.path().join("outer.zip");
        let mut zip = zip::ZipWriter::new(std::fs::File::create(&outer).unwrap());
        zip.start_file("Inner.zip", zip::write::SimpleFileOptions::default()).unwrap();
        zip.write_all(&std::fs::read(&inner).unwrap()).unwrap();
        zip.finish().unwrap();
        let staged = lib.stage(&outer, CRIMSON, Unpacker::default(), None).unwrap();
        assert_eq!(laid(&staged), ["ui\\x.css"]);
        assert_eq!(staged.layout().root, "Inner.zip\\Inner");
        assert_eq!(staged.info.layout, None, "found by Stroma itself");
    }

    /// Stages a Crimson Desert archive that holds the archives `inner`, in a folder and beside a readme.
    fn stage_several(lib: &GameSetup, dir: &Path, file: &str, inner: &[(&str, &[(&str, &str)])]) -> Staged {
        let outer = dir.join(file);
        let mut zip = zip::ZipWriter::new(std::fs::File::create(&outer).unwrap());
        let options = zip::write::SimpleFileOptions::default();
        zip.start_file("Pick/readme.txt", options).unwrap();
        for (name, entries) in inner {
            let made = dir.join(name);
            zip_with(&made, entries);
            zip.start_file(format!("Pick/{name}"), options).unwrap();
            zip.write_all(&std::fs::read(&made).unwrap()).unwrap();
        }
        zip.finish().unwrap();
        lib.stage(&outer, CRIMSON, Unpacker::default(), None).unwrap()
    }

    #[test]
    fn an_archive_is_what_it_holds_not_what_it_is_called() {
        let (dir, lib) = library();
        let at = |name: &str| dir.path().join(name);
        zip_with(&at("a.zip"), &[("ui/x.css", "x")]);
        std::fs::rename(at("a.zip"), at("a.7z")).unwrap();
        assert_eq!(laid(&lib.stage(&at("a.7z"), CRIMSON, Unpacker::default(), None).unwrap()), ["ui\\x.css"]);

        std::fs::create_dir_all(at("in/ui")).unwrap();
        std::fs::write(at("in/ui/y.css"), "y").unwrap();
        sevenz_rust2::compress_to_path(at("in"), at("b.zip")).unwrap();
        assert_eq!(laid(&lib.stage(&at("b.zip"), CRIMSON, Unpacker::default(), None).unwrap()), ["ui\\y.css"]);

        std::fs::write(at("c.zip"), b"Rar!\x1a\x07\x01\0").unwrap();
        assert!(needs_seven_zip(&at("c.zip")) && !needs_seven_zip(&at("a.7z")));
        let why = lib.stage(&at("c.zip"), CRIMSON, Unpacker::default(), None).unwrap_err().to_string();
        assert!(why.contains("7-Zip"), "{why}");
        // (not there, or something else before it: its name says it)
        std::fs::write(at("d.rar"), "no archive").unwrap();
        assert!(needs_seven_zip(&at("d.rar")) && needs_seven_zip(Path::new("Pick/A.rar")));
        assert!(!needs_seven_zip(Path::new("Pick/A.zip")));
    }

    #[test]
    fn archives_side_by_side_are_the_mods_variants_or_modules() {
        let (dir, lib) = library();
        let parts = |staged: &Staged| {
            let parts = staged.info.parts().expect("it has parts");
            (parts.kind, parts.list.iter().map(|p| p.folder.clone()).collect::<Vec<_>>())
        };
        // (the same file in each, one of them in a wrapper; a name that ends in a space without its extension)
        let same: &[(&str, &[(&str, &str)])] =
            &[("Black .zip", &[("Black/ui/x.css", "b")]), ("White 1.2.zip", &[("ui/x.css", "w")])];
        let staged = stage_several(&lib, dir.path(), "same.zip", same);
        assert_eq!(staged.look().trouble, None);
        assert_eq!(parts(&staged), (stroma_game_api::PartsKind::Variants, vec!["Black".into(), "White 1.2".into()]));
        assert_eq!(staged.info.layout, None, "found by Stroma itself");

        let other: &[(&str, &[(&str, &str)])] = &[("A.zip", &[("ui/a.css", "a")]), ("B.zip", &[("ui/b.css", "b")])];
        let staged = stage_several(&lib, dir.path(), "other.zip", other);
        assert_eq!(parts(&staged).0, stroma_game_api::PartsKind::Modules);
        assert!(!holds_one_for_seven_zip(&dir.path().join("other.zip")));
        zip_with(&dir.path().join("rar.zip"), &[("Pick/A.rar", "")]);
        assert!(holds_one_for_seven_zip(&dir.path().join("rar.zip")));

        // (the game's own folder at an archive's top is no wrapper; the outer archive's neither)
        let staged = stage(&lib, dir.path(), "top.zip", &[("ui/x.css", "x")]);
        assert_eq!((&staged.look().trouble, laid(&staged)), (&None, vec!["ui\\x.css".to_string()]));

        // (one the user sorted by hand, by the archive's name, is found the same way in the next version)
        let mut by_hand = lib.stage(&dir.path().join("same.zip"), CRIMSON, Unpacker::default(), None).unwrap();
        by_hand.info.layout = Some(Layout::of("Pick\\White 1.2.zip".into()));
        let name = by_hand.name().unwrap();
        lib.finish(by_hand, &name, true).unwrap();
        let again = lib.stage(&dir.path().join("same.zip"), CRIMSON, Unpacker::default(), Some(&name)).unwrap();
        assert_eq!((laid(&again), again.info.parts().is_none()), (vec!["ui\\x.css".to_string()], true));
    }

    #[test]
    fn what_stroma_cant_place_the_user_sorts_once() {
        let files = |v: &'static str| {
            let at = |path: &str| format!("Sword {v}/{path}");
            [at("Black/bin64/x.asi"), at("Gold/bin64/x.asi"), at("Gold/bin64/y.ini"), at("more/z.ini")]
        };
        let (dir, lib) = library();
        let staged_of = |v: &'static str| {
            let all = files(v);
            // (three folders, so they aren't variants of each other)
            stage(
                &lib,
                dir.path(),
                &format!("Sword {v} 77 {v} 2026-11-13T14-11Z b.zip"),
                &all.each_ref().map(|f| (f.as_str(), v)),
            )
        };
        let mut staged = staged_of("1.0");
        assert_eq!(staged.look().trouble.as_ref().map(|t| t.kind), Some(Kind::Misplaced));
        let layout = Layout {
            root: "Sword 1.0\\Gold".into(),
            without: vec!["Sword 1.0\\Gold\\bin64\\y.ini".into()],
            moved: vec![crate::library::layout::Moved {
                from: "Sword 1.0\\more\\z.ini".into(),
                to: "bin64\\z.ini".into(),
            }],
        };
        staged.lay_out(&layout, CRIMSON).unwrap();
        assert_eq!(laid(&staged), ["bin64\\x.asi", "bin64\\z.ini"]);
        assert_eq!((staged.look().used, &staged.look().trouble), (2, &None));
        let name = staged.name().unwrap();
        lib.finish(staged, &name, true).unwrap();
        assert_eq!(lib.mod_info(&name).layout.unwrap().root, "*\\Gold");

        // (the next version goes the same way, and its archive can be sorted again)
        let staged = staged_of("1.1");
        assert_eq!(laid(&staged), ["bin64\\x.asi", "bin64\\z.ini"]);
        lib.finish(staged, &name, true).unwrap();
        let mut again = lib.stage_again(&name, CRIMSON, Unpacker::default()).unwrap();
        assert_eq!(again.layout().root, "Sword 1.1\\Gold");
        again.lay_out(&Layout::of("Sword 1.1\\Black".into()), CRIMSON).unwrap();
        lib.finish(again, &name, true).unwrap();
        assert!(!lib.mods_dir().join(&name).join("bin64\\z.ini").exists());
        assert!(lib.mod_info(&name).nexus_id.is_some(), "what was known of it stays");
    }

    #[test]
    fn a_mod_without_its_archive_is_sorted_from_its_own_files() {
        let (_dir, lib) = library();
        let name = FolderName::new("A").unwrap();
        let dir = lib.mods_dir().join(&name);
        std::fs::create_dir_all(dir.join("Cool\\bin64")).unwrap();
        std::fs::write(dir.join("Cool\\bin64\\x.ini"), "mine").unwrap();
        let edited = vec![mod_info::Edited { file: "Cool\\bin64\\x.ini".into(), original: "00".into() }];
        ModInfo { author: Some("B".into()), edited, ..ModInfo::default() }.write(&dir.join(mod_info::FILE)).unwrap();
        let mut staged = lib.stage_again(&name, CRIMSON, Unpacker::default()).unwrap();
        assert!(staged.look().trouble.is_some());
        staged.lay_out(&Layout::of("Cool".into()), CRIMSON).unwrap();
        assert!(staged.is_the_mod_itself());
        lib.finish(staged, &name, true).unwrap();
        let info = lib.mod_info(&name);
        assert_eq!((info.author.as_deref(), info.layout), (Some("B"), None));
        assert_eq!(std::fs::read_to_string(dir.join("bin64\\x.ini")).unwrap(), "mine");
        assert!(!dir.join("Cool").exists());
        assert_eq!((info.edited[0].file.as_str(), info.edited[0].original.as_str()), ("bin64\\x.ini", "00"));
    }

    #[test]
    fn dates_are_utc() {
        let text = now().to_string();
        assert!(text.len() == 20 && text.ends_with('Z') && text.starts_with("20"), "{text}");
    }
}
