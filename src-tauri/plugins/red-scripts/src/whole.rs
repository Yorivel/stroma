//! What a merged script has to have besides the changed lines: whatever a mod, or an update of the game, adds to a script is
//! called from other scripts, and the game starts with none of them if one is missing. Where two change the same lines only
//! one's lines are used; what the other adds there goes in all the same: its functions, variables and classes. A list of
//! names (`enum`) is put together name by name, as most mods add theirs at its end.

use std::collections::{BTreeMap, BTreeSet, HashMap, HashSet};
use std::ops::Range;

use crate::functions::{blocks, code_lines, functions, head_of, parameters, Block, Key};
use crate::merge::{matches, plain};

/// Something with a name in a script, and its lines.
pub(crate) struct Named {
    /// The class it is in, "" for none.
    pub of: String,
    pub name: String,
    pub lines: Range<usize>,
}

impl Named {
    pub fn key(&self) -> (&str, &str) {
        (&self.of, &self.name)
    }
}

/// A script, by its parts.
pub(crate) struct Parts {
    pub lines: Vec<String>,
    blocks: Vec<Block>,
    pub functions: Vec<Named>,
    pub variables: Vec<Named>,
    /// The lines that give a variable the value it starts with.
    pub values: Vec<Named>,
}

impl Parts {
    pub fn of(text: &str) -> Self {
        let blocks = blocks(text);
        let of = |at: usize| blocks.iter().find(|block| block.lines.contains(&at)).map_or("", |block| &block.name);
        let functions: Vec<Named> = functions(text)
            .into_iter()
            .map(|function| Named {
                of: of(function.lines.start).to_owned(),
                name: function.key.1,
                lines: function.lines,
            })
            .collect();
        let (mut variables, mut values) = (Vec::new(), Vec::new());
        let mut next = functions.iter().peekable();
        for (at, line) in code_lines(text).iter().enumerate() {
            while next.next_if(|function| function.lines.end <= at).is_some() {}
            if next.peek().is_some_and(|function| function.lines.contains(&at)) || of(at).is_empty() {
                continue;
            }
            for name in variables_in(line) {
                variables.push(Named { of: of(at).to_owned(), name, lines: at..at + 1 });
            }
            if let Some(name) = given_a_value(line) {
                values.push(Named { of: of(at).to_owned(), name: name.to_owned(), lines: at..at + 1 });
            }
        }
        Self { lines: text.lines().map(str::to_owned).collect(), blocks, functions, variables, values }
    }

    pub fn block(&self, name: &str) -> Option<&Block> {
        self.blocks.iter().find(|block| block.name == name)
    }

    /// The names in the list `block`, each with the value it is given.
    fn list(&self, block: &Block) -> Vec<(String, String)> {
        let code = code_lines(&self.lines[block.lines.clone()].join("\n")).join(" ");
        let inside = code.split_once('{').map_or("", |(_, rest)| rest.rsplit_once('}').map_or(rest, |(list, _)| list));
        let entry = |entry: &str| {
            let (name, value) = entry.split_once('=').unwrap_or((entry, ""));
            (name.trim().to_owned(), value.trim().to_owned())
        };
        inside.split(',').map(entry).filter(|(name, _)| !name.is_empty()).collect()
    }
}

/// The variables a line of a class declares (`private var a, b : int;`).
fn variables_in(code: &str) -> Vec<String> {
    let Some((names, _)) = code.split_once(':') else { return Vec::new() };
    let mut words = names.split_whitespace();
    if !words.by_ref().take(5).any(|word| word == "var") {
        return Vec::new();
    }
    words.collect::<Vec<_>>().join(" ").split(',').map(|name| name.trim().to_owned()).collect()
}

/// The variable that a line gives its first value (`default a = 5;`).
fn given_a_value(line: &str) -> Option<&str> {
    let mut words = line.split(|c: char| c.is_whitespace() || c == '=').filter(|word| !word.is_empty());
    words.next().filter(|first| *first == "default").and_then(|_| words.next())
}

/// `made`, put together from the `mods`' copies of `game`, with all that they add, and all that the `installed` game's script
/// has: a copy without some of it is mostly one from before it was there. And the game's lists that were put together
/// by their names, their lines in `game`.
pub fn complete(made: &str, game: &str, mods: &[&str], installed: &str) -> (String, Vec<Range<usize>>) {
    let own = Parts::of(game);
    let mods: Vec<Parts> = mods.iter().map(|text| Parts::of(text)).collect();
    let installed = Parts::of(installed);
    let mut made = made.to_owned();
    let (mut lists, mut there) = (Vec::new(), Parts::of(&made));
    if let Some(new) = blocks_once(&there, || mods.iter().chain([&own, &installed])) {
        made = new;
        there = Parts::of(&made);
    }
    for block in own.blocks.iter().filter(|block| block.name.starts_with("enum ")) {
        if let Some(new) = list(&there, &own.list(block), &block.name, &mods, &installed) {
            made = new;
            there = Parts::of(&made);
            lists.push(block.lines.clone());
        }
    }
    let nothing = Parts::of("");
    for (own, its) in mods.iter().map(|its| (&own, its)).chain([(&nothing, &installed)]) {
        add_blocks(&mut made, own, its);
        add_variables(&mut made, own, its);
        add_functions(&mut made, own, its);
    }
    if let Some(new) = once(&made, || mods.iter().chain([&own]), &installed) {
        made = new;
    }
    if let Some(new) = variables_once(&made, || mods.iter().chain([&own, &installed])) {
        made = new;
    }
    (variables_first(&made).unwrap_or(made), lists)
}

/// Whether `copy`, a mod's, has less than the `installed` game's script: a class, a list or a name in it, a function or a variable.
pub fn lacks_some(copy: &str, installed: &str) -> bool {
    let (copy, installed) = (Parts::of(copy), Parts::of(installed));
    let is_whole = |block: &Block| {
        copy.block(&block.name).is_some_and(|its| {
            let has: HashSet<String> = copy.list(its).into_iter().map(|(name, _)| name).collect();
            !block.name.starts_with("enum ") || installed.list(block).iter().all(|(name, _)| has.contains(name))
        })
    };
    !installed.blocks.iter().all(is_whole)
        || !keys(&installed.functions).is_subset(&keys(&copy.functions))
        || !keys(&installed.variables).is_subset(&keys(&copy.variables))
}

/// The functions and the classes' variables that `text` has.
pub fn named(text: &str) -> BTreeSet<Key> {
    let parts = Parts::of(text);
    parts.functions.iter().chain(&parts.variables).map(|one| (one.of.clone(), one.name.clone())).collect()
}

/// Those of the [`named`] in `text` that can't be there a second time in another script: functions outside of classes, and what a
/// class hands on to those that extend it and to its states: its variables, and its functions that are `final`.
pub fn only_once(text: &str) -> BTreeSet<Key> {
    let parts = Parts::of(text);
    let is_final = |one: &Named| {
        let head = head_of(&parts.lines[one.lines.clone()].join("\n"));
        head.split_whitespace().any(|word| word == "final")
    };
    let functions = parts.functions.iter().filter(|one| one.of.is_empty() || is_final(one));
    functions.chain(&parts.variables).map(|one| (one.of.clone(), one.name.clone())).collect()
}

/// `made` without the `gone` of its [`named`], and without the value such a variable starts with where the mod's `copy` gives it none.
pub fn without(made: &str, gone: &BTreeSet<Key>, copy: &str) -> String {
    let (mut there, copy) = (Parts::of(made), Parts::of(copy));
    let is_gone = |one: &Named| gone.contains(&(one.of.clone(), one.name.clone()));
    let variables: Vec<(usize, String)> =
        there.variables.iter().filter(|one| is_gone(one)).map(|one| (one.lines.start, one.name.clone())).collect();
    let mut lines: BTreeSet<usize> = BTreeSet::new();
    for (at, name) in variables {
        match with_names(&there.lines[at], |other| other != name) {
            Some(rest) => there.lines[at] = rest,
            None => drop(lines.insert(at)),
        }
    }
    let values = keys(&copy.values);
    lines.extend(
        there.values.iter().filter(|one| is_gone(one) && !values.contains(&one.key())).map(|one| one.lines.start),
    );
    let functions = there.functions.iter().filter(|one| is_gone(one));
    lines.extend(functions.flat_map(|one| one.lines.clone()));
    let stay = there.lines.into_iter().enumerate().filter(|(at, _)| !lines.contains(at));
    text(&stay.map(|(_, line)| line).collect::<Vec<_>>())
}

/// The script `made` with each class and list once, the longest one; what that one lacks is added after. None: it is so, as far as the
/// scripts it was made of (`from`) are.
fn blocks_once<'a, I: Iterator<Item = &'a Parts>>(made: &Parts, from: impl Fn() -> I) -> Option<String> {
    let count = |parts: &Parts, name: &str| parts.blocks.iter().filter(|block| block.name == name).count();
    let mut gone: Vec<Range<usize>> = Vec::new();
    for (at, block) in made.blocks.iter().enumerate() {
        let long = |other: &Block| other.lines.len();
        let mut others = made.blocks.iter().enumerate().filter(|(other, its)| *other != at && its.name == block.name);
        let is_less = others.any(|(other, its)| (long(its), at) > (long(block), other));
        if is_less && !from().any(|parts| count(parts, &block.name) > 1) {
            gone.push(block.lines.clone());
        }
    }
    let mut lines = made.lines.clone();
    for its in gone.iter().rev() {
        lines.drain(its.clone());
    }
    (!gone.is_empty()).then(|| text(&lines))
}

/// `made` with each function once: a mod may have added one that an update brought too, elsewhere in the script. The one with
/// the `installed` game's parameters stays, as the game calls it with those; of several such, one that isn't the game's, and of
/// these the first mod's.
/// None: it is so, as far as the scripts it was made of are.
fn once<'a, I: Iterator<Item = &'a Parts>>(made: &str, from: impl Fn() -> I, installed: &Parts) -> Option<String> {
    let mut there = Parts::of(made);
    let mut by: HashMap<(&str, &str), Vec<&Named>> = HashMap::new();
    for one in &there.functions {
        by.entry(one.key()).or_default().push(one);
    }
    let count = |parts: &Parts, key: (&str, &str)| parts.functions.iter().filter(|one| one.key() == key).count();
    by.retain(|key, all| all.len() > 1 && count(installed, *key) < 2 && !from().any(|its| count(its, *key) > 1));
    let of = |parts: &Parts, one: &Named| parts.lines[one.lines.clone()].join("\n");
    let mut gone: Vec<Range<usize>> = Vec::new();
    for (key, all) in by {
        let its = installed.functions.iter().find(|one| one.key() == key).map(|one| of(installed, one));
        let rank = |one: &&&Named| {
            let text = of(&there, one);
            let calls = its.as_ref().is_some_and(|its| types(its) == types(&text));
            // (none: it was put together from several, so it has the most in it)
            let whose =
                from().position(|parts| parts.functions.iter().any(|one| plain(&of(parts, one)) == plain(&text)));
            (!calls, its.as_ref().is_some_and(|its| plain(its) == plain(&text)), whose)
        };
        let stays = all.iter().min_by_key(rank).map(|one| one.lines.clone());
        gone.extend(all.iter().map(|one| one.lines.clone()).filter(|lines| Some(lines) != stays.as_ref()));
    }
    if gone.is_empty() {
        return None;
    }
    gone.sort_by_key(|lines| lines.start);
    for lines in gone.into_iter().rev() {
        there.lines.drain(lines);
    }
    Some(text(&there.lines))
}

/// The types of a function's parameters.
pub fn types(function: &str) -> Vec<String> {
    parameters(&head_of(function)).into_iter().map(|(_, of)| of).collect()
}

/// `made` with the variables of each function before all it does, as the language wants them: one may have added a line where
/// the other added a variable. None: it is so.
fn variables_first(made: &str) -> Option<String> {
    let code = code_lines(made);
    let mut lines: Vec<&str> = made.lines().collect();
    let mut changed = false;
    for function in functions(made) {
        let Some(opens) = function.lines.clone().find(|at| code[*at].contains('{')) else { continue };
        let is_variable = |at: &usize| {
            let code = code[*at].trim();
            code.starts_with("var ") && code.ends_with(';')
        };
        let inside = opens + 1..function.lines.end;
        let does = |at: &usize| !code[*at].trim().is_empty() && !code[*at].trim().starts_with("var ");
        let Some(first) = inside.clone().find(does) else { continue };
        let (late, rest): (Vec<usize>, Vec<usize>) = (first..inside.end).partition(is_variable);
        if !late.is_empty() {
            let new: Vec<&str> = late.iter().chain(&rest).map(|at| lines[*at]).collect();
            lines[first..inside.end].copy_from_slice(&new);
            changed = true;
        }
    }
    changed.then(|| lines.join("\r\n") + "\r\n")
}

fn text(lines: &[String]) -> String {
    lines.join("\r\n") + "\r\n"
}

/// The script `made` with the list `name` as the mods want it, `own` being the game's; None: it is.
fn list(made: &Parts, own: &[(String, String)], name: &str, mods: &[Parts], installed: &Parts) -> Option<String> {
    let block = made.block(name)?;
    let mut now = made.list(block);
    let theirs: Vec<Vec<(String, String)>> =
        mods.iter().filter_map(|its| its.block(name).map(|block| its.list(block))).collect();
    let has = |list: &[(String, String)], name: &str| list.iter().any(|(other, _)| other == name);
    let before = now.len();
    let stay = installed.block(name).map_or_default(|block| installed.list(block));
    now.retain(|(name, _)| !has(own, name) || has(&stay, name) || theirs.iter().all(|its| has(its, name)));
    let mut changed = now.len() != before;
    for its in theirs.iter().chain([&stay]) {
        for (at, entry) in its.iter().enumerate().filter(|(_, (name, _))| !has(own, name) || has(&stay, name)) {
            if !has(&now, &entry.0) {
                let after =
                    its[..at].iter().rev().find_map(|(name, _)| now.iter().position(|(other, _)| other == name));
                now.insert(after.map_or(0, |after| after + 1), entry.clone());
                changed = true;
            }
        }
    }
    if !changed {
        return None;
    }
    let entry = |(name, value): &(String, String)| {
        if value.is_empty() {
            format!("\t{name},")
        } else {
            format!("\t{name} = {value},")
        }
    };
    let mut lines = made.lines[..block.lines.start].to_vec();
    lines.extend([name.to_owned(), "{".to_owned()]);
    lines.extend(now.iter().map(entry));
    lines.push("}".to_owned());
    lines.extend(made.lines[block.lines.end..].iter().cloned());
    Some(text(&lines))
}

/// Puts the classes and lists that `its` adds to the game's script into `made`, at its end.
fn add_blocks(made: &mut String, own: &Parts, its: &Parts) {
    let there = Parts::of(made);
    let lost = its.blocks.iter().filter(|block| own.block(&block.name).is_none() && there.block(&block.name).is_none());
    for block in lost {
        made.push_str("\r\n");
        made.push_str(&text(&its.lines[block.lines.clone()]));
    }
}

/// The class and the name of each.
fn keys(named: &[Named]) -> HashSet<(&str, &str)> {
    named.iter().map(Named::key).collect()
}

/// The line that declares variables with only those of them that are to `stay`; None: none is, or it declares none.
fn with_names(line: &str, stay: impl Fn(&str) -> bool) -> Option<String> {
    let code = code_lines(line).pop()?;
    let names = variables_in(&code);
    let kept: Vec<&str> = names.iter().map(String::as_str).filter(|name| stay(name)).collect();
    if kept.len() == names.len() {
        return (!kept.is_empty()).then(|| line.to_owned());
    }
    let (head, rest) = code.split_once(':')?;
    let start = head.find("var ")? + "var ".len();
    (!kept.is_empty()).then(|| format!("{}{} :{rest}", &head[..start], kept.join(", ")))
}

/// `made` with each variable of a class, and the value it starts with, once: two may have added the same one in different places,
/// and the first mod's stays. None: it is so, as far as the scripts it was made of (`from`) are.
fn variables_once<'a, I: Iterator<Item = &'a Parts>>(made: &str, from: impl Fn() -> I) -> Option<String> {
    let mut there = Parts::of(made);
    let twice = again(&there, |parts| &parts.variables, &from);
    for (at, name) in twice.iter().rev() {
        there.lines[*at] = with_names(&there.lines[*at], |other| other != name).unwrap_or_default();
    }
    let values = again(&there, |parts| &parts.values, &from);
    for (at, _) in values.iter().rev() {
        there.lines.remove(*at);
    }
    (!twice.is_empty() || !values.is_empty()).then(|| text(&there.lines))
}

/// The lines, with the name, that say once more what another line of `there` does, and none of the scripts in `from` twice: all
/// but the first mod's.
fn again<'a, I: Iterator<Item = &'a Parts>>(
    there: &Parts,
    of: fn(&Parts) -> &[Named],
    from: &impl Fn() -> I,
) -> Vec<(usize, String)> {
    let mut by: BTreeMap<(&str, &str), Vec<usize>> = BTreeMap::new();
    for one in of(there) {
        by.entry(one.key()).or_default().push(one.lines.start);
    }
    let count = |parts: &Parts, key: (&str, &str)| of(parts).iter().filter(|one| one.key() == key).count();
    by.retain(|key, all| all.len() > 1 && !from().any(|parts| count(parts, *key) > 1));
    let mut twice: Vec<(usize, String)> = Vec::new();
    for (key, all) in by {
        let whose = |at: &usize| {
            let is_it = |line: &String| plain(line) == plain(&there.lines[*at]);
            from().position(|parts| parts.lines.iter().any(is_it)).unwrap_or(usize::MAX)
        };
        let stays = all.iter().copied().min_by_key(whose);
        twice.extend(all.iter().filter(|at| Some(**at) != stays).map(|at| (*at, key.1.to_owned())));
    }
    twice.sort_unstable();
    twice
}

/// Puts the variables that `its` adds to the game's classes into `made`, at the top of each class, with their first values.
fn add_variables(made: &mut String, own: &Parts, its: &Parts) {
    let mut there = Parts::of(made);
    let (known, now) = (keys(&own.variables), keys(&there.variables));
    let lost = its.variables.iter().filter(|one| !known.contains(&one.key()) && !now.contains(&one.key()));
    let mut new: Vec<(usize, String)> = Vec::new();
    for one in lost {
        let (Some(block), Some(from)) = (there.block(&one.of), its.block(&one.of)) else { continue };
        let first = |line: &&String| given_a_value(line) == Some(one.name.as_str());
        // (of a line with several, only those that aren't there)
        let is_lost = |name: &str| {
            let key = (one.of.as_str(), name);
            !known.contains(&key) && !now.contains(&key)
        };
        let declared = its.lines[one.lines.clone()].iter().filter_map(|line| with_names(line, is_lost));
        for line in declared.chain(its.lines[from.lines.clone()].iter().filter(first).cloned()) {
            if !new.iter().any(|(at, other)| *at == block.opens + 1 && *other == line) {
                new.push((block.opens + 1, line));
            }
        }
    }
    if new.is_empty() {
        return;
    }
    new.sort_by_key(|(at, _)| *at);
    for (at, line) in new.into_iter().rev() {
        there.lines.insert(at, line);
    }
    *made = text(&there.lines);
}

/// Puts the functions that `its` adds to the game's script, or has otherwise than it, into `made`, beside those they are beside there.
fn add_functions(made: &mut String, own_parts: &Parts, its: &Parts) {
    let mut there = Parts::of(made);
    let mut new: Vec<(usize, &Named)> = Vec::new();
    let now = keys(&there.functions);
    let text_in = |parts: &Parts, one: &Named| plain(&parts.lines[one.lines.clone()].join("\n"));
    let known: HashMap<_, _> = own_parts.functions.iter().map(|one| (one.key(), one)).collect();
    for (at, one) in its.functions.iter().enumerate() {
        // (one that another mod's copy lacks comes back as the mod has it that changed it)
        let is_games = || known.get(&one.key()).is_some_and(|own| text_in(own_parts, own) == text_in(its, one));
        if now.contains(&one.key()) || is_games() {
            continue;
        }
        let find = |other: &Named| {
            let same = |f: &&Named| f.name == other.name && f.of == one.of && f.of == other.of;
            there.functions.iter().find(same).map(|function| function.lines.end)
        };
        let end =
            || if one.of.is_empty() { Some(there.lines.len()) } else { Some(there.block(&one.of)?.lines.end - 1) };
        if let Some(place) = its.functions[..at].iter().rev().find_map(find).or_else(end) {
            new.push((place, one));
        }
    }
    if new.is_empty() {
        return;
    }
    new.sort_by_key(|(place, _)| *place);
    for (place, one) in new.into_iter().rev() {
        let lines = its.lines[one.lines.clone()].iter().cloned();
        there.lines.splice(place..place, std::iter::once(String::new()).chain(lines));
    }
    *made = text(&there.lines);
}

/// What has another name in `new` than in `old`, both a script's lines: where a line differs in nothing but one word, and that
/// word is no name that `is_there` any more.
fn other_names(old: &[String], new: &[String], is_there: &dyn Fn(&str) -> bool) -> HashMap<String, String> {
    // (what stands in quotes is no name)
    let code = |lines: &[String]| code_lines(&lines.join("\n")).iter().map(|line| plain(line)).collect::<Vec<_>>();
    let (old, new) = (code(old), code(new));
    let refs = |lines: &[String]| lines.iter().map(|line| stroma_game_api::packed::hash(line)).collect::<Vec<u64>>();
    let mut found: HashMap<String, Option<String>> = HashMap::new();
    let (mut from, mut to) = (0, 0);
    let ends = std::iter::once((old.len(), new.len()));
    for (at, there) in matches(&refs(&old), &refs(&new)).into_iter().chain(ends) {
        if at - from == there - to {
            for (before, after) in old[from..at].iter().zip(&new[to..there]) {
                let Some((before, after)) = one_word(before, after) else { continue };
                if !is_there(before) {
                    let known = found.entry(before.to_owned()).or_insert_with(|| Some(after.to_owned()));
                    if known.as_deref() != Some(after) {
                        *known = None; // (one here, another there)
                    }
                }
            }
        }
        (from, to) = (at + 1, there + 1);
    }
    found.into_iter().filter_map(|(before, after)| Some((before, after?))).collect()
}

/// The line with other words where there are, but for what stands in quotes.
fn with_words<'a>(line: &str, other: impl Fn(&str) -> Option<&'a str>) -> String {
    let mut quote = None;
    let word = |word| {
        match (quote, word) {
            (None, "\"" | "'") => quote = Some(word),
            (Some(open), _) if open == word => quote = None,
            (None, _) => return other(word).unwrap_or(word).to_owned(),
            _ => {}
        }
        word.to_owned()
    };
    crate::merge::words(line).into_iter().map(word).collect()
}

/// The word that is another one in `after`, all else being the same.
fn one_word<'a>(before: &'a str, after: &'a str) -> Option<(&'a str, &'a str)> {
    let (before, after) = (crate::merge::words(before), crate::merge::words(after));
    let mut differ = before.iter().zip(&after).filter(|(a, b)| a != b);
    let first = differ.next().filter(|_| before.len() == after.len())?;
    let is_name = |word: &str| word.starts_with(|c: char| c.is_alphabetic() || c == '_');
    (differ.all(|other| other == first) && is_name(first.0) && is_name(first.1)).then_some((*first.0, *first.1))
}

/// `copy`, a mod's script made from `old`, with the parameters that the update to `new` gave another name called by it in the
/// lines that are the mod's own; and so with whatever else has another name now ([`other_names`]).
pub fn renamed(copy: &str, old: &str, new: &str, is_there: &dyn Fn(&str) -> bool) -> String {
    let (old, new, its) = (Parts::of(old), Parts::of(new), Parts::of(copy));
    let mut lines = its.lines.clone();
    let function = |parts: &Parts, one: &Named| {
        let there = parts.functions.iter().find(|other| other.of == one.of && other.name == one.name)?;
        Some(parts.lines[there.lines.clone()].to_vec())
    };
    let names = |lines: &[String]| parameters(&head_of(&lines.join("\n")));
    let others = other_names(&old.lines, &new.lines, is_there);
    if !others.is_empty() {
        for line in &mut lines {
            *line = with_words(line, |word| others.get(word).map(String::as_str));
        }
    }
    for one in &its.functions {
        let (Some(before), Some(after)) = (function(&old, one), function(&new, one)) else { continue };
        let (from, to) = (names(&before), names(&after));
        let is_in = |list: &[(String, String)], name: &str| list.iter().any(|(other, _)| other == name);
        let changes: Vec<(&str, &str)> = from
            .iter()
            .zip(&to)
            .filter(|(a, b)| a.1 == b.1 && a.0 != b.0 && !is_in(&to, &a.0) && !is_in(&from, &b.0))
            .map(|(a, b)| (a.0.as_str(), b.0.as_str()))
            .collect();
        if changes.is_empty() {
            continue;
        }
        let known: HashSet<String> = before.iter().map(|line| plain(line)).collect();
        for line in &mut lines[one.lines.clone()] {
            if !known.contains(&plain(line)) {
                *line = with_words(line, |word| changes.iter().find(|(from, _)| *from == word).map(|(_, to)| *to));
            }
        }
    }
    text(&lines)
}

#[cfg(test)]
mod tests {
    use super::*;

    const GAME: &str = "enum E\n{\n\tE_One, // the first\n\tE_Two,\n\tE_Size,\n\tE_Max = 100\n}\n\nclass A\n{\n\tvar a : int;\n\n\tfunction One()\n\t{\n\t}\n}\n";

    fn done(made: &str, mods: &[&str]) -> String {
        complete(made, GAME, mods, mods.last().unwrap()).0.replace("\r\n", "\n")
    }

    #[test]
    fn a_list_is_put_together_by_its_names() {
        let one = GAME.replace("\tE_Size,", "\tE_Size, E_Mine, //mod");
        let two = GAME.replace("\tE_Size,\n\tE_Max = 100\n", "\n");
        assert_eq!(
            done(&one, &[&one, &two]),
            GAME.replace(" // the first", "").replace("\tE_Size,\n\tE_Max = 100\n", "\tE_Mine,\n")
        );
        let three = GAME.replace("\tE_Two,", "\tE_Two,\n\tE_Three = 7,");
        let both = done(&one, &[&one, &three]);
        assert!(both.contains("\tE_Two,\n\tE_Three = 7,\n\tE_Size,\n\tE_Mine,\n\tE_Max = 100,\n}"), "{both}");
        assert_eq!(complete(&one, GAME, &[&one], GAME), (one.clone(), vec![]), "it is as it should be");
    }

    #[test]
    fn a_variable_is_there_once() {
        // (both add one to the same line)
        let (one, two) = (GAME.replace("var a : int", "var a, x : int"), GAME.replace("var a : int", "var a, y : int"));
        let made = done(&one, &[&one, &two]);
        assert!(made.contains("{\n\tvar y : int;\n\tvar a, x : int;\n"), "{made}");
        // (both add the same one, in different places)
        let twice = GAME.replace("\tvar a : int;\n", "\tvar x : int;\n\tvar a : int;\n\tprivate var x, z : int;\n");
        let one = GAME.replace("\tvar a : int;\n", "\tvar x : int;\n\tvar a : int;\n");
        assert_eq!(
            done(&twice, &[&one, &one]),
            one.replace("var a : int;\n", "var a : int;\n\tprivate var z : int;\n")
        );
    }

    #[test]
    fn a_class_is_there_once() {
        let class = "class B\n{\n\tvar z : int;\n}\n";
        let its = GAME.to_owned() + class;
        let twice = its.clone() + "class B\n{\n\tvar z : int;\n\tvar y : int;\n}\n" + class;
        let made = complete(&twice, &its, &[&its], &its).0.replace("\r\n", "\n");
        assert_eq!(made, GAME.to_owned() + "class B\n{\n\tvar z : int;\n\tvar y : int;\n}\n");
    }

    #[test]
    fn a_function_is_there_once() {
        // (the mod brings one that the update has too, with other parameters)
        let its =
            GAME.replace("\tvar a : int;\n", "\tvar a : int;\n\tfunction New( b : int )\n\t{\n\t\tMine();\n\t}\n");
        let new = GAME.replace("\t}\n}\n", "\t}\n\tfunction New( c, b : int )\n\t{\n\t}\n}\n");
        let both = its.replace("\t}\n}\n", "\t}\n\tfunction New( c, b : int )\n\t{\n\t}\n}\n");
        let made = complete(&both, GAME, &[&its], &new).0.replace("\r\n", "\n");
        assert_eq!(made, new);
        // (with the same ones the mod's stays)
        let new = new.replace("( c, b : int )", "( c : int )");
        let both = both.replace("( c, b : int )", "( c : int )");
        assert_eq!(complete(&both, GAME, &[&its], &new).0.replace("\r\n", "\n"), its);
    }

    #[test]
    fn what_is_added_is_there() {
        let its = GAME
            .replace("\tvar a : int;\n", "\tprivate var b, c : float;\n\tdefault b = 1;\n\tvar a : int;\n")
            .replace(
                "\tfunction One()\n\t{\n\t}\n",
                "\tfunction One()\n\t{\n\t}\n\tfunction Two()\n\t{\n\t\tb = 2;\n\t}\n",
            )
            + "function All() {}\nclass B\n{\n\tvar z : int;\n}\n";
        let made = done(GAME, &[GAME, &its]);
        for (what, count) in [
            ("{\n\tprivate var b, c : float;\n\tdefault b = 1;\n\tvar a", 1),
            ("\t}\n\n\tfunction Two()\n\t{\n\t\tb = 2;\n\t}\n}\n", 1),
            ("function All() {}", 1),
            ("class B\n{\n\tvar z : int;\n}\n", 1),
        ] {
            assert_eq!(made.matches(what).count(), count, "{what} in {made}");
        }
        assert_eq!(done(&its, &[&its]), its);
        // (a mod's copy from before the game had it all)
        let old =
            GAME.replace("\tE_Two,\n", "").replace("\tvar a : int;\n", "").replace("\tfunction One()\n\t{\n\t}\n", "");
        let made = complete(&old, GAME, &[&old], GAME).0.replace("\r\n", "\n");
        for what in ["\tE_One,\n\tE_Two,\n\tE_Size,\n", "{\n\tvar a : int;\n", "\tfunction One()\n\t{\n\t}\n}\n"] {
            assert!(made.contains(what), "{what} in {made}");
        }
        // (and what another mod made of it comes back so)
        let its = GAME.replace("One()\n\t{\n", "One()\n\t{\n\t\tMine();\n");
        let made = complete(&old, GAME, &[&old, &its], GAME).0.replace("\r\n", "\n");
        assert!(made.contains("\tfunction One()\n\t{\n\t\tMine();\n\t}\n}\n"), "{made}");
    }

    #[test]
    fn a_functions_variables_come_first() {
        let with = |lines: &str| GAME.replace("\t{\n\t}\n", &format!("\t{{\n{lines}\t}}\n"));
        let made = with("\t\tvar a : int;\n\n\t\tDo(\n\t\t\ta );\n\t\tvar b, c : int; // the update's\n\t\tMore();\n");
        let good = with("\t\tvar a : int;\n\n\t\tvar b, c : int; // the update's\n\t\tDo(\n\t\t\ta );\n\t\tMore();\n");
        assert_eq!((done(&made, &[&made]), done(&good, &[&good])), (good.clone(), good));
    }

    #[test]
    fn a_mods_lines_follow_a_new_name() {
        let old = "class A\n{\n\tfunction F( s, kind : int, on : bool )\n\t{\n\t\tUse( kind );\n\t}\n}\n";
        let new = old.replace("kind", "level").replace("on : bool", "on : bool, optional f : bool");
        let copy = old.replace("\t\tUse( kind );\n", "\t\tUse( kind );\n\t\tmine = kind;\n");
        let now = renamed(&copy, old, &new, &|_| true).replace("\r\n", "\n");
        assert_eq!(now, copy.replace("mine = kind", "mine = level"));
        assert_eq!(
            renamed(&copy, old, &old.replace("kind : int", "level : float"), &|_| true).replace("\r\n", "\n"),
            copy
        );
        // (a text that the update changed is no name)
        let (old_text, new_text) = (old.replace("kind );", "'foo' );"), old.replace("kind );", "'bar' );"));
        let copy_text = old_text.replace("}\n}", "\tUse( 'foo' );\n\t}\n}");
        assert_eq!(renamed(&copy_text, &old_text, &new_text, &|_| false).replace("\r\n", "\n"), copy_text);
        // (a type)
        let new = old.replace(": int", ": number");
        let copy = old.replace("\t\tUse(", "\t\tvar mine : int;\n\t\tUse(");
        let now = renamed(&copy, old, &new, &|name| name != "int").replace("\r\n", "\n");
        assert_eq!(now, copy.replace(": int", ": number"));
    }
}
