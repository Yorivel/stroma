//! DMM's partial files: a mod's changes to a file instead of a whole copy of it, so several mods can change the same
//! one. Our own reading of DMM's formats. Each is at its target's path and an ending more:
//!
//! - **`<name>.xml.merge`** ([`merge_xml`]): elements in a `<__dmm_root__>`, each put over the target's element of the
//!   same tag and naming attribute ([`NAMING`]): its attributes are set, `__delete="true"` removes it, one the target
//!   lacks goes beside the others of its tag. An element with others in it names a section to do that in.
//! - **`<name>.xml.patch`** ([`patch_xml`]): `<xml-patch>` with `replace`, `insert`, `insert-before`, `insert-after`,
//!   `delete`, `set` and `unset`, each saying where: `target="<XPath>"`, or `find` / `into="<tag>"` with `key="..."`
//!   and `match-<attribute>="..."`.
//! - **`<name>.css.merge`** ([`change_css`]): rules, each property set in the target's rule of that selector; rules it
//!   lacks go at its end. In a **`.css.patch`**, comments say what the rules after them do: `/* @merge */`,
//!   `/* @replace */`, `/* @add */` (only new rules), `/* @remove ".selector" */`.
//! - **`<name>.html.patch`**: `pages.rs`.
//! - **JSON** at the mod's top (DMM's format 2, [`patch_bytes`]): bytes of files replaced.
//!
//! What can't be made is left out and told (`notes`), as the rest of the mod's changes still work.

use std::collections::{HashMap, HashSet};
use std::ops::Range;

use serde_json::Value;
use stroma_game_api::Relations;

use crate::xml::{plain, Doc, Id, TOP};

/// The attributes that name an element; then any ending in `_key`, `_id` or `_name`.
const NAMING: [&str; 7] = ["Key", "Name", "Id", "key", "name", "id", "PartName"];

/// Elements that only hold a partial file's others.
const WRAPPERS: [&str; 3] = ["__dmm_root__", "xml-merge", "__cdumm_root__"];

/// The most colours the game takes in a palette: with more it stops loading and quits.
const MOST_COLOURS: usize = 255;

fn is_naming(name: &str) -> bool {
    let name = name.to_ascii_lowercase();
    !name.starts_with("__") && ["_key", "_id", "_name"].iter().any(|end| name.ends_with(end))
}

/// The element's naming attribute and its value.
fn naming(doc: &Doc, id: Id) -> Option<(&str, &str)> {
    NAMING.iter().find_map(|n| Some((*n, doc.attribute(id, n)?))).or_else(|| {
        let mut all = doc.attributes(id).iter().map(|(n, v)| (n.as_str(), v.as_str()));
        all.find(|(n, _)| is_naming(n))
    })
}

/// The first element of `tag` in `scope` (it too).
fn first(doc: &Doc, scope: Id, tag: &str) -> Option<Id> {
    doc.all(scope).find(|&id| doc.name(id) == tag)
}

/// Puts the `.merge` file `changes` over `target`.
pub fn merge_xml(target: &mut Doc, changes: &Doc, notes: &mut Vec<String>) {
    let top = changes.children(TOP);
    let entries = match top {
        [only] if WRAPPERS.contains(&changes.name(*only)) => changes.children(*only),
        _ => top,
    };
    for &entry in entries {
        if changes.children(entry).is_empty() {
            merge_element(target, TOP, changes, entry);
        } else if let Some(section) = first(target, TOP, changes.name(entry)) {
            for &child in changes.children(entry) {
                merge_element(target, section, changes, child);
            }
        } else {
            notes.push(format!("the game's file has no <{}> for its changes", changes.name(entry)));
        }
    }
}

/// Puts the element `new` of `changes` over the one it names in `target`'s `scope`.
fn merge_element(target: &mut Doc, scope: Id, changes: &Doc, new: Id) {
    let tag = changes.name(new);
    let like = first(target, scope, tag);
    let delete = changes.attribute(new, "__delete").is_some_and(|v| v.eq_ignore_ascii_case("true"));
    let name = naming(changes, new);
    let named = |value: &str| {
        let (name, _) = name?;
        target.all(scope).find(|&id| target.name(id) == tag && target.attribute(id, name) == Some(value))
    };
    let exact = name.and_then(|(_, value)| named(value));
    // (game 2.04 dropped the `cd_` in front of names: a mod's older name finds the new one, which stays)
    let renamed = || {
        let (cd, rest) = name?.1.split_at_checked(3)?;
        cd.eq_ignore_ascii_case("cd_").then(|| named(rest)).flatten()
    };
    match exact.or_else(renamed) {
        Some(old) if delete => target.remove(old),
        Some(old) => {
            for (attribute, value) in changes.attributes(new) {
                let kept = exact.is_none() && name.is_some_and(|(name, _)| name == attribute);
                if !attribute.starts_with("__") && !kept {
                    target.set(old, attribute, value);
                }
            }
        }
        None if delete => {}
        None => {
            let beside = like.and_then(|id| target.parent(id));
            let home = if name.is_none() && scope != TOP { scope } else { beside.unwrap_or(scope) };
            let added = target.append(home, changes, new);
            let own: Vec<String> = changes.attributes(new).iter().map(|(n, _)| n.clone()).collect();
            own.iter().filter(|n| n.starts_with("__")).for_each(|n| target.unset(added, n));
        }
    }
}

/// Makes the changes of the `.patch` file `changes` in `target`. `whole`: all of them or none (a character's look file:
/// half of another version's changes makes a look the game quits on).
///
/// # Errors
/// Not all could be made of a `whole` one: why. `target` is of no use then.
pub fn patch_xml(target: &mut Doc, changes: &Doc, whole: bool, notes: &mut Vec<String>) -> Result<(), String> {
    let Some(&patch) = changes.children(TOP).iter().find(|&&id| changes.name(id).eq_ignore_ascii_case("xml-patch"))
    else {
        notes.push("it has no <xml-patch>".into());
        return Ok(());
    };
    let (all, mut failed) = (changes.children(patch), Vec::new());
    for &step in all {
        if let Err(why) = patch_step(target, changes, step) {
            failed.push(format!("<{}> {why}", changes.name(step)));
        }
    }
    let Some(first) = failed.first() else { return Ok(()) };
    let count = format!("{} of its {} changes don't fit the game's file (the first: {first})", failed.len(), all.len());
    if whole {
        return Err(count);
    }
    notes.push(count);
    Ok(())
}

/// Makes the changes that `targets` of a JSON file (DMM's format 3) have for `file`, which is XML, in `target`:
///
/// ```text
/// { "entry": "CameraPreset", "field": "Player_Climb.ZoomLevelInfo.ZoomLevel[2].UpOffset", "op": "set", "new": "0.36" }
/// { "entry": "CameraPreset", "field": "Player_Climb.ZoomLevelInfo.ZoomLevel", "op": "add", "new": { "Level": "4" } }
/// ```
///
/// The entry is the element at the top; the path the elements in it by their tags, with which of several
/// ([`numbered`]), and at its end the attribute, or the element to add. `whole`: as in [`patch_xml`].
///
/// # Errors
/// Not all could be made of a `whole` one: why. `target` is of no use then.
pub fn set_fields(
    target: &mut Doc,
    targets: &Value,
    file: &str,
    whole: bool,
    notes: &mut Vec<String>,
) -> Result<(), String> {
    let of_it = targets.as_array().into_iter().flatten().filter(|t| t["file"].as_str() == Some(file));
    let all: Vec<&Value> = of_it.filter_map(|t| t["intents"].as_array()).flatten().collect();
    let failed: Vec<String> = all.iter().filter_map(|change| set_field(target, change).err()).collect();
    let Some(first) = failed.first() else { return Ok(()) };
    let (failed, all) = (failed.len(), all.len());
    let count = format!("{failed} of its {all} changes to {file} don't fit the game's file (the first: {first})");
    if whole {
        return Err(count);
    }
    notes.push(count);
    Ok(())
}

/// Whether an element or an attribute can be called `name`: what a JSON file gives is written as it is.
fn is_name(name: &str) -> bool {
    let mut signs = name.chars();
    signs.next().is_some_and(|first| first.is_alphabetic() || first == '_')
        && signs.all(|sign| sign.is_alphanumeric() || "_-.:".contains(sign))
}

/// `text` as an attribute's value in XML. (What is written as XML in it already, `&amp;`, stays.)
fn escaped(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    for (at, sign) in text.char_indices() {
        match sign {
            '<' => out.push_str("&lt;"),
            '"' => out.push_str("&quot;"),
            '&' => {
                let name = text[at + 1..].split_once(';').map(|(name, _)| name.strip_prefix('#').unwrap_or(name));
                let is_one = name.is_some_and(|n| !n.is_empty() && n.chars().all(|sign| sign.is_ascii_alphanumeric()));
                out.push_str(if is_one { "&" } else { "&amp;" });
            }
            sign => out.push(sign),
        }
    }
    out
}

/// The one of `like` elements with the number `which`: their own (`Level="4"`, what the first of them has first, when all
/// have another there), else by their order, from 0. (DMM 5.6.5 goes by the order alone, which puts what Pywel Follow
/// Camera has for the levels 2 to 4 one too far where the game has none with 1.)
fn numbered(target: &Doc, like: &[Id], which: &str) -> Option<Id> {
    let (name, _) = target.attributes(*like.first()?).first()?;
    let number = |id: Id| target.attribute(id, name).filter(|value| value.parse::<u32>().is_ok());
    let own: HashMap<&str, Id> = like.iter().filter_map(|&id| Some((number(id)?, id))).collect();
    if own.len() == like.len() {
        return own.get(which).copied();
    }
    like.get(which.parse::<usize>().ok()?).copied()
}

fn set_field(target: &mut Doc, change: &Value) -> Result<(), String> {
    fn text(value: &Value) -> Option<String> {
        match value {
            Value::String(text) => Some(escaped(text)),
            Value::Number(_) | Value::Bool(_) => Some(value.to_string()),
            _ => None,
        }
    }
    let path = change["field"].as_str().ok_or("one doesn't say which field")?;
    let (within, last) = path.rsplit_once('.').unwrap_or(("", path));
    let mut at = TOP;
    for step in change["entry"].as_str().into_iter().chain(within.split('.')).filter(|step| !step.is_empty()) {
        let (tag, which) = step.split_once('[').map_or((step, "0"), |(tag, which)| (tag, which.trim_end_matches(']')));
        let like: Vec<Id> = target.children(at).iter().copied().filter(|&id| target.name(id) == tag).collect();
        let found = if step.len() > tag.len() { numbered(target, &like, which) } else { like.first().copied() };
        at = found.ok_or_else(|| format!("{path}: there is no {step}"))?;
    }
    if at == TOP {
        return Err(format!("{path}: it doesn't say in which element"));
    }
    if !is_name(last) {
        return Err(format!("{path}: {last} can't be a name"));
    }
    let new = change.get("new").or_else(|| change.get("value")).unwrap_or(&Value::Null);
    match (change["op"].as_str().unwrap_or("set"), new) {
        ("set", new) => target.set(at, last, &text(new).ok_or_else(|| format!("{path}: it has no value"))?),
        ("add", Value::Object(new)) => {
            let attributes: Option<Vec<_>> =
                new.iter().map(|(name, value)| Some((name.clone(), text(value).filter(|_| is_name(name))?))).collect();
            target.push(at, last, attributes.ok_or_else(|| format!("{path}: it has no values"))?, String::new());
        }
        (op, _) => return Err(format!("{path}: {op} isn't a change this version of Stroma knows")),
    }
    Ok(())
}

fn patch_step(target: &mut Doc, changes: &Doc, step: Id) -> Result<(), String> {
    let of = |name: &str| changes.attribute(step, name);
    let found = if let Some(path) = of("target") {
        let path = plain(path);
        target.select(&path).ok_or_else(|| format!("uses XPath Stroma doesn't know: {path}"))?
    } else {
        let tag = of("find").or_else(|| of("into")).ok_or("doesn't say where")?;
        let matches = |id: &Id| {
            let all = changes.attributes(step).iter().filter_map(|(n, v)| Some((n.strip_prefix("match-")?, v)));
            all.clone().all(|(name, value)| target.attribute(*id, name) == Some(value))
        };
        let tagged: Vec<Id> = target.all(TOP).filter(|&id| target.name(id) == tag).filter(matches).collect();
        match of("key") {
            None => tagged,
            Some(key) => {
                let by = |n: &str| tagged.iter().copied().filter(|&id| target.attribute(id, n) == Some(key)).collect();
                NAMING.iter().map(|n| by(n)).find(|found: &Vec<Id>| !found.is_empty()).unwrap_or_default()
            }
        }
    };
    if found.is_empty() {
        let mut said: Vec<String> = changes.attributes(step).iter().map(|(n, v)| format!("{n}=\"{v}\"")).collect();
        said.retain(|s| !s.starts_with("value="));
        return Err(format!("finds nothing with {}", said.join(" ")));
    }
    let new = changes.children(step);
    let attribute = || of("attr").or_else(|| of("attribute")).ok_or_else(|| "names no attribute".to_owned());
    let action = changes.name(step).to_ascii_lowercase();
    for id in found {
        let Some((parent, at)) = target.place(id) else { continue }; // (gone with one it was in)
        let put = |target: &mut Doc, at: usize| {
            for (i, &child) in new.iter().enumerate() {
                target.insert(parent, at + i, changes, child);
            }
        };
        match action.as_str() {
            "replace" => {
                target.remove(id);
                put(target, at);
            }
            "insert" | "add" => new.iter().for_each(|&child| {
                target.append(id, changes, child);
            }),
            "insert-before" | "add-before" => put(target, at),
            "insert-after" | "add-after" => put(target, at + 1),
            "delete" | "remove" => target.remove(id),
            "set" | "set-attr" => target.set(id, attribute()?, of("value").unwrap_or_default()),
            "unset" | "remove-attr" => target.unset(id, attribute()?),
            _ => return Err("isn't a change Stroma knows".into()),
        }
    }
    Ok(())
}

/// The palettes of `doc` (a palette file) with more colours than the game takes.
pub fn overfull_palettes(doc: &Doc) -> Vec<&str> {
    let palettes = doc.all(TOP).filter(|&id| doc.name(id) == "PaletteInfo");
    let over = palettes.filter(|&id| doc.children(id).len() > MOST_COLOURS);
    over.map(|id| doc.attribute(id, "PaletteIndex").unwrap_or("?")).collect()
}

/// A rule of a style sheet, or the text between two (no selector).
struct Piece<'a> {
    selector: String,
    /// Up to and with its `{`.
    head: &'a str,
    body: String,
    /// Its `}`.
    tail: &'a str,
}

/// A style sheet in pieces, each rule with the text before it (blocks like `@media` are one rule).
fn pieces(text: &str) -> Vec<(&str, Piece<'_>)> {
    let bytes = text.as_bytes();
    let (mut out, mut at, mut start, mut last) = (Vec::new(), 0, 0, 0);
    while at < bytes.len() {
        if bytes[at..].starts_with(b"/*") {
            at = text[at + 2..].find("*/").map_or(text.len(), |end| at + 2 + end + 2);
            start = at;
        } else if bytes[at] == b'{' {
            let (body, mut depth) = (at + 1, 1);
            at += 1;
            while at < bytes.len() && depth > 0 {
                depth += i32::from(bytes[at] == b'{') - i32::from(bytes[at] == b'}');
                at += 1;
            }
            let end = if depth == 0 { at - 1 } else { at };
            let selector = text[start..body - 1].split_whitespace().collect::<Vec<_>>().join(" ");
            let piece =
                Piece { selector, head: &text[start..body], body: text[body..end].to_owned(), tail: &text[end..at] };
            out.push((&text[last..start], piece));
            (start, last) = (at, at);
        } else {
            if bytes[at] == b'}' {
                start = at + 1;
            }
            at += 1;
        }
    }
    out.push((&text[last..], Piece { selector: String::new(), head: "", body: String::new(), tail: "" }));
    out
}

/// A rule's properties, in order.
fn properties(body: &str) -> Vec<(&str, &str)> {
    let all = body.split(';').filter_map(|p| p.split_once(':'));
    all.map(|(name, value)| (name.trim(), value.trim())).filter(|(name, _)| !name.is_empty()).collect()
}

/// What [`css_doc`] calls a rule.
pub const RULE: &str = "rule";

/// The style sheet as a document, to compare: an element per rule, named by its selector, with the rule's properties. A
/// block with rules in it (`@media`) is one, with its text.
pub fn css_doc(sheet: &str) -> Doc {
    let mut doc = Doc::default();
    for (_, rule) in pieces(sheet).into_iter().filter(|(_, rule)| !rule.head.is_empty()) {
        let block = rule.body.contains('{') || rule.selector.starts_with('@');
        let mut all = vec![("Name".to_owned(), rule.selector)];
        for (name, value) in properties(&rule.body).into_iter().filter(|_| !block) {
            match all[1..].iter_mut().find(|(known, _)| known == name) {
                Some((_, known)) => value.clone_into(known),
                None => all.push((name.to_owned(), value.to_owned())),
            }
        }
        let text = if block { rule.body.split_whitespace().collect::<Vec<_>>().join(" ") } else { String::new() };
        doc.push(TOP, RULE, all, text);
    }
    doc
}

/// Puts the rules of `changes` into the style sheet `target`; `patch`: its comments say how.
pub fn change_css(target: &str, changes: &str, patch: bool) -> String {
    let mut rules: Vec<Option<(&str, Piece)>> = pieces(target).into_iter().map(Some).collect();
    let end = rules.pop().flatten().map_or("", |(after, _)| after);
    let mut where_is: HashMap<String, Vec<usize>> = HashMap::new();
    for (i, rule) in rules.iter().enumerate() {
        let selector = rule.as_ref().map_or_default(|(_, r)| r.selector.clone());
        where_is.entry(selector).or_default().push(i);
    }
    let there = rules.len();
    let mut action = "@merge".to_owned();
    for (comments, new) in pieces(changes) {
        let said = comments.split("/*").skip(1).filter_map(|c| c.split_once("*/")).map(|(c, _)| c.trim());
        for said in said.filter(|_| patch) {
            let low = said.to_ascii_lowercase();
            if ["@merge", "@replace", "@add"].contains(&low.as_str()) {
                action = low;
            } else if low.starts_with("@remove") {
                let selector = said["@remove".len()..].trim().trim_matches(['"', '\'']);
                let selector = selector.split_whitespace().collect::<Vec<_>>().join(" ");
                let first = where_is.get_mut(&selector).filter(|all| !all.is_empty()).map(|all| all.remove(0));
                if let Some(rule) = first {
                    if let Some((before, _)) = rules[rule].take() {
                        // (what stood before it stays)
                        let body = before.to_owned();
                        rules[rule] = Some(("", Piece { selector: String::new(), head: "", body, tail: "" }));
                    }
                }
            }
        }
        if new.head.is_empty() {
            continue;
        }
        let old = where_is.get(&new.selector).and_then(|all| all.first()).copied();
        let Some((_, rule)) = old.and_then(|i| rules[i].as_mut()) else {
            where_is.entry(new.selector.clone()).or_default().push(rules.len());
            rules.push(Some(("\n", Piece { head: new.head.trim_start(), ..new })));
            continue;
        };
        if action == "@add" {
            continue;
        }
        if action == "@replace" || new.body.contains('{') || new.selector.starts_with('@') {
            rule.body = new.body;
        } else {
            let mut all: Vec<(String, String)> = Vec::new();
            for (name, value) in properties(&rule.body).into_iter().chain(properties(&new.body)) {
                match all.iter_mut().find(|(n, _)| n == name) {
                    Some((_, v)) => value.clone_into(v),
                    None => all.push((name.to_owned(), value.to_owned())),
                }
            }
            let text: Vec<String> = all.iter().map(|(name, value)| format!("{name}: {value};")).collect();
            rule.body = format!(" {} ", text.join(" "));
        }
    }
    let write = |rules: &[Option<(&str, Piece)>]| {
        let all = rules.iter().flatten();
        all.map(|(before, r)| [before, r.head, &r.body, r.tail].concat()).collect::<String>()
    };
    let (own, added) = rules.split_at(there);
    let own = write(own) + end;
    if added.is_empty() {
        own
    } else {
        format!("{}{}\n", own.trim_end(), write(added))
    }
}

/// What a mod's JSON file changes. One file can have both.
#[derive(Debug, Default, PartialEq, Eq)]
pub struct Changed {
    /// The game files it has byte patches for (`patches`, format 2).
    pub bytes: Vec<String>,
    /// The game's tables it edits (`targets`, format 3).
    pub tables: Vec<String>,
}

/// Reads a mod's JSON file. As in DMM, it may have comments, a comma after the last of a list, one missing between two values,
/// and tabs and line breaks in its texts; and one that changes a
/// single table may name it beside its changes (`"target": "iteminfo.pabgb", "intents": [...]`): it is given as those that
/// list theirs. So is a byte patch that is a change itself (`{"file", "offset", "original", "patched"}`).
pub fn read_json(bytes: &[u8]) -> Option<Value> {
    let bytes = bytes.strip_prefix(b"\xEF\xBB\xBF").unwrap_or(bytes);
    let mut json: Value =
        serde_json::from_slice(bytes).or_else(|_| serde_json::from_slice(&strict_json(bytes))).ok()?;
    if json["format"] == 3 && json["target"].is_string() && json["intents"].is_array() && !json["targets"].is_array() {
        let (file, intents) = (json["target"].take(), json["intents"].take());
        json["targets"] = serde_json::json!([{ "file": file, "intents": intents }]);
    }
    for patch in json.get_mut("patches").and_then(Value::as_array_mut).into_iter().flatten() {
        let file = ["game_file", "file"].iter().find_map(|name| patch[*name].as_str()).map(str::to_owned);
        if let (Some(file), true, true) = (file, patch["changes"].is_null(), !patch["offset"].is_null()) {
            let mut change = patch.take();
            // (DMM doesn't look at the groups of these)
            change.as_object_mut().and_then(|change| change.remove("preset_group"));
            *patch = serde_json::json!({ "game_file": file, "changes": [change] });
        }
    }
    Some(json)
}

/// Whether the mod's file says that it needs the game's DLC (`requires_dlc`: yes, or which).
pub fn needs_dlc(json: &Value) -> bool {
    [&json["modinfo"]["requires_dlc"], &json["requires_dlc"]].iter().any(|needs| match needs {
        Value::Bool(needs) => *needs,
        Value::String(which) => !which.is_empty(),
        Value::Array(which) => !which.is_empty(),
        _ => false,
    })
}

/// What the mod's file says about other mods: `requires`, and `after`, `before` and `conflicts_with` of its `load_order`. (Its
/// `priority` is a number against the other mods' that have one; the user's list has the order here.)
pub fn relations(json: &Value) -> Relations {
    let texts = |all: &[&Value]| {
        let mut found: Vec<String> = Vec::new();
        for value in all {
            let each = value.as_array().map_or(std::slice::from_ref(*value), Vec::as_slice);
            for text in each.iter().filter_map(Value::as_str).map(str::trim).filter(|text| !text.is_empty()) {
                if !found.iter().any(|known| known.eq_ignore_ascii_case(text)) {
                    found.push(text.to_owned());
                }
            }
        }
        found
    };
    let info = &json["modinfo"];
    let order = |name: &str| texts(&[&info["load_order"][name], &info[name], &json["load_order"][name]]);
    Relations {
        titles: texts(&[&info["title"], &info["name"], &json["title"], &json["name"]]),
        needs: texts(&[&info["requires"], &json["requires"]]),
        after: order("after"),
        before: order("before"),
        conflicts: order("conflicts_with"),
    }
}

/// `json` without comments (`//` to the line's end, `/* */`) and without commas before a closing bracket, with one between
/// two values where it is missing, and with the signs its texts can't have as they are (a tab, a line break) written out.
fn strict_json(json: &[u8]) -> Vec<u8> {
    let mut out: Vec<u8> = Vec::with_capacity(json.len());
    let is_word = |byte: u8| byte.is_ascii_alphanumeric() || b"+-.".contains(&byte);
    // (`ended`: what stands last is a value, or a name)
    let (mut at, mut in_text, mut ended) = (0, false, false);
    while let Some(&byte) = json.get(at) {
        let next = json.get(at + 1);
        let skip = |end: &[u8]| memchr::memmem::find(&json[at + 2..], end).map_or(json.len(), |n| at + 2 + n);
        match byte {
            b'\\' if in_text => {
                out.push(byte);
                out.extend(next);
                at += 1;
            }
            b'/' if !in_text && next == Some(&b'/') => {
                at = skip(b"\n");
                continue;
            }
            b'/' if !in_text && next == Some(&b'*') => {
                at = skip(b"*/") + 2;
                continue;
            }
            0..=0x1F if in_text => out.extend(format!("\\u{byte:04x}").bytes()),
            _ if in_text => {
                in_text = byte != b'"';
                ended = !in_text;
                out.push(byte);
            }
            b']' | b'}' => {
                let end = out.trim_ascii_end().len();
                if out[..end].ends_with(b",") {
                    out.truncate(end - 1);
                }
                ended = true;
                out.push(byte);
            }
            _ => {
                let word = is_word(byte);
                if ended && (b"\"{[".contains(&byte) || word && !out.last().is_some_and(|last| is_word(*last))) {
                    out.push(b',');
                }
                in_text = byte == b'"';
                ended = word || ended && byte.is_ascii_whitespace();
                out.push(byte);
            }
        }
        at += 1;
    }
    out
}

/// What `json` changes; None: it is none of a mod's changes.
pub fn changed(json: &Value) -> Option<Changed> {
    let each = |list: &Value, name: &str| -> Vec<String> {
        let mut all: Vec<String> =
            list.as_array().into_iter().flatten().filter_map(|p| Some(p.get(name)?.as_str()?.to_owned())).collect();
        all.sort();
        all.dedup();
        all
    };
    let (patches, targets) = (&json["patches"], &json["targets"]);
    let edits = targets.is_array() && json["format"] == 3;
    let tables = if edits { each(targets, "file") } else { Vec::new() };
    (edits || patches.is_array()).then(|| Changed { bytes: each(patches, "game_file"), tables })
}

/// One of a JSON file's byte patches.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Hunk {
    /// Where in the game's own file.
    pub offset: i64,
    pub original: Vec<u8>,
    pub patched: Vec<u8>,
    /// What its author calls it.
    pub label: Option<String>,
}

impl Hunk {
    /// Whether both change some of the same bytes.
    pub fn meets(&self, other: &Self) -> bool {
        let end = |hunk: &Self| hunk.offset + i64::try_from(hunk.original.len()).unwrap_or(0).max(1);
        self.offset < end(other) && other.offset < end(self)
    }
}

/// The patches a JSON file has for one game file.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Patches {
    /// In the order they are made in.
    pub hunks: Vec<Hunk>,
    /// How many it lists (some can't be read), without those another of their group is used for.
    pub all: usize,
    /// How many are in a form made for older versions of the game: an `insert`, or a place counted from a record.
    pub outdated: usize,
    /// How many aren't used because another of their `preset_group` is.
    pub others: usize,
    /// Whether they are only for where they say (`autorelocate_disable`).
    pub fixed: bool,
    /// The file, as it names it.
    pub file: String,
}

/// The patches `json` has for `game_file`. Of those with the same `preset_group`, anywhere in it, only the first is used.
pub fn patches(json: &Value, game_file: &str) -> Patches {
    let (mut found, mut all, mut outdated, mut others) = (Vec::new(), 0, 0, 0);
    let mut groups = HashSet::new();
    for patch in json["patches"].as_array().into_iter().flatten() {
        let changes = patch["changes"].as_array().map_or(&[][..], Vec::as_slice);
        let grouped = changes.iter().map(|change| (change, change["preset_group"].as_str()));
        let used: Vec<&Value> =
            grouped.filter(|(_, group)| group.is_none_or(|group| groups.insert(group))).map(|(c, _)| c).collect();
        if patch["game_file"].as_str() != Some(game_file) {
            continue;
        }
        let read = |change: &Value| {
            let offset = match &change["offset"] {
                Value::String(text) => match text.trim().to_ascii_lowercase().strip_prefix("0x") {
                    Some(hex) => i64::from_str_radix(hex, 16).ok()?,
                    None => text.trim().parse().ok()?,
                },
                number => number.as_i64()?,
            };
            let label = change["label"].as_str().or_else(|| change["name"].as_str()).map(str::to_owned);
            let bytes = |name: &str| hex(change[name].as_str()?);
            Some(Hunk { offset, original: bytes("original")?, patched: bytes("patched")?, label })
        };
        all += used.len();
        others += changes.len() - used.len();
        let mut readable: Vec<Hunk> = Vec::new();
        for change in used {
            match read(change) {
                Some(hunk) => readable.push(hunk),
                None if change["type"] == "insert" || !change["rel_offset"].is_null() => outdated += 1,
                None => (),
            }
        }
        readable.sort_by_key(|c| c.offset);
        found.extend(readable);
    }
    let fixed = json["autorelocate_disable"] == true;
    Patches { hunks: found, all, outdated, others, fixed, file: game_file.to_owned() }
}

/// The one field that DMM's JSON has for the bytes of `file`, and after how many of them it begins: such files' contents have
/// no names there.
pub fn field_of_bytes(file: &str) -> Option<(&'static str, usize)> {
    let is = |end: &str| file.rsplit('.').next().is_some_and(|own| own.eq_ignore_ascii_case(end));
    match () {
        () if is("paac") => Some(("raw", 0)),
        () if is("paatt") => Some(("body", 8)),
        () => None,
    }
}

/// The changes `json` has for `file` by [`field_of_bytes`], as patches of the game's file (`game`): of the whole contents a
/// mod gives, only what is another there. So two mods with all of one file come together, where they change other places.
pub fn byte_field(json: &Value, file: &str, game: &[u8]) -> Patches {
    let (name, begins) = field_of_bytes(file).unwrap_or(("", 0));
    let own = game.get(begins..).unwrap_or_default();
    let targets = json["targets"].as_array().into_iter().flatten().filter(|t| t["file"].as_str() == Some(file));
    let (mut now, mut failed) = (own.to_vec(), 0);
    for change in targets.flat_map(|t| t["intents"].as_array().into_iter().flatten()) {
        if set_bytes(&mut now, name, change).is_none() && change["optional"] != true {
            failed += 1;
        }
    }
    let hunks: Vec<Hunk> = differing(own, &now)
        .into_iter()
        .map(|(was, is)| Hunk {
            offset: i64::try_from(begins + was.start).unwrap_or(i64::MAX),
            original: own[was].to_vec(),
            patched: now[is].to_vec(),
            label: None,
        })
        .collect();
    Patches { all: hunks.len() + failed, hunks, fixed: true, file: file.to_owned(), ..Patches::default() }
}

/// Makes one change of [`byte_field`]; None: it can't be.
fn set_bytes(now: &mut Vec<u8>, name: &str, change: &Value) -> Option<()> {
    let byte = |value: &Value| u8::try_from(value.as_u64()?).ok();
    let bytes = |value: &Value| value.as_array()?.iter().map(byte).collect::<Option<Vec<u8>>>();
    // (there is one record, 0)
    if change["key"].as_u64().is_some_and(|key| key != 0) {
        return None;
    }
    let new = change.get("new").or_else(|| change.get("value"))?;
    let place = change["field"].as_str()?.strip_prefix(name)?;
    match (change["op"].as_str().unwrap_or("set"), place) {
        ("set", "") => *now = bytes(new)?,
        ("set", at) => *now.get_mut(at.strip_prefix('[')?.strip_suffix(']')?.parse::<usize>().ok()?)? = byte(new)?,
        ("list_append", "") => now.extend(bytes(new).or_else(|| Some(vec![byte(new)?]))?),
        _ => return None,
    }
    Some(())
}

/// Where `is` has other bytes than `was`: the places in both. With other lengths, all from the first to the last that differ.
fn differing(was: &[u8], is: &[u8]) -> Vec<(Range<usize>, Range<usize>)> {
    // (a number is up to four bytes, and where it begins isn't known: half of one mod's and half of another's is neither)
    const NUMBER: usize = 4;
    if was.len() != is.len() {
        let start = was.iter().zip(is).take_while(|(a, b)| a == b).count();
        let left = was.len().min(is.len()) - start;
        let end = was.iter().rev().zip(is.iter().rev()).take(left).take_while(|(a, b)| a == b).count();
        return vec![(start..was.len() - end, start..is.len() - end)];
    }
    let mut found: Vec<Range<usize>> = Vec::new();
    for at in (0..was.len()).filter(|&at| was[at] != is[at]) {
        let (from, to) = (at.saturating_sub(NUMBER - 1), (at + NUMBER).min(was.len()));
        match found.last_mut() {
            Some(last) if last.end >= from => last.end = to,
            _ => found.push(from..to),
        }
    }
    found.into_iter().map(|range| (range.clone(), range)).collect()
}

/// Makes `patches` in `target`, and says which (by their place among them) don't fit it. One whose original bytes aren't
/// at its offset (the file changed since the mod was made) goes where they are, when they are there once and most of the
/// others fit too: a few of many that do are there by chance.
pub fn patch(target: &mut Vec<u8>, patches: &Patches) -> Vec<usize> {
    let mut moved = target.clone();
    let failed = patch_at(&mut moved, &patches.hunks, patches.fixed);
    if failed.len() * 2 > patches.hunks.len() && !patches.fixed {
        return patch_at(target, &patches.hunks, true);
    }
    *target = moved;
    failed
}

/// [`patch`]; `fixed`: only where they say.
fn patch_at(target: &mut Vec<u8>, hunks: &[Hunk], fixed: bool) -> Vec<usize> {
    let (mut failed, mut grown) = (Vec::new(), 0_i64);
    for (i, Hunk { offset, original, patched, .. }) in hunks.iter().enumerate() {
        let at = usize::try_from(offset + grown).ok().filter(|&at| at <= target.len());
        let has = |bytes: &[u8]| at.is_some_and(|at| target[at..].starts_with(bytes));
        let only = || {
            let mut places = memchr::memmem::find_iter(target, original);
            let place = places.next().filter(|_| !fixed && !original.is_empty())?;
            places.next().is_none().then_some(place)
        };
        let place = if has(original) {
            at
        } else if has(patched) {
            continue; // (made already)
        } else {
            only()
        };
        let Some(place) = place else {
            failed.push(i);
            continue;
        };
        grown += i64::try_from(patched.len()).unwrap_or(0) - i64::try_from(original.len()).unwrap_or(0);
        target.splice(place..place + original.len(), patched.iter().copied());
    }
    failed
}

/// Makes `patches` in `target`; how many don't fit, and why others aren't made, is said in `notes`.
pub fn patch_bytes(target: &mut Vec<u8>, patches: &Patches, notes: &mut Vec<String>) {
    let Patches { all, file, outdated, others, hunks, .. } = patches;
    let failed = all - outdated - hunks.len() + patch(target, patches).len();
    if failed > 0 {
        notes.push(format!("{failed} of its {all} changes to {file} don't fit the game's file"));
    }
    if *outdated > 0 {
        notes.push(format!(
            "{outdated} of its {all} changes to {file} are written for an older version of the game (they insert bytes, \
             or count from a record) and can't be used: the mod needs an update by its author"
        ));
    }
    if *others > 0 {
        notes.push(format!(
            "{others} more of its changes to {file} aren't used: its author lets only the first of a group be used"
        ));
    }
}

/// Bytes written as hex (spaces between them allowed).
fn hex(text: &str) -> Option<Vec<u8>> {
    let digits: Vec<u8> =
        text.chars().filter(|c| !c.is_whitespace()).map(|c| c.to_digit(16)?.try_into().ok()).collect::<Option<_>>()?;
    digits.len().is_multiple_of(2).then(|| digits.chunks(2).map(|d| d[0] << 4 | d[1]).collect())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn doc(text: &str) -> Doc {
        Doc::parse(text.as_bytes()).unwrap()
    }

    fn tight(doc: &Doc) -> String {
        doc.write().replace(['\n', '\t'], "").replace('"', "'")
    }

    #[test]
    fn merges_xml() {
        let merged = |target: &str, changes: &str| {
            let (mut target, mut notes) = (doc(target), Vec::new());
            merge_xml(&mut target, &doc(changes), &mut notes);
            (tight(&target), notes.join("; "))
        };
        let game = "<A><P><i Key='1' v='a'/><i Key='2'/></P><Q><i Key='1'/></Q></A>";
        assert_eq!(
            merged(
                game,
                "<__dmm_root__><i Key='1' v='b' w='c'/><i Key='2' __delete='true'/><i Key='3' __x='1'/></__dmm_root__>"
            ),
            ("<A><P><i Key='1' v='b' w='c'/><i Key='3'/></P><Q><i Key='1'/></Q></A>".into(), String::new())
        );
        assert_eq!(
            merged(game, "<Q><i Key='1' v='q'/><i v='nameless'/></Q><R><i Key='1'/></R>"),
            (
                "<A><P><i Key='1' v='a'/><i Key='2'/></P><Q><i Key='1' v='q'/><i v='nameless'/></Q></A>".into(),
                "the game's file has no <R> for its changes".into()
            )
        );
        assert_eq!(
            merged("<S><s PartName='Sword'/></S>", "<s PartName='CD_Sword' v='1'/>").0,
            "<S><s PartName='Sword' v='1'/></S>"
        );
        assert_eq!(merged("<S><s bone_id='7'/></S>", "<s bone_id='7' v='1'/>").0, "<S><s bone_id='7' v='1'/></S>");
    }

    #[test]
    fn patches_xml() {
        let patched = |changes: &str, whole| {
            let mut target = doc("<A><P n='1'><i Key='1' v='a'/><i Key='2'/></P><P n='2'/></A>");
            let mut notes = Vec::new();
            let made = patch_xml(&mut target, &doc(&format!("<xml-patch>{changes}</xml-patch>")), whole, &mut notes);
            (tight(&target), made.err().unwrap_or_else(|| notes.join("; ")))
        };
        let (after, notes) = patched(
            "<set find='i' key='1' attr='v' value='b'/><insert-after find='i' match-Key='1'><n/><m/></insert-after>\
             <insert into='P' match-n='2'><i Key='9'/></insert><replace target=\"//i[@Key='2']\"><r/></replace>\
             <unset find='P' match-n='1' attr='n'/>",
            true,
        );
        assert_eq!(after, "<A><P><i Key='1' v='b'/><n/><m/><r/></P><P n='2'><i Key='9'/></P></A>");
        assert_eq!(notes, "");
        let some = "<delete find='i'/><delete find='gone' key='1'/>";
        assert_eq!(
            patched(some, false),
            (
                "<A><P n='1'/><P n='2'/></A>".into(),
                "1 of its 2 changes don't fit the game's file (the first: <delete> finds nothing with find=\"gone\" \
                 key=\"1\")"
                    .into()
            )
        );
        let why = patched(some, true).1;
        assert!(why.starts_with("1 of its 2 changes don't fit"), "refused as a whole: {why}");
        assert!(patched("<set target='//i/@v' value='1'/>", false).1.contains("XPath"));
        assert!(patched("<swap find='i'/>", false).1.contains("isn't a change"));
    }

    #[test]
    fn fields_of_xml_are_set_by_their_path() {
        let mut target = doc("<C><Climb Fov='50'><Z><L n='1'/><L n='2' v='a'/></Z><M v='7'/><M/></Climb></C><D/>");
        let targets: Value = serde_json::from_str(
            r#"[{"file":"b.xml","intents":[{"entry":"C","field":"Climb.Fov","new":"9"}]},{"file":"a.xml","intents":[
            {"entry":"C","field":"Climb.Fov","op":"set","new":"48"},
            {"entry":"C","field":"Climb.Z.L[2].v","op":"set","new":0.5},
            {"entry":"C","field":"Climb.Z.L","op":"add","new":{"a":0,"n":"3","v":true}},
            {"entry":"C","field":"Climb.Z.L[3].w","op":"set","new":"x"},
            {"entry":"C","field":"Climb.M[1].v","op":"set","new":"8"},
            {"entry":"C","field":"Climb.Z.L[0].v","op":"set","new":"x"},
            {"entry":"C","field":"Climb.Y.v","op":"set","new":"x"},{"field":"v","new":"x"},
            {"entry":"C","field":"Climb.Fov","op":"scale","new":2}]}]"#,
        )
        .unwrap();
        let mut notes = Vec::new();
        set_fields(&mut target, &targets, "a.xml", false, &mut notes).unwrap();
        let after = "<C><Climb Fov='48'><Z><L n='1'/><L n='2' v='0.5'/><L a='0' n='3' v='true' w='x'/></Z>\
                     <M v='7'/><M v='8'/></Climb></C><D/>";
        assert_eq!(tight(&target), after);
        let says =
            "4 of its 9 changes to a.xml don't fit the game's file (the first: Climb.Z.L[0].v: there is no L[0])";
        assert_eq!(notes, [says]);
        let whole = set_fields(&mut target, &targets, "a.xml", true, &mut notes).unwrap_err();
        assert!(whole.starts_with("4 of its 9") && notes.len() == 1, "all or none: {whole}");

        // (what they give is no XML of its own)
        let targets: Value = serde_json::from_str(
            r#"[{"file":"a.xml","intents":[{"entry":"D","field":"v","new":"a \"b\" 'c' <d> & &amp; &#38; e;"},
            {"entry":"D","field":"v[2]","new":"1"},{"entry":"D","field":"a b","new":"1"},
            {"entry":"D","field":"<x/>","op":"add","new":{}},{"entry":"D","field":"x","op":"add","new":{"n=":1}}]}]"#,
        )
        .unwrap();
        let (mut target, mut notes) = (doc("<D/>"), Vec::new());
        set_fields(&mut target, &targets, "a.xml", false, &mut notes).unwrap();
        let after = "<D v=\"a &quot;b&quot; 'c' &lt;d> &amp; &amp; &#38; e;\"/>\n";
        assert_eq!(target.write(), after);
        assert_eq!(doc(&target.write()).write(), after, "it reads as it was written");
        assert!(notes[0].starts_with("4 of its 5"), "{notes:?}");
    }

    #[test]
    fn changes_css() {
        let game =
            "/* a */\r\n.a { color: red; left: 1px; }\r\n.b  .c{top:0}\r\n@keyframes k { from { x: 1 } }\r\n\r\n";
        assert_eq!(
            change_css(game, ".a{left:2px;right:3px}\n.new { x: y }\n@keyframes k { to { x: 2 } }", false),
            "/* a */\r\n.a { color: red; left: 2px; right: 3px; }\r\n.b  .c{top:0}\r\n@keyframes k { to { x: 2 } }\n.new { x: y }\n"
        );
        assert_eq!(
            change_css(
                game,
                "/* @replace */ .a { z: 1 } /* @add */ .b .c { top: 9 } .d { w: 1 } /* @remove \"@keyframes k\" */",
                true
            ),
            "/* a */\r\n.a{ z: 1 }\r\n.b  .c{top:0}\n.d { w: 1 }\n".replace(".a{", ".a {")
        );
        assert_eq!(change_css(game, "/* @remove .a */", false), game, "a .merge has no such comments");
    }

    #[test]
    fn bytes_given_as_a_field_change_only_what_differs() {
        let game: Vec<u8> = (0..40).collect();
        let changed = |bytes: &mut Vec<u8>, file: &str, changes: &str| {
            let json = format!(r#"{{"format":3,"targets":[{{"file":"{file}","intents":[{changes}]}}]}}"#);
            let mut notes = Vec::new();
            patch_bytes(bytes, &byte_field(&read_json(json.as_bytes()).unwrap(), file, &game), &mut notes);
            notes.join("; ")
        };
        let whole = |at: usize, to: u8| {
            let mut all = game[8..].to_vec();
            all[at] = to;
            format!(r#"{{"key":0,"field":"body","new":{all:?}}}"#)
        };
        // (two mods with all of the file)
        let mut bytes = game.clone();
        assert_eq!(changed(&mut bytes, "a.paatt", &whole(2, 99)), "");
        assert_eq!(changed(&mut bytes, "a.paatt", &whole(20, 98)), "");
        assert_eq!((bytes[10], bytes[28], bytes.len()), (99, 98, 40));
        let notes = changed(&mut bytes, "a.paatt", &whole(3, 97));
        assert_eq!((bytes[11], notes.starts_with("1 of its 1 changes")), (11, true), "maybe the same number: {notes}");

        let mut bytes = game.clone();
        let some = r#"{"field":"raw[9]","new":77},{"op":"list_append","field":"raw","new":5},{"field":"speed","new":1},
            {"field":"raw[99]","new":1,"optional":true},{"key":5,"field":"raw[1]","new":1}"#;
        let notes = changed(&mut bytes, "b.paac", some);
        assert_eq!((bytes[9], bytes[1], bytes[39], bytes[40]), (77, 1, 39, 5));
        assert!(notes.starts_with("2 of its 3 changes to b.paac"), "{notes}");
        assert_eq!(
            changed(&mut bytes, "b.paac", r#"{"field":"raw","new":[1,2,3]}"#),
            "1 of its 1 changes to b.paac don't fit the game's file"
        );
        let mut bytes = game.clone();
        changed(&mut bytes, "b.paac", r#"{"field":"raw","new":[1,2,3]}"#);
        assert_eq!(bytes, [1, 2, 3]);
    }

    #[test]
    fn patches_bytes() {
        let json = |more: &str| {
            let text = format!(
                r#"{{"patches":[{{"game_file":"a","changes":[
                {{"offset":"0x4","original":"0405","patched":"FF"}},{{"offset":1,"original":"01","patched":"AAAA"}},
                {{"offset":7,"original":"08 09","patched":"BBBB"}},{{"offset":0,"original":"77","patched":"78"}}]}},
                {{"game_file":"b","changes":[]}}]{more}}}"#
            );
            read_json(text.as_bytes()).unwrap()
        };
        let patched = |json: &Value| {
            let (mut bytes, mut notes) = ((0..10).collect::<Vec<u8>>(), Vec::new());
            patch_bytes(&mut bytes, &patches(json, "a"), &mut notes);
            (bytes, notes.join("; "))
        };
        let bytes = vec!["a".into(), "b".into()];
        assert_eq!(changed(&json("")), Some(Changed { bytes, ..Changed::default() }));
        let (bytes, notes) = patched(&json(""));
        assert_eq!(bytes, [0, 0xAA, 0xAA, 2, 3, 0xFF, 6, 7, 0xBB, 0xBB]);
        assert_eq!(notes, "1 of its 4 changes to a don't fit the game's file");
        let (bytes, notes) = patched(&json(r#","autorelocate_disable":true"#));
        assert_eq!((&bytes[7..], notes.starts_with("2 of")), (&[7, 8, 9][..], true), "not where it says");
        assert_eq!(
            changed(&read_json(br#"{"format":3,"targets":[{"file":"iteminfo.pabgb"}]}"#).unwrap()),
            Some(Changed { tables: vec!["iteminfo.pabgb".into()], ..Changed::default() })
        );
        // (3 of 4 don't fit: that the fourth's bytes are somewhere is chance)
        let old = br#"{"patches":[{"game_file":"a","changes":[{"offset":1,"original":"08","patched":"00"},
            {"offset":2,"original":"77","patched":"00"},{"offset":3,"original":"77","patched":"00"},
            {"offset":4,"original":"77","patched":"00"}]}]}"#;
        assert_eq!(patched(&read_json(old).unwrap()).0, (0..10).collect::<Vec<u8>>());

        // (one of a group, which can be in several patches; a change without a list has none)
        let groups = br#"{"patches":[{"game_file":"b","changes":[{"offset":1,"original":"01","patched":"FF","preset_group":"y"}]},
            {"game_file":"a","changes":[{"offset":3,"original":"03","patched":"A3","preset_group":"x"},
            {"offset":1,"original":"01","patched":"A1","preset_group":"x"},{"offset":2,"original":"02","patched":"A2"},
            {"offset":4,"original":"04","patched":"A4","preset_group":"y"},
            {"offset":5,"original":"05","patched":"A5","preset_group":"X"}]},
            {"file":"a","offset":6,"original":"06","patched":"A6","preset_group":"x"},
            {"game_file":"a","offset":"7","original":"07","patched":"A7"}]}"#;
        let (bytes, notes) = patched(&read_json(groups).unwrap());
        assert_eq!(bytes, [0, 1, 0xA2, 0xA3, 4, 0xA5, 0xA6, 0xA7, 8, 9]);
        assert!(notes.starts_with("2 more of its changes to a aren't used"), "{notes}");
        let outdated = br#"{"patches":[{"game_file":"a","changes":[{"type":"insert","offset":1,"bytes":"01"},
            {"entry":"Potion","rel_offset":2,"original":"02","patched":"00"},{"offset":3,"original":"03","patched":"A3"}]}]}"#;
        let (bytes, notes) = patched(&read_json(outdated).unwrap());
        assert_eq!(bytes[..4], [0, 1, 2, 0xA3]);
        assert!(notes.starts_with("2 of its 3 changes to a are written for an older version"), "{notes}");
        let both = br#"{"format":3,"patches":[{"game_file":"a"}],"targets":[{"file":"b"}]}"#;
        let want = Changed { bytes: vec!["a".into()], tables: vec!["b".into()] };
        assert_eq!(changed(&read_json(both).unwrap()), Some(want));
        assert_eq!(changed(&read_json(b"[1]").unwrap()), None);
        let one = br#"{"format":3,"target":"iteminfo.pabgb","intents":[{"key":1}]}"#;
        let same = br#"{"format":3,"targets":[{"file":"iteminfo.pabgb","intents":[{"key":1}]}]}"#;
        assert_eq!(read_json(one).unwrap()["targets"], read_json(same).unwrap()["targets"], "a single table");
        let loose = br#"{ // a
            "a//": ["\" /* no */", 1, /* yes */ ], "b": {"c": 2,}, }"#;
        assert_eq!(read_json(loose).unwrap(), serde_json::json!({"a//": ["\" /* no */", 1], "b": {"c": 2}}));
        assert!(read_json(b"{ /* a").is_none());
        let lacking = b"{\"a\": 1\n \"b\": [1.5 true {} [] \"x\ty\n\"] // z\n \"c\": \"\" \"d\": null}";
        let whole = serde_json::json!({"a": 1, "b": [1.5, true, {}, [], "x\ty\n"], "c": "", "d": null});
        assert_eq!(read_json(lacking).unwrap(), whole);
        for wrong in [&b"{\"a\" 1}"[..], b"{\"a\": 1,, \"b\": 2}", b"{'a': 1}", b"{\"a\": 1", b"{} thanks"] {
            assert!(read_json(wrong).is_none(), "{}", String::from_utf8_lossy(wrong));
        }
    }
}
