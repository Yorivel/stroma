//! What LOOT's masterlist says of a game's plugins (#116): plugins with leftovers of their editor in them ("dirty"), missing
//! patches, mods that don't go together. The list is the LOOT team's (CC0-1.0, `[plugin-files] masterlist` in the game's
//! file names it), read with code of Stroma's own: LOOT itself is GPL, so nothing of it is used. How it is written is in
//! libloot's documentation ("Metadata File Structure").
//!
//! Only what it says is taken, for the plugins that are on: their order stays the user's (LOOT sorts them, as a tool). A
//! message whose condition isn't understood isn't shown.

mod condition;
mod version;

use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex, PoisonError};
use std::time::SystemTime;

use serde::Serialize;
use yaml_rust2::{Yaml, YamlLoader};

use crate::error::{io, Result};
use crate::files::name_key;
use crate::plugin_files::Plugin;

pub use condition::Game;

/// How much a message matters, as the list has it.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize)]
#[serde(rename_all = "camelCase")]
pub enum Kind {
    Error,
    Warn,
    Say,
}

/// Something said of a plugin.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Message {
    pub kind: Kind,
    /// In Markdown.
    pub text: String,
}

/// What the list says of the plugins that are on.
#[derive(Debug, Default, PartialEq, Eq, Serialize)]
pub struct Advice {
    /// Of the whole setup.
    pub general: Vec<Message>,
    /// Of each plugin there is something to say about, in their order; what matters most comes first.
    pub plugins: Vec<(String, Vec<Message>)>,
}

/// A message with its condition.
#[derive(Debug, Clone)]
struct Note {
    message: Message,
    condition: Option<String>,
}

/// A file a plugin needs, or doesn't go with.
#[derive(Debug, Clone)]
struct Other {
    file: String,
    /// What people call it, and more about it.
    shown: String,
    detail: Option<String>,
    condition: Option<String>,
    /// Without which the file there doesn't count.
    constraint: Option<String>,
}

/// A version of the plugin that its editor left something in.
#[derive(Debug, Clone)]
struct Dirty {
    sum: u32,
    message: String,
}

/// What the list has for a plugin.
#[derive(Debug, Clone, Default)]
struct Entry {
    notes: Vec<Note>,
    needs: Vec<Other>,
    against: Vec<Other>,
    dirty: Vec<Dirty>,
}

/// The list.
#[derive(Debug, Default)]
pub struct Masterlist {
    general: Vec<Note>,
    /// By name, and by regular expressions for several.
    named: HashMap<String, Entry>,
    like: Vec<(regex::Regex, Entry)>,
}

impl Masterlist {
    /// Reads the list's `text`.
    ///
    /// # Errors
    /// It isn't such a list; why, in words.
    pub fn read(text: &str) -> std::result::Result<Self, String> {
        let documents = YamlLoader::load_from_str(text).map_err(|e| e.to_string())?;
        let list = documents.first().ok_or("it is empty")?;
        let plugins = field(list, "plugins").and_then(Yaml::as_vec).ok_or("it has no plugins")?;
        let mut read = Self { general: notes(field(list, "globals")), ..Self::default() };
        read.general.retain(|note| note.message.kind != Kind::Say || is_for_the_mods(note.condition.as_deref()));
        for plugin in plugins {
            let Some(name) = text_of(field(plugin, "name")) else { continue };
            let entry = Entry {
                notes: notes(field(plugin, "msg")),
                needs: others(field(plugin, "req")),
                against: others(field(plugin, "inc")),
                dirty: items(field(plugin, "dirty")).iter().filter_map(dirty).collect(),
            };
            if !condition::is_pattern(&name) {
                read.named.insert(name_key(&name), entry);
            } else if let Some(pattern) = condition::whole(&name) {
                read.like.push((pattern, entry));
            }
        }
        Ok(read)
    }

    /// What it says of `plugins`, those of `game`.
    pub fn advice(&self, game: &Game, plugins: &[Plugin]) -> Advice {
        let holds = |condition: Option<&String>| condition.is_none_or(|c| game.answer(c) == Some(true));
        let said = |notes: &[Note]| -> Vec<Message> {
            notes.iter().filter(|n| holds(n.condition.as_ref())).map(|n| n.message.clone()).collect()
        };
        let mut advice = Advice { general: said(&self.general), plugins: Vec::new() };
        for plugin in plugins.iter().filter(|p| p.enabled) {
            let name = &plugin.found.name;
            let entries = self.named.get(&name_key(name)).into_iter();
            let entries = entries.chain(self.like.iter().filter(|(like, _)| like.is_match(name)).map(|(_, e)| e));
            let mut messages: Vec<Message> = Vec::new();
            for entry in entries {
                messages.extend(said(&entry.notes));
                let missing = entry.needs.iter().filter(|other| {
                    let is_there = match game.has(&other.file) {
                        Some(true) => other.constraint.as_ref().map_or(Some(true), |c| game.answer(c)),
                        answer => answer,
                    };
                    // (the plugins it names itself are told by Stroma: missing, off or loaded too late)
                    let is_named = plugin.header.masters.iter().any(|m| m.eq_ignore_ascii_case(&other.file));
                    is_there == Some(false) && !is_named && holds(other.condition.as_ref())
                });
                messages.extend(missing.map(|other| other.told("Needs", "which isn't there or is off")));
                let clashing = entry.against.iter().filter(|other| {
                    !other.file.eq_ignore_ascii_case(name)
                        && game.has(&other.file) == Some(true)
                        && other.constraint.as_ref().is_none_or(|c| game.answer(c) == Some(true))
                        && holds(other.condition.as_ref())
                });
                messages.extend(clashing.map(|other| other.told("Doesn't go together with", "which is there too")));
                if !entry.dirty.is_empty() {
                    let sum = checksum(&plugin.found.file);
                    let found = entry.dirty.iter().find(|d| Some(d.sum) == sum);
                    // (the game's own are left as they are by most)
                    let kind = if plugin.fixed { Kind::Say } else { Kind::Warn };
                    messages.extend(found.map(|d| Message { kind, text: d.message.clone() }));
                }
            }
            messages.sort_by_key(|m| m.kind);
            let mut seen = std::collections::HashSet::new();
            messages.retain(|m| seen.insert(m.text.clone()));
            if !messages.is_empty() {
                advice.plugins.push((name.clone(), messages));
            }
        }
        let mut seen = std::collections::HashSet::new();
        advice.general.retain(|m| seen.insert(m.text.clone()));
        advice.general.sort_by_key(|m| m.kind);
        advice
    }
}

impl Other {
    fn told(&self, start: &str, end: &str) -> Message {
        let detail = self.detail.as_ref().map_or_default(|d| format!(" {d}"));
        Message { kind: Kind::Error, text: format!("{start} **{}**, {end}.{detail}", self.shown) }
    }
}

/// Whether a remark on the whole setup is about its mods: the others say whether the game and SKSE are the newest, which
/// Stroma tells by itself, where it matters.
fn is_for_the_mods(condition: Option<&str>) -> bool {
    let used = condition.map_or_default(condition::functions);
    !used.is_empty() && !used.contains("version") && !used.contains("product_version")
}

/// The field `name` of a map, also one from another map it takes in (`<<: *other`): its own goes first.
fn field<'a>(of: &'a Yaml, name: &str) -> Option<&'a Yaml> {
    let map = of.as_hash()?;
    if let Some(own) = map.get(&Yaml::String(name.to_owned())) {
        return Some(own);
    }
    match map.get(&Yaml::String("<<".to_owned()))? {
        Yaml::Array(several) => several.iter().find_map(|one| field(one, name)),
        one => field(one, name),
    }
}

/// A text, or a number written as one (a version: 1.2).
fn text_of(of: Option<&Yaml>) -> Option<String> {
    match of? {
        Yaml::String(text) | Yaml::Real(text) => Some(text.trim().to_owned()),
        Yaml::Integer(number) => Some(number.to_string()),
        _ => None,
    }
}

/// A text for people, which can be there in several languages: the English one.
fn content(of: Option<&Yaml>) -> Option<String> {
    match of? {
        Yaml::Array(languages) => {
            let english = languages.iter().find(|one| text_of(field(one, "lang")).as_deref() == Some("en"));
            text_of(field(english.or(languages.first())?, "text"))
        }
        _ => text_of(of),
    }
}

fn items(of: Option<&Yaml>) -> &[Yaml] {
    of.and_then(Yaml::as_vec).map_or(&[], Vec::as_slice)
}

fn notes(of: Option<&Yaml>) -> Vec<Note> {
    let note = |of: &Yaml| {
        let kind = match text_of(field(of, "type"))?.as_str() {
            "error" => Kind::Error,
            "warn" => Kind::Warn,
            _ => Kind::Say,
        };
        let subs: Vec<String> = items(field(of, "subs")).iter().filter_map(|s| content(Some(s))).collect();
        let text = filled(&content(field(of, "content"))?, &subs);
        Some(Note { message: Message { kind, text }, condition: text_of(field(of, "condition")) })
    };
    items(of).iter().filter_map(note).collect()
}

/// `text` with each `{0}` replaced by the one of `subs` it stands for.
fn filled(text: &str, subs: &[String]) -> String {
    let mut out = String::with_capacity(text.len());
    let mut rest = text;
    while let Some(at) = rest.find('{') {
        out.push_str(&rest[..at]);
        rest = &rest[at..];
        let number = rest.find('}').and_then(|end| Some((rest[1..end].parse::<usize>().ok()?, end)));
        if let Some((sub, end)) = number.and_then(|(number, end)| Some((subs.get(number)?, end))) {
            out.push_str(sub);
            rest = &rest[end + 1..];
        } else {
            out.push('{');
            rest = &rest[1..];
        }
    }
    (out + rest).trim().to_owned()
}

fn others(of: Option<&Yaml>) -> Vec<Other> {
    let other = |of: &Yaml| {
        let file = text_of(Some(of)).or_else(|| text_of(field(of, "name")))?;
        let shown =
            text_of(field(of, "display")).unwrap_or_else(|| file.rsplit('/').next().unwrap_or(&file).to_owned());
        let [condition, constraint] = ["condition", "constraint"].map(|name| text_of(field(of, name)));
        Some(Other { shown, detail: content(field(of, "detail")), condition, constraint, file })
    };
    items(of).iter().filter_map(other).collect()
}

fn dirty(of: &Yaml) -> Option<Dirty> {
    let sum = u32::try_from(field(of, "crc")?.as_i64()?).ok()?;
    let count = |name: &str| field(of, name).and_then(Yaml::as_i64).unwrap_or(0);
    let some = |n: i64, one: &str, many: &str| (n > 0).then(|| format!("{n} {}", if n == 1 { one } else { many }));
    let found: Vec<String> = [
        some(count("itm"), "record that changes nothing", "records that change nothing"),
        some(count("udr"), "deleted reference", "deleted references"),
        some(count("nav"), "deleted navmesh", "deleted navmeshes"),
    ]
    .into_iter()
    .flatten()
    .collect();
    let has = if found.is_empty() { "leftovers of its editor".to_owned() } else { found.join(", ") };
    let tool = text_of(field(of, "util")).map_or_default(|tool| format!(" Found with {tool}."));
    let detail = content(field(of, "detail")).map_or_default(|d| format!(" {d}"));
    Some(Dirty { sum, message: format!("Has {has} in it.{tool}{detail}") })
}

/// When a file was changed last, its size, and its checksum.
type Known = (Option<SystemTime>, u64, u32);

/// The CRC-32 of a file, read once for as long as it stays the same. None: it can't be read.
fn checksum(file: &Path) -> Option<u32> {
    use std::io::Read;
    static KNOWN: Mutex<Option<HashMap<PathBuf, Known>>> = Mutex::new(None);
    let about = std::fs::metadata(file).ok()?;
    let is = (about.modified().ok(), about.len());
    let known = |all: &Option<HashMap<PathBuf, Known>>| all.as_ref()?.get(file).copied();
    if let Some((.., sum)) = known(&KNOWN.lock().unwrap_or_else(PoisonError::into_inner)).filter(|k| (k.0, k.1) == is) {
        return Some(sum);
    }
    let mut from = std::fs::File::open(file).ok()?;
    let mut sum = crc32fast::Hasher::new();
    let mut part = vec![0; 1 << 20];
    loop {
        match from.read(&mut part).ok()? {
            0 => break,
            read => sum.update(&part[..read]),
        }
    }
    let sum = sum.finalize();
    let mut all = KNOWN.lock().unwrap_or_else(PoisonError::into_inner);
    all.get_or_insert_default().insert(file.to_owned(), (is.0, is.1, sum));
    Some(sum)
}

/// The list kept at `file`, read once for as long as it stays the same.
///
/// # Errors
/// It can't be read, or isn't such a list.
pub fn open(file: &Path) -> Result<Arc<Masterlist>> {
    type Kept = Option<(PathBuf, Option<SystemTime>, Arc<Masterlist>)>;
    static KEPT: Mutex<Kept> = Mutex::new(None);
    let changed = std::fs::metadata(file).and_then(|m| m.modified()).ok();
    let mut kept = KEPT.lock().unwrap_or_else(PoisonError::into_inner);
    if let Some((of, at, list)) = &*kept {
        if of == file && *at == changed {
            return Ok(list.clone());
        }
    }
    let text = std::fs::read_to_string(file).map_err(io("read", file))?;
    let list = Masterlist::read(&text).map_err(|why| crate::error::Error::tool("LOOT's list", "reading", why))?;
    let list = Arc::new(list);
    *kept = Some((file.to_owned(), changed, list.clone()));
    Ok(list)
}

#[cfg(test)]
mod tests {
    use super::condition::tests::plugin;
    use super::*;
    use crate::plugin_files::Header;

    const LIST: &str = r#"
common:
  - &patchFor
    type: say
    content: 'There is a patch for {0}: {1}'
  - &old
    <<: *patchFor
    type: warn
    content: 'Update {0}.'
globals:
  - type: say
    content: 'Your game is up-to-date.'
    condition: 'product_version("../Game.exe", ==, "1.0")'
  - type: say
    content: '[Latest thread](https://example.org)'
  - type: say
    content: 'Run Nemesis again.'
    condition: 'file("table.nif")'
plugins:
  - name: 'A.esp'
    req:
      - 'Main.esm'
      - 'Gone.esm'
      - name: 'skse/plugins/gone.dll'
        display: '[Gone](https://example.org/gone)'
        condition: 'active("Main.esm")'
      - name: 'table.nif'
        constraint: 'active("Off.esp")'
        display: 'a newer table'
    inc: [ 'B.esp', 'Off.esp', 'A.esp' ]
    msg:
      - <<: *patchFor
        subs: [ '**X**', 'here {1}' ]
      - <<: *old
        subs: [ 'A' ]
        condition: 'active("B.esp")'
      - type: error
        content: 'Never.'
        condition: 'made_up("B.esp")'
      - type: error
        content:
          - lang: de
            text: 'Kaputt'
          - lang: en
            text: 'Broken'
  - name: '(A|B)\.esp'
    dirty:
      - crc: 0xCBF43926
        util: '[xEdit](https://example.org/xedit)'
        itm: 3
        udr: 1
        detail: 'A guide.'
      - crc: 0x1
        nav: 2
  - name: 'Off.esp'
    msg: [ { type: error, content: 'It is off.' } ]
"#;

    #[test]
    fn the_list_says_what_holds_for_the_plugins_that_are_on() {
        let tmp = tempfile::tempdir().unwrap();
        let game = tmp.path().join("Game");
        std::fs::create_dir_all(game.join("Data")).unwrap();
        std::fs::write(game.join(r"Data\table.nif"), "").unwrap();
        let file = tmp.path().join("plugin");
        std::fs::write(&file, "123456789").unwrap();
        let header = Header { masters: vec!["gone.ESM".into()], ..Header::default() };
        let plugins = [
            plugin("Main.esm", true, &file, Header::default()),
            plugin("a.esp", true, &file, header),
            plugin("B.esp", true, &file, Header::default()),
            plugin("Off.esp", false, &file, Header::default()),
        ];
        let index = stroma_vfs::Index::default();
        let list = Masterlist::read(LIST).unwrap();
        let advice = list.advice(&Game::new(&game, "Data", &index, &plugins), &plugins);
        let told = |messages: &[Message]| -> Vec<String> {
            messages.iter().map(|m| format!("{:?}: {}", m.kind, m.text)).collect()
        };
        assert_eq!(told(&advice.general), ["Say: Run Nemesis again."]);
        assert_eq!(advice.plugins.iter().map(|(name, _)| name.as_str()).collect::<Vec<_>>(), ["a.esp", "B.esp"]);
        let dirty = "Warn: Has 3 records that change nothing, 1 deleted reference in it. Found with \
                     [xEdit](https://example.org/xedit). A guide.";
        assert_eq!(
            told(&advice.plugins[0].1),
            [
                "Error: Broken",
                "Error: Needs **[Gone](https://example.org/gone)**, which isn't there or is off.",
                "Error: Needs **a newer table**, which isn't there or is off.",
                "Error: Doesn't go together with **B.esp**, which is there too.",
                "Warn: Update A.",
                dirty,
                "Say: There is a patch for **X**: here {1}",
            ]
        );
        assert_eq!(told(&advice.plugins[1].1), [dirty]);
    }

    #[test]
    fn something_else_is_no_list() {
        assert!(Masterlist::read("").is_err());
        assert!(Masterlist::read("404: Not Found").is_err());
        assert!(Masterlist::read("plugins: [").is_err());
    }

    /// The real one: `STROMA_MASTERLIST` is the file.
    #[test]
    #[ignore = "needs LOOT's masterlist"]
    fn the_real_list() {
        let text = std::fs::read_to_string(std::env::var_os("STROMA_MASTERLIST").unwrap()).unwrap();
        let since = std::time::Instant::now();
        let list = Masterlist::read(&text).unwrap();
        println!(
            "{} named, {} like, {} general, {:?}",
            list.named.len(),
            list.like.len(),
            list.general.len(),
            since.elapsed()
        );
        let entries = || list.named.values().chain(list.like.iter().map(|(_, e)| e));
        let notes = list.general.iter().chain(entries().flat_map(|e| &e.notes)).filter_map(|n| n.condition.clone());
        let others = entries().flat_map(|e| e.needs.iter().chain(&e.against)).filter_map(|o| o.condition.clone());
        let (tmp, index) = (tempfile::tempdir().unwrap(), stroma_vfs::Index::default());
        let game = Game::new(tmp.path(), "Data", &index, &[]);
        let (mut all, mut unknown) = (0, Vec::new());
        for condition in notes.chain(others) {
            all += 1;
            // (nothing is there, so each has an answer if it is understood)
            if game.answer(&condition).is_none() {
                unknown.push(condition);
            }
        }
        println!("{all} conditions, not understood: {unknown:#?}");
        assert_eq!(unknown, [] as [&str; 0]);
    }
}
