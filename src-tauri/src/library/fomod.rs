//! FOMOD installers (#61): an archive with `fomod\ModuleConfig.xml` says itself which of its files go where, after a
//! few questions (steps of groups of options, each with a description and a picture). The format is the same for
//! every game, so it is the core's, not a game plugin's.
//!
//! What it has: files always installed; steps, each shown or not by the flags earlier answers set; groups that take
//! exactly one, at most one, at least one, all or any of their options; options with their files, the flags they set,
//! and whether they are required, recommended, optional or not usable (fixed, or by flags and the files the game
//! has); files installed when flags or the game's files say so; a priority for each file, the higher one winning.
//! The game's version (`gameDependency`) and the installer program's own (`fommDependency`) count as met.
//!
//! [`Installer`] holds an archive's installer; the answers ([`Answer`]) go into `Mod.toml`, so an update can take them
//! again ([`Installer::fits`]) and Change Options... starts from them.

use std::collections::{BTreeMap, HashMap, HashSet};
use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};
use stroma_game_api::GamePlugin;

use crate::error::{io, Error, Result};
use crate::files::{name_key, same_name};
use crate::library::check::Judge;
use crate::library::layout::{inside, join};
use crate::library::load_order::{Entry as Line, LoadOrder};

/// Where the installer is, in the folder its files start in, and what it says of the mod.
const CONFIG: &str = "fomod\\ModuleConfig.xml";
const INFO: &str = "fomod\\info.xml";

/// The options chosen in one group (`[[fomod]]` in `Mod.toml`).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub struct Answer {
    pub step: String,
    pub group: String,
    #[serde(default)]
    pub chosen: Vec<String>,
}

/// How many of its options a group takes.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub enum GroupKind {
    AtLeastOne,
    AtMostOne,
    ExactlyOne,
    All,
    Any,
}

/// What an option is for this game, as its installer says.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub enum OptionKind {
    Required,
    Recommended,
    Optional,
    CouldBeUsable,
    NotUsable,
}

/// What a file the installer asks about is in the game: there and used, in a mod that is off, or not there.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum FileState {
    Active,
    Inactive,
    Missing,
}

/// What a file a mod's installer asks about is, by its path as the installer has it: used by the game, being in its folder
/// or in a mod of `mods` that is on in `order`; not used, as its mod is off or it is a plugin file that is off; or nowhere.
pub fn file_state<'a>(judge: Judge<'a>, order: &LoadOrder, mods: &Path) -> impl Fn(&str) -> FileState + 'a {
    let mods: Vec<(PathBuf, bool)> = order
        .entries
        .iter()
        .filter_map(|line| match line {
            Line::Mod { name, enabled, .. } => Some((mods.join(name), *enabled)),
            Line::Separator { .. } => None,
        })
        .collect();
    let plugins: HashMap<String, bool> = order.plugins.iter().map(|p| (name_key(&p.name), p.enabled)).collect();
    let start = judge.plugin.and_then(GamePlugin::mods_start_in);
    let folder = judge.plugin.and_then(GamePlugin::plugin_files).map(|files| files.folder.as_str());
    move |path| {
        // (some name it from the game's folder all the same)
        let places = [start.map(|start| join(start, path)), Some(path.to_owned())];
        let found = places.iter().flatten().find_map(|path| {
            let there = |dir: &Path| dir.join(path).is_file();
            let on = |name: &str| plugins.get(&name_key(name)).is_none_or(|on| *on);
            let is_on = folder.and_then(|folder| inside(path, folder)).is_none_or(on);
            if judge.game.is_some_and(there) || mods.iter().any(|(dir, on)| *on && there(dir)) {
                Some(if is_on { FileState::Active } else { FileState::Inactive })
            } else {
                mods.iter().any(|(dir, _)| there(dir)).then_some(FileState::Inactive)
            }
        });
        found.unwrap_or(FileState::Missing)
    }
}

/// A file or folder to install: where it is (in the installer's folder) and where it goes.
#[derive(Debug, Clone)]
struct Entry {
    source: String,
    /// None: where it is.
    destination: Option<String>,
    folder: bool,
    priority: i64,
    /// Installed whether the option is chosen or not, or whenever the option is usable.
    always: bool,
    if_usable: bool,
}

#[derive(Debug, Clone)]
enum Condition {
    All(Vec<Condition>),
    Any(Vec<Condition>),
    Flag { name: String, value: String },
    File { path: String, state: FileState },
    Met,
}

#[derive(Debug, Clone)]
struct Choice {
    name: String,
    description: Option<String>,
    image: Option<String>,
    files: Vec<Entry>,
    flags: Vec<(String, String)>,
    /// What it is: by default, and where a condition holds.
    kind: OptionKind,
    kinds: Vec<(Condition, OptionKind)>,
}

#[derive(Debug, Clone)]
struct Group {
    name: String,
    kind: GroupKind,
    options: Vec<Choice>,
}

#[derive(Debug, Clone)]
struct Step {
    name: String,
    visible: Condition,
    groups: Vec<Group>,
}

impl Entry {
    /// Where the archive's file `path` goes, if this installs it; `source`: its own source, from the archive's top.
    fn place_of(&self, path: &str, source: &str) -> Option<String> {
        let rest = inside(path, source)?;
        let to = match (&self.destination, self.folder) {
            (None, _) => join(&self.source, rest),
            (Some(d), true) => join(d, rest),
            (Some(d), false) => d.clone(),
        };
        (!to.is_empty() && (self.folder || rest.is_empty())).then_some(to)
    }
}

/// What [`Installer::guess`] found.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Guess {
    /// Only these answers install what is there.
    One(Vec<Answer>),
    /// More than one set of answers does.
    Several,
    /// None does: files were changed since, or another version was installed.
    None,
    /// There are too many to try.
    TooMany,
}

/// How many sets of answers [`Installer::guess`] tries at most: each goes through all of the archive's files.
const MOST_TRIES: usize = 1000;

/// [`Installer::guess`] at work.
struct Search<'a> {
    paths: &'a [String],
    same: &'a dyn Fn(&str, &str) -> Option<bool>,
    count: usize,
    stop: &'a dyn Fn() -> bool,
    tries: usize,
    found: Vec<Vec<Answer>>,
}

/// An archive's installer.
#[derive(Debug, Clone)]
pub struct Installer {
    /// The archive's folder that holds `fomod\` (empty: its top); the paths it names start there.
    base: String,
    name: Option<String>,
    image: Option<String>,
    required: Vec<Entry>,
    steps: Vec<Step>,
    conditional: Vec<(Condition, Vec<Entry>)>,
    /// What the files its conditions name are in the game (by [`key`]); one not here is missing.
    files: HashMap<String, FileState>,
    /// What `info.xml` says of the mod.
    pub about: About,
}

/// What an installer's `info.xml` says of the mod.
#[derive(Debug, Clone, Default)]
pub struct About {
    pub author: Option<String>,
    pub version: Option<String>,
    pub description: Option<String>,
}

/// What the install dialog asks: the installer's name for the mod, its picture (a path in the archive), and the
/// steps for the answers it starts with.
#[derive(Debug, Clone, Serialize)]
pub struct Question {
    pub name: Option<String>,
    pub image: Option<String>,
    #[serde(flatten)]
    pub state: State,
}

/// A step as the install dialog shows it.
#[derive(Debug, Clone, Serialize)]
pub struct StepView {
    pub name: String,
    pub groups: Vec<GroupView>,
}

#[derive(Debug, Clone, Serialize)]
pub struct GroupView {
    pub name: String,
    pub kind: GroupKind,
    pub options: Vec<OptionView>,
}

#[derive(Debug, Clone, Serialize)]
pub struct OptionView {
    pub name: String,
    pub description: Option<String>,
    /// Its picture's path in the archive.
    pub image: Option<String>,
    pub kind: OptionKind,
}

/// The installer for some answers: the steps shown, and the answers as they hold (required options on, unusable ones
/// off, a group that needs one with one).
#[derive(Debug, Clone, Serialize)]
pub struct State {
    pub steps: Vec<StepView>,
    pub answers: Vec<Answer>,
    /// They install no file (patches for other mods, none chosen).
    pub nothing: bool,
}

/// A path as the installer's conditions are matched: `\` between names, no case.
fn key(path: &str) -> String {
    name_key(path.replace('/', "\\").trim_matches('\\'))
}

/// A path the installer names, as the archive's are written; `.` in it is the folder it is in already.
fn tidy(path: &str) -> String {
    path.split(['/', '\\']).filter(|part| !matches!(*part, "" | ".")).collect::<Vec<_>>().join("\\")
}

fn is(node: roxmltree::Node, name: &str) -> bool {
    node.is_element() && node.tag_name().name().eq_ignore_ascii_case(name)
}

fn child<'a, 'i>(node: roxmltree::Node<'a, 'i>, name: &str) -> Option<roxmltree::Node<'a, 'i>> {
    node.children().find(|c| is(*c, name))
}

fn children<'a, 'i>(
    node: roxmltree::Node<'a, 'i>,
    name: &'static str,
) -> impl Iterator<Item = roxmltree::Node<'a, 'i>> {
    node.children().filter(move |c| is(*c, name))
}

fn attr<'a>(node: roxmltree::Node<'a, '_>, name: &str) -> Option<&'a str> {
    node.attributes().find(|a| a.name().eq_ignore_ascii_case(name)).map(|a| a.value())
}

fn text(node: Option<roxmltree::Node>) -> Option<String> {
    let text: String = node?.descendants().filter(roxmltree::Node::is_text).filter_map(|n| n.text()).collect();
    let text = text.trim();
    (!text.is_empty()).then(|| text.to_owned())
}

/// Things in the order the installer asks for (by name unless it says `Explicit`, as the format's default).
fn ordered<T>(node: roxmltree::Node, mut list: Vec<T>, name: impl Fn(&T) -> String) -> Vec<T> {
    match attr(node, "order").unwrap_or("Ascending") {
        o if o.eq_ignore_ascii_case("Explicit") => {}
        o if o.eq_ignore_ascii_case("Descending") => list.sort_by_key(|t| std::cmp::Reverse(name_key(&name(t)))),
        _ => list.sort_by_key(|t| name_key(&name(t))),
    }
    list
}

/// Numbers the names used twice among `list` ("Options", "Options (2)"), as Windows compares names: a step, group or
/// option is told from the others by its name, in the dialog, the answers and `Mod.toml`, and the format lets an author
/// use one twice.
fn tell_apart<T>(list: &mut [T], name: impl Fn(&mut T) -> &mut String) {
    let mut taken: HashSet<String> = list.iter_mut().map(|item| name_key(name(item))).collect();
    let mut seen = HashSet::new();
    for item in list {
        let name = name(item);
        if seen.insert(name_key(name)) {
            continue;
        }
        let mut n = 2;
        let numbered = loop {
            let numbered = format!("{name} ({n})").trim_start().to_owned();
            if taken.insert(name_key(&numbered)) {
                break numbered;
            }
            n += 1;
        };
        *name = numbered;
    }
}

fn yes(node: roxmltree::Node, name: &str) -> bool {
    attr(node, name).is_some_and(|v| v.eq_ignore_ascii_case("true") || v == "1")
}

fn entries(files: Option<roxmltree::Node>) -> Vec<Entry> {
    let Some(files) = files else { return Vec::new() };
    files
        .children()
        .filter(|n| is(*n, "file") || is(*n, "folder"))
        .map(|n| (n, is(n, "folder"), tidy(attr(n, "source").unwrap_or_default())))
        .map(|(n, folder, source)| Entry {
            destination: attr(n, "destination").map(|to| {
                // (a file sent to a folder keeps its name, as in other mod managers)
                let into = !folder && matches!(to.rsplit(['/', '\\']).next(), Some("" | "."));
                let name = source.rsplit('\\').next().filter(|_| into).unwrap_or_default();
                join(&tidy(to), name)
            }),
            source,
            folder,
            priority: attr(n, "priority").and_then(|p| p.trim().parse().ok()).unwrap_or(0),
            always: yes(n, "alwaysInstall"),
            if_usable: yes(n, "installIfUsable"),
        })
        .collect()
}

/// How deep an installer's elements may be in one another: conditions are read by going into each, and a file made of
/// thousands would end the program.
const DEEPEST: usize = 200;

/// Whether some element of `document` has more than `most` around it.
fn deeper_than(document: &roxmltree::Document, most: usize) -> bool {
    let mut at = document.root();
    let mut depth = 0;
    loop {
        if let Some(child) = at.first_child() {
            (at, depth) = (child, depth + 1);
        } else {
            while at.next_sibling().is_none() {
                match at.parent() {
                    Some(parent) => (at, depth) = (parent, depth - 1),
                    None => return false,
                }
            }
            at = at.next_sibling().unwrap_or(at);
        }
        if depth > most {
            return true;
        }
    }
}

fn condition(node: Option<roxmltree::Node>) -> Condition {
    let Some(node) = node else { return Condition::Met };
    let parts = node
        .children()
        .filter(roxmltree::Node::is_element)
        .map(|n| {
            if is(n, "flagDependency") {
                let name = attr(n, "flag").unwrap_or_default().to_owned();
                Condition::Flag { name, value: attr(n, "value").unwrap_or_default().to_owned() }
            } else if is(n, "fileDependency") {
                let state = match attr(n, "state").unwrap_or_default().to_ascii_lowercase().as_str() {
                    "active" => FileState::Active,
                    "inactive" => FileState::Inactive,
                    _ => FileState::Missing,
                };
                Condition::File { path: key(attr(n, "file").unwrap_or_default()), state }
            } else if is(n, "dependencies") {
                condition(Some(n))
            } else {
                Condition::Met
            }
        })
        .collect();
    if attr(node, "operator").is_some_and(|o| o.eq_ignore_ascii_case("Or")) {
        Condition::Any(parts)
    } else {
        Condition::All(parts)
    }
}

fn option_kind(name: Option<&str>) -> OptionKind {
    match name.unwrap_or_default().to_ascii_lowercase().as_str() {
        "required" => OptionKind::Required,
        "recommended" => OptionKind::Recommended,
        "notusable" => OptionKind::NotUsable,
        "couldbeusable" => OptionKind::CouldBeUsable,
        _ => OptionKind::Optional,
    }
}

fn group_kind(name: Option<&str>) -> GroupKind {
    match name.unwrap_or_default().to_ascii_lowercase().as_str() {
        "selectatleastone" => GroupKind::AtLeastOne,
        "selectatmostone" => GroupKind::AtMostOne,
        "selectexactlyone" => GroupKind::ExactlyOne,
        "selectall" => GroupKind::All,
        _ => GroupKind::Any,
    }
}

fn choice(node: roxmltree::Node) -> Choice {
    let typing = child(node, "typeDescriptor");
    let fixed = typing.and_then(|t| child(t, "type")).and_then(|t| attr(t, "name"));
    let by = typing.and_then(|t| child(t, "dependencyType"));
    let kind = option_kind(fixed.or_else(|| by.and_then(|b| child(b, "defaultType")).and_then(|d| attr(d, "name"))));
    let patterns = by.and_then(|b| child(b, "patterns"));
    let kinds = patterns.map_or_default(|p| {
        children(p, "pattern")
            .map(|p| {
                let of = option_kind(child(p, "type").and_then(|t| attr(t, "name")));
                (condition(child(p, "dependencies")), of)
            })
            .collect()
    });
    let flags = child(node, "conditionFlags").map_or_default(|f| {
        children(f, "flag")
            .map(|f| (attr(f, "name").unwrap_or_default().to_owned(), text(Some(f)).unwrap_or_default()))
            .collect()
    });
    Choice {
        name: attr(node, "name").unwrap_or_default().trim().to_owned(),
        description: text(child(node, "description")),
        image: child(node, "image").and_then(|i| attr(i, "path")).map(tidy).filter(|p| !p.is_empty()),
        files: entries(child(node, "files")),
        flags,
        kind,
        kinds: if fixed.is_some() { Vec::new() } else { kinds },
    }
}

/// The text of an installer's file: UTF-8, or UTF-16 as some installers are written.
fn decode(bytes: &[u8]) -> String {
    let utf16 = |bytes: &[u8], big: bool| {
        let units = bytes.as_chunks::<2>().0.iter().map(|p| {
            if big {
                u16::from_be_bytes([p[0], p[1]])
            } else {
                u16::from_le_bytes([p[0], p[1]])
            }
        });
        String::from_utf16_lossy(&units.collect::<Vec<_>>())
    };
    match bytes {
        [0xFF, 0xFE, rest @ ..] => utf16(rest, false),
        [0xFE, 0xFF, rest @ ..] => utf16(rest, true),
        [0xEF, 0xBB, 0xBF, rest @ ..] => String::from_utf8_lossy(rest).into_owned(),
        [b'<', 0, ..] => utf16(bytes, false),
        _ => String::from_utf8_lossy(bytes).into_owned(),
    }
}

/// What an `info.xml` says (nothing, when it can't be read).
fn about(path: &Path) -> About {
    let Ok(bytes) = std::fs::read(path) else { return About::default() };
    let source = decode(&bytes);
    let options = roxmltree::ParsingOptions { allow_dtd: true, ..roxmltree::ParsingOptions::default() };
    let Ok(document) = roxmltree::Document::parse_with_options(&source, options) else { return About::default() };
    let root = document.root_element();
    About {
        author: text(child(root, "Author")),
        version: text(child(root, "Version")),
        description: text(child(root, "Description")),
    }
}

impl Installer {
    /// The installer among an archive's files (their paths, as `all` has them unpacked), the one nearest the top;
    /// none when it has none.
    pub fn find(all: &Path, paths: &[String]) -> Option<Result<Self>> {
        let at = paths
            .iter()
            .filter(|p| key(p) == key(CONFIG) || key(p).ends_with(&format!("\\{}", key(CONFIG))))
            .min_by_key(|p| p.matches('\\').count())?;
        let base = at[..at.len() - CONFIG.len()].trim_end_matches('\\').to_owned();
        let path = all.join(at);
        let about = paths.iter().find(|p| key(p) == key(&join(&base, INFO))).map(|p| about(&all.join(p)));
        let read = std::fs::read(&path).map_err(io("read", &path));
        Some(read.and_then(|bytes| {
            let installer = Self::parse(&decode(&bytes), base);
            let installer = installer.map_err(|message| Error::Parse { path: path.clone(), message })?;
            Ok(Self { about: about.unwrap_or_default(), ..installer })
        }))
    }

    /// What it asks, starting from `given` answers.
    pub fn question(&self, given: &[Answer]) -> Question {
        Question { name: self.name.clone(), image: self.image(), state: self.state(given) }
    }

    fn parse(source: &str, base: String) -> std::result::Result<Self, String> {
        let options = roxmltree::ParsingOptions { allow_dtd: true, ..roxmltree::ParsingOptions::default() };
        let document = roxmltree::Document::parse_with_options(source, options).map_err(|e| e.to_string())?;
        if deeper_than(&document, DEEPEST) {
            return Err(format!("its parts are more than {DEEPEST} deep in one another"));
        }
        let config = document.root_element();
        if !is(config, "config") {
            return Err("it isn't a FOMOD installer".into());
        }
        let mut steps = child(config, "installSteps").map_or_default(|steps| {
            let list = children(steps, "installStep")
                .map(|step| {
                    let groups = child(step, "optionalFileGroups").map_or_default(|groups| {
                        let list = children(groups, "group")
                            .map(|group| {
                                let plugins = child(group, "plugins");
                                let options = plugins.map_or_default(|p| {
                                    ordered(p, children(p, "plugin").map(choice).collect(), |c| c.name.clone())
                                });
                                Group {
                                    name: attr(group, "name").unwrap_or_default().trim().to_owned(),
                                    kind: group_kind(attr(group, "type")),
                                    options,
                                }
                            })
                            .collect();
                        ordered(groups, list, |g: &Group| g.name.clone())
                    });
                    Step {
                        name: attr(step, "name").unwrap_or_default().trim().to_owned(),
                        visible: condition(child(step, "visible")),
                        groups,
                    }
                })
                .collect();
            ordered(steps, list, |s: &Step| s.name.clone())
        });
        tell_apart(&mut steps, |step| &mut step.name);
        for step in &mut steps {
            tell_apart(&mut step.groups, |group| &mut group.name);
            for group in &mut step.groups {
                tell_apart(&mut group.options, |option| &mut option.name);
            }
        }
        let conditional =
            child(config, "conditionalFileInstalls").and_then(|c| child(c, "patterns")).map_or_default(|p| {
                children(p, "pattern")
                    .map(|p| (condition(child(p, "dependencies")), entries(child(p, "files"))))
                    .collect()
            });
        Ok(Self {
            base,
            name: text(child(config, "moduleName")),
            image: child(config, "moduleImage").and_then(|i| attr(i, "path")).map(tidy).filter(|p| !p.is_empty()),
            required: entries(child(config, "requiredInstallFiles")),
            steps,
            conditional,
            files: HashMap::new(),
            about: About::default(),
        })
    }

    /// The mod's picture: its path in the archive.
    pub fn image(&self) -> Option<String> {
        self.image.as_ref().map(|i| join(&self.base, i))
    }

    /// Whether it asks anything.
    pub fn asks(&self) -> bool {
        self.steps.iter().any(|s| s.groups.iter().any(|g| !g.options.is_empty()))
    }

    /// The files its conditions ask about (game paths).
    pub fn asked_files(&self) -> Vec<String> {
        fn of(c: &Condition, into: &mut Vec<String>) {
            match c {
                Condition::All(list) | Condition::Any(list) => list.iter().for_each(|c| of(c, into)),
                Condition::File { path, .. } => into.push(path.clone()),
                Condition::Flag { .. } | Condition::Met => {}
            }
        }
        let mut files = Vec::new();
        for step in &self.steps {
            of(&step.visible, &mut files);
            let kinds = step.groups.iter().flat_map(|g| &g.options).flat_map(|o| &o.kinds);
            kinds.for_each(|(c, _)| of(c, &mut files));
        }
        self.conditional.iter().for_each(|(c, _)| of(c, &mut files));
        files.sort();
        files.dedup();
        files
    }

    /// Tells it what the files it asks about are in the game.
    pub fn set_files(&mut self, state: impl Fn(&str) -> FileState) {
        self.files = self.asked_files().into_iter().map(|f| (f.clone(), state(&f))).collect();
    }

    fn holds(&self, condition: &Condition, flags: &BTreeMap<String, String>) -> bool {
        match condition {
            Condition::All(list) => list.iter().all(|c| self.holds(c, flags)),
            Condition::Any(list) => list.is_empty() || list.iter().any(|c| self.holds(c, flags)),
            Condition::Flag { name, value } => flags.get(name).map_or("", String::as_str) == value,
            Condition::File { path, state } => self.files.get(path).copied().unwrap_or(FileState::Missing) == *state,
            Condition::Met => true,
        }
    }

    fn kind(&self, option: &Choice, flags: &BTreeMap<String, String>) -> OptionKind {
        option.kinds.iter().find(|(c, _)| self.holds(c, flags)).map_or(option.kind, |&(_, kind)| kind)
    }

    /// The steps shown for `given` answers, and the answers as they hold; a group without one gets the installer's
    /// suggestion (its required and recommended options, or the first it can take).
    pub fn state(&self, given: &[Answer]) -> State {
        let (mut state, flags) = self.walk(given);
        state.nothing = self.chosen(&state, &flags).is_empty();
        state
    }

    /// [`Self::state`], and the flags the answers set.
    fn walk(&self, given: &[Answer]) -> (State, BTreeMap<String, String>) {
        let mut flags = BTreeMap::new();
        let (mut steps, mut answers) = (Vec::new(), Vec::new());
        for step in &self.steps {
            if !self.holds(&step.visible, &flags) {
                continue;
            }
            let mut set = Vec::new();
            let mut groups = Vec::new();
            for group in &step.groups {
                let kinds: Vec<OptionKind> = group.options.iter().map(|o| self.kind(o, &flags)).collect();
                let usable = |i: usize| kinds[i] != OptionKind::NotUsable;
                let named = |name: &String| group.options.iter().position(|o| same_name(&o.name, name));
                let given = given.iter().find(|a| same_name(&a.step, &step.name) && same_name(&a.group, &group.name));
                let mut on: Vec<usize> = match given {
                    Some(answer) => answer.chosen.iter().filter_map(named).filter(|&i| usable(i)).collect(),
                    None => (0..kinds.len())
                        .filter(|&i| matches!(kinds[i], OptionKind::Required | OptionKind::Recommended))
                        .collect(),
                };
                let required = (0..kinds.len()).filter(|&i| kinds[i] == OptionKind::Required);
                on.extend(required.filter(|i| !on.contains(i)).collect::<Vec<_>>());
                let first_usable = (0..kinds.len()).find(|&i| usable(i));
                match group.kind {
                    GroupKind::All => on = (0..kinds.len()).filter(|&i| usable(i)).collect(),
                    GroupKind::ExactlyOne | GroupKind::AtLeastOne if on.is_empty() => on.extend(first_usable),
                    _ => {}
                }
                on.sort_unstable();
                on.dedup();
                if matches!(group.kind, GroupKind::ExactlyOne | GroupKind::AtMostOne) {
                    on.truncate(1);
                }
                for &i in &on {
                    set.extend(group.options[i].flags.iter().cloned());
                }
                answers.push(Answer {
                    step: step.name.clone(),
                    group: group.name.clone(),
                    chosen: on.iter().map(|&i| group.options[i].name.clone()).collect(),
                });
                let options = group.options.iter().zip(&kinds).map(|(o, &kind)| OptionView {
                    name: o.name.clone(),
                    description: o.description.clone(),
                    image: o.image.as_ref().map(|i| join(&self.base, i)),
                    kind,
                });
                groups.push(GroupView { name: group.name.clone(), kind: group.kind, options: options.collect() });
            }
            // (a step's flags count from the next step on)
            flags.extend(set);
            steps.push(StepView { name: step.name.clone(), groups });
        }
        (State { steps, answers, nothing: false }, flags)
    }

    /// Whether earlier answers (`kept`) answer every question as it is asked now, each option they name still there:
    /// an update then installs without asking.
    pub fn fits(&self, kept: &[Answer]) -> bool {
        let now = self.state(kept).answers;
        now.iter().all(|answer| {
            kept.iter().any(|k| {
                let mut chosen: Vec<String> = k.chosen.iter().map(|c| name_key(c)).collect();
                let mut held: Vec<String> = answer.chosen.iter().map(|c| name_key(c)).collect();
                chosen.sort();
                held.sort();
                same_name(&k.step, &answer.step) && same_name(&k.group, &answer.group) && chosen == held
            })
        })
    }

    /// What its options, whichever are chosen, would install and isn't among the archive's `paths`.
    #[cfg(test)]
    pub fn unfound(&self, paths: &[String]) -> Vec<String> {
        let options = self.steps.iter().flat_map(|s| &s.groups).flat_map(|g| &g.options).flat_map(|o| &o.files);
        let all = self.required.iter().chain(options).chain(self.conditional.iter().flat_map(|(_, files)| files));
        let sources = all.map(|entry| join(&self.base, &entry.source));
        sources.filter(|source| !paths.iter().any(|path| inside(path, source).is_some())).collect()
    }

    /// What is installed for a walk's answers and flags, in the order it is named.
    fn chosen(&self, state: &State, flags: &BTreeMap<String, String>) -> Vec<&Entry> {
        let mut chosen: Vec<&Entry> = self.required.iter().collect();
        for step in self.steps.iter().filter(|s| state.steps.iter().any(|v| v.name == s.name)) {
            for group in &step.groups {
                let answer = state.answers.iter().find(|a| a.step == step.name && a.group == group.name);
                for option in &group.options {
                    let on = answer.is_some_and(|a| a.chosen.contains(&option.name));
                    let usable = self.kind(option, flags) != OptionKind::NotUsable;
                    chosen.extend(option.files.iter().filter(|e| on || e.always || (e.if_usable && usable)));
                }
            }
        }
        for (condition, files) in &self.conditional {
            if self.holds(condition, flags) {
                chosen.extend(files);
            }
        }
        chosen
    }

    /// Where the archive's files go for `answers`: each of `paths` (the archive's files) that is installed, with its
    /// path in the mod. Of two that go to one place, the one of higher priority wins, then the one named later.
    pub fn plan(&self, answers: &[Answer], paths: &[String]) -> Vec<(String, String)> {
        let (state, flags) = self.walk(answers);
        let mut chosen = self.chosen(&state, &flags);
        chosen.sort_by_key(|e| e.priority); // (stable: the order named stays within a priority)
        let mut placed: BTreeMap<String, (String, String)> = BTreeMap::new();
        for entry in chosen {
            let source = join(&self.base, &entry.source);
            for path in paths {
                if let Some(to) = entry.place_of(path, &source) {
                    placed.insert(key(&to), (path.clone(), to));
                }
            }
        }
        placed.into_values().collect()
    }

    /// The answers that install exactly the files that are there (#121). `paths`: the archive's files; `same`: whether the
    /// archive's file (the first) is there at a path of the mod (the second), None: nothing is at that path; `count`: how
    /// many files are there. `stop` ends it as [`Guess::TooMany`].
    pub fn guess(
        &self,
        paths: &[String],
        same: &dyn Fn(&str, &str) -> Option<bool>,
        count: usize,
        stop: &dyn Fn() -> bool,
    ) -> Guess {
        let mut search = Search { paths, same, count, stop, tries: 0, found: Vec::new() };
        if self.try_groups(&mut search, &mut Vec::new()) {
            return Guess::TooMany;
        }
        match search.found.len() {
            0 => Guess::None,
            1 => Guess::One(search.found.remove(0)),
            _ => Guess::Several,
        }
    }

    /// Tries what the first question without an answer in `given` could have been answered with, and so on through all of
    /// them. Whether to end: there are too many, or it was stopped.
    fn try_groups(&self, search: &mut Search, given: &mut Vec<Answer>) -> bool {
        let (state, _) = self.walk(given);
        let is = |a: &Answer, b: &Answer| a.step == b.step && a.group == b.group;
        let Some(open) = state.answers.iter().find(|a| !given.iter().any(|g| is(g, a))) else {
            search.tries += 1;
            if search.tries > MOST_TRIES || (search.stop)() {
                return true;
            }
            let plan = self.plan(given, search.paths);
            let fits =
                plan.len() == search.count && plan.iter().all(|(from, to)| (search.same)(from, to) == Some(true));
            // (an option that can't be used counts as not chosen: the same answers again)
            if fits && !search.found.contains(&state.answers) {
                search.found.push(state.answers);
            }
            return false;
        };
        let steps = self.steps.iter().filter(|s| s.name == open.step);
        let Some(group) = steps.flat_map(|s| &s.groups).find(|g| g.name == open.group) else { return false };
        for chosen in self.candidates(group, search) {
            given.push(Answer { step: open.step.clone(), group: open.group.clone(), chosen });
            let end = self.try_groups(search, given);
            given.pop();
            // (two are enough to know that it can't be told)
            if end || search.found.len() > 1 {
                return end;
            }
        }
        false
    }

    /// The answers to `group` that the files there allow: an option whose files aren't there wasn't chosen.
    fn candidates(&self, group: &Group, search: &Search) -> Vec<Vec<String>> {
        /// What the files there say of an option.
        #[derive(PartialEq)]
        enum Says {
            Chosen,
            Maybe,
            /// It installs nothing and sets nothing: whether it was chosen can't be known, and makes no difference.
            Nothing,
        }
        let says = |option: &Choice| {
            let (mut any, mut all_same) = (false, true);
            for entry in &option.files {
                let source = join(&self.base, &entry.source);
                for path in search.paths {
                    let Some(to) = entry.place_of(path, &source) else { continue };
                    // (there, but another one: a file of higher priority may have its place)
                    all_same &= (search.same)(path, &to)?;
                    any = true;
                }
            }
            // (some name files their archive doesn't have)
            if !any {
                return Some(if option.flags.is_empty() { Says::Nothing } else { Says::Maybe });
            }
            Some(if all_same { Says::Chosen } else { Says::Maybe })
        };
        let options: Vec<(String, Says)> =
            group.options.iter().filter_map(|o| Some((o.name.clone(), says(o)?))).collect();
        let one = || {
            let mut nothing = false;
            let real = options.iter().filter(move |(_, says)| {
                // (of several that do nothing the first)
                *says != Says::Nothing || !std::mem::replace(&mut nothing, true)
            });
            real.map(|(name, _)| vec![name.clone()]).collect::<Vec<_>>()
        };
        match group.kind {
            GroupKind::All => vec![group.options.iter().map(|o| o.name.clone()).collect()],
            GroupKind::ExactlyOne => one(),
            GroupKind::AtMostOne if options.iter().any(|(_, says)| *says == Says::Nothing) => one(),
            GroupKind::AtMostOne => one().into_iter().chain([Vec::new()]).collect(),
            GroupKind::Any | GroupKind::AtLeastOne => {
                let sure = options.iter().filter(|(_, says)| *says == Says::Chosen).map(|(name, _)| name.clone());
                let mut all: Vec<Vec<String>> = vec![sure.collect()];
                for (name, _) in options.iter().filter(|(_, says)| *says == Says::Maybe) {
                    let with = all.iter().map(|chosen| [&chosen[..], std::slice::from_ref(name)].concat());
                    all = all.iter().cloned().chain(with).take(MOST_TRIES + 1).collect();
                }
                if group.kind == GroupKind::AtLeastOne && all[0].is_empty() {
                    match options.iter().find(|(_, says)| *says == Says::Nothing) {
                        Some((name, _)) => all[0].push(name.clone()),
                        None => drop(all.remove(0)),
                    }
                }
                all
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const CONFIG_XML: &str = r#"<?xml version="1.0" encoding="utf-8"?>
<config xmlns:xsi="http://www.w3.org/2001/XMLSchema-instance">
  <moduleName>Pistols</moduleName>
  <requiredInstallFiles><folder source="00 Core" destination="" /></requiredInstallFiles>
  <installSteps order="Explicit">
    <installStep name="Look">
      <optionalFileGroups order="Explicit">
        <group name="Colour" type="SelectExactlyOne">
          <plugins order="Explicit">
            <plugin name="Clean"><description>As made.</description><image path="fomod\clean.png"/>
              <files><file source="Clean\gun.tex" destination="tex\gun.tex" /></files>
              <typeDescriptor><type name="Optional"/></typeDescriptor></plugin>
            <plugin name="Gold">
              <files><file source="Gold\gun.tex" destination="tex\gun.tex" priority="1"/></files>
              <conditionFlags><flag name="gold">On</flag></conditionFlags>
              <typeDescriptor><type name="Optional"/></typeDescriptor></plugin>
          </plugins>
        </group>
      </optionalFileGroups>
    </installStep>
    <installStep name="Finish">
      <visible><flagDependency flag="gold" value="On"/></visible>
      <optionalFileGroups><group name="Shine" type="SelectAny"><plugins>
        <plugin name="Polished"><files><folder source="Polished" destination="tex"/></files>
          <typeDescriptor><type name="Optional"/></typeDescriptor></plugin>
      </plugins></group></optionalFileGroups>
    </installStep>
    <installStep name="Patches">
      <optionalFileGroups><group name="Patches" type="SelectAny"><plugins>
        <plugin name="Phone patch"><files><folder source="Phone" destination=""/></files>
          <typeDescriptor><dependencyType><defaultType name="Optional"/><patterns><pattern>
            <dependencies operator="And"><fileDependency file="r6/scripts/Phone.reds" state="Active"/></dependencies>
            <type name="Recommended"/></pattern></patterns></dependencyType></typeDescriptor></plugin>
        <plugin name="Shop patch"><files><folder source="Shop" destination=""/></files>
          <typeDescriptor><dependencyType><defaultType name="NotUsable"/><patterns><pattern>
            <dependencies><fileDependency file="r6\scripts\Shop.reds" state="Active"/></dependencies>
            <type name="Optional"/></pattern></patterns></dependencyType></typeDescriptor></plugin>
      </plugins></group></optionalFileGroups>
    </installStep>
  </installSteps>
  <conditionalFileInstalls><patterns><pattern>
    <dependencies><flagDependency flag="gold" value="On"/></dependencies>
    <files><file source="Extras\gold.txt" destination="docs\gold.txt"/></files>
  </pattern></patterns></conditionalFileInstalls>
</config>"#;

    const PATHS: &[&str] = &[
        "Pistols\\fomod\\ModuleConfig.xml",
        "Pistols\\00 Core\\r6\\scripts\\Core.reds",
        "Pistols\\Clean\\gun.tex",
        "Pistols\\Gold\\gun.tex",
        "Pistols\\Polished\\shine.tex",
        "Pistols\\Phone\\r6\\scripts\\Patch.reds",
        "Pistols\\Shop\\r6\\scripts\\Shop.reds",
        "Pistols\\Extras\\gold.txt",
    ];

    fn installer(phone: bool) -> Installer {
        let mut installer = Installer::parse(CONFIG_XML, "Pistols".into()).unwrap();
        installer.set_files(|f| {
            if phone && f == "r6\\scripts\\phone.reds" {
                FileState::Active
            } else {
                FileState::Missing
            }
        });
        installer
    }

    fn answer(step: &str, group: &str, chosen: &[&str]) -> Answer {
        Answer { step: step.into(), group: group.into(), chosen: chosen.iter().map(|c| (*c).into()).collect() }
    }

    fn plan(installer: &Installer, answers: &[Answer]) -> Vec<String> {
        let paths: Vec<String> = PATHS.iter().map(|p| (*p).into()).collect();
        installer.plan(answers, &paths).into_iter().map(|(from, to)| format!("{to} <- {from}")).collect()
    }

    #[test]
    fn finds_the_installer_and_its_folder() {
        let tmp = tempfile::tempdir().unwrap();
        std::fs::create_dir_all(tmp.path().join("Pistols\\fomod")).unwrap();
        let utf16: Vec<u8> =
            [0xFF, 0xFE].into_iter().chain(CONFIG_XML.encode_utf16().flat_map(u16::to_le_bytes)).collect();
        std::fs::write(tmp.path().join("Pistols\\fomod\\moduleconfig.xml"), utf16).unwrap();
        let paths = vec!["Pistols\\fomod\\moduleconfig.xml".to_owned()];
        let found = Installer::find(tmp.path(), &paths).unwrap().unwrap();
        assert_eq!((found.base.as_str(), found.name.as_deref()), ("Pistols", Some("Pistols")));
        assert!(Installer::find(tmp.path(), &["a\\b.txt".to_owned()]).is_none());
    }

    #[test]
    fn refuses_an_installer_nested_without_end() {
        let nested = |deep: usize| {
            let (open, close) = ("<dependencies>".repeat(deep), "</dependencies>".repeat(deep));
            Installer::parse(&format!("<config>{open}{close}</config>"), String::new())
        };
        assert!(nested(100).is_ok());
        assert!(nested(300).is_err_and(|e| e.contains("deep")));
    }

    #[test]
    fn tells_the_answers_from_the_files() {
        let paths: Vec<String> = PATHS.iter().map(|p| (*p).to_owned()).collect();
        // (each file that is there, and whose content it has: an archive's file, or the user's own)
        let guess = |there: &[(&str, &str)]| {
            let same = |from: &str, to: &str| {
                let of = there.iter().find(|(at, _)| same_name(at, to))?.1;
                Some(from.ends_with(of))
            };
            installer(true).guess(&paths, &same, there.len(), &|| false)
        };
        let chosen = |guess: Guess| match guess {
            Guess::One(answers) => answers.into_iter().map(|a| a.chosen.join("+")).collect::<Vec<_>>(),
            other => vec![format!("{other:?}")],
        };
        let core = ("r6\\scripts\\Core.reds", "Core.reds");
        let gold = [core, ("tex\\gun.tex", "Gold\\gun.tex"), ("docs\\gold.txt", "gold.txt")];
        assert_eq!(chosen(guess(&[core, ("tex\\gun.tex", "Clean\\gun.tex")])), ["Clean", ""]);
        // (a step that only shows for Gold, and a file that comes with its flag)
        assert_eq!(chosen(guess(&gold)), ["Gold", "", ""]);
        let more = [("tex\\shine.tex", "shine.tex"), ("r6\\scripts\\Patch.reds", "Patch.reds")];
        assert_eq!(chosen(guess(&[&gold[..], &more].concat())), ["Gold", "Polished", "Phone patch"]);
        // (changed by the user, one too many, one missing)
        assert_eq!(chosen(guess(&[core, ("tex\\gun.tex", "mine")])), ["None"]);
        assert_eq!(chosen(guess(&[&gold[..], &[("mine.txt", "mine")]].concat())), ["None"]);
        assert_eq!(chosen(guess(&gold[1..])), ["None"]);
        let stopped = installer(true).guess(&paths, &|_, _| Some(true), 2, &|| true);
        assert_eq!(stopped, Guess::TooMany);
    }

    #[test]
    fn says_so_when_several_answers_fit() {
        let option = |name: &str, folder: &str| {
            format!(r#"<plugin name="{name}"><files><folder source="{folder}" destination=""/></files></plugin>"#)
        };
        let config = format!(
            r#"<config><installSteps><installStep name="S"><optionalFileGroups><group name="G" type="SelectExactlyOne">
            <plugins>{}{}</plugins></group></optionalFileGroups></installStep></installSteps></config>"#,
            option("A", "A"),
            option("B", "B")
        );
        let it = Installer::parse(&config, String::new()).unwrap();
        let paths = ["A\\x.txt", "B\\x.txt"].map(str::to_owned);
        assert_eq!(it.guess(&paths, &|_, _| Some(true), 1, &|| false), Guess::Several);
        let only_b = |from: &str, _: &str| Some(from.starts_with('B'));
        assert!(matches!(it.guess(&paths, &only_b, 1, &|| false), Guess::One(a) if a[0].chosen == ["B"]));
    }

    #[test]
    fn suggests_answers_and_shows_steps_by_flags() {
        let fresh = installer(true).state(&[]);
        let names: Vec<&str> = fresh.steps.iter().map(|s| s.name.as_str()).collect();
        assert_eq!(names, ["Look", "Patches"], "Finish waits for Gold");
        assert_eq!(fresh.answers[0].chosen, ["Clean"], "one of exactly one");
        assert_eq!(fresh.answers[1].chosen, ["Phone patch"], "recommended, as its file is there");
        let kinds: Vec<OptionKind> = fresh.steps[1].groups[0].options.iter().map(|o| o.kind).collect();
        assert_eq!(kinds, [OptionKind::Recommended, OptionKind::NotUsable]);
        let two = installer(false).state(&[answer("Look", "Colour", &["Gold", "Clean"])]);
        assert_eq!(two.answers[0].chosen, ["Clean"], "of two, the first in the installer's order");
        let gold = installer(false)
            .state(&[answer("Look", "Colour", &["Gold"]), answer("Patches", "Patches", &["Shop patch"])]);
        let names: Vec<&str> = gold.steps.iter().map(|s| s.name.as_str()).collect();
        assert_eq!(names, ["Look", "Finish", "Patches"]);
        assert!(gold.answers[2].chosen.is_empty(), "an option that isn't usable is left off");
    }

    #[test]
    fn places_a_file_as_other_managers_do() {
        let config = r#"<config><requiredInstallFiles><folder source="Core" destination="."/>
            <file source="./b.esp" destination=".\meshes//b.nif"/><file source="One\c.esp" destination=""/>
            <file source="One\c.esp" destination="SKSE\"/><file source="One\c.esp" destination="."/>
            <file source="One\c.esp"/></requiredInstallFiles></config>"#;
        let it = Installer::parse(config, String::new()).unwrap();
        let plan = it.plan(&[], &["Core\\a.esp", "b.esp", "One\\c.esp"].map(str::to_owned));
        let to: Vec<&str> = plan.iter().map(|(_, to)| to.as_str()).collect();
        assert_eq!(to, ["a.esp", "c.esp", "meshes\\b.nif", "One\\c.esp", "SKSE\\c.esp"]);
    }

    #[test]
    fn says_when_the_answers_install_nothing() {
        let patches = r#"<config><installSteps><installStep name="Patches"><optionalFileGroups>
            <group name="Patches" type="SelectAny"><plugins><plugin name="One"><files><file source="1.esp"/></files>
            </plugin></plugins></group></optionalFileGroups></installStep></installSteps></config>"#;
        let it = Installer::parse(patches, String::new()).unwrap();
        assert!(it.state(&[]).nothing);
        assert!(!it.state(&[answer("Patches", "Patches", &["One"])]).nothing);
        assert!(!installer(false).state(&[]).nothing, "files always installed count");
    }

    #[test]
    fn plans_files_by_answers_priority_and_flags() {
        let clean = plan(&installer(false), &[]);
        assert_eq!(
            clean,
            [
                "r6\\scripts\\Core.reds <- Pistols\\00 Core\\r6\\scripts\\Core.reds",
                "tex\\gun.tex <- Pistols\\Clean\\gun.tex"
            ]
        );
        let gold = plan(
            &installer(true),
            &[
                answer("Look", "Colour", &["Gold"]),
                answer("Finish", "Shine", &["Polished"]),
                answer("Patches", "Patches", &[]),
            ],
        );
        assert_eq!(
            gold,
            [
                "docs\\gold.txt <- Pistols\\Extras\\gold.txt",
                "r6\\scripts\\Core.reds <- Pistols\\00 Core\\r6\\scripts\\Core.reds",
                "tex\\gun.tex <- Pistols\\Gold\\gun.tex",
                "tex\\shine.tex <- Pistols\\Polished\\shine.tex",
            ]
        );
    }

    #[test]
    fn earlier_answers_fit_until_a_question_changes() {
        let it = installer(true);
        let kept = it.state(&[answer("Look", "Colour", &["Gold"])]).answers;
        assert!(it.fits(&kept));
        assert!(!it.fits(&kept[..1]), "a question without an answer");
        let mut gone = kept.clone();
        gone[0].chosen = vec!["Silver".into()];
        assert!(!it.fits(&gone), "an option that isn't there any more");
    }

    #[test]
    fn steps_groups_and_options_of_one_name_are_told_apart() {
        let option = |name: &str, file: &str| {
            format!(
                "<plugin name=\"{name}\"><files><file source=\"{file}\" destination=\"{file}\"/></files>\
                 <typeDescriptor><type name=\"Optional\"/></typeDescriptor></plugin>"
            )
        };
        let group = |options: &str| {
            format!(
                "<group name=\"Options\" type=\"SelectExactlyOne\"><plugins order=\"Explicit\">{options}</plugins></group>"
            )
        };
        let step = |groups: &str| {
            format!(
                "<installStep name=\"Page\"><optionalFileGroups order=\"Explicit\">{groups}</optionalFileGroups>\
                 </installStep>"
            )
        };
        let colours =
            group(&(option("Armor", "red.txt") + &option("armor", "blue.txt") + &option("Armor (2)", "x.txt")));
        let sizes = group(&(option("Big", "big.txt") + &option("Small", "small.txt")));
        let config = format!(
            "<config><installSteps order=\"Explicit\">{}{}</installSteps></config>",
            step(&(colours + &sizes)),
            step(&sizes)
        );
        let it = Installer::parse(&config, String::new()).unwrap();
        let shown = it.state(&[]).steps;
        let names: Vec<&str> = shown.iter().map(|s| s.name.as_str()).collect();
        assert_eq!(names, ["Page", "Page (2)"]);
        let groups: Vec<&str> = shown[0].groups.iter().map(|g| g.name.as_str()).collect();
        assert_eq!(groups, ["Options", "Options (2)"]);
        let options: Vec<&str> = shown[0].groups[0].options.iter().map(|o| o.name.as_str()).collect();
        assert_eq!(options, ["Armor", "armor (3)", "Armor (2)"], "a name the author gave stays free of the number");
        // (each answer is found where it was given)
        let answers = [
            answer("Page", "Options", &["armor (3)"]),
            answer("Page", "Options (2)", &["Small"]),
            answer("Page (2)", "Options", &["Small"]),
        ];
        assert_eq!(it.state(&answers).answers, answers);
        let paths = ["red.txt", "blue.txt", "x.txt", "big.txt", "small.txt"].map(str::to_owned);
        let mut planned: Vec<String> = it.plan(&answers, &paths).into_iter().map(|(_, to)| to).collect();
        planned.sort();
        planned.dedup();
        assert_eq!(planned, ["blue.txt", "small.txt"]);
    }

    #[test]
    fn a_file_is_looked_for_where_the_games_mods_start() {
        let dir = tempfile::tempdir().unwrap();
        let (game, mods) = (dir.path().join("Game"), dir.path().join("Mods"));
        for file in [
            "Game\\Data\\Skyrim.esm",
            "Game\\SkyrimSE.exe",
            "Mods\\On\\Data\\On.esp",
            "Mods\\On\\Data\\Switched off.esp",
            "Mods\\On\\Data\\Interface\\a.swf",
            "Mods\\Off\\Data\\Off.esp",
        ] {
            let file = dir.path().join(file);
            std::fs::create_dir_all(file.parent().unwrap()).unwrap();
            std::fs::write(file, "").unwrap();
        }
        let order: LoadOrder = toml::from_str(
            "[[entry]]\nmod = 'On'\nenabled = true\n[[entry]]\nmod = 'Off'\nenabled = false\n\
             [[plugin]]\nname = 'switched off.esp'\nenabled = false\n",
        )
        .unwrap();
        let judge = Judge { plugin: crate::plugins::for_steam(489_830), game: Some(&game) };
        let state = file_state(judge, &order, &mods);
        for path in ["Skyrim.esm", "On.esp", "Interface\\a.swf", "Data\\On.esp", "SkyrimSE.exe"] {
            assert_eq!(state(path), FileState::Active, "{path}");
        }
        assert_eq!(state("Off.esp"), FileState::Inactive);
        assert_eq!(state("Switched off.esp"), FileState::Inactive);
        assert_eq!(state("Nowhere.esp"), FileState::Missing);
    }
}
