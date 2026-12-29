//! What a tool made out of the profile's mods, as built outfits or distant objects are (#116): the mod with
//! it notes what of the other mods the tool read ([`MadeWith`]), and is outdated ([`Outdated`]) once that is something else.
//! Which files count is the tool's own `reads` ([`KnownTool::reads`]).

use std::collections::{BTreeMap, HashMap};
use std::fs::Metadata;
use std::path::{Path, PathBuf};
use std::time::UNIX_EPOCH;

use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use stroma_game_api::KnownTool;
use stroma_vfs::{Index, Layer};

use super::load_order::{Entry, LoadOrder};
use super::{mod_info, GameSetup};
use crate::error::{Error, Result};
use crate::files::{self, same_name, Document, FolderName};
use crate::session::{owner, OUTPUT};

/// The mods' files: who wins each path, and the layers that is made of.
pub type Mods<'a> = (&'a Index, &'a [Layer]);

/// What a tool's work was made with.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct MadeWith {
    /// The tool, by the name it is known by. (Not `tool`: that one of `Mod.toml` is something else, and so is its comment.)
    #[serde(rename = "made-by")]
    pub tool: String,
    /// Each mod whose files it read, with a checksum of what they were.
    pub mods: BTreeMap<String, String>,
}

/// One that waits for the mod which the tool's finished folder becomes.
impl Document for MadeWith {
    const HEADER: &'static str = "The mods a tool worked with. Stroma puts this into the mod that its result becomes.";
}

/// A mod that a tool made with other mods than there are now.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Outdated {
    #[serde(rename = "mod")]
    pub name: String,
    /// The tool, by the name it is known by.
    pub tool: String,
    /// The mods whose files changed since.
    pub changed: Vec<String>,
    /// Those it didn't know.
    pub new: Vec<String>,
    /// Those that are off or gone.
    pub gone: Vec<String>,
}

impl MadeWith {
    /// What `tool` reads of the mods in `index`, made of `layers`. `output`: the mod it writes into, whose files are its own
    /// work: what they win over is what it read.
    pub fn now(setup: &GameSetup, tool: &KnownTool, (index, layers): Mods, output: &str) -> Self {
        let mods_dir = setup.mods_dir();
        let of = |source: &Path| match source.strip_prefix(&mods_dir) {
            Ok(inside) => inside.components().next().map(|own| own.as_os_str().to_string_lossy().into_owned()),
            Err(_) => Some(OUTPUT.to_owned()),
        };
        let mut folders = Folders::default();
        let mut sums: BTreeMap<String, Sha256> = BTreeMap::new();
        for file in index.files().filter(|file| tool.reads(&file.path)) {
            let Some(source) = file.source_without(layers, |layer| same_name(owner(layer), output)) else { continue };
            let Some(name) = of(&source) else { continue };
            let sum = sums.entry(name).or_default();
            sum.update(file.path.to_lowercase());
            sum.update(folders.stamp(&source));
        }
        let short = |sum: Sha256| files::hex(&sum.finalize()[..8]);
        Self { tool: tool.name.clone(), mods: sums.into_iter().map(|(name, sum)| (name, short(sum))).collect() }
    }

    /// What is different `now` for the mod `name`; None: nothing.
    fn against(&self, now: &Self, name: &str) -> Option<Outdated> {
        let find = |mods: &BTreeMap<String, String>, name: &str| {
            mods.iter().find(|(other, _)| same_name(other, name)).map(|(_, sum)| sum.clone())
        };
        let only_in = |these: &Self, others: &Self| -> Vec<(String, String)> {
            let mods = these.mods.iter().filter(|(name, _)| find(&others.mods, name).is_none());
            mods.map(|(name, sum)| (name.clone(), sum.clone())).collect()
        };
        let (mut gone, mut new) = (only_in(self, now), only_in(now, self));
        // (one that has another name now is the same mod)
        gone.retain(|(_, sum)| {
            let renamed = new.iter().position(|(_, other)| other == sum);
            renamed.map(|at| new.remove(at)).is_none()
        });
        let changed =
            now.mods.iter().filter(|(name, sum)| find(&self.mods, name).is_some_and(|before| before != **sum));
        let names = |mods: Vec<(String, String)>| mods.into_iter().map(|(name, _)| name).collect::<Vec<_>>();
        let outdated = Outdated {
            name: name.to_owned(),
            tool: self.tool.clone(),
            changed: changed.map(|(name, _)| name.clone()).collect(),
            new: names(new),
            gone: names(gone),
        };
        let any = [&outdated.changed, &outdated.new, &outdated.gone].iter().any(|mods| !mods.is_empty());
        any.then_some(outdated)
    }

    /// Where it waits for the mod that the finished folder of `tool` becomes.
    fn waiting(setup: &GameSetup, tool: &str) -> PathBuf {
        setup.generated_dir().join(format!("Made by {}.toml", files::to_folder_name(tool, "a tool")))
    }

    /// Keeps it until what `tool` made is a mod ([`Self::take`]).
    pub fn wait(&self, setup: &GameSetup, tool: &str) -> Result<()> {
        self.write(&Self::waiting(setup, tool))
    }

    /// The one that waits for what `tool` made, which is a mod now. None: that was made before Stroma noted it.
    pub fn take(setup: &GameSetup, tool: &str) -> Option<Self> {
        let path = Self::waiting(setup, tool);
        let read = Self::read(&path).unwrap_or_else(|e| {
            log::warn!("what {tool} worked with isn't known: {e}");
            None
        });
        if let Err(e) = files::missing_ok(std::fs::remove_file(&path)) {
            log::warn!("{} can't be deleted: {e}", path.display());
        }
        read
    }
}

/// The files' sizes and dates, a folder at a time: Windows lists them with the names.
#[derive(Default)]
struct Folders(HashMap<PathBuf, HashMap<String, Metadata>>);

impl Folders {
    /// The size and date of `file` as bytes; none when it can't be read.
    fn stamp(&mut self, file: &Path) -> Vec<u8> {
        let Some((folder, name)) = file.parent().zip(file.file_name()) else { return Vec::new() };
        let listed = self.0.entry(folder.to_owned()).or_insert_with(|| {
            let entries = std::fs::read_dir(folder).into_iter().flatten().flatten();
            entries.filter_map(|e| Some((e.file_name().to_string_lossy().to_lowercase(), e.metadata().ok()?))).collect()
        });
        let Some(found) = listed.get(&name.to_string_lossy().to_lowercase()) else { return Vec::new() };
        // (whole seconds: a copy on another kind of drive keeps no more)
        let date = found.modified().ok().and_then(|at| at.duration_since(UNIX_EPOCH).ok()).map_or(0, |d| d.as_secs());
        [found.len().to_le_bytes(), date.to_le_bytes()].concat()
    }
}

/// The enabled mods of `order` that one of the `known` tools made with other mods than there are in `mods`.
pub fn outdated(setup: &GameSetup, known: &[KnownTool], order: &LoadOrder, mods: Mods) -> Vec<Outdated> {
    if !known.iter().any(KnownTool::notes_mods) {
        return Vec::new();
    }
    let on = order.entries.iter().filter_map(|entry| match entry {
        Entry::Mod { name, enabled: true, .. } => Some(name),
        _ => None,
    });
    let made = on.filter_map(|name| Some((name, made_with(setup, name)?)));
    made.filter_map(|(name, made)| {
        let tool = known.iter().find(|tool| tool.notes_mods() && same_name(&tool.name, &made.tool))?;
        made.against(&MadeWith::now(setup, tool, mods, name), name)
    })
    .collect()
}

/// What the mod `name` says it was made with.
fn made_with(setup: &GameSetup, name: &FolderName) -> Option<MadeWith> {
    // (few mods have one: the others' files aren't taken apart for it)
    let text = std::fs::read_to_string(setup.mods_dir().join(name).join(mod_info::FILE)).ok()?;
    text.contains("[made-with").then(|| setup.mod_info(name).made_with)?
}

/// The user says that what is in the mod `name` still does: it counts as made with those in `mods`.
pub fn dismiss(setup: &GameSetup, known: &[KnownTool], mods: Mods, name: &str) -> Result<()> {
    let folder = setup.existing_mod(name)?;
    let made = made_with(setup, &folder).ok_or_else(|| Error::not_found("note on what it was made with", name))?;
    let tool = known.iter().find(|tool| same_name(&tool.name, &made.tool));
    let now = tool.map(|tool| MadeWith::now(setup, tool, mods, name));
    setup.edit_mod_info(name, |info| info.made_with = now)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn tool() -> KnownTool {
        KnownTool { name: "Builder".into(), reads: vec![r"data\shapes\*".into()], ..KnownTool::default() }
    }

    fn write(setup: &GameSetup, file: &str, text: &str) {
        let path = setup.mods_dir().join(file);
        std::fs::create_dir_all(path.parent().unwrap()).unwrap();
        std::fs::write(path, text).unwrap();
    }

    fn mods(setup: &GameSetup, mods: &[&str]) -> (Index, Vec<Layer>) {
        let layer = |name: &&str| Layer {
            name: (*name).into(),
            dir: setup.mods_dir().join(name),
            target: String::new(),
            skip: vec![mod_info::FILE.into()],
        };
        let layers: Vec<Layer> = mods.iter().map(layer).collect();
        (Index::compile(&setup.dir, &layers).unwrap(), layers)
    }

    fn order(mods: &[&str]) -> LoadOrder {
        let mut order = LoadOrder::default();
        for name in mods {
            order.entries.push(Entry::Mod { name: FolderName::new(name).unwrap(), enabled: true, choice: None });
        }
        order
    }

    #[test]
    fn a_tools_work_is_outdated_once_what_it_read_is_something_else() {
        let dir = tempfile::tempdir().unwrap();
        let setup = GameSetup::at(dir.path().join("Game"));
        setup.create_folders().unwrap();
        write(&setup, r"Body\Data\Shapes\body.osd", "1");
        write(&setup, r"Outfit\Data\Shapes\outfit.osd", "1");
        write(&setup, r"Sounds\Data\Sound\a.wav", "1");
        write(&setup, r"Output\Data\Meshes\body.nif", "1");
        write(&setup, r"Output\Data\Shapes\own.xml", "1");
        write(&setup, r"Output\Mod.toml", "");
        let known = [tool()];
        let all = ["Body", "Outfit", "Sounds", "Output"];
        let look = |names: &[&str]| {
            let (index, layers) = mods(&setup, names);
            outdated(&setup, &known, &order(names), (&index, &layers))
        };
        assert_eq!(look(&all), [], "nobody noted what it was made with");

        let (index, layers) = mods(&setup, &all);
        let made = MadeWith::now(&setup, &known[0], (&index, &layers), "Output");
        assert_eq!(made.mods.keys().collect::<Vec<_>>(), ["Body", "Outfit"], "not what it doesn't read, nor its own");
        setup.edit_mod_info("Output", |info| info.made_with = Some(made)).unwrap();
        assert_eq!(look(&all), []);
        assert_eq!(look(&["Body", "Outfit", "Output"]), [], "it never read that one");

        write(&setup, r"Body\Data\Shapes\body.osd", "longer");
        write(&setup, r"New\Data\Shapes\new.osd", "1");
        let found = look(&["Body", "New", "Output"]);
        assert_eq!(found.len(), 1);
        assert_eq!((found[0].name.as_str(), found[0].tool.as_str()), ("Output", "Builder"));
        assert_eq!([&found[0].changed, &found[0].new, &found[0].gone], [&["Body"], &["New"], &["Outfit"]]);

        let (index, layers) = mods(&setup, &["Body", "New", "Output"]);
        dismiss(&setup, &known, (&index, &layers), "Output").unwrap();
        assert_eq!(look(&["Body", "New", "Output"]), []);
        assert_eq!(look(&["Body", "New"]), [], "what is off isn't looked at");

        std::fs::rename(setup.mods_dir().join("New"), setup.mods_dir().join("Newer")).unwrap();
        assert_eq!(look(&["Body", "Newer", "Output"]), [], "a mod with another name is the same mod");
    }

    #[test]
    fn a_tools_own_files_over_those_it_read_dont_make_it_outdated() {
        let dir = tempfile::tempdir().unwrap();
        let setup = GameSetup::at(dir.path().join("Game"));
        setup.create_folders().unwrap();
        write(&setup, r"Under\Data\Shapes\wall.dds", "1");
        write(&setup, r"Body\Data\Shapes\wall.dds", "22");
        write(&setup, r"Body\Data\Shapes\body.osd", "1");
        let known = [tool()];
        let look = |names: &[&str]| {
            let (index, layers) = mods(&setup, names);
            outdated(&setup, &known, &order(names), (&index, &layers))
        };
        // (it runs before its mod is there, as those that make it from the start do)
        let (index, layers) = mods(&setup, &["Under", "Body"]);
        let made = MadeWith::now(&setup, &known[0], (&index, &layers), "Output");
        assert_eq!(made.mods.keys().collect::<Vec<_>>(), ["Body"], "not what another mod wins over");
        write(&setup, r"Output\Data\Shapes\wall.dds", "333");
        write(&setup, r"Output\Mod.toml", "");
        setup.edit_mod_info("Output", |info| info.made_with = Some(made)).unwrap();
        assert_eq!(look(&["Under", "Body", "Output"]), []);

        write(&setup, r"Body\Data\Shapes\wall.dds", "4444");
        assert_eq!(look(&["Under", "Body", "Output"])[0].changed, ["Body"], "also a file its own one wins over");
    }

    #[test]
    fn what_a_tool_worked_with_waits_for_the_mod_it_becomes() {
        let dir = tempfile::tempdir().unwrap();
        let setup = GameSetup::at(dir.path().join("Game"));
        setup.create_folders().unwrap();
        let made = MadeWith { tool: "Builder".into(), mods: [("Body".to_owned(), "1f".to_owned())].into() };
        made.wait(&setup, "My: Builder").unwrap();
        assert_eq!(MadeWith::take(&setup, "My: Builder"), Some(made));
        assert_eq!(MadeWith::take(&setup, "My: Builder"), None, "once");
    }
}
