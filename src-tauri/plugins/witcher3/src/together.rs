//! What a merged script is looked through for though it holds together: two mods' functions or variables of one name, of which only
//! one stays, and calls that nobody means as they are now ([`Remark`]).

use std::collections::BTreeMap;
use std::ops::RangeInclusive;

use crate::functions::{called, code_lines, functions, head_of, Function, Key};
use crate::merge::{plain, Clash, Remark};
use crate::whole::{Named, Parts};

/// The functions, variables and first values that several `mods` add to the script `game` under one name, each with something else in it: `made`
/// has the one whose mod is named first.
pub(crate) fn two_of_a_name(made: &str, game: &str, mods: &[&str]) -> Vec<Clash> {
    let (own, made) = (Parts::of(game), Parts::of(made));
    let theirs: Vec<Parts> = mods.iter().map(|text| Parts::of(text)).collect();
    let mut all = Vec::new();
    let kinds: [fn(&Parts) -> &[Named]; 3] =
        [|parts| &parts.functions, |parts| &parts.variables, |parts| &parts.values];
    for of in kinds {
        // (each mod with its lines)
        type Versions = Vec<(usize, Vec<String>)>;
        let mut added: BTreeMap<(&str, &str), Versions> = BTreeMap::new();
        for (at, its) in theirs.iter().enumerate() {
            for one in of(its).iter().filter(|one| !of(&own).iter().any(|other| other.key() == one.key())) {
                added.entry(one.key()).or_default().push((at, lines_of(its, one)));
            }
        }
        for (key, mut versions) in added {
            let now = of(&made).iter().find(|one| one.key() == key).map(|one| lines_of(&made, one));
            // (the one that is used first)
            versions.sort_by_key(|(_, lines)| Some(lines) != now.as_ref());
            let first = versions[0].1.clone();
            let is_first = versions[0].0;
            let differ: Versions =
                versions.into_iter().filter(|(at, lines)| *at == is_first || *lines != first).collect();
            if differ.len() < 2 {
                continue;
            }
            let everywhere = |line: &String| differ.iter().all(|(_, lines)| lines.contains(line));
            let told = |lines: &Vec<String>| {
                let its: Vec<&str> = lines.iter().filter(|line| !everywhere(line)).map(String::as_str).collect();
                its.join("\n")
            };
            // (it has no line in the game's script: that of its class, or the last one)
            let line = own.block(key.0).map_or(own.lines.len(), |block| block.lines.start + 1);
            let mods = differ.iter().map(|(at, lines)| (*at, told(lines))).collect();
            let line = line.max(1);
            all.push(Clash { line, function: Some(key.1.to_owned()), mods, own: line - 1..line - 1 });
        }
    }
    all
}

/// The code of `one`, without what stands between its words.
fn lines_of(parts: &Parts, one: &Named) -> Vec<String> {
    let code = code_lines(&parts.lines[one.lines.clone()].join("\n"));
    code.iter().map(|line| plain(line)).filter(|line| !line.is_empty()).collect()
}

/// A script's function.
struct Body {
    key: Key,
    code: String,
    /// The lines that do nothing but call something, as they are written.
    calls: Vec<String>,
}

fn bodies(text: &str) -> Vec<Body> {
    let (code, lines) = (code_lines(text), text.lines().collect::<Vec<_>>());
    // (the code alone has nothing between its quotes)
    let is_call = |code: &str| code.ends_with(';') && !code.contains('=') && called(code).len() == 1;
    let body = |one: Function| Body {
        code: code[one.lines.clone()].join("\n"),
        calls: one.lines.filter(|at| is_call(&plain(&code[*at]))).map(|at| plain(lines[at])).collect(),
        key: one.key,
    };
    functions(text).into_iter().map(body).collect()
}

/// What of the script `made` from the `mods`' copies of `game` none of them means so.
pub(crate) fn remarks(made: &str, game: &str, mods: &[&str]) -> Vec<Remark> {
    let (own, made) = (bodies(game), bodies(made));
    let theirs: Vec<_> = mods.iter().map(|text| bodies(text)).collect();
    let mut all = Vec::new();
    for one in &made {
        let is_only_one = made.iter().filter(|other| other.key.1 == one.key.1).count() == 1;
        let Some(before) = find(&own, &one.key) else { continue };
        let (was, now) = (wants(&before.code), wants(&one.code));
        if is_only_one && was != now {
            let by = theirs.iter().position(|its| find(its, &one.key).is_some_and(|its| wants(&its.code) == now));
            all.extend(by.and_then(|by| lost_call(&one.key.1, by, &now, &made, &theirs)));
        }
        all.extend(twice(one, before, &theirs));
    }
    all
}

fn find<'a>(bodies: &'a [Body], key: &Key) -> Option<&'a Body> {
    bodies.iter().find(|one| one.key == *key)
}

/// How many values a function takes, from its code: those that may be left out make it a range.
fn wants(function: &str) -> RangeInclusive<usize> {
    let head = head_of(function);
    let list = head.split_once('(').map_or("", |(_, rest)| rest.rsplit_once(')').map_or(rest, |(list, _)| list));
    let (mut least, mut most, mut may) = (0, 0, false);
    for part in list.split(',').map(str::trim).filter(|part| !part.is_empty()) {
        may |= part.starts_with("optional ");
        most += 1;
        least += usize::from(!may);
        // (`optional a, b : int`: both may)
        may &= !part.contains(':');
    }
    least..=most
}

/// A call of the function `name` in `made` with fewer or more values than it takes `now`, as the mod `by` has it: by which mod.
/// Only one by its name alone: another class may have one of the same name.
fn lost_call(
    name: &str,
    by: usize,
    now: &RangeInclusive<usize>,
    made: &[Body],
    theirs: &[Vec<Body>],
) -> Option<Remark> {
    let gets =
        made.iter().flat_map(|one| calls(&one.code, name)).map(|(_, gets)| gets).find(|gets| !now.contains(gets))?;
    let has = |its: &[Body]| its.iter().any(|one| calls(&one.code, name).iter().any(|(_, other)| *other == gets));
    // (the one that adds it; one of the game's own lines that is back is in every other mod)
    let called_by = (0..theirs.len()).filter(|&at| at != by).find(|&at| has(&theirs[at]))?;
    let wants = if gets < *now.start() { *now.start() } else { *now.end() };
    Some(Remark::Call { function: name.to_owned(), changed_by: by, called_by, wants, gets })
}

/// The calls of `name` in the `code` of a function, but for one on another thing (`a.Name()`): where, and with how many values.
fn calls(code: &str, name: &str) -> Vec<(usize, usize)> {
    let body = code.find('{').unwrap_or(code.len());
    let is_part = |c: char| c.is_alphanumeric() || c == '_';
    let mut all = Vec::new();
    for (at, _) in code.match_indices(name).filter(|(at, _)| *at > body) {
        let before = code[..at].trim_end_matches("this.");
        let after = code[at + name.len()..].trim_start();
        if !before.ends_with(|c: char| is_part(c) || c == '.') && after.starts_with('(') {
            all.extend(values(after).map(|count| (at, count)));
        }
    }
    all
}

/// How many values the brackets that `text` starts with have in them; None: they don't close.
fn values(text: &str) -> Option<usize> {
    let (mut deep, mut commas, mut any) = (0, 0, false);
    for c in text.chars() {
        match c {
            '(' | '[' => deep += 1,
            ')' | ']' => deep -= 1,
            ',' if deep == 1 => commas += 1,
            _ => {}
        }
        if deep == 0 {
            return Some(if any { commas + 1 } else { 0 });
        }
        any |= deep > 1 || !c.is_whitespace() && c != '(';
    }
    None
}

/// The calls that several mods add to a function, each somewhere else: `now` has them more often than any of them does.
fn twice(now: &Body, before: &Body, theirs: &[Vec<Body>]) -> Vec<Remark> {
    let count = |lines: &[String], line: &String| lines.iter().filter(|other| *other == line).count();
    let each: Vec<&[String]> =
        theirs.iter().map(|its| find(its, &now.key).map_or(&[][..], |its| its.calls.as_slice())).collect();
    let is_more = |line: &&String| each.iter().all(|its| count(its, line) < count(&now.calls, line));
    let mut found: Vec<&String> =
        now.calls.iter().filter(|line| !before.calls.contains(line)).filter(is_more).collect();
    found.sort_unstable();
    found.dedup();
    let by = |line: &String| (0..each.len()).filter(|at| each[*at].contains(line)).collect::<Vec<_>>();
    // (one that was put together from several is in none of them)
    let told = found.into_iter().map(|line| (line, by(line))).filter(|(_, mods)| mods.len() > 1);
    let mut by_mods: BTreeMap<Vec<usize>, Vec<String>> = BTreeMap::new();
    for (line, mods) in told {
        by_mods.entry(mods).or_default().push(line.clone());
    }
    by_mods.into_iter().map(|(mods, calls)| Remark::Twice { function: now.key.1.clone(), calls, mods }).collect()
}
