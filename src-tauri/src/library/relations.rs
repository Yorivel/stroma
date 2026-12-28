//! What a mod's author says about other mods, held against a profile: the mod it is an add-on of, those it goes below or
//! above, and those it doesn't work with (Crimson Desert's DMM mods say so, `Prepared::relations`).
//!
//! A mod whose main mod isn't on is left out of launches, as DMM does: some such add-ons keep the game from loading. The
//! order is the user's: a new mod is put where its author wants it, and one that stands elsewhere is only marked.

use serde::Serialize;
use stroma_game_api::Relations;

use super::load_order::{Entry, EntryRef, LoadOrder};
use super::mod_info::ModInfo;
use crate::error::Result;
use crate::files::{name_key, FolderName};

/// Something a mod's author asks for that a profile doesn't have.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Ask {
    pub kind: AskKind,
    /// The other mod, as the author calls it.
    pub name: String,
    /// The installed mod that is (the one that is on, else the first in the load order).
    pub with: Option<String>,
    /// That one is on, but launches leave it out.
    pub left: bool,
    /// The user said not to mind it.
    pub ignored: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "kebab-case")]
pub enum AskKind {
    /// The other mod is to be on: without it, launches leave this one out.
    Needs,
    /// This one belongs below the other, which is on.
    Below,
    /// Above it.
    Above,
    /// They don't work together, and both are on.
    Conflicts,
}

/// A mod of a profile, in the load order's order.
#[derive(Debug, Clone, Copy)]
pub struct Listed<'a> {
    pub name: &'a str,
    pub enabled: bool,
    /// Whether the game gets it: not when it is enabled and launches leave it out.
    pub on: bool,
    pub info: &'a ModInfo,
}

impl Listed<'_> {
    /// Whether an author who writes `title` means it: its folder's name, or a title it has of its own.
    pub fn is_called(&self, title: &str) -> bool {
        let title = name_key(title.trim());
        name_key(self.name) == title || self.info.relations.titles.iter().any(|own| name_key(own.trim()) == title)
    }
}

/// What the mod `at` of `mods` asks for and hasn't got.
pub fn asks(mods: &[Listed], at: usize) -> Vec<Ask> {
    let this = &mods[at];
    let Relations { needs, after, before, conflicts, .. } = &this.info.relations;
    if !this.enabled {
        return Vec::new();
    }
    let called = |title: &str| {
        let all = mods.iter().enumerate().filter(|(other, _)| *other != at);
        all.filter(|(_, m)| m.is_called(title)).map(|(other, _)| other).collect::<Vec<_>>()
    };
    let ask = |kind, title: &str, with: Option<usize>| Ask {
        kind,
        name: title.to_owned(),
        with: with.map(|with| mods[with].name.to_owned()),
        left: with.is_some_and(|with| mods[with].enabled && !mods[with].on),
        ignored: this.info.ignored_relations.iter().any(|one| name_key(one) == name_key(title)),
    };
    let mut found = Vec::new();
    for title in needs {
        let all = called(title);
        if !all.iter().any(|&other| mods[other].on) {
            let with = all.iter().find(|&&other| mods[other].enabled).or(all.first());
            found.push(ask(AskKind::Needs, title, with.copied()));
        }
    }
    // (two that each want to be below the other: nothing puts that right)
    let wants_too = |other: usize, titles: fn(&Relations) -> [&Vec<String>; 2]| {
        titles(&mods[other].info.relations).into_iter().flatten().any(|title| this.is_called(title))
    };
    let below = needs.iter().chain(after.iter().filter(|title| !needs.contains(title)));
    for title in below {
        let late = called(title).into_iter().rfind(|&other| mods[other].on && other > at);
        found.extend(
            late.filter(|&o| !wants_too(o, |r| [&r.after, &r.needs])).map(|o| ask(AskKind::Below, title, Some(o))),
        );
    }
    for title in before {
        let early = called(title).into_iter().find(|&other| mods[other].on && other < at);
        found.extend(
            early.filter(|&o| !wants_too(o, |r| [&r.before, &r.before])).map(|o| ask(AskKind::Above, title, Some(o))),
        );
    }
    for title in conflicts {
        let on = called(title).into_iter().find(|&other| mods[other].on);
        found.extend(on.map(|other| ask(AskKind::Conflicts, title, Some(other))));
    }
    found
}

/// Why a mod that asks for this is left out of launches, a sentence about it; None: it isn't.
pub fn left_out(asks: &[Ask]) -> Option<String> {
    let need = asks.iter().find(|ask| ask.kind == AskKind::Needs && !ask.ignored)?;
    let is = match need.with {
        Some(_) if need.left => "is left out too",
        Some(_) => "is turned off",
        None => "isn't installed",
    };
    Some(format!("It needs '{}', which {is}.", need.with.as_ref().unwrap_or(&need.name)))
}

/// Takes the mods that need one which isn't on out of `mods` ([`Listed::on`]), and those that need them in turn; answers
/// with their places there and why.
pub fn leave_out(mods: &mut [Listed]) -> Vec<(usize, String)> {
    let mut left = Vec::new();
    if mods.iter().all(|one| one.info.relations.needs.is_empty()) {
        return left;
    }
    loop {
        let on = (0..mods.len()).filter(|&at| mods[at].on);
        let without: Vec<(usize, String)> = on.filter_map(|at| Some((at, left_out(&asks(mods, at))?))).collect();
        if without.is_empty() {
            return left;
        }
        for (at, why) in without {
            mods[at].on = false;
            left.push((at, why));
        }
    }
}

/// Switches off the mods of `order` that [`leave_out`] takes out, and answers with their names and why. `was`: the order
/// before others were left out of it; `info_of`: None for a mod whose folder is gone.
pub fn without_their_mod(
    order: &mut LoadOrder,
    was: &LoadOrder,
    info_of: impl Fn(&FolderName) -> Option<ModInfo>,
) -> Vec<(String, String)> {
    let infos: Vec<(usize, FolderName, ModInfo)> = (order.entries.iter().enumerate())
        .filter_map(|(at, entry)| entry.mod_name().and_then(|name| Some((at, name.clone(), info_of(name)?))))
        .collect();
    let is_on = |entry: &Entry| matches!(entry, Entry::Mod { enabled: true, .. });
    let mut mods: Vec<Listed> = Vec::new();
    for (at, name, info) in &infos {
        let (enabled, on) = (is_on(&was.entries[*at]), is_on(&order.entries[*at]));
        mods.push(Listed { name: name.as_str(), enabled, on, info });
    }
    let left = leave_out(&mut mods);
    let mut named = Vec::new();
    for (at, why) in left {
        let (entry, name, _) = &infos[at];
        if let Entry::Mod { enabled, .. } = &mut order.entries[*entry] {
            *enabled = false;
        }
        named.push((name.to_string(), why));
    }
    named
}

/// Moves the new mod `name` up to where its author, and those of the other mods, want it: right above the first mod that
/// belongs below it. It stays where it is when a mod it belongs below itself stands there or further down.
///
/// # Errors
/// It isn't in the list.
pub fn settle(order: &mut LoadOrder, name: &str, info_of: impl Fn(&FolderName) -> ModInfo) -> Result<()> {
    let infos: Vec<(&FolderName, ModInfo)> =
        order.entries.iter().filter_map(Entry::mod_name).map(|name| (name, info_of(name))).collect();
    let mods: Vec<Listed> =
        infos.iter().map(|(name, info)| Listed { name: name.as_str(), enabled: true, on: true, info }).collect();
    let Some(at) = mods.iter().position(|m| m.name == name) else { return Ok(()) };
    let says = |one: &Listed, titles: &[&Vec<String>], other: &Listed| {
        !titles.is_empty()
            && titles.iter().copied().flatten().any(|title| other.is_called(title))
            && one.name != other.name
    };
    let below = |one: &Listed, other: &Listed| {
        let (its, others) = (&one.info.relations, &other.info.relations);
        says(one, &[&its.needs, &its.after], other) || says(other, &[&others.before], one)
    };
    let Some(first) = mods[..at].iter().position(|other| below(other, &mods[at])) else { return Ok(()) };
    if mods[first..].iter().any(|other| below(&mods[at], other)) {
        return Ok(());
    }
    let entry = |name: &str| EntryRef { name: name.to_owned(), separator: false };
    let (moving, above) = (entry(name), entry(mods[first].name));
    order.move_entries(&[moving], Some(&above))
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A profile's mods, in order: name, whether it is on, and what `Mod.toml` says.
    fn profile(mods: &[(&str, bool, &str)]) -> (LoadOrder, std::collections::HashMap<String, ModInfo>) {
        let entry = |(name, enabled, _): &(&str, bool, &str)| Entry::Mod {
            name: FolderName::new(name).unwrap(),
            enabled: *enabled,
            choice: None,
        };
        let infos = mods.iter().map(|(name, _, info)| ((*name).to_owned(), toml::from_str(info).unwrap())).collect();
        (LoadOrder { entries: mods.iter().map(entry).collect(), ..LoadOrder::default() }, infos)
    }

    /// Each ask of the mod `at`, in short.
    fn asked(mods: &[(&str, bool, &str)], at: usize) -> Vec<String> {
        let (_, infos) = profile(mods);
        let mods: Vec<Listed> =
            mods.iter().map(|(name, on, _)| Listed { name, enabled: *on, on: *on, info: &infos[*name] }).collect();
        let short = |a: Ask| {
            format!(
                "{:?} {} {}{}",
                a.kind,
                a.name,
                a.with.unwrap_or("-".into()),
                if a.ignored { " ignored" } else { "" }
            )
        };
        asks(&mods, at).into_iter().map(short).collect()
    }

    const ADD_ON: &str = "relations = { needs = ['Boss Gems'] }";
    const MAIN: &str = "relations = { titles = ['Boss gems '] }";

    #[test]
    fn an_add_on_asks_for_its_mod_and_its_place() {
        assert_eq!(asked(&[("Main", true, MAIN), ("Add-On", true, ADD_ON)], 1), [""; 0]);
        assert_eq!(asked(&[("boss gems", true, ""), ("Add-On", true, ADD_ON)], 1), [""; 0], "its folder's name");
        assert_eq!(asked(&[("Main", false, MAIN), ("Add-On", true, ADD_ON)], 1), ["Needs Boss Gems Main"]);
        assert_eq!(asked(&[("Main", false, MAIN), ("Add-On", false, ADD_ON)], 1), [""; 0], "off itself");
        assert_eq!(asked(&[("Add-On", true, ADD_ON)], 0), ["Needs Boss Gems -"]);
        let ignores = "ignored-relations = ['boss gems']\nrelations = { needs = ['Boss Gems'] }";
        assert_eq!(asked(&[("Add-On", true, ignores)], 0), ["Needs Boss Gems - ignored"]);
        assert_eq!(asked(&[("Add-On", true, ADD_ON), ("Main", true, MAIN)], 0), ["Below Boss Gems Main"]);
    }

    #[test]
    fn a_mod_asks_for_its_order_and_what_it_doesnt_work_with() {
        let after = "relations = { after = ['B'] }";
        assert_eq!(asked(&[("A", true, after), ("B", true, "")], 0), ["Below B B"]);
        assert_eq!(asked(&[("A", true, after), ("B", false, "")], 0), [""; 0]);
        assert_eq!(asked(&[("B", true, ""), ("A", true, after)], 1), [""; 0]);
        assert_eq!(asked(&[("B", true, ""), ("A", true, "relations = { before = ['B'] }")], 1), ["Above B B"]);
        let circle = "relations = { after = ['A'] }";
        assert_eq!(asked(&[("A", true, after), ("B", true, circle)], 0), [""; 0], "each wants to be below the other");
        assert_eq!(asked(&[("A", true, "relations = { conflicts = ['B'] }"), ("B", true, "")], 0), ["Conflicts B B"]);
    }

    #[test]
    fn a_launch_leaves_out_add_ons_without_their_mod_and_what_needs_them() {
        let third = "relations = { needs = ['Add-On'] }";
        let (mut order, infos) =
            profile(&[("Main", false, MAIN), ("Third", true, third), ("Add-On", true, ADD_ON), ("Other", true, "")]);
        let was = order.clone();
        let left = without_their_mod(&mut order, &was, |name| infos.get(name.as_str()).cloned());
        assert_eq!(
            left,
            [
                ("Add-On".to_owned(), "It needs 'Main', which is turned off.".to_owned()),
                ("Third".to_owned(), "It needs 'Add-On', which is left out too.".to_owned()),
            ]
        );
        assert_eq!(order.enabled_count(), 1);
    }

    #[test]
    fn a_mod_that_was_left_out_is_not_called_switched_off() {
        let (was, infos) = profile(&[("Main", true, MAIN), ("Add-On", true, ADD_ON)]);
        let mut order = was.clone();
        order.set_enabled("Main", false).unwrap(); // (it is broken, say)
        let left = without_their_mod(&mut order, &was, |name| infos.get(name.as_str()).cloned());
        assert_eq!(left, [("Add-On".to_owned(), "It needs 'Main', which is left out too.".to_owned())]);
        let left = without_their_mod(&mut was.clone(), &was, |name| {
            infos.get(name.as_str()).filter(|_| name.as_str() != "Main").cloned()
        });
        assert_eq!(left, [("Add-On".to_owned(), "It needs 'Boss Gems', which isn't installed.".to_owned())]);
        // (the list says the same)
        let on = |name: &str| name != "Main";
        let mut mods: Vec<Listed> = (infos.iter())
            .map(|(name, info)| Listed { name: name.as_str(), enabled: true, on: on(name.as_str()), info })
            .collect();
        leave_out(&mut mods);
        let at = mods.iter().position(|one| one.name == "Add-On").unwrap();
        assert!(!mods[at].on);
        assert!(asks(&mods, at).iter().any(|ask| ask.kind == AskKind::Needs && ask.left));
    }

    #[test]
    fn a_new_mod_goes_where_the_authors_want_it() {
        let settled = |mods: &[(&str, bool, &str)], new: &str| {
            let (mut order, infos) = profile(mods);
            settle(&mut order, new, |name| infos[name.as_str()].clone()).unwrap();
            order.entries.iter().map(|e| e.name().to_owned()).collect::<Vec<_>>()
        };
        let mods = [("Other", true, ""), ("Add-On", true, ADD_ON), ("Last", true, ""), ("Main", true, MAIN)];
        assert_eq!(settled(&mods, "Main"), ["Other", "Main", "Add-On", "Last"], "above its add-on");
        assert_eq!(settled(&mods, "Last"), ["Other", "Add-On", "Last", "Main"]);
        let new = "relations = { before = ['A'], after = ['B'] }";
        assert_eq!(settled(&[("A", true, ""), ("B", true, ""), ("New", true, new)], "New"), ["A", "B", "New"]);
        assert_eq!(settled(&[("B", true, ""), ("A", true, ""), ("New", true, new)], "New"), ["B", "New", "A"]);
    }
}
