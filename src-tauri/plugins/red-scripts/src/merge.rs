//! Several mods' copies of one of the game's scripts made into one: what each changed of the game's own is found, and all of
//! it goes in.
//!
//! Lines are compared without what stands between their words, as authors' editors change that. Changes that share no line
//! of the game's all go in. Those that do are put together word by word; where that contradicts too, the mod that the game
//! would load first has it, and the place is told ([`Clash`]). What several mods add at one place all goes in, but once
//! where one brings what another does.
//!
//! Whatever a mod adds goes in, also where its lines aren't used ([`crate::whole`]).
//!
//! What came of it has to hold together ([`crate::functions`]): braces in pairs, each local variable declared, and once. A
//! function in which it doesn't is used whole, as the first mod has it; where that isn't enough, every changed function is, in the
//! game's own script; and where that isn't either, the first mod's script.

use std::collections::HashMap;
use std::hash::Hash;
use std::ops::Range;

use stroma_game_api::{ClashSide, Settled};

use crate::by_words::by_words;
use crate::functions::{
    code_lines, depth, function_at, functions, head_of, in_comments, text_of_function, Function, Key,
};
use crate::together::{remarks, two_of_a_name};
use crate::whole::complete;

/// One change of a mod: the game's lines `at` become `to`.
#[derive(Debug, Clone, PartialEq, Eq)]
struct Hunk {
    at: Range<usize>,
    to: Vec<String>,
}

/// A place where mods' changes contradict each other: whose is used.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Clash {
    /// The game's line it starts at, from 1; 0: the whole script.
    pub line: usize,
    /// The function it is in.
    pub function: Option<String>,
    /// The mods that differ there, by their place in what was given, each with its lines; the first one's are used.
    pub mods: Vec<(usize, String)>,
    /// The game's lines it is about.
    pub(crate) own: Range<usize>,
}

/// What came of it.
#[derive(Clone, Default)]
pub struct Merged {
    /// The one script.
    pub text: String,
    /// Where the mods contradict each other.
    pub clashes: Vec<Clash>,
    /// What there is to know of it besides: nobody's lines are left out for these.
    pub remarks: Vec<Remark>,
    /// How many of each mod's changes are in it, beside those it loses at the clashes.
    pub used: Vec<usize>,
}

impl Merged {
    /// Nothing that was put together: the first of the `mods` wins with its whole file.
    pub fn whole(mods: Vec<(usize, String)>) -> Self {
        Self { clashes: vec![Clash { line: 0, function: None, mods, own: 0..0 }], ..Self::default() }
    }

    /// The clashes as the user is told them, each with one mod that loses; `file`: the game's, `side`: whose the copies are.
    pub fn for_user(&self, file: &str, side: impl Fn(usize) -> ClashSide) -> Vec<stroma_game_api::Clash> {
        let mut all = Vec::new();
        for clash in &self.clashes {
            let place = |name: &String| format!("{name}, line {}", clash.line);
            let at = clash.function.as_ref().map_or_else(|| format!("line {}", clash.line), place);
            let Some(((first, gets), others)) = clash.mods.split_first() else { continue };
            for (other, instead) in others {
                let (won, lost) = (side(*first), side(*other));
                if won.order == lost.order {
                    continue; // (one mod's own folders)
                }
                all.push(stroma_game_api::Clash {
                    file: file.to_owned(),
                    at: (clash.line > 0).then(|| at.clone()),
                    gets: gets.clone(),
                    instead: instead.clone(),
                    settled: if won.order > lost.order { Settled::Later } else { Settled::First },
                    lost,
                    won,
                    used: self.used.get(*other).copied(),
                });
            }
        }
        all
    }
}

/// Something in a merged script that no mod means so, though each one's lines are all there. The mods by their place in what
/// was given.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Remark {
    /// One mod gave a function other parameters, and another one calls it as it was.
    Call {
        /// The function.
        function: String,
        /// The mod whose parameters it has now.
        changed_by: usize,
        /// The one that calls it.
        called_by: usize,
        /// How many values it takes, at least or at most.
        wants: usize,
        /// How many it is called with.
        gets: usize,
    },
    /// Several mods add the same call to a function, at different places.
    Twice {
        /// The function it is in.
        function: String,
        /// The lines.
        calls: Vec<String>,
        /// The mods that add it.
        mods: Vec<usize>,
    },
}

impl Remark {
    /// What the user is told of it, in a merged `script` in which every mod's lines are; `of`: a mod's name.
    pub fn told<'a>(&self, script: &str, of: impl Fn(usize) -> &'a str) -> String {
        let script = script.rsplit('\\').next().unwrap_or(script);
        let values = |count: usize| if count == 1 { "1 value".to_owned() } else { format!("{count} values") };
        match self {
            Self::Call { function, changed_by, called_by, wants, gets } => format!(
                "{} and {} don't go together in {script}: {function} takes {} with the first one, and the second one calls it \
                 with {gets}. The game may not start with these scripts; if so, turn one of the two off.",
                of(*changed_by),
                of(*called_by),
                values(*wants)
            ),
            Self::Twice { function, calls, mods } => {
                let names: Vec<&str> = mods.iter().map(|at| of(*at)).collect();
                format!(
                    "{} each add {} to {function} in {script}, in different places. Both are used, so it runs twice there.",
                    names.join(" and "),
                    calls.iter().map(|call| call.trim_end_matches(';')).collect::<Vec<_>>().join(", ")
                )
            }
        }
    }
}

/// A line as it is compared: what stands between its words doesn't count.
pub fn plain(line: &str) -> String {
    line.split_whitespace().collect::<Vec<_>>().join(" ")
}

/// Which items of `old` and `new` are the same, in order: first what is there once in both (such lines don't match by
/// accident), then what lies between by the longest common run.
pub fn matches<T: Copy + Eq + Hash>(old: &[T], new: &[T]) -> Vec<(usize, usize)> {
    let mut found = Vec::new();
    let mut todo = vec![(0..old.len(), 0..new.len())];
    while let Some((mut a, mut b)) = todo.pop() {
        while !a.is_empty() && !b.is_empty() && old[a.start] == new[b.start] {
            found.push((a.start, b.start));
            a.start += 1;
            b.start += 1;
        }
        while !a.is_empty() && !b.is_empty() && old[a.end - 1] == new[b.end - 1] {
            a.end -= 1;
            b.end -= 1;
            found.push((a.end, b.end));
        }
        if a.is_empty() || b.is_empty() {
            continue;
        }
        let anchors = unique(old, new, &a, &b);
        if anchors.is_empty() {
            longest(old, new, &a, &b, &mut found);
            continue;
        }
        let (mut from_a, mut from_b) = (a.start, b.start);
        for (at_a, at_b) in anchors {
            found.push((at_a, at_b));
            todo.push((from_a..at_a, from_b..at_b));
            (from_a, from_b) = (at_a + 1, at_b + 1);
        }
        todo.push((from_a..a.end, from_b..b.end));
    }
    found.sort_unstable();
    found
}

/// Items that are once in both, those of them that keep their order (the most there are).
fn unique<T: Copy + Eq + Hash>(old: &[T], new: &[T], a: &Range<usize>, b: &Range<usize>) -> Vec<(usize, usize)> {
    let mut seen: HashMap<T, (usize, usize, usize, usize)> = HashMap::new();
    for at in a.clone() {
        let one = seen.entry(old[at]).or_default();
        *one = (one.0 + 1, at, one.2, one.3);
    }
    for at in b.clone() {
        if let Some(one) = seen.get_mut(&new[at]) {
            *one = (one.0, one.1, one.2 + 1, at);
        }
    }
    let mut pairs: Vec<(usize, usize)> =
        seen.into_values().filter(|one| one.0 == 1 && one.2 == 1).map(|one| (one.1, one.3)).collect();
    pairs.sort_unstable();
    // (the longest rising run of the second ones)
    let (mut piles, mut before): (Vec<usize>, Vec<Option<usize>>) = (Vec::new(), vec![None; pairs.len()]);
    for (at, pair) in pairs.iter().enumerate() {
        let pile = piles.partition_point(|top| pairs[*top].1 < pair.1);
        before[at] = pile.checked_sub(1).map(|under| piles[under]);
        if pile == piles.len() {
            piles.push(at);
        } else {
            piles[pile] = at;
        }
    }
    let mut run = Vec::new();
    let mut at = piles.last().copied();
    while let Some(now) = at {
        run.push(pairs[now]);
        at = before[now];
    }
    run.reverse();
    run
}

/// The longest common run of a small stretch; a large one without any item of its own is taken as another altogether.
fn longest<T: Eq>(old: &[T], new: &[T], a: &Range<usize>, b: &Range<usize>, found: &mut Vec<(usize, usize)>) {
    let (rows, columns) = (a.len(), b.len());
    if rows * columns > 4_000_000 {
        return;
    }
    let mut table = vec![0_u32; (rows + 1) * (columns + 1)];
    let at = |row: usize, column: usize| row * (columns + 1) + column;
    for row in (0..rows).rev() {
        for column in (0..columns).rev() {
            table[at(row, column)] = if old[a.start + row] == new[b.start + column] {
                table[at(row + 1, column + 1)] + 1
            } else {
                table[at(row + 1, column)].max(table[at(row, column + 1)])
            };
        }
    }
    let (mut row, mut column) = (0, 0);
    while row < rows && column < columns {
        if old[a.start + row] == new[b.start + column] {
            found.push((a.start + row, b.start + column));
            row += 1;
            column += 1;
        } else if table[at(row + 1, column)] >= table[at(row, column + 1)] {
            row += 1;
        } else {
            column += 1;
        }
    }
}

/// Which parts of `old` are other ones in `new`, and those.
pub(crate) fn changed(old: &[&str], new: &[&str]) -> Vec<(Range<usize>, Range<usize>)> {
    parts_between(&matches(old, new), old.len(), new.len())
}

/// What lies between the `same` items of two lists, `old` and `new` long.
fn parts_between(same: &[(usize, usize)], old: usize, new: usize) -> Vec<(Range<usize>, Range<usize>)> {
    let mut all = Vec::new();
    let (mut from, mut to) = (0, 0);
    for &(at, there) in same.iter().chain(&[(old, new)]) {
        if at > from || there > to {
            all.push((from..at, to..there));
        }
        (from, to) = (at + 1, there + 1);
    }
    all
}

/// Whether two changes are about the same place: they share a line of the game's, or one adds inside what the other takes.
/// (One that adds right beside what the other changes doesn't meet it.)
fn meet(one: &Range<usize>, other: &Range<usize>) -> bool {
    one.is_empty() && one == other
        || one.start < other.end && other.start < one.end
        || one.is_empty() && other.start < one.start && one.start < other.end
        || other.is_empty() && one.start < other.start && other.start < one.end
}

/// Which mod's version of a function is used where the mods' changes don't go together.
pub trait Judge {
    /// Whether a function still has something of an earlier version of the game's that is there no more, by its text.
    fn is_stale(&self, _function: &str) -> bool {
        false
    }

    /// Whether a function can be used so, by its text; where the first mod's can't, the next one's is.
    fn fits(&self, _function: &str) -> bool {
        true
    }
}

/// The mods' order decides.
struct First;
impl Judge for First {}

/// `mods`: each one's copy of `game`, the one that wins first.
pub fn merge(game: &str, mods: &[&str]) -> Merged {
    let own: Vec<&str> = game.lines().collect();
    let all = changes(&own, mods, Kind::Script);
    let mut made = merge_changes(game, mods, &all, game, &First);
    for clash in two_of_a_name(&made.text, game, mods) {
        // (told already where both stand at one place)
        let is_told = |other: &Clash| {
            other.mods.iter().any(|(_, lines)| clash.mods.iter().any(|(_, its)| !its.is_empty() && lines.contains(its)))
        };
        if !made.clashes.iter().any(is_told) {
            made.clashes.push(clash);
        }
    }
    made.clashes.sort_by_key(|clash| clash.line);
    made.remarks = remarks(&made.text, game, mods);
    made.used = used(&all, &made.clashes, mods.len());
    made
}

/// How many of `all` the changes are used of each mod: those that no clash it loses is about.
fn used(all: &[(usize, Hunk)], clashes: &[Clash], mods: usize) -> Vec<usize> {
    let mut used = vec![0; mods];
    for (by, hunk) in all {
        let is_lost = |clash: &Clash| {
            // (one of a name has no lines of the game's: it is in what the mod adds)
            let adds = || {
                clash
                    .function
                    .as_ref()
                    .is_some_and(|name| hunk.to.iter().any(|line| words(line).contains(&name.as_str())))
            };
            let loses = clash.mods.iter().skip(1).any(|(at, _)| at == by);
            loses && (clash.line == 0 || meet(&clash.own, &hunk.at) || clash.own.is_empty() && adds())
        };
        used[*by] += usize::from(!clashes.iter().any(is_lost));
    }
    used
}

/// [`merge`] for a file that is no script, line by line; None: what came of it isn't `sound`.
pub fn merge_lines(game: &str, mods: &[&str], sound: impl Fn(&str) -> bool) -> Option<Merged> {
    let own: Vec<&str> = game.lines().collect();
    // (each line stands for itself: two that are changed one below the other are two changes)
    let mut all: Vec<(usize, Hunk)> = Vec::new();
    for (by, hunk) in changes(&own, mods, Kind::Lines) {
        let first = |line: &str| {
            words(line.trim_start_matches(|c: char| !c.is_alphanumeric())).first().map(|word| (*word).to_owned())
        };
        let same = |(at, to): (usize, &String)| first(own[at]) == first(to);
        if hunk.at.len() == hunk.to.len() && hunk.at.clone().zip(&hunk.to).all(same) {
            all.extend(hunk.at.zip(hunk.to).map(|(at, to)| (by, Hunk { at: at..at + 1, to: vec![to] })));
        } else {
            all.push((by, hunk));
        }
    }
    all.sort_by_key(|(at, hunk)| (hunk.at.start, hunk.at.end, *at));
    let mut made = put(&own, all.clone(), Kind::Lines);
    made.used = used(&all, &made.clashes, mods.len());
    for clash in &mut made.clashes {
        clash.function = None;
    }
    sound(&made.text).then_some(made)
}

/// What the lines are that are put together.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Kind {
    Script,
    /// Each stands for itself.
    Lines,
}

/// What each mod changes of the game's lines `own`, by their places. A script's lines that it makes a comment are changed too.
fn changes(own: &[&str], mods: &[&str], kind: Kind) -> Vec<(usize, Hunk)> {
    let own_silent = if kind == Kind::Script { in_comments(own) } else { Vec::new() };
    let own_plain: Vec<String> = own.iter().map(|line| plain(line)).collect();
    let own_refs: Vec<&str> = own_plain.iter().map(String::as_str).collect();
    let mut all: Vec<(usize, Hunk)> = Vec::new();
    for (at, text) in mods.iter().enumerate() {
        let lines: Vec<&str> = text.lines().collect();
        let plains: Vec<String> = lines.iter().map(|line| plain(line)).collect();
        let refs: Vec<&str> = plains.iter().map(String::as_str).collect();
        let same = matches(&own_refs, &refs);
        let mut parts = parts_between(&same, own.len(), lines.len());
        if kind == Kind::Script {
            let silent = in_comments(&lines);
            let made_silent = same.iter().filter(|(old, new)| own_silent[*old] != silent[*new]);
            join(&mut parts, made_silent.map(|&(old, new)| (old..old + 1, new..new + 1)).collect());
        }
        let hunk = |(at, there): (Range<usize>, Range<usize>)| Hunk {
            at,
            to: lines[there].iter().map(|line| (*line).to_owned()).collect(),
        };
        all.extend(parts.into_iter().map(|part| (at, hunk(part))));
    }
    all.sort_by_key(|(at, hunk)| (hunk.at.start, hunk.at.end, *at));
    all
}

/// Puts `more` among the changed `parts`, as one with those they touch: a comment's signs with all that is in it.
fn join(parts: &mut Vec<(Range<usize>, Range<usize>)>, more: Vec<(Range<usize>, Range<usize>)>) {
    if more.is_empty() {
        return;
    }
    let mut all: Vec<_> =
        parts.drain(..).map(|part| (part, false)).chain(more.into_iter().map(|part| (part, true))).collect();
    all.sort_by_key(|((at, there), _)| (at.start, there.start));
    let mut joined = false;
    for ((at, there), joins) in all {
        let last = parts.last_mut().filter(|(last, new)| last.end == at.start && new.end == there.start);
        if let Some(last) = last.filter(|_| joins || joined) {
            (last.0.end, last.1.end) = (at.end, there.end);
            joined = true;
        } else {
            parts.push((at, there));
            joined = joins;
        }
    }
}

/// [`merge`], with a judge for the functions in which the mods' changes don't go together; `installed`: the game's script as it
/// is now, whose parts all stay.
pub fn merge_by(game: &str, mods: &[&str], installed: &str, judge: &dyn Judge) -> Merged {
    let own: Vec<&str> = game.lines().collect();
    merge_changes(game, mods, &changes(&own, mods, Kind::Script), installed, judge)
}

/// How often more functions are taken whole until the script holds together.
const ROUNDS: usize = 8;

/// [`merge_by`], with `all` that the mods change.
fn merge_changes(game: &str, mods: &[&str], all: &[(usize, Hunk)], installed: &str, judge: &dyn Judge) -> Merged {
    let own: Vec<&str> = game.lines().collect();
    let made = put(&own, all.to_vec(), Kind::Script);
    let texts: Vec<&str> = std::iter::once(game).chain(mods.iter().copied()).collect();
    let (sound, mut broken) = check(&made.text, &texts);
    let functions = functions(game);
    let of_line = |line: usize| functions.iter().find(|function| function.lines.contains(&(line - 1)));
    let contested: Vec<&Key> =
        made.clashes.iter().filter_map(|clash| of_line(clash.line)).map(|function| &function.key).collect();
    let lines: Vec<&str> = made.text.lines().collect();
    let is_whole = |function: &Function| {
        let text = lines[function.lines.clone()].join("\n");
        judge.is_stale(&text) || contested.contains(&&function.key) && (!sound || !judge.fits(&text))
    };
    broken.extend(crate::functions::functions(&made.text).into_iter().filter(is_whole).map(|function| function.key));
    if sound && broken.is_empty() {
        return finished(made, game, mods, installed);
    }
    // (each function that is used whole, with the mods that change it, the one whose it is first)
    let within =
        |hunk: &Hunk, of: &Range<usize>| hunk.at.start < of.end && of.start < hunk.at.end.max(hunk.at.start + 1);
    let given = |broken: &[Key]| {
        let mut given: Vec<(&Function, Vec<usize>)> = Vec::new();
        for function in functions.iter().filter(|function| broken.contains(&function.key)) {
            let mut by: Vec<usize> =
                all.iter().filter(|(_, hunk)| within(hunk, &function.lines)).map(|(by, _)| *by).collect();
            by.sort_unstable();
            by.dedup();
            if by.len() > 1 {
                let of = |text: &str| text_of_function(text, &function.key);
                first_that_fits(&mut by, of(game).as_deref(), |at| of(mods[at]), judge);
                given.push((function, by));
            }
        }
        given
    };
    // (one that ends too early or too late hides others further on: those are found once it is whole)
    let mut round = 0;
    let (given, again) = loop {
        let given = given(&broken);
        let mut left = all.to_vec();
        left.retain(|(by, hunk)| !given.iter().any(|(function, has)| *by != has[0] && within(hunk, &function.lines)));
        let mut again = put(&own, left, Kind::Script);
        again.text = with_functions(&again.text, given.iter().map(|(function, by)| (&function.key, mods[by[0]])));
        let (sound, more) = check(&again.text, &texts);
        if sound {
            break (given, again);
        }
        round += 1;
        let known = broken.len();
        broken.extend(more.into_iter().filter(|key| !broken.contains(key)).collect::<Vec<_>>());
        if broken.len() > known && round < ROUNDS {
            continue;
        }
        if let Some(made) = by_functions(game, mods, installed, judge) {
            return made;
        }
        let mods_there = (0..mods.len()).map(|at| (at, String::new())).collect();
        let whole = Clash { line: 0, function: None, mods: mods_there, own: 0..own.len() };
        return Merged { text: mods[0].to_owned(), clashes: vec![whole], ..Merged::default() };
    };
    let changes: Vec<Vec<(usize, String)>> = given
        .iter()
        .map(|(function, by)| {
            let its = |at: &usize| (*at, told(&own, mods[*at], function));
            let text = |at: usize| text_of_function(mods[at], &function.key).unwrap_or_default();
            let first = text(by[0]);
            let differs = |at: &&usize| **at == by[0] || !same_text(&first, &text(**at));
            by.iter().filter(differs).map(its).collect()
        })
        .collect();
    let mut clashes = again.clashes;
    // (where they all have the same there is nothing to tell)
    let contested = given.iter().zip(changes).filter(|(_, mods)| mods.len() > 1);
    clashes.extend(contested.map(|((function, _), mods)| Clash {
        line: function.lines.start + 1,
        function: Some(function.key.1.clone()),
        mods,
        own: function.lines.clone(),
    }));
    clashes.sort_by_key(|clash| clash.line);
    finished(Merged { text: again.text, clashes, ..Merged::default() }, game, mods, installed)
}

/// The script `made` with each of these functions as the script beside it has it, to the letter.
fn with_functions<'a>(made: &str, whole: impl Iterator<Item = (&'a Key, &'a str)>) -> String {
    let mut lines: Vec<String> = made.lines().map(str::to_owned).collect();
    let mut places: Vec<(Range<usize>, String)> = Vec::new();
    let there = functions(made);
    for (key, text) in whole {
        let place = there.iter().find(|function| function.key == *key).map(|function| function.lines.clone());
        places.extend(place.zip(text_of_function(text, key)));
    }
    places.sort_by_key(|(lines, _)| lines.start);
    for (place, text) in places.into_iter().rev() {
        lines.splice(place, text.lines().map(str::to_owned));
    }
    lines.join("\r\n") + "\r\n"
}

/// Puts the mod whose version of a function is used first in `by`; `own`: the game's, `of`: a mod's.
fn first_that_fits(by: &mut [usize], own: Option<&str>, of: impl Fn(usize) -> Option<String>, judge: &dyn Judge) {
    // (other places call it as the one that changed its head has it)
    let own = own.map(head_of);
    let other = |at: &usize| of(*at).is_some_and(|its| Some(head_of(&its)) != own);
    if let Some(first) = by.iter().position(other) {
        by.rotate_left(first);
    }
    if of(by[0]).is_some_and(|text| !judge.fits(&text)) {
        by.rotate_left(1);
    }
}

/// The start of a line that stands for a function ([`Skeleton`]).
const FUNCTION: char = '\u{2}';

/// A script with one line in place of each function.
struct Skeleton {
    lines: Vec<String>,
    /// Where each line is in the script.
    places: Vec<usize>,
    functions: HashMap<Key, String>,
}

impl Skeleton {
    fn of(text: &str) -> Self {
        let its: Vec<&str> = text.lines().collect();
        let mut made = Self { lines: Vec::new(), places: Vec::new(), functions: HashMap::new() };
        let mut done = 0;
        for function in functions(text) {
            let between = done..function.lines.start.max(done);
            made.lines.extend(its[between.clone()].iter().map(|line| (*line).to_owned()));
            made.places.extend(between);
            made.lines.push(Self::line(&function.key));
            made.places.push(function.lines.start);
            done = function.lines.end;
            made.functions.entry(function.key).or_insert_with(|| its[function.lines].join("\n"));
        }
        made.lines.extend(its[done..].iter().map(|line| (*line).to_owned()));
        made.places.extend(done..its.len());
        made
    }

    fn line((class, name): &Key) -> String {
        format!("{FUNCTION}{class}{FUNCTION}{name}")
    }

    fn key(line: &str) -> Option<Key> {
        let (class, name) = line.strip_prefix(FUNCTION)?.split_once(FUNCTION)?;
        Some((class.to_owned(), name.to_owned()))
    }
}

/// The script with each function that a mod changed as that mod has it, whole, and what lies outside of them line by line:
/// where the changes don't go together otherwise. None: it doesn't hold together so either.
fn by_functions(game: &str, mods: &[&str], installed: &str, judge: &dyn Judge) -> Option<Merged> {
    let (own, theirs) = (Skeleton::of(game), mods.iter().map(|text| Skeleton::of(text)).collect::<Vec<_>>());
    let own_lines: Vec<&str> = own.lines.iter().map(String::as_str).collect();
    let its_lines: Vec<String> = theirs.iter().map(|its| its.lines.join("\n")).collect();
    let its_lines: Vec<&str> = its_lines.iter().map(String::as_str).collect();
    let game_lines: Vec<&str> = game.lines().collect();
    let frame = put(&own_lines, changes(&own_lines, &its_lines, Kind::Script), Kind::Script);
    let mut clashes: Vec<Clash> = frame
        .clashes
        .into_iter()
        .map(|clash| {
            let at = |line: usize| own.places.get(line).copied().unwrap_or(game_lines.len());
            let lines = at(clash.own.start)..at(clash.own.end);
            Clash { line: own.places.get(clash.line - 1).map_or(1, |at| at + 1), function: None, own: lines, ..clash }
        })
        .collect();
    let (places, mut lines) = (functions(game), Vec::new());
    for line in frame.text.lines() {
        let Some(key) = Skeleton::key(line) else {
            lines.push(line.to_owned());
            continue;
        };
        let before = own.functions.get(&key).map(String::as_str);
        let is_changed = |at: &usize| match (theirs[*at].functions.get(&key), before) {
            (Some(its), Some(before)) => !same_text(its, before),
            (its, _) => its.is_some(),
        };
        let mut by: Vec<usize> = (0..mods.len()).filter(is_changed).collect();
        if by.len() > 1 && !by.iter().all(|at| same_text(&theirs[*at].functions[&key], &theirs[by[0]].functions[&key]))
        {
            first_that_fits(&mut by, before, |at| theirs[at].functions.get(&key).cloned(), judge);
            if let Some(place) = places.iter().find(|place| place.key == key) {
                let differs = |at: &&usize| {
                    **at == by[0] || !same_text(&theirs[**at].functions[&key], &theirs[by[0]].functions[&key])
                };
                let changes = by.iter().filter(differs);
                let changes = changes.map(|at| (*at, told(&game_lines, mods[*at], place))).collect();
                let own = place.lines.clone();
                clashes.push(Clash { line: own.start + 1, function: Some(key.1.clone()), mods: changes, own });
            }
        }
        let text = by.first().map(|at| theirs[*at].functions[&key].as_str()).or(before);
        lines.extend(text.unwrap_or_default().lines().map(str::to_owned));
    }
    clashes.sort_by_key(|clash| clash.line);
    let made =
        finished(Merged { text: lines.join("\r\n") + "\r\n", clashes, ..Merged::default() }, game, mods, installed);
    let texts: Vec<&str> = mods.iter().copied().chain([game, installed]).collect();
    check(&made.text, &texts).0.then_some(made)
}

/// `made` with all that the mods add ([`complete`]), unless it doesn't hold together so.
fn finished(made: Merged, game: &str, mods: &[&str], installed: &str) -> Merged {
    let (text, lists) = complete(&made.text, game, mods, installed);
    if depth(&text) != depth(&made.text) {
        return made;
    }
    // (in a list nothing is contested any more)
    let settled = |clash: &Clash| lists.iter().any(|lines| lines.contains(&(clash.line.saturating_sub(1))));
    let clashes = made.clashes.into_iter().filter(|clash| !settled(clash)).collect();
    Merged { text, clashes, ..Merged::default() }
}

/// What the script `text` has in `function` that the game's hasn't, for the user.
fn told(own: &[&str], text: &str, function: &Function) -> String {
    let own: Vec<String> = own[function.lines.clone()].iter().map(|line| plain(line)).collect();
    let its = text_of_function(text, &function.key).unwrap_or_default();
    let new: Vec<String> = its.lines().filter(|line| !own.contains(&plain(line))).map(str::to_owned).collect();
    shown(&new)
}

/// Whether the script `made` holds together as far as the `texts` it came from do, and the functions in which it doesn't.
fn check(made: &str, texts: &[&str]) -> (bool, Vec<Key>) {
    let mut broken = crate::functions::broken(made, texts);
    broken.extend(crate::functions::out_of_place(made, texts));
    let sound = broken.is_empty() && (depth(made) == 0 || texts.iter().any(|text| depth(text) != 0));
    (sound, broken)
}

/// The game's lines with the mods' changes in, `all` by their places.
fn put(own: &[&str], all: Vec<(usize, Hunk)>, kind: Kind) -> Merged {
    let (mut lines, mut clashes, mut done) = (Vec::new(), Vec::new(), 0);
    let mut all = all.into_iter().peekable();
    while let Some(first) = all.next() {
        let mut span = first.1.at.clone();
        let mut group = vec![first];
        let mut is_torn = false;
        while let Some(next) = all.next_if(|next| {
            let tears = kind == Kind::Script && group.iter().any(|one| tears(one, next));
            is_torn |= tears;
            tears || meet(&span, &next.1.at)
        }) {
            span = span.start.min(next.1.at.start)..span.end.max(next.1.at.end);
            group.push(next);
        }
        lines.extend(own[done..span.start.max(done)].iter().map(|line| (*line).to_owned()));
        let (made, clash) = settle(own, &span, &group, kind, is_torn);
        lines.extend(made);
        if let Some(mods) = clash {
            clashes.push(Clash {
                line: span.start + 1,
                function: function_at(own, span.start),
                mods,
                own: span.clone(),
            });
        }
        done = done.max(span.end);
    }
    lines.extend(own[done..].iter().map(|line| (*line).to_owned()));
    Merged { text: lines.join("\r\n") + "\r\n", clashes, ..Merged::default() }
}

/// Whether a mod puts an `if` (or `else`, `for`, `while`) without braces before a line of the game's, and another one makes that line
/// something else than one other line: it would guard another thing then.
fn tears((by, one): &(usize, Hunk), (other_by, other): &(usize, Hunk)) -> bool {
    by != other_by
        && one.at.end == other.at.start
        && !other.at.is_empty()
        && other.at.len() != other.to.len()
        && ends_open(&code_lines(&one.to.join("\n")).join("\n"))
}

/// Whether the code ends with an `if`, `else`, `for` or `while` that what comes next belongs to.
fn ends_open(code: &str) -> bool {
    let (mut deep, mut from) = (0, 0);
    for (at, c) in code.char_indices() {
        match c {
            '(' => deep += 1,
            ')' => deep -= 1,
            ';' | '{' | '}' if deep == 0 => from = at + 1,
            _ => {}
        }
    }
    let last = &code[from..];
    let first = words(last).into_iter().find(|word| !word.trim().is_empty());
    deep == 0
        && (first == Some("else") || last.trim_end().ends_with(')') && matches!(first, Some("if" | "for" | "while")))
}

/// Where lines that a mod adds belong among what others add at the same place: what closes a block comes first, what opens one,
/// or is an `if` for the game's next line, last. None: it does both.
fn rank(lines: &[String]) -> Option<u8> {
    let code = code_lines(&lines.join("\n")).join("\n");
    let (mut deep, mut least) = (0, 0);
    for c in code.chars() {
        deep += i64::from(c == '{') - i64::from(c == '}');
        least = least.min(deep);
    }
    match (least < 0, deep > least || ends_open(&code)) {
        (true, true) => None,
        (true, false) => Some(0),
        (false, true) => Some(2),
        (false, false) => Some(1),
    }
}

/// What the game's lines `span` become, by the changes in `group`; and the mods that contradict each other there. `is_torn`:
/// they do in any case ([`tears`]).
fn settle(
    own: &[&str],
    span: &Range<usize>,
    group: &[(usize, Hunk)],
    kind: Kind,
    is_torn: bool,
) -> (Vec<String>, Option<Vec<(usize, String)>>) {
    // each mod's whole version of the lines; and those that another has too
    let mut versions: Vec<(usize, Vec<String>)> = Vec::new();
    let mut again: Vec<(usize, Vec<String>)> = Vec::new();
    let mut mods: Vec<usize> = group.iter().map(|(at, _)| *at).collect();
    mods.sort_unstable();
    mods.dedup();
    for at in mods {
        let (mut lines, mut done) = (Vec::new(), span.start);
        for (_, hunk) in group.iter().filter(|(by, _)| *by == at) {
            lines.extend(own[done..hunk.at.start].iter().map(|line| (*line).to_owned()));
            lines.extend(hunk.to.iter().cloned());
            done = hunk.at.end;
        }
        lines.extend(own[done..span.end].iter().map(|line| (*line).to_owned()));
        let known = versions.iter().any(|(_, other)| same_lines(other, &lines));
        if known { &mut again } else { &mut versions }.push((at, lines));
    }
    if let [(_, only)] = &versions[..] {
        return (only.clone(), None);
    }
    if span.is_empty() {
        return added(&versions, &again, kind);
    }
    if !is_torn {
        if let Some(words) = by_words(&own[span.clone()], &versions, kind == Kind::Script) {
            return (words, None);
        }
    }
    let losing = versions[1..].iter().chain(again.iter().filter(|(_, lines)| !same_lines(lines, &versions[0].1)));
    let mut losing: Vec<(usize, String)> = losing.map(|(at, lines)| (*at, shown(lines))).collect();
    losing.sort_by_key(|(at, _)| *at);
    let first = (versions[0].0, shown(&versions[0].1));
    (versions[0].1.clone(), Some(std::iter::once(first).chain(losing).collect()))
}

/// Whether two stretches say the same, however they are moved in and spaced.
fn same_lines(one: &[String], other: &[String]) -> bool {
    same(one.iter().map(String::as_str), other.iter().map(String::as_str))
}

/// Whether two texts say the same, line by line, but for empty lines.
fn same_text(one: &str, other: &str) -> bool {
    same(one.lines(), other.lines())
}

fn same<'a>(one: impl Iterator<Item = &'a str>, other: impl Iterator<Item = &'a str>) -> bool {
    let said = |line: &String| !line.is_empty();
    one.map(plain).filter(said).eq(other.map(plain).filter(said))
}

/// What several mods add at one place: all of it, unless one brings what another does too. `again`: what further mods add that
/// is in `versions` already.
fn added(
    versions: &[(usize, Vec<String>)],
    again: &[(usize, Vec<String>)],
    kind: Kind,
) -> (Vec<String>, Option<Vec<(usize, String)>>) {
    // (braces and empty lines are everywhere)
    let telling = |lines: &[String]| -> Vec<String> {
        lines.iter().map(|line| plain(line)).filter(|line| line.chars().any(char::is_alphanumeric)).collect()
    };
    let mut kept: Vec<&(usize, Vec<String>)> = Vec::new();
    for one in versions {
        let its = telling(&one.1);
        let within = |inner: &[String], outer: &[String]| outer.windows(inner.len().max(1)).any(|run| run == inner);
        if kept.iter().any(|other| within(&its, &telling(&other.1))) {
            continue;
        }
        kept.retain(|other| !within(&telling(&other.1), &its));
        kept.push(one);
    }
    let shares = |one: &Vec<String>, other: &Vec<String>| {
        let (one, other) = (telling(one), telling(other));
        one.iter().filter(|line| other.contains(line)).count() * 2 > one.len().min(other.len())
    };
    let alike = kept.iter().enumerate().any(|(at, one)| kept[at + 1..].iter().any(|other| shares(&one.1, &other.1)));
    let ranks: Vec<Option<u8>> = kept.iter().map(|(_, lines)| rank(lines)).collect();
    let is_open = |(_, lines): &&(usize, Vec<String>)| ends_open(&code_lines(&lines.join("\n")).join("\n"));
    let mixed = kind == Kind::Script
        && kept.len() > 1
        && (ranks.contains(&None) || kept.iter().filter(|one| is_open(one)).count() > 1);
    if alike || mixed {
        let (first, first_lines) = (kept[0].0, telling(&kept[0].1));
        let has = |lines: &[String]| first_lines.windows(lines.len().max(1)).any(|run| run == lines);
        let losing = versions.iter().chain(again).filter(|(at, lines)| *at != first && !has(&telling(lines)));
        let mut losing: Vec<(usize, String)> = losing.map(|(at, lines)| (*at, shown(lines))).collect();
        losing.sort_by_key(|(at, _)| *at);
        let mods = std::iter::once((first, shown(&kept[0].1))).chain(losing).collect();
        return (kept[0].1.clone(), Some(mods));
    }
    if kind == Kind::Script {
        kept.sort_by_key(|(_, lines)| rank(lines));
    }
    (kept.into_iter().flat_map(|(_, lines)| lines.clone()).collect(), None)
}

/// Lines as the user is shown them.
fn shown(lines: &[String]) -> String {
    let is_shown = |line: &String| !line.is_empty() && !line.starts_with(FUNCTION);
    lines.iter().map(|line| plain(line)).filter(is_shown).collect::<Vec<_>>().join("\n")
}

/// `text` in words, signs and what stands between them.
pub(crate) fn words(text: &str) -> Vec<&str> {
    let kind = |c: char| {
        if c.is_alphanumeric() || c == '_' {
            0
        } else if c.is_whitespace() {
            1
        } else {
            2
        }
    };
    let mut all = Vec::new();
    let mut from = 0;
    let mut last = None;
    for (at, c) in text.char_indices() {
        if last.is_some_and(|last| last != kind(c) || last == 2) {
            all.push(&text[from..at]);
            from = at;
        }
        last = Some(kind(c));
    }
    if from < text.len() {
        all.push(&text[from..]);
    }
    all
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn what_a_merge_leaves_open_is_told_by_the_mods_names() {
        let of = |at: usize| ["Harder Fights", "Easy Stamina"][at];
        let call = Remark::Call { function: "Heal".to_owned(), changed_by: 0, called_by: 1, wants: 2, gets: 1 };
        assert_eq!(
            call.told(r"game\player\a.ws", of),
            "Harder Fights and Easy Stamina don't go together in a.ws: Heal takes 2 values with the first one, and the second \
             one calls it with 1. The game may not start with these scripts; if so, turn one of the two off."
        );
        let twice =
            Remark::Twice { function: "One".to_owned(), calls: vec!["CountHit();".to_owned()], mods: vec![0, 1] };
        assert!(twice
            .told("a.ws", of)
            .starts_with("Harder Fights and Easy Stamina each add CountHit() to One in a.ws"));
    }

    const GAME: &str = "class A\n{\n\tfunction One()\n\t{\n\t\tx = 1;\n\t\ty = 2;\n\t}\n\n\tevent Two( a : int )\n\t{\n\t\tCall( a, 3 );\n\t}\n}\n";

    /// Where they contradict each other: the function, and the mods.
    type Clashing = Vec<(Option<String>, Vec<usize>)>;

    fn merged(mods: &[String]) -> (String, Clashing) {
        let made = merge(GAME, &mods.iter().map(String::as_str).collect::<Vec<_>>());
        let clashes = made.clashes.into_iter().map(|c| (c.function, c.mods.into_iter().map(|(at, _)| at).collect()));
        (made.text.replace("\r\n", "\n"), clashes.collect())
    }

    #[test]
    fn changes_at_different_places_all_go_in() {
        let one = GAME.replace("x = 1;", "x = 10;").replace('\n', "\r\n");
        let two = GAME.replace("\t\ty = 2;\n", "").replace("\tevent", "    event");
        let three = GAME.replace("Call( a, 3 );", "Call( a, 3 );\n\t\tMore();");
        let all = GAME.replace("x = 1;", "x = 10;").replace("\t\ty = 2;\n", "").replace("3 );", "3 );\n\t\tMore();");
        assert_eq!(merged(&[one.clone(), two.clone(), three.clone()]), (all.clone(), vec![]));
        assert_eq!(merged(&[three, two, one]), (all, vec![]), "whatever their order");
        assert_eq!(merged(&[GAME.to_owned()]), (GAME.to_owned(), vec![]));
    }

    #[test]
    fn changes_on_one_line_go_in_word_by_word_or_the_first_mod_has_it() {
        let (one, two) = (GAME.replace("Call( a", "Call( b"), GAME.replace("3 );", "4 );"));
        assert_eq!(merged(&[one.clone(), two]), (GAME.replace("Call( a, 3 );", "Call( b, 4 );"), vec![]));
        let other = GAME.replace("Call( a", "Call( c");
        let clash = |first: &String, second: &String| merged(&[first.clone(), second.clone()]);
        assert_eq!(clash(&one, &other), (one.clone(), vec![(Some("Two".into()), vec![0, 1])]));
        assert_eq!(clash(&other, &one), (other.clone(), vec![(Some("Two".into()), vec![0, 1])]));
        assert_eq!(clash(&one, &one), (one.clone(), vec![]), "the same change");
    }

    #[test]
    fn what_is_added_at_one_place_goes_in_once() {
        let with = |lines: &str| GAME.replace("\t\ty = 2;\n", &format!("\t\ty = 2;\n{lines}"));
        let (one, two) = (with("\t\tOne();\n"), with("\t\tTwo();\n"));
        assert_eq!(merged(&[one.clone(), two.clone()]), (with("\t\tOne();\n\t\tTwo();\n"), vec![]));
        let both = with("\t\tOne();\n\t\tTwo();\n");
        assert_eq!(merged(&[one.clone(), both.clone()]), (both.clone(), vec![]), "one is in the other");
        // (a line like the one before it is still a line)
        let block = with("\t\tif( a )\n\t\t{\n\t\t\tOne();\n\t\t}\n");
        assert_eq!(merged(&[block.clone(), GAME.to_owned()]), (block, vec![]));
        let doubled = GAME.replace("\t}\n}\n", "\t}\n}\n}\n");
        assert_eq!(merged(std::slice::from_ref(&doubled)).0, doubled);
        // (nearly the same block, by two mods)
        let like = |last: &str| with(&format!("\t\tFirst();\n\t\tSecond();\n\t\t{last}();\n"));
        assert_eq!(merged(&[like("A"), like("B")]), (like("A"), vec![(Some("One".into()), vec![0, 1])]));
    }

    #[test]
    fn braces_stay_in_pairs() {
        // (one mod puts a block around the call, the other makes that call another one and opens a block before it)
        let one = GAME.replace("\t\tCall( a, 3 );\n", "\t\tif( a ) { Call( a, 3 ); }\n");
        let two = GAME.replace("\t\tCall( a, 3 );\n", "\t\twhile( b ) {\n\t\t\tCall( a, 4 );\n\t\t}\n");
        for (first, second) in [(&one, &two), (&two, &one)] {
            let made = merge(GAME, &[first, second]);
            assert_eq!(depth(&made.text), 0, "{}", made.text);
        }
    }

    #[test]
    fn a_function_keeps_its_variables() {
        // (one mod renames a variable, the other uses it by its old name in a line that both change)
        let game =
            GAME.replace("\t\tx = 1;\n\t\ty = 2;\n", "\t\tvar a : int;\n\t\tx = 1;\n\n\t\ta = 2;\n\t\tUse( a );\n");
        let one = game.replace("a = 2;", "a = 5;");
        let two = game.replace("var a", "var b").replace("a = 2;", "b = 7;").replace("Use( a )", "Use( b )");
        let two = two.replace("Call( a", "Call( c");
        let made = merge(&game, &[&one, &two]);
        assert_eq!(made.text.replace("\r\n", "\n"), one.replace("Call( a", "Call( c"), "One is the first mod's");
        assert_eq!(made.clashes.iter().map(|c| c.function.as_deref()).collect::<Vec<_>>(), [Some("One")]);
        // (both add a variable of one name, in two places)
        let first = game.replace("\t\tvar a : int;\n", "\t\tvar i : int;\n\t\tvar a : int;\n");
        let second = game.replace("\t\tvar a : int;\n", "\t\tvar a : int;\n\t\tvar i : float;\n");
        let made = merge(&game, &[&first, &second]);
        assert_eq!(made.text.replace("\r\n", "\n"), first);
        assert_eq!(made.clashes[0].mods, [(0, "var i : int;".to_owned()), (1, "var i : float;".to_owned())]);
    }

    #[test]
    fn functions_put_together_whole_leave_nothing_out() {
        let game = GAME.replace("{\n\tfunction One", "{\n\tvar w : int;\n\tdefault w = 60;\n\tfunction One");
        let one = game.replace("w = 60", "w = 600").replace("x = 1", "x = 5");
        let two = game.replace("Call( a, 3 )", "Call( a, 4 )");
        let made = by_functions(&game, &[&one, &two], &game, &First).unwrap();
        assert_eq!(made.text.replace("\r\n", "\n"), one.replace("Call( a, 3 )", "Call( a, 4 )"));
        assert_eq!(made.clashes, []);
        let two = two.replace("w = 60", "w = 70").replace("x = 1", "x = 7");
        let made = by_functions(&game, &[&one, &two], &game, &First).unwrap();
        let told: Vec<_> = made.clashes.iter().map(|clash| (clash.line, clash.function.as_deref())).collect();
        assert_eq!(told, [(4, None), (5, Some("One"))]);
    }
}
