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
//! - **JSON** at the mod's top (DMM's format 2, [`patch_bytes`]): bytes of files replaced.
//!
//! What can't be made is left out and told (`notes`), as the rest of the mod's changes still work.

use std::collections::HashMap;

use serde_json::Value;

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

/// Reads a mod's JSON file. As in DMM, it may have comments, and a comma after the last of a list.
pub fn read_json(bytes: &[u8]) -> Option<Value> {
    let bytes = bytes.strip_prefix(b"\xEF\xBB\xBF").unwrap_or(bytes);
    serde_json::from_slice(bytes).or_else(|_| serde_json::from_slice(&strict_json(bytes))).ok()
}

/// `json` without comments (`//` to the line's end, `/* */`) and without commas before a closing bracket.
fn strict_json(json: &[u8]) -> Vec<u8> {
    let mut out: Vec<u8> = Vec::with_capacity(json.len());
    let (mut at, mut in_text) = (0, false);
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
            b']' | b'}' if !in_text => {
                let end = out.trim_ascii_end().len();
                if out[..end].ends_with(b",") {
                    out.truncate(end - 1);
                }
                out.push(byte);
            }
            _ => {
                in_text ^= byte == b'"';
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
    original: Vec<u8>,
    patched: Vec<u8>,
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

/// The patches `json` has for `game_file`, in the order they are made in, and how many it lists (some can't be read).
pub fn hunks(json: &Value, game_file: &str) -> (Vec<Hunk>, usize) {
    let patches = json["patches"].as_array().into_iter().flatten();
    let (mut found, mut all) = (Vec::new(), 0);
    for patch in patches.filter(|p| p["game_file"].as_str() == Some(game_file)) {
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
        let changes = patch["changes"].as_array().map_or(&[][..], Vec::as_slice);
        all += changes.len();
        let mut readable: Vec<Hunk> = changes.iter().filter_map(read).collect();
        readable.sort_by_key(|c| c.offset);
        found.extend(readable);
    }
    (found, all)
}

/// Makes `hunks` in `target`, and says which (by their place among them) don't fit it. `fixed`: only where they say.
pub fn patch(target: &mut Vec<u8>, hunks: &[Hunk], fixed: bool) -> Vec<usize> {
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

/// Makes the byte changes `json` has for `game_file` in `target`. A change whose original bytes aren't at its offset
/// (the file changed since the mod was made) goes where they are, when they are there once and the mod doesn't forbid
/// it (`autorelocate_disable`).
pub fn patch_bytes(target: &mut Vec<u8>, json: &Value, game_file: &str, notes: &mut Vec<String>) {
    let (hunks, all) = hunks(json, game_file);
    let failed = all - hunks.len() + patch(target, &hunks, json["autorelocate_disable"] == true).len();
    if failed > 0 {
        notes.push(format!("{failed} of its {all} changes to {game_file} don't fit the game's file"));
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
            patch_bytes(&mut bytes, json, "a", &mut notes);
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
        let both = br#"{"format":3,"patches":[{"game_file":"a"}],"targets":[{"file":"b"}]}"#;
        let want = Changed { bytes: vec!["a".into()], tables: vec!["b".into()] };
        assert_eq!(changed(&read_json(both).unwrap()), Some(want));
        assert_eq!(changed(&read_json(b"[1]").unwrap()), None);
        let loose = br#"{ // a
            "a//": ["\" /* no */", 1, /* yes */ ], "b": {"c": 2,}, }"#;
        assert_eq!(read_json(loose).unwrap(), serde_json::json!({"a//": ["\" /* no */", 1], "b": {"c": 2}}));
        assert!(read_json(b"{ /* a").is_none());
    }
}
