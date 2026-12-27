//! Several mods' copies of one of the game's scripts made into one: what each changed of the game's own is found, and all of
//! it goes in.
//!
//! Lines are compared without what stands between their words, as authors' editors change that. Changes that share no line
//! of the game's all go in. Those that do are put together word by word; where that contradicts too, the mod that the game
//! would load first has it, and the place is told ([`Clash`]). What several mods add at one place all goes in, but once
//! where one brings what another does.
//!
//! What came of it has to have its braces in pairs, as the copies have. Where it hasn't, the changes of a function that
//! contradict each other don't go together at all: the first mod's version of that function is used, and where that isn't
//! enough either, its version of the script.

use std::collections::HashMap;
use std::hash::Hash;
use std::ops::Range;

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
}

/// What came of it.
pub struct Merged {
    /// The one script.
    pub text: String,
    /// Where the mods contradict each other.
    pub clashes: Vec<Clash>,
}

/// A line as it is compared: what stands between its words doesn't count.
pub(crate) fn plain(line: &str) -> String {
    line.split_whitespace().collect::<Vec<_>>().join(" ")
}

/// Which items of `old` and `new` are the same, in order: first what is there once in both (such lines don't match by
/// accident), then what lies between by the longest common run.
pub(crate) fn matches<T: Copy + Eq + Hash>(old: &[T], new: &[T]) -> Vec<(usize, usize)> {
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

/// What turns `old` into `new`.
fn hunks(old: &[&str], new: &[&str], show: &[&str]) -> Vec<Hunk> {
    let mut all = Vec::new();
    let (mut from, mut to) = (0, 0);
    let end = std::iter::once((old.len(), new.len()));
    for (at, there) in matches(old, new).into_iter().chain(end) {
        if at > from || there > to {
            all.push(Hunk { at: from..at, to: show[to..there].iter().map(|line| (*line).to_owned()).collect() });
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

/// `mods`: each one's copy of `game`, the one that wins first.
pub fn merge(game: &str, mods: &[&str]) -> Merged {
    let own: Vec<&str> = game.lines().collect();
    let own_plain: Vec<String> = own.iter().map(|line| plain(line)).collect();
    let own_refs: Vec<&str> = own_plain.iter().map(String::as_str).collect();
    let mut all: Vec<(usize, Hunk)> = Vec::new();
    for (at, text) in mods.iter().enumerate() {
        let lines: Vec<&str> = text.lines().collect();
        let plains: Vec<String> = lines.iter().map(|line| plain(line)).collect();
        let refs: Vec<&str> = plains.iter().map(String::as_str).collect();
        all.extend(hunks(&own_refs, &refs, &lines).into_iter().map(|hunk| (at, hunk)));
    }
    all.sort_by_key(|(at, hunk)| (hunk.at.start, hunk.at.end, *at));
    let made = put(&own, all.clone());
    if depth(&made.text) == 0 || mods.iter().any(|text| depth(text) != 0) {
        return made;
    }
    // (each function whose changes don't fit together, with the mod that has it)
    let mut given: Vec<(Range<usize>, usize)> = Vec::new();
    for clash in &made.clashes {
        let function = function_around(&own, clash.line - 1);
        if !given.iter().any(|(other, _)| *other == function) {
            given.push((function, clash.mods[0].0));
        }
    }
    all.retain(|(by, hunk)| {
        let within = |of: &Range<usize>| hunk.at.start < of.end && of.start < hunk.at.end.max(hunk.at.start + 1);
        !given.iter().any(|(function, has)| by != has && within(function))
    });
    let again = put(&own, all);
    if depth(&again.text) == 0 {
        let clashes = made.clashes.into_iter().chain(again.clashes).collect();
        return Merged { text: again.text, clashes };
    }
    let whole = Clash { line: 0, function: None, mods: (0..mods.len()).map(|at| (at, String::new())).collect() };
    Merged { text: mods[0].to_owned(), clashes: vec![whole] }
}

/// The game's lines with the mods' changes in, `all` by their places.
fn put(own: &[&str], all: Vec<(usize, Hunk)>) -> Merged {
    let (mut lines, mut clashes, mut done) = (Vec::new(), Vec::new(), 0);
    let mut all = all.into_iter().peekable();
    while let Some(first) = all.next() {
        let mut span = first.1.at.clone();
        let mut group = vec![first];
        while let Some(next) = all.next_if(|(_, next)| meet(&span, &next.at)) {
            span = span.start.min(next.1.at.start)..span.end.max(next.1.at.end);
            group.push(next);
        }
        lines.extend(own[done..span.start.max(done)].iter().map(|line| (*line).to_owned()));
        let (made, clash) = settle(own, &span, &group);
        lines.extend(made);
        if let Some(mods) = clash {
            clashes.push(Clash { line: span.start + 1, function: function_at(own, span.start), mods });
        }
        done = done.max(span.end);
    }
    lines.extend(own[done..].iter().map(|line| (*line).to_owned()));
    Merged { text: lines.join("\r\n") + "\r\n", clashes }
}

/// What the game's lines `span` become, by the changes in `group`; and the mods that contradict each other there.
fn settle(own: &[&str], span: &Range<usize>, group: &[(usize, Hunk)]) -> (Vec<String>, Option<Vec<(usize, String)>>) {
    // each mod's whole version of the lines
    let mut versions: Vec<(usize, Vec<String>)> = Vec::new();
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
        let same = |other: &[String]| other.iter().map(|l| plain(l)).eq(lines.iter().map(|l| plain(l)));
        if !versions.iter().any(|(_, other)| same(other)) {
            versions.push((at, lines));
        }
    }
    if let [(_, only)] = &versions[..] {
        return (only.clone(), None);
    }
    if span.is_empty() {
        return added(&versions);
    }
    if let Some(words) = by_words(&own[span.clone()], &versions) {
        return (words, None);
    }
    (versions[0].1.clone(), Some(versions.iter().map(|(at, lines)| (*at, shown(lines))).collect()))
}

/// What several mods add at one place: all of it, unless one brings what another does too.
fn added(versions: &[(usize, Vec<String>)]) -> (Vec<String>, Option<Vec<(usize, String)>>) {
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
    if alike {
        return (kept[0].1.clone(), Some(kept.iter().map(|(at, lines)| (*at, shown(lines))).collect()));
    }
    (kept.into_iter().flat_map(|(_, lines)| lines.clone()).collect(), None)
}

/// Lines as the user is shown them.
fn shown(lines: &[String]) -> String {
    lines.iter().map(|line| plain(line)).filter(|line| !line.is_empty()).collect::<Vec<_>>().join("\n")
}

/// The changes put together word by word; None when they contradict each other there too.
fn by_words(own: &[&str], versions: &[(usize, Vec<String>)]) -> Option<Vec<String>> {
    let old_text = own.join("\n");
    let old = words(&old_text);
    let mut all: Vec<Hunk> = Vec::new();
    for (_, lines) in versions {
        let text = lines.join("\n");
        let new = words(&text);
        for hunk in hunks(&old, &new, &new) {
            // (beside each other counts here: words that touch belong together)
            let near = |other: &Hunk| hunk.at.start <= other.at.end && other.at.start <= hunk.at.end;
            if all.contains(&hunk) {
                continue;
            }
            if all.iter().any(near) {
                return None;
            }
            all.push(hunk);
        }
    }
    all.sort_by_key(|hunk| hunk.at.start);
    let (mut text, mut done) = (String::new(), 0);
    for hunk in all {
        text.extend(old[done..hunk.at.start].iter().copied());
        text.extend(hunk.to);
        done = hunk.at.end;
    }
    text.extend(old[done..].iter().copied());
    Some(text.lines().map(str::to_owned).collect())
}

/// `text` in words, signs and what stands between them.
fn words(text: &str) -> Vec<&str> {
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

/// The function that starts in this line.
fn function_in(line: &str) -> Option<&str> {
    let code = line.split("//").next().unwrap_or_default();
    let mut words = code.split(|c: char| !c.is_alphanumeric() && c != '_').filter(|word| !word.is_empty());
    words.find(|word| ["function", "event"].contains(word)).and_then(|_| words.next())
}

/// The function the game's line `at` is in.
fn function_at(own: &[&str], at: usize) -> Option<String> {
    own[..own.len().min(at + 1)].iter().rev().find_map(|line| function_in(line)).map(str::to_owned)
}

/// The lines of the function that `at` is in: up to the next one.
fn function_around(own: &[&str], at: usize) -> Range<usize> {
    let starts = |line: &usize| function_in(own[*line]).is_some();
    let start = (0..own.len().min(at + 1)).rev().find(starts).unwrap_or(0);
    start..(at + 1..own.len()).find(starts).unwrap_or(own.len())
}

/// How many braces of the script stay open (fewer than 0: too many close), those in comments and texts aside.
pub(crate) fn depth(text: &str) -> i64 {
    let (mut open, mut rest) = (0, text);
    while let Some(at) = rest.find(['{', '}', '"', '/', '\'']) {
        let after = &rest[at + 1..];
        let past = |end: &str| after.find(end).map_or("", |to| &after[to + end.len()..]);
        rest = match rest.as_bytes()[at] {
            b'/' if after.starts_with('/') => past("\n"),
            b'/' if after.starts_with('*') => past("*/"),
            b'"' => past("\""),
            b'\'' => past("'"),
            brace => {
                open += i64::from(brace == b'{') - i64::from(brace == b'}');
                after
            }
        };
    }
    open
}

/// A script's text: the game's are UTF-8, those of its earlier versions UTF-16.
pub fn text_of(bytes: &[u8]) -> String {
    match bytes {
        [0xFF, 0xFE, rest @ ..] => {
            let units: Vec<u16> = rest.as_chunks::<2>().0.iter().map(|two| u16::from_le_bytes(*two)).collect();
            String::from_utf16_lossy(&units)
        }
        [0xEF, 0xBB, 0xBF, rest @ ..] => String::from_utf8_lossy(rest).into_owned(),
        // (an old editor's: every byte a letter)
        _ => std::str::from_utf8(bytes)
            .map_or_else(|_| bytes.iter().map(|&byte| char::from(byte)).collect(), str::to_owned),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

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
        assert_eq!(depth("{ // }\n \"}\" /* } */ '}' }"), 0);
        // (one mod puts a block around the call, the other makes that call another one and opens a block before it)
        let one = GAME.replace("\t\tCall( a, 3 );\n", "\t\tif( a ) { Call( a, 3 ); }\n");
        let two = GAME.replace("\t\tCall( a, 3 );\n", "\t\twhile( b ) {\n\t\t\tCall( a, 4 );\n\t\t}\n");
        for (first, second) in [(&one, &two), (&two, &one)] {
            let made = merge(GAME, &[first, second]);
            assert_eq!(depth(&made.text), 0, "{}", made.text);
        }
        let own: Vec<&str> = GAME.lines().collect();
        assert_eq!(function_around(&own, 4), 2..8);
        assert_eq!(function_around(&own, 10), 8..13);
    }

    #[test]
    fn a_script_is_read_in_the_encodings_there_are() {
        let utf16: Vec<u8> =
            [0xFF, 0xFE].into_iter().chain("a\u{e9}".encode_utf16().flat_map(u16::to_le_bytes)).collect();
        for bytes in [&utf16[..], "a\u{e9}".as_bytes(), b"\xEF\xBB\xBFa\xC3\xA9", b"a\xE9"] {
            assert_eq!(text_of(bytes), "a\u{e9}");
        }
    }
}
