//! Lines that several mods change, put together word by word: where each changes other words of a line, all of it goes in.
//!
//! What would come out as nobody meant it is a contradiction instead: a number and the sign before it are one value, a change
//! in what another mod made a comment does nothing, and brackets have to stay in pairs.

use std::ops::Range;

use crate::functions::comments;
use crate::merge::{changed, words};

/// The changes of the `versions` of the lines `own` put together; None when they contradict each other. `script`: the lines are
/// code.
pub(crate) fn by_words(own: &[&str], versions: &[(usize, Vec<String>)], script: bool) -> Option<Vec<String>> {
    /// The words `at` become `to`, which is code in the mod's own version.
    struct Change {
        at: Range<usize>,
        to: String,
        is_code: bool,
    }
    let old_text = own.join("\n");
    let old = pieces(&old_text);
    let old_silent = if script { comments(&old_text) } else { Vec::new() };
    let mut all: Vec<Change> = Vec::new();
    let texts: Vec<String> = versions.iter().map(|(_, lines)| lines.join("\n")).collect();
    for text in &texts {
        let (new, silent) = (pieces(text), if script { comments(text) } else { Vec::new() });
        for (at, there) in changed(&old, &new) {
            let to = new[there.clone()].concat();
            if all.iter().any(|other| other.at == at && other.to == to) {
                continue;
            }
            if all.iter().any(|other| touch(&old, &at, &other.at)) {
                return None;
            }
            let from: usize = new[..there.start].iter().map(|piece| piece.len()).sum();
            // (words that are only taken out leave nothing to see but the place)
            let is_code = if to.trim().is_empty() {
                let start = old[..at.start].iter().map(|piece| piece.len()).sum();
                is_seen(&old[at.clone()].concat(), start, &old_silent) && !is_within(text, from, &silent)
            } else {
                is_seen(&to, from, &silent)
            };
            all.push(Change { at, to, is_code });
        }
    }
    all.sort_by_key(|change| change.at.start);
    let (mut text, mut done, mut placed) = (String::new(), 0, Vec::new());
    for change in all {
        text.extend(old[done..change.at.start].iter().copied());
        if change.is_code {
            placed.push(text.len());
        }
        text.push_str(&change.to);
        if change.is_code {
            placed.push(text.len());
        }
        done = change.at.end;
    }
    text.extend(old[done..].iter().copied());
    if script {
        let silent = comments(&text);
        let is_lost = |part: &[usize]| {
            let its = &text[part[0]..part[1]];
            if its.trim().is_empty() {
                is_within(&text, part[0], &silent)
            } else {
                !is_seen(its, part[0], &silent)
            }
        };
        let in_pairs = |text: &str| brackets(text) == (0, 0);
        if placed.chunks(2).any(is_lost)
            || !in_pairs(&text) && in_pairs(&old_text) && texts.iter().all(|text| in_pairs(text))
        {
            return None;
        }
    }
    Some(text.lines().map(str::to_owned).collect())
}

/// Whether `part`, which starts at the byte `from`, has something outside of the comments `silent`.
fn is_seen(part: &str, from: usize, silent: &[Range<usize>]) -> bool {
    part.char_indices().any(|(at, c)| !c.is_whitespace() && !silent.iter().any(|one| one.contains(&(from + at))))
}

/// Whether the place `at` in `text` lies in one of its comments `silent`.
fn is_within(text: &str, at: usize, silent: &[Range<usize>]) -> bool {
    // (one that ends with its line goes on at its end)
    let goes_on = |one: &Range<usize>| at < one.end || at == one.end && text[one.start..].starts_with("//");
    silent.iter().any(|one| one.start < at && goes_on(one))
}

/// How many round brackets the code opens less those it closes, and the same for square ones.
fn brackets(text: &str) -> (i64, i64) {
    let code = crate::functions::code_lines(text).join("\n");
    let less = |open: u8, close: u8| code.bytes().map(|byte| i64::from(byte == open) - i64::from(byte == close)).sum();
    (less(b'(', b')'), less(b'[', b']'))
}

/// Whether two changes to the words `old` contradict each other. Beside each other counts: words that touch belong together. So
/// do a sign and the value after it, whatever stands between them.
fn touch(old: &[&str], one: &Range<usize>, other: &Range<usize>) -> bool {
    let reach = |of: &Range<usize>| {
        let is_sign = |at: usize| old[at].starts_with(|c| "*/+-%<>=!&|".contains(c));
        let is_blank = |at: usize| old.get(at).is_some_and(|word| word.trim().is_empty());
        of.end + usize::from(!of.is_empty() && is_sign(of.end - 1) && is_blank(of.end))
    };
    one.start <= reach(other) && other.start <= reach(one)
}

/// `text` in [`words`], but for a number with its point and signs that are one (`>=`), which stay whole.
fn pieces(text: &str) -> Vec<&str> {
    const PAIRS: [&str; 10] = ["<=", ">=", "==", "!=", "&&", "||", "+=", "-=", "*=", "/="];
    let words = words(text);
    let is_number = |at: usize| words.get(at).is_some_and(|word| word.starts_with(|c: char| c.is_ascii_digit()));
    let (mut all, mut next, mut from) = (Vec::new(), 0, 0);
    while next < words.len() {
        let mut end = next + 1;
        while is_number(next) && words.get(end) == Some(&".") && is_number(end + 1) {
            end += 2;
        }
        let long = |end: usize| words[next..end].iter().map(|word| word.len()).sum::<usize>();
        if end == next + 1 && end < words.len() && PAIRS.contains(&&text[from..from + long(end + 1)]) {
            end += 1;
        }
        all.push(&text[from..from + long(end)]);
        from += long(end);
        next = end;
    }
    all
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn numbers_and_signs_stay_whole() {
        let shown = |text| pieces(text).into_iter().filter(|piece| !piece.trim().is_empty()).collect::<Vec<_>>();
        assert_eq!(shown("a >= 1.75f*b.c1.d"), ["a", ">=", "1.75f", "*", "b", ".", "c1", ".", "d"]);
        assert_eq!(shown("ä+=1.2.3; é"), ["ä", "+=", "1.2.3", ";", "é"]);
        assert_eq!(pieces("a = 1.\n").concat(), "a = 1.\n");
    }
}
