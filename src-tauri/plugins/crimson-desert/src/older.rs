//! Mods' copies of the game's files that only fit an older version of it, brought up to this one:
//!
//! - **Characters' looks** (`.app_xml`): game 2.04 dropped the `cd_` in front of the names of most parts, took the eyebrows
//!   and eyelashes off the heads and made them parts of their own, and gave some files of settings up. A look from before
//!   gets the new names, the brows and lashes the game's own characters with that head have (or the game's own copy of
//!   this look), and the game's settings. Parts the game has no more go, of any look.
//! - **What models are covered with** (`.pac_xml`): textures it names as the game did before get their new names.
//! - **Prefabs** name files too, but aren't text: one that names what has another name now isn't used ([`stale`]).
//! - **Render passes** (`renderpass\*.xml`): the game ends while loading when these aren't as its shaders were built. Seen in the
//!   running game: a `Define` changed, added or gone; a switch (`Element`) added, or changed in more
//!   than its `Default`. It bears other settings, passes added or gone, and switches gone. A copy that would end it, or lacks a
//!   pass, only gives its settings to the game's own.

use std::collections::HashMap;

use stroma_game_api::Result;

use crate::make::{is_same_place, Places};
use crate::xml::{Doc, Id, TOP};

/// Every look the game has.
const LOOKS: &str = "*.app_xml";
/// What 2.04 made parts of their own.
const FACE: [&str; 2] = ["eyebrow", "eyelash"];
/// The sections of a look a character can't do without.
const BODY: [&str; 2] = ["Nude", "Head"];
/// What the shaders were built with, and what they are.
const BUILT: [&str; 7] =
    ["Define", "ComputeShader", "VertexShader", "PixelShader", "GeometryShader", "RaytracingShaders", "FunctionShader"];

/// The parts and files that `text` names, as the packs may call them: a mod's, for the packed file `key`.
pub(crate) fn names(key: &str, text: &str) -> Vec<String> {
    if is_prefab(key) {
        let files = files_in(text).map(|(_, file)| file.to_ascii_lowercase());
        return files.flat_map(|file| [file.strip_prefix("cd_").unwrap_or_default().to_owned(), file]).collect();
    }
    let text = text.to_ascii_lowercase();
    let mut names = Vec::new();
    for name in text.split(['"', '\'']).filter(|n| (5..200).contains(&n.len())) {
        if let Some((_, file)) = name.rsplit_once('/') {
            names.push(file.to_owned());
            names.extend(file.strip_prefix("cd_").map(str::to_owned));
        } else if name.ends_with(".xml") {
            names.push(name.to_owned());
        } else if name.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'_') {
            names.push(part(name));
            names.extend(name.strip_prefix("cd_").map(part));
        }
    }
    if is_look(key) && text.contains("cd_ph") && !FACE.iter().any(|kind| text.contains(kind)) {
        names.push(LOOKS.to_owned());
    }
    names
}

/// The file of the part `name`.
fn part(name: &str) -> String {
    format!("{}.prefab", name.to_ascii_lowercase())
}

/// Whether [`renewed`] knows files like `key`.
pub(crate) fn is_known(key: &str) -> bool {
    is_look(key) || is_cover(key) || is_render_pass(key)
}

/// Whether it is a file that names others of the game's.
pub(crate) fn is_naming(key: &str) -> bool {
    is_look(key) || is_cover(key) || is_prefab(key)
}

fn is_prefab(key: &str) -> bool {
    key.ends_with(".prefab")
}

/// The files a prefab names: each one's path, and its name.
fn files_in(prefab: &str) -> impl Iterator<Item = (&str, &str)> {
    let paths = prefab.split(|c: char| !c.is_ascii_alphanumeric() && !"_/.".contains(c));
    // (what stands behind a path can look like a letter of it)
    let paths = paths.filter_map(|path| path.find(".pac").map(|at| &path[..at + ".pac".len()]));
    paths.filter_map(|path| Some((path, path.rsplit_once('/')?.1)))
}

/// What a mod's prefab, the packed file `key`, names that the game calls otherwise since version 2.04.
pub(crate) fn stale(key: &str, prefab: &[u8], places: &Places) -> Option<String> {
    if !is_prefab(key) {
        return None;
    }
    let text = String::from_utf8_lossy(prefab);
    let mut old = files_in(&text).filter(|(_, file)| {
        let file = file.to_ascii_lowercase();
        places.is_gone(&file) && file.strip_prefix("cd_").is_some_and(|new| places.has(new))
    });
    old.next().map(|(_, file)| file.to_owned())
}

fn is_look(key: &str) -> bool {
    key.ends_with(".app_xml")
}

fn is_cover(key: &str) -> bool {
    key.ends_with(".pac_xml")
}

fn is_render_pass(key: &str) -> bool {
    key.starts_with(r"renderpass\") && key.ends_with(".xml")
}

/// `text`, a mod's packed file `key`, as it has to be for this version of the game, and what the user is told about it.
/// None: it fits as it is, or can't be read.
///
/// # Errors
/// One of the game's files can't be read.
pub(crate) fn renewed(key: &str, text: &[u8], places: &Places) -> Result<Option<(Vec<u8>, Option<String>)>> {
    if !is_known(key) {
        return Ok(None);
    }
    let Ok(mut doc) = Doc::parse(text) else { return Ok(None) };
    if is_cover(key) {
        return Ok(cover(&mut doc, places).then(|| (doc.write().into_bytes(), None)));
    }
    let game = places.own(key).map(crate::packs::Packed::read).transpose()?;
    let game = game.and_then(|bytes| Doc::parse(&bytes).ok());
    if is_look(key) {
        let told = look(&mut doc, game.as_ref(), places)?;
        return Ok(told.map(|told| (doc.write().into_bytes(), told)));
    }
    let Some(mut merged) = game.filter(|game| !fits(game, TOP, &doc, TOP)) else { return Ok(None) };
    take_settings(&mut merged, TOP, &doc, TOP);
    let what = "this version of the game would crash with it while loading, so only its settings are used";
    Ok(Some((merged.write().into_bytes(), Some(what.into()))))
}

/// Brings a look up to this version of the game: None when it was. Else what the user should know, if anything.
#[allow(clippy::option_option)] // (whether it changed, and what is told about it)
fn look(doc: &mut Doc, game: Option<&Doc>, places: &Places) -> Result<Option<Option<String>>> {
    let (mut old, mut changed, mut lost) = (false, false, Vec::new());
    for id in parts(doc) {
        let Some(name) = doc.attribute(id, "Name").map(str::to_owned) else { continue };
        if !places.is_gone(&part(&name)) {
            continue;
        }
        let new = name.split_at_checked(3).filter(|(cd, _)| cd.eq_ignore_ascii_case("cd_")).map(|(_, new)| new);
        if let Some(new) = new.filter(|new| places.has(&part(new))) {
            doc.set(id, "Name", new);
            (old, changed) = (true, true);
            continue;
        }
        let section = doc.parent(id).map(|section| doc.name(section).to_owned()).unwrap_or_default();
        let of_game = game.and_then(|game| Some((game, first_part(game, &section)?)));
        if game.is_some_and(|game| parts(game).iter().any(|&id| game.attribute(id, "Name") == Some(&name))) {
            continue; // (the game names it as well)
        }
        // (nobody goes without a body or a head)
        if let Some((game, now)) = of_game.filter(|_| BODY.contains(&section.as_str())) {
            doc.set(id, "Name", game.attribute(now, "Name").unwrap_or_default());
            lost.push(name);
        } else {
            doc.remove(id);
        }
        changed = true;
    }
    for (id, name, value) in attributes(doc) {
        let gone = value.to_ascii_lowercase().ends_with(".xml") && places.is_gone(&value.to_ascii_lowercase());
        let now = game.filter(|_| gone).and_then(|game| {
            let same = game.all(TOP).find(|&other| game.name(other) == doc.name(id))?;
            game.attribute(same, &name)
        });
        if let Some(now) = now.filter(|now| *now != value) {
            doc.set(id, &name, now);
            changed = true;
        }
    }
    if let Some((section, head)) = head(doc).filter(|_| old && face(doc).is_empty()) {
        let mut its = faces(places)?.remove(&head).unwrap_or_default();
        if its.is_empty() {
            its = game.map(face).unwrap_or_default();
        }
        let beside = doc.parent(section).unwrap_or(TOP);
        let hair = doc.children(beside).iter().copied().find(|&id| doc.name(id) == "Hair");
        let hair = hair.unwrap_or_else(|| doc.push(beside, "Hair", Vec::new(), String::new()));
        for name in its {
            doc.push(hair, "Prefab", vec![("Name".into(), name)], String::new());
        }
    }
    let what = |lost: &[String]| {
        let names = lost.join(", ");
        format!("it names what the game doesn't have ({names}), so the game's own is used there")
    };
    Ok(changed.then(|| (!lost.is_empty()).then(|| what(&lost))))
}

/// Gives the files a cover names their new names; whether one had an old one.
fn cover(doc: &mut Doc, places: &Places) -> bool {
    let mut changed = false;
    for (id, name, value) in attributes(doc) {
        let old = value.replace('/', "\\").to_ascii_lowercase();
        let file = old.rsplit_once('\\').map_or("", |(_, file)| file);
        let new = file.strip_prefix("cd_").filter(|_| places.is_gone(file));
        let now = new.and_then(|new| places.named_so(new).iter().find(|p| is_same_place(&p.path, &old)));
        if let Some(now) = now {
            doc.set(id, &name, &now.path.replace('\\', "/"));
            changed = true;
        }
    }
    changed
}

/// Every attribute of every element.
fn attributes(doc: &Doc) -> Vec<(Id, String, String)> {
    let of = |id| doc.attributes(id).iter().map(move |(name, value)| (id, name.clone(), value.clone()));
    doc.all(TOP).flat_map(of).collect()
}

/// The first part of a look's section (`Nude`, `Head` ...).
fn first_part(doc: &Doc, section: &str) -> Option<Id> {
    let section = doc.all(TOP).find(|&id| doc.name(id) == section)?;
    doc.children(section).iter().copied().find(|&id| doc.name(id) == "Prefab")
}

fn parts(doc: &Doc) -> Vec<Id> {
    doc.all(TOP).filter(|&id| doc.name(id) == "Prefab").collect()
}

/// The section with a look's head, and the head's name, lower case.
fn head(doc: &Doc) -> Option<(Id, String)> {
    let part = first_part(doc, "Head")?;
    Some((doc.parent(part)?, doc.attribute(part, "Name")?.to_ascii_lowercase()))
}

/// The eyebrows and eyelashes of a look.
fn face(doc: &Doc) -> Vec<String> {
    let names = parts(doc).into_iter().filter_map(|id| doc.attribute(id, "Name"));
    let of_face = |name: &&str| FACE.iter().any(|kind| name.to_ascii_lowercase().contains(kind));
    names.filter(of_face).map(str::to_owned).collect()
}

/// The eyebrows and eyelashes most of the game's looks with a head have, by its name.
fn faces(places: &Places) -> Result<HashMap<String, Vec<String>>> {
    let mut heads: HashMap<String, HashMap<Vec<String>, usize>> = HashMap::new();
    for file in places.named_so(LOOKS) {
        let Ok(doc) = Doc::parse(&file.read()?) else { continue };
        let its = face(&doc);
        if let Some((_, head)) = head(&doc).filter(|_| !its.is_empty()) {
            *heads.entry(head).or_default().entry(its).or_default() += 1;
        }
    }
    let most = |all: HashMap<Vec<String>, usize>| all.into_iter().max_by(|a, b| (a.1, &b.0).cmp(&(b.1, &a.0)));
    Ok(heads.into_iter().filter_map(|(head, all)| Some((head, most(all)?.0))).collect())
}

/// What an element of a render pass is known by among its siblings.
type Key = (String, Option<String>, usize);

fn keyed(doc: &Doc, id: Id) -> Vec<(Key, Id)> {
    let mut seen: HashMap<(String, Option<String>), usize> = HashMap::new();
    let key = |&child: &Id| {
        let named = ["Name", "Pass", "Value"].iter().find_map(|name| doc.attribute(child, name));
        let key = (doc.name(child).to_owned(), named.map(str::to_ascii_lowercase));
        let count = seen.entry(key.clone()).or_default();
        *count += 1;
        ((key.0, key.1, *count), child)
    };
    doc.children(id).iter().map(key).collect()
}

fn is_built(doc: &Doc, id: Id) -> bool {
    BUILT.contains(&doc.name(id))
}

/// Whether two switches are the same but for the value they have when nothing is said.
fn is_same_switch(game: &Doc, g: Id, copy: &Doc, m: Id) -> bool {
    let of = |doc: &Doc, id| -> HashMap<String, String> {
        let all = doc.attributes(id).iter().filter(|(name, _)| name != "Default");
        all.map(|(name, value)| (name.clone(), value.to_ascii_lowercase())).collect()
    };
    of(game, g) == of(copy, m)
}

/// Whether the shaders of the game's element `g` are there for the mod's `m`.
fn fits(game: &Doc, g: Id, copy: &Doc, m: Id) -> bool {
    let is_define = |doc: &Doc, id| doc.name(id) == "Define";
    if game.name(g) == "Element" && !is_same_switch(game, g, copy, m) {
        return false;
    }
    let its: HashMap<Key, Id> = keyed(copy, m).into_iter().collect();
    let own: HashMap<Key, Id> = keyed(game, g).into_iter().collect();
    let kept = own.iter().all(|(key, &id)| match its.get(key) {
        Some(&is) if is_define(game, id) => game.same(id, copy, is),
        Some(&is) => fits(game, id, copy, is),
        None => !game.all(id).any(|id| is_define(game, id) || game.name(id) == "Pipeline"),
    });
    let is_built_in = |id| is_define(copy, id) || copy.name(id) == "Element";
    kept && its.iter().all(|(key, &id)| own.contains_key(key) || !is_built_in(id))
}

/// Puts the settings of a mod's element `m` into the game's `g`: which value a switch has when nothing is said, and everything
/// about how is drawn (samples, depth, blending ...).
fn take_settings(game: &mut Doc, g: Id, copy: &Doc, m: Id) {
    if is_built(game, g) {
        return;
    }
    let is_switch = game.name(g) == "Element";
    if !["Pipeline", "RenderPass"].contains(&game.name(g)) {
        for (name, value) in copy.attributes(m) {
            if game.attribute(g, name).is_some() && (!is_switch || name == "Default") {
                game.set(g, name, value);
            }
        }
    }
    let its: HashMap<Key, Id> = keyed(copy, m).into_iter().collect();
    for (key, id) in keyed(game, g) {
        if let Some(&is) = its.get(&key) {
            take_settings(game, id, copy, is);
        }
    }
}

#[cfg(test)]
mod tests {
    use stroma_game_api::ModCopy;

    use super::*;
    use crate::make::Does;
    use crate::packs::tests::group;

    /// A game with these files, and what [`renewed`] makes of a mod's at `key`.
    fn of(game: &[(&str, &str)], key: &str, text: &str) -> Option<(String, Option<String>)> {
        let tmp = tempfile::tempdir().unwrap();
        let files: Vec<(&str, &[u8], u16)> = game.iter().map(|(path, text)| (*path, text.as_bytes(), 0)).collect();
        group(&tmp.path().join("0009"), &files);
        let source = tmp.path().join("mod");
        std::fs::write(&source, text).unwrap();
        let copy = ModCopy { order: 0, from: "Mod", source, over: &[] };
        let given = [(&copy, key, key.to_owned(), Does::Replace)];
        let places = Places::find(tmp.path(), &given, &[], &|_, _| Ok(())).unwrap();
        let (new, note) = renewed(key, text.as_bytes(), &places).unwrap()?;
        Some((String::from_utf8(new).unwrap().replace(['\n', '\t'], ""), note))
    }

    const LOOK: &str = r"character\appearance\her.app_xml";
    const HER: &str = "<Appearance><Customization File=\"now.xml\"/><Head><Prefab Name=\"phw_head_1\"/></Head>\
                       <Hair><Prefab Name=\"phw_hair\"/><Prefab Name=\"phw_eyebrow_1\"/></Hair></Appearance>";
    const OTHER: &str = "<Appearance><Head><Prefab Name=\"phw_head_2\"/></Head>\
                         <Hair><Prefab Name=\"phw_eyelash_2\"/><Prefab Name=\"phw_eyebrow_2\"/></Hair></Appearance>";

    fn look_of(text: &str) -> Option<(String, Option<String>)> {
        let parts = [
            "phw_head_1",
            "phw_head_2",
            "phw_head_3",
            "phw_hair",
            "phw_eyebrow_1",
            "phw_eyebrow_2",
            "phw_eyelash_2",
            "cd_phw_foot",
        ];
        let parts: Vec<String> = parts.iter().map(|p| format!("character/prefab/{p}.prefab")).collect();
        let mut game = vec![
            ("character/appearance/her.app_xml", HER),
            ("character/appearance/npc/a.app_xml", OTHER),
            ("character/meta/now.xml", "<a/>"),
        ];
        game.extend(parts.iter().map(|path| (path.as_str(), "")));
        of(&game, LOOK, text)
    }

    #[test]
    fn a_look_from_before_is_brought_up_to_this_version() {
        let old = |head: &str, more: &str| {
            format!(
                "<Appearance><Customization File=\"before.xml\"/><Head><Prefab Name=\"cd_phw_head_{head}\" HeadScale=\"2\"/></Head>\
                 {more}<Armor><Prefab Name=\"cd_phw_foot\"/><Prefab Name=\"cd_phw_gone\"/></Armor></Appearance>"
            )
        };
        let new = |head: &str, hair: &str| {
            old(head, hair)
                .replace("cd_phw_head", "phw_head")
                .replace("before.xml", "now.xml")
                .replace("<Prefab Name=\"cd_phw_gone\"/>", "")
        };
        // (the brows and lashes of the game's own with that head; hers for a head nobody has)
        let hair = |more: &str| format!("<Hair><Prefab Name=\"phw_hair\"/>{more}</Hair>");
        let theirs = "<Prefab Name=\"phw_eyelash_2\"/><Prefab Name=\"phw_eyebrow_2\"/>";
        let had = "<Hair><Prefab Name=\"cd_phw_hair\"/></Hair>";
        assert_eq!(look_of(&old("2", had)), Some((new("2", &hair(theirs)), None)));
        assert_eq!(look_of(&old("3", had)), Some((new("3", &hair("<Prefab Name=\"phw_eyebrow_1\"/>")), None)));
        // (without hair the section comes at the end)
        let bald = new("2", "").replace("</Appearance>", &format!("<Hair>{theirs}</Hair></Appearance>"));
        assert_eq!(look_of(&old("2", "")), Some((bald, None)));
        // (one that has brows keeps them)
        let own = |hair: &str| format!("<Hair><Prefab Name=\"{hair}\"/><Prefab Name=\"phw_eyebrow_1\"/></Hair>");
        assert_eq!(look_of(&old("2", &own("cd_phw_hair"))), Some((new("2", &own("phw_hair")), None)));
    }

    #[test]
    fn a_look_for_this_version_stays() {
        assert_eq!(look_of(OTHER), None);
        assert_eq!(look_of(&HER.replace("<Prefab Name=\"phw_eyebrow_1\"/>", "")), None, "no brows, on purpose");
        let (made, note) = look_of(&HER.replace("phw_head_1", "phw_head_9")).unwrap();
        assert_eq!(made, HER, "nobody goes without a head");
        assert!(note.unwrap().contains("(phw_head_9)"));
    }

    #[test]
    fn a_prefab_that_names_what_was_renamed_is_told() {
        let tmp = tempfile::tempdir().unwrap();
        group(
            &tmp.path().join("0009"),
            &[("character/model/head.pac", b"", 0), ("character/model/cd_foot.pac", b"", 0)],
        );
        let key = r"character\prefab\cd_her.prefab";
        let is_stale = |file: &str| {
            let source = tmp.path().join("mod");
            let prefab = [b"\xFF\xFF\x04", &b"\x19\0\0\0character/model/"[..], file.as_bytes(), b"D\0\0"].concat();
            std::fs::write(&source, &prefab).unwrap();
            let copy = ModCopy { order: 0, from: "Mod", source, over: &[] };
            let given = [(&copy, key, key.to_owned(), Does::Replace)];
            stale(key, &prefab, &Places::find(tmp.path(), &given, &[], &|_, _| Ok(())).unwrap())
        };
        assert_eq!(is_stale("cd_head.pac").as_deref(), Some("cd_head.pac"));
        assert_eq!([is_stale("head.pac"), is_stale("cd_foot.pac"), is_stale("cd_new.pac")], [None, None, None]);
    }

    #[test]
    fn a_cover_names_the_textures_as_the_game_does() {
        let game = [("character/texture/scar.dds", ""), ("character/texture/cd_kept.dds", ""), ("other/gone.dds", "")];
        let text = |scar: &str| {
            format!(
                "<a><t _path=\"character/texture/{scar}.dds\"/><t _path=\"character/texture/cd_kept.dds\"/>\
                 <t _path=\"character/texture/cd_gone.dds\"/></a>"
            )
        };
        let key = r"character\modelproperty\dragon.pac_xml";
        assert_eq!(of(&game, key, &text("cd_scar")), Some((text("scar"), None)));
        assert_eq!(of(&game, key, &text("scar")), None);
    }

    #[test]
    fn render_passes_keep_what_the_shaders_were_built_with() {
        let pass = |define: &str, on: &str, samples: &str, more: &str| {
            format!(
                "<RenderPass Name=\"a\"><Define Name=\"D\" Value=\"{define}\"/><Pipeline Pass=\"p\"><Permutation>\
                 <Element Name=\"S\" Default=\"{on}\" CacheSuffix=\"s\"/></Permutation>\
                 <VertexShader Filename=\"a.hlsl\"/><Rasterizer MultiSampleCount=\"{samples}\"/></Pipeline>{more}</RenderPass>"
            )
        };
        let next = "<Pipeline Pass=\"q\"><ComputeShader Filename=\"b.hlsl\"/></Pipeline>";
        let game = pass("1", "False", "4", next);
        let made = |text: &str| of(&[("renderpass/a.xml", &game)], r"renderpass\a.xml", text);
        assert_eq!(made(&pass("1", "True", "8", next)), None, "only settings");
        let kept = pass("1", "True", "8", next);
        let old = pass("0", "True", "8", next).replace("CacheSuffix=\"s\"", "CacheSuffix=\"old\"");
        for other in [
            old.replace("a.hlsl", "c.hlsl"),
            pass("1", "True", "8", next)
                .replace("</Permutation>", "<Element Name=\"T\" Default=\"True\"/></Permutation>"),
            pass("1", "True", "8", next).replace("CacheSuffix=\"s\"", "CacheSuffix=\"t\""),
            pass("1", "True", "8", ""),
            pass("1", "True", "8", next).replace("<Define Name=\"D\" Value=\"1\"/>", ""),
            pass("1", "True", "8", next).replace("<Permutation>", "<Define Name=\"E\" Value=\"1\"/><Permutation>"),
        ] {
            let (text, note) = made(&other).unwrap_or_else(|| panic!("{other} was let through"));
            assert_eq!(text, kept);
            assert!(note.is_some());
        }
        assert_eq!(of(&[], r"renderpass\new.xml", &game), None, "the game has none");
    }
}
