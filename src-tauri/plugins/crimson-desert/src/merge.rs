//! One file from several mods' whole copies of it: each mod's changes against the game's own file, the later mods over
//! the earlier ones.
//!
//! It works on elements, not lines (mods reformat files): one is known by its tag and its first naming attribute
//! ([`NAMING`], [`NAMING_IF_UNIQUE`]), counted when several share them, and one without any by its place. From each mod:
//!
//! - changed attributes and texts are made, the last mod's winning;
//! - added elements go after the one they follow in that mod (one that an earlier mod added too gets this one's attributes and
//!   elements over its own);
//! - what it lacks goes, but for what it may only be too old to have ([`takes_out`]);
//! - a list it put in another order takes that order, what other mods added staying behind the element it followed;
//! - a list of elements without naming attributes that it made longer or shorter is taken as the mod has it;
//! - a list that says how many it has says the real number after it ([`Doc::recount`]).

use std::collections::{HashMap, HashSet};

use crate::xml::{Doc, Id, TOP};

/// The attributes that name an element, the first it has counting.
const NAMING: [&str; 9] = ["Name", "File", "Key", "StringKey", "ID", "Id", "Index", "Path", "Type"];
/// The attributes that name the entries of the game's other lists (weapons' places on a body, sockets, bones, shapes,
/// settings), where no two of a list have the same. Without a name, a list two mods add to is the last one's alone.
const NAMING_IF_UNIQUE: [&str; 8] =
    ["PartName", "EquipTypeName", "ActionName", "BoneName", "boneName", "BodyName", "ShapeName", "ItemID"];

/// What an element is known by among its siblings: tag, naming attribute and its value, which one of those.
pub(crate) type Key = (String, Option<(&'static str, String)>, usize);

/// `game` with the changes of each of `mods` (whole copies of it, lowest in the load order first).
pub fn merge(game: &Doc, mods: &[Doc]) -> Doc {
    let mut merged = game.clone();
    for copy in mods {
        change(game, TOP, copy, TOP, &mut merged, TOP);
    }
    merged.recount(game);
    merged
}

/// The first of the attributes `by` that `id` has, and its value.
fn named(doc: &Doc, id: Id, by: &[&'static str]) -> Option<(&'static str, String)> {
    by.iter().find_map(|n| Some((*n, doc.attribute(id, n)?.to_lowercase())))
}

/// The tags whose elements [`NAMING_IF_UNIQUE`] doesn't name in the game's list, and in a mod's copy of it: what two have one name of
/// in the game's, or in the copy's where the game has none. All who look at the list go by this: when a mod adds a second one of a
/// name, the game's keeps it, and that one counts as the second.
pub(crate) fn shared<'a>((game, its): (&'a Doc, &[Id]), (copy, mods): (&'a Doc, &[Id])) -> HashSet<&'a str> {
    let has: HashSet<&str> = its.iter().map(|&id| game.name(id)).collect();
    let mut all = shared_in(game, its);
    all.extend(shared_in(copy, mods).into_iter().filter(|tag| !has.contains(tag)));
    all
}

fn shared_in<'a>(doc: &'a Doc, children: &[Id]) -> HashSet<&'a str> {
    let mut uses: HashMap<_, usize> = HashMap::new();
    for &id in children {
        *uses.entry((doc.name(id), named(doc, id, &NAMING_IF_UNIQUE))).or_default() += 1;
    }
    uses.into_iter().filter(|(_, uses)| *uses > 1).map(|((tag, _), _)| tag).collect()
}

/// What each of `children` may be known by, whichever of its names count ([`shared`]).
pub(crate) fn all_keys(doc: &Doc, children: &[Id]) -> Vec<[Key; 2]> {
    let all: HashSet<&str> = children.iter().map(|&id| doc.name(id)).collect();
    keys(doc, children, &HashSet::new()).into_iter().zip(keys(doc, children, &all)).map(|(a, b)| [a, b]).collect()
}

/// What each of `children` is known by, those with the tags `shared` not by [`NAMING_IF_UNIQUE`].
pub(crate) fn keys(doc: &Doc, children: &[Id], shared: &HashSet<&str>) -> Vec<Key> {
    let mut seen = HashMap::new();
    let key = |&id: &Id| {
        let by_other = || named(doc, id, &NAMING_IF_UNIQUE).filter(|_| !shared.contains(doc.name(id)));
        let naming = named(doc, id, &NAMING).or_else(by_other);
        let count: &mut usize = seen.entry((doc.name(id).to_owned(), naming.clone())).or_default();
        *count += 1;
        (doc.name(id).to_owned(), naming, *count)
    };
    children.iter().map(key).collect()
}

/// Whether the elements a mod has (`its`) can't be told from the game's one by one: those without a name are more, fewer or
/// of other tags.
pub(crate) fn is_other_list(game: &[Key], its: &[Key]) -> bool {
    fn nameless(keys: &[Key]) -> impl Iterator<Item = &String> {
        keys.iter().filter(|k| k.1.is_none()).map(|k| &k.0)
    }
    !nameless(game).eq(nameless(its))
}

/// Whether `copy` takes out the game's element `key`, which it doesn't have, on purpose. Of a list whose elements share a name
/// it does: which of them it lacks can't be told.
pub(crate) fn takes_out(copy: &Doc, key: &Key, game: &[Key]) -> bool {
    let is_shared = || game.iter().any(|k| k.2 > 1 && k.0 == key.0 && k.1 == key.1);
    key.1.as_ref().is_none_or(|(_, name)| copy.takes_out(name)) || is_shared()
}

/// What `merged` still has of the game's though `copy` lacks it, as `copy` may only be too old for it ([`takes_out`]): the names,
/// without those of what is in such an element.
pub(crate) fn kept(game: &Doc, copy: &Doc, merged: &Doc) -> Vec<String> {
    fn look((game, g): (&Doc, Id), (copy, m): (&Doc, Id), (merged, r): (&Doc, Id), out: &mut Vec<String>) {
        let shared = shared((game, game.children(g)), (copy, copy.children(m)));
        let (game_keys, mod_keys) = (keys(game, game.children(g), &shared), keys(copy, copy.children(m), &shared));
        if is_other_list(&game_keys, &mod_keys) {
            return;
        }
        let merged_keys = keys(merged, merged.children(r), &shared);
        let in_mod: HashMap<&Key, Id> = mod_keys.iter().zip(copy.children(m).iter().copied()).collect();
        let in_merged: HashMap<&Key, Id> = merged_keys.iter().zip(merged.children(r).iter().copied()).collect();
        for (key, &was) in game_keys.iter().zip(game.children(g)) {
            match (in_mod.get(key), in_merged.get(key), &key.1) {
                (Some(&is), Some(&now), _) if !game.same(was, copy, is) => {
                    look((game, was), (copy, is), (merged, now), out);
                }
                (None, Some(_), Some((by, _))) => out.extend(game.attribute(was, by).map(crate::xml::plain)),
                _ => {}
            }
        }
    }
    let mut out = Vec::new();
    look((game, TOP), (copy, TOP), (merged, TOP), &mut out);
    out
}

/// Makes the changes from the game's element `g` to the mod's `m` in `merged`'s `r`.
fn change(game: &Doc, g: Id, copy: &Doc, m: Id, merged: &mut Doc, r: Id) {
    for (name, value) in copy.attributes(m) {
        if game.attribute(g, name) != Some(value) {
            merged.set(r, name, value);
        }
    }
    for (name, _) in game.attributes(g) {
        if copy.attribute(m, name).is_none() {
            merged.unset(r, name);
        }
    }
    if game.text(g) != copy.text(m) {
        merged.set_text(r, copy.text(m));
    }
    let (game_list, mod_list) = (game.children(g), copy.children(m));
    let shared = shared((game, game_list), (copy, mod_list));
    let (game_keys, mod_keys) = (keys(game, game_list, &shared), keys(copy, mod_list, &shared));
    if is_other_list(&game_keys, &mod_keys) {
        for child in merged.children(r).to_vec() {
            merged.remove(child);
        }
        for &child in mod_list {
            merged.append(r, copy, child);
        }
        return;
    }
    let in_mod: HashMap<&Key, Id> = mod_keys.iter().zip(mod_list.iter().copied()).collect();
    let in_game: HashMap<&Key, Id> = game_keys.iter().zip(game_list.iter().copied()).collect();
    let here = merged.children(r).to_vec();
    let merged_keys = keys(merged, &here, &shared);
    let mut in_merged: HashMap<Key, Id> = merged_keys.into_iter().zip(here).collect();
    for (key, &was) in game_keys.iter().zip(game_list) {
        let Some(&now) = in_merged.get(key) else { continue }; // (an earlier mod removed it)
        match in_mod.get(key) {
            Some(&is) if game.same(was, copy, is) => {}
            Some(&is) => change(game, was, copy, is, merged, now),
            None if takes_out(copy, key, &game_keys) => {
                merged.remove(now);
                in_merged.remove(key);
            }
            None => {}
        }
    }
    let (mut before, nothing) = (None, Doc::default());
    for (key, &id) in mod_keys.iter().zip(mod_list) {
        match in_merged.get(key) {
            _ if in_game.contains_key(key) => {}
            // (an earlier mod added it too: this one's goes over it)
            Some(&now) => change(&nothing, TOP, copy, id, merged, now),
            None => {
                let at = before.and_then(|id| merged.place(id)).map_or(0, |(_, at)| at + 1);
                in_merged.insert(key.clone(), merged.insert(r, at, copy, id));
            }
        }
        before = in_merged.get(key).copied().or(before);
    }
    let kept = mod_keys.iter().filter(|k| in_game.contains_key(k));
    if !kept.eq(game_keys.iter().filter(|k| in_mod.contains_key(k))) {
        let mut order: Vec<Id> = mod_keys.iter().filter_map(|k| in_merged.get(k).copied()).collect();
        let mut follows = None;
        for &child in merged.children(r) {
            if !order.contains(&child) {
                let at = follows.and_then(|f| order.iter().position(|&o| o == f)).map_or(0, |at| at + 1);
                order.insert(at, child);
            }
            follows = Some(child);
        }
        merged.reorder(r, order);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_change_to_an_entry_stays_beside_another_mods_second_one_of_its_name() {
        let read = |text: &str| Doc::parse(text.as_bytes()).unwrap();
        let game = read("<L><P PartName='Bow' In='Back'/><P PartName='Axe' In='Hip'/></L>");
        let adds = read("<L><P PartName='Bow' In='Back'/><P PartName='Bow' In='Hip'/><P PartName='Axe' In='Hip'/></L>");
        let changes =
            read("<L><P PartName='Bow' In='Spine'/><P PartName='Axe' In='Hip'/><P PartName='New' In='Arm'/></L>");
        let text = merge(&game, &[adds, changes]).write().replace(['\n', '\t'], "").replace('"', "'");
        let bows = "<P PartName='Bow' In='Spine'/><P PartName='Bow' In='Hip'/>";
        assert_eq!(text, format!("<L>{bows}<P PartName='Axe' In='Hip'/><P PartName='New' In='Arm'/></L>"));
    }

    #[test]
    fn what_a_copy_is_too_old_for_stays() {
        let merged = |mods: &[&str], is_shared: bool| {
            let read = |text: &&str| {
                let mut doc = Doc::parse(text.as_bytes()).unwrap();
                if is_shared {
                    doc.lacks_by_comment(text.as_bytes());
                }
                doc
            };
            let game =
                Doc::parse(b"<L><i Name='A'/><i Name='b'/><i Name='new'/><p Type='x' v='1'/><p Type='x' v='2'/></L>");
            let mods: Vec<Doc> = mods.iter().map(read).collect();
            merge(&game.unwrap(), &mods).write().replace(['\n', '\t'], "").replace('"', "'")
        };
        let two = "<p Type='x' v='1'/><p Type='x' v='2'/>";
        // (one still has what it took out as a comment, and no mod knows the new one)
        let mods = [
            format!("<L><!-- <i Name='A'/> --><i Name='b' v='1'/>{two}</L>"),
            format!("<L><i Name='A'/><i Name='b'/><i Name='c'/>{two}</L>"),
        ];
        let mods = [&mods[0][..], &mods[1][..]];
        assert_eq!(merged(&mods, true), format!("<L><i Name='b' v='1'/><i Name='c'/><i Name='new'/>{two}</L>"));
        // (what is told of the second: the first took one of the two out)
        let shared = |text: &str| {
            let mut doc = Doc::parse(text.as_bytes()).unwrap();
            doc.lacks_by_comment(text.as_bytes());
            doc
        };
        let game =
            Doc::parse(b"<L><i Name='A'/><i Name='New'><i Name='in'/></i><i Name='o'><i Name='Too'/></i></L>").unwrap();
        let copies = ["<L><!-- 'a' --><i Name='o'><i Name='Too'/></i></L>", "<L><i Name='o' v='1'/></L>"].map(shared);
        let all = merge(&game, &copies);
        assert_eq!(kept(&game, &copies[0], &all), ["New"]);
        assert_eq!(kept(&game, &copies[1], &all), ["New", "Too"]);
        // (a look says all there is)
        assert_eq!(merged(&mods, false), format!("<L><i Name='b' v='1'/><i Name='c'/>{two}</L>"));
        // (of two with one name, one is gone, and none is there twice)
        let one = "<L><i Name='A'/><i Name='b'/><i Name='new'/><p Type='x' v='2'/></L>";
        assert_eq!(merged(&[one], true), one);
    }

    #[test]
    fn mods_changes_come_together() {
        let merged = |game: &str, mods: &[&str]| {
            let doc = |text: &str| Doc::parse(text.as_bytes()).unwrap();
            let mods: Vec<Doc> = mods.iter().map(|m| doc(m)).collect();
            merge(&doc(game), &mods).write().replace(['\n', '\t'], "").replace('"', "'")
        };
        let game = "<L><i Name='a' v='1' w='1'/><i Name='b'/><i Name='c'/></L>";
        // (one changes an attribute, the other another and adds; the later wins the one both change)
        assert_eq!(
            merged(
                game,
                &[
                    "<L><i Name='a' v='2' w='2'/><i Name='b'/><i Name='c'/></L>",
                    "<L><i Name='A' v='1' w='3'/><i Name='b'/><i Name='x'/><i Name='c'/></L>"
                ]
            ),
            "<L><i Name='A' v='2' w='3'/><i Name='b'/><i Name='x'/><i Name='c'/></L>"
        );
        // (one removes what the other leaves, the other turns the list round: an addition stays behind its element)
        assert_eq!(
            merged(
                game,
                &[
                    "<L><i Name='a' v='1' w='1'/><i Name='x'/><i Name='c'/></L>",
                    "<L><i Name='c'/><i Name='b'/><i Name='a' v='1'/></L>"
                ]
            ),
            "<L><i Name='c'/><i Name='a' v='1'/><i Name='x'/></L>"
        );
        // (both add one of a name: it has what either says, and the later one's where both say something)
        let new = |of: &str| format!("<L><i Name='a' v='1' w='1'/><i Name='b'/><i Name='c'/><i Name='n' {of}</i></L>");
        assert_eq!(
            merged(game, &[&new("v='1' w='1'><k Key='1'/>"), &new("v='2'><k Key='2'/>")]),
            "<L><i Name='a' v='1' w='1'/><i Name='b'/><i Name='c'/><i Name='n' v='2' w='1'><k Key='2'/><k Key='1'/></i></L>"
        );
        // (weapons' places are known by their part, also beside elements without a name: both mods' stay)
        let list = |parts: &str| format!("<L><Sockets Count='0'/>{parts}</L>");
        let part = |name: &str, bone: &str| format!("<P PartName='{name}' In='{bone}'/>");
        let (bow, pike, axe) = (part("Bow", "Back"), part("Pike", "Spine"), part("Axe", "Hip"));
        assert_eq!(
            merged(&list(&bow), &[&list(&format!("{bow}{pike}")), &list(&format!("{}{axe}", part("Bow", "Hip")))]),
            list(&format!("{}{axe}{pike}", part("Bow", "Hip")))
        );
        // (a list that a mod brings says how many it has, whatever the mod says)
        assert_eq!(
            merged("<L/>", &["<L><SocketList Count='1'><i Name='a'/><i Name='b'/></SocketList></L>"]),
            "<L><SocketList Count='2'><i Name='a'/><i Name='b'/></SocketList></L>"
        );
        // (nameless elements: by their place while as many, else the mod's list)
        assert_eq!(
            merged("<L><p v='1'/><p v='2'/></L>", &["<L><p v='3'/><p v='2'/></L>"]),
            "<L><p v='3'/><p v='2'/></L>"
        );
        assert_eq!(merged("<L><p v='1'/><p v='2'/></L>", &["<L><p v='2'/></L>"]), "<L><p v='2'/></L>");
        assert_eq!(merged("<L>old</L>", &["<L>new</L>", "<L>old</L>"]), "<L>new</L>");
    }
}
