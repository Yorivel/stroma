//! Undo of a profile's load order: its last changes (order, on and off, parts, separators, winners, ignored conflicts),
//! kept until Stroma closes. Mods installed, renamed or deleted since stay so: going back never brings a mod in or out.

use super::load_order::{Entry, LoadOrder};
use crate::files::FolderName;

/// How many changes of a profile can be taken back.
const KEPT: usize = 50;

/// A change: the load order before it and after it.
#[derive(Debug)]
struct Step {
    before: LoadOrder,
    after: LoadOrder,
}

/// A profile's changes: those that can be undone, and those that were and can be made again, each with the last at the end.
#[derive(Debug, Default)]
pub struct History {
    done: Vec<Step>,
    undone: Vec<Step>,
}

impl History {
    /// Keeps a change.
    pub fn changed(&mut self, before: LoadOrder, after: LoadOrder) {
        if before == after {
            return;
        }
        self.undone.clear();
        if self.done.len() == KEPT {
            self.done.remove(0);
        }
        self.done.push(Step { before, after });
    }

    /// Whether there is a change to undo, or with `redo` one to make again.
    pub fn has(&self, redo: bool) -> bool {
        !if redo { &self.undone } else { &self.done }.is_empty()
    }

    /// The load order `now` without the last change, or with `redo` with the one last undone; none: there is none. It
    /// counts as done with [`History::went`].
    pub fn back(&self, now: &LoadOrder, redo: bool) -> Option<LoadOrder> {
        let step = if redo { &self.undone } else { &self.done }.last()?;
        Some(if redo { turned(now, &step.before, &step.after) } else { turned(now, &step.after, &step.before) })
    }

    /// The load order [`History::back`] gave is saved.
    pub fn went(&mut self, redo: bool) {
        let (from, to) = if redo { (&mut self.undone, &mut self.done) } else { (&mut self.done, &mut self.undone) };
        to.extend(from.pop());
    }

    /// A mod has another name now.
    pub fn renamed(&mut self, old: &str, new: &FolderName) {
        for step in self.done.iter_mut().chain(&mut self.undone) {
            step.before.rename_mod(old, new);
            step.after.rename_mod(old, new);
        }
    }
}

/// `now` with the change from `from` to `to` made: what else was changed since stays.
pub(super) fn turned(now: &LoadOrder, from: &LoadOrder, to: &LoadOrder) -> LoadOrder {
    let find = |order: &LoadOrder, entry: &Entry| order.entries.iter().find(|e| e.key() == entry.key()).cloned();
    let mut order = to.clone();
    let mut gone = Vec::new();
    for entry in &mut order.entries {
        if entry.separator().is_some() {
            continue;
        }
        match find(now, entry) {
            None => gone.push(entry.name().to_owned()),
            // (an update chose other parts, an install turned it on)
            Some(own) if find(from, entry).is_none_or(|was| was != own) => *entry = own,
            Some(_) => {}
        }
    }
    // (what came since: below what it is below now)
    let mut last = None;
    for entry in &now.entries {
        let at = order.entries.iter().position(|e| e.key() == entry.key());
        let made = entry.separator().is_some() && find(from, entry).is_some();
        if at.is_none() && !made {
            let below = last.and_then(|last: &Entry| order.entries.iter().position(|e| e.key() == last.key()));
            order.entries.insert(below.map_or(0, |i| i + 1), entry.clone());
        }
        if at.is_some() || !made {
            last = Some(entry);
        }
    }
    if now.ignored != from.ignored {
        order.ignored.clone_from(&now.ignored);
    }
    // (another change than this one's: it stays. So do rules made since)
    if from.rules == to.rules {
        order.rules.clone_from(&now.rules);
    }
    // (another change than this one's: it stays. Plugins that came since are found again, last)
    if from.plugins == to.plugins {
        order.plugins.clone_from(&now.plugins);
    }
    for name in gone {
        order.remove_mod(&name);
    }
    order
}

#[cfg(test)]
mod tests {
    use super::super::load_order::EntryRef;
    use super::*;

    fn folder(name: &str) -> FolderName {
        FolderName::new(name).unwrap()
    }

    fn order(mods: &[&str]) -> LoadOrder {
        let mut order = LoadOrder::default();
        order.sync(&mods.iter().map(|m| folder(m)).collect::<Vec<_>>());
        order
    }

    /// "A* X: B": A is on, B is under the separator X.
    fn shown(order: &LoadOrder) -> String {
        let show = |e: &Entry| match e {
            Entry::Separator { label } => format!("{label}:"),
            Entry::Mod { name, enabled, .. } => format!("{name}{}", if *enabled { "*" } else { "" }),
        };
        order.entries.iter().map(show).collect::<Vec<_>>().join(" ")
    }

    struct Profile {
        now: LoadOrder,
        history: History,
    }

    impl Profile {
        fn change(&mut self, change: impl FnOnce(&mut LoadOrder)) {
            let before = self.now.clone();
            change(&mut self.now);
            self.history.changed(before, self.now.clone());
        }

        fn go(&mut self, redo: bool) -> String {
            self.now = self.history.back(&self.now, redo).unwrap();
            self.history.went(redo);
            shown(&self.now)
        }
    }

    #[test]
    fn goes_back_and_forth() {
        let mut p = Profile { now: order(&["A", "B", "C"]), history: History::default() };
        p.change(|o| o.add_separator("X", 1).unwrap());
        p.change(|o| o.set_enabled("B", true).unwrap());
        p.change(|o| o.move_entries(&[EntryRef { name: "C".into(), separator: false }], None).unwrap());
        assert_eq!(p.history.done.len(), 2, "nothing moved: no change");
        p.change(|o| o.remove_separator("X").unwrap());
        assert_eq!(p.go(false), "A X: B* C");
        assert_eq!(p.go(false), "A X: B C");
        assert_eq!(p.go(false), "A B C");
        assert!(!p.history.has(false) && p.history.back(&p.now, false).is_none());
        assert_eq!(p.go(true), "A X: B C");
        assert_eq!(p.go(true), "A X: B* C");
        p.change(|o| o.rename_separator("X", "Y").unwrap());
        assert!(!p.history.has(true), "another change: those undone are gone");
        assert_eq!(p.go(false), "A X: B* C");
    }

    #[test]
    fn plugins_go_back_only_with_their_own_change() {
        let plugins = |names: &[&str]| {
            let entry = |n: &&str| super::super::load_order::PluginEntry { name: (*n).into(), enabled: true };
            names.iter().map(entry).collect::<Vec<_>>()
        };
        let mut p = Profile { now: order(&["A", "B"]), history: History::default() };
        p.change(|o| o.plugins = plugins(&["a.esp", "b.esp"]));
        p.change(|o| o.set_enabled("B", true).unwrap());
        p.now.plugins = plugins(&["b.esp", "a.esp"]); // (by a tool, say)
        assert_eq!(p.go(false), "A B");
        assert_eq!(p.now.plugins, plugins(&["b.esp", "a.esp"]), "(the mod's change didn't touch them)");
        p.go(false);
        assert_eq!(p.now.plugins, []);
        p.go(true);
        assert_eq!(p.now.plugins, plugins(&["a.esp", "b.esp"]));
    }

    #[test]
    fn rules_go_back_only_with_their_own_change() {
        use super::super::rules::{Rule, Scope};
        let rule = |winner: &str, loser: &str| Rule { winner: winner.into(), loser: loser.into(), scope: Scope::Mod };
        let mut p = Profile { now: order(&["A", "B"]), history: History::default() };
        p.change(|o| o.set_rule(rule("A", "B"), None));
        p.change(|o| o.set_enabled("B", true).unwrap());
        p.change(|o| o.remove_rules(&[rule("A", "B")]));
        p.go(false);
        assert_eq!(p.now.rules, [rule("A", "B")]);
        assert_eq!(p.go(false), "A B");
        assert_eq!(p.now.rules, [rule("A", "B")], "(the mod's change didn't touch it)");
        p.go(false);
        assert_eq!(p.now.rules, []);
        p.go(true);
        assert_eq!(p.now.rules, [rule("A", "B")]);
    }

    #[test]
    fn leaves_what_happened_since() {
        let mut p = Profile { now: order(&["A", "B", "C", "D"]), history: History::default() };
        p.change(|o| o.move_entries(&[EntryRef { name: "A".into(), separator: false }], None).unwrap());
        p.change(|o| ["A", "B", "C"].iter().for_each(|m| o.set_enabled(m, true).unwrap()));
        // (installed under C and turned on; B deleted; C renamed; D turned on by an install)
        p.now.sync(&[folder("B"), folder("New")]);
        p.now
            .move_entries(
                &[EntryRef { name: "New".into(), separator: false }],
                Some(&EntryRef { name: "D".into(), separator: false }),
            )
            .unwrap();
        p.now.set_enabled("New", true).unwrap();
        p.now.set_enabled("D", true).unwrap();
        p.now.remove_mod("B");
        p.now.rename_mod("C", &folder("See"));
        p.history.renamed("C", &folder("See"));
        assert_eq!(shown(&p.now), "See* New* D* A*");
        assert_eq!(p.go(false), "See New* D* A");
        assert_eq!(p.go(false), "A See New* D*");
        assert_eq!(p.go(true), "See New* D* A");
        assert_eq!(p.go(true), "See* New* D* A*");
    }

    #[test]
    fn keeps_the_last_fifty() {
        let mut p = Profile { now: order(&["A"]), history: History::default() };
        for i in 0..=KEPT {
            p.change(|o| o.set_enabled("A", i % 2 == 0).unwrap());
        }
        assert_eq!(p.history.done.len(), KEPT);
    }
}
