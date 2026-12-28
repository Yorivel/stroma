//! Versions as LOOT's masterlist compares them ("Version Syntax & Comparison Rules" in libloot's documentation): semantic
//! versioning's rules, but as many numbers as there are, and what follows them without regard to case.

use std::cmp::Ordering;

/// A part of what follows the numbers (`beta`, `2`): numbers come before words.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord)]
enum Part {
    Number(u64),
    Word(String),
}

/// A version: its numbers, and what follows them (`1.2.0-beta.2`).
#[derive(Debug, Clone)]
pub struct Version {
    numbers: Vec<u64>,
    after: Vec<Part>,
}

impl Version {
    /// Reads `text`. None: it doesn't start with a number.
    pub fn read(text: &str) -> Option<Self> {
        let text = text.trim().trim_start_matches(['v', 'V']);
        let text = text.split('+').next().unwrap_or(text); // (what a build is called doesn't count)
        let mut numbers = Vec::new();
        let mut rest = text;
        loop {
            let digits = rest.find(|c: char| !c.is_ascii_digit()).unwrap_or(rest.len());
            let Ok(number) = rest[..digits].parse() else { break };
            numbers.push(number);
            rest = &rest[digits..];
            match rest.strip_prefix(['.', ',']) {
                Some(next) if next.starts_with(|c: char| c.is_ascii_digit()) => rest = next,
                _ => break,
            }
        }
        let part = |part: &str| part.parse().map_or_else(|_| Part::Word(part.to_lowercase()), Part::Number);
        let after = rest.split(['.', '-', ' ', ':', '_']).filter(|p| !p.is_empty()).map(part).collect();
        (!numbers.is_empty()).then_some(Self { numbers, after })
    }

    /// The version a plugin's description gives ("Version: 1.2.3", "v2.1b"), else the first number with a point in it.
    pub fn told_in(description: &str) -> Option<Self> {
        let words = description.split(|c: char| c.is_whitespace() || matches!(c, ':' | '(' | ')' | '[' | ']' | ';'));
        let words: Vec<&str> = words.filter(|w| !w.is_empty()).collect();
        let is_version = |word: &str| word.starts_with(|c: char| c.is_ascii_digit());
        let named = words.iter().enumerate().find_map(|(at, word)| {
            let word = word.to_lowercase();
            if matches!(word.trim_end_matches('.'), "version" | "ver" | "v") {
                return words
                    .get(at + 1)
                    .map(|next| next.trim_start_matches(['v', 'V']))
                    .filter(|next| is_version(next));
            }
            words[at].strip_prefix(['v', 'V']).filter(|rest| is_version(rest))
        });
        let dotted = || words.iter().copied().find(|w| is_version(w) && w.trim_end_matches('.').contains('.'));
        Self::read(named.or_else(dotted)?.trim_end_matches(['.', ',']))
    }
}

impl Ord for Version {
    fn cmp(&self, other: &Self) -> Ordering {
        let long = self.numbers.len().max(other.numbers.len());
        let numbers =
            |v: &Self| -> Vec<u64> { v.numbers.iter().copied().chain([0].into_iter().cycle()).take(long).collect() };
        numbers(self).cmp(&numbers(other)).then_with(|| match (self.after.is_empty(), other.after.is_empty()) {
            // (1.0-beta comes before 1.0)
            (true, false) => Ordering::Greater,
            (false, true) => Ordering::Less,
            _ => self.after.cmp(&other.after),
        })
    }
}

impl PartialOrd for Version {
    fn partial_cmp(&self, other: &Self) -> Option<Ordering> {
        Some(self.cmp(other))
    }
}

impl PartialEq for Version {
    fn eq(&self, other: &Self) -> bool {
        self.cmp(other).is_eq()
    }
}

impl Eq for Version {}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn versions_compare_by_their_numbers_then_by_what_follows() {
        let v = |text: &str| Version::read(text).unwrap();
        for (lower, higher) in [
            ("1.9", "1.10"),
            ("1.0-beta", "1.0"),
            ("1.0-alpha", "1.0-Beta"),
            ("1.0-beta.2", "1.0-beta.10"),
            ("1", "1.0.0.1"),
            ("1.0-2", "1.0-rc"),
        ] {
            assert!(v(lower) < v(higher), "{lower} {higher}");
        }
        for (one, other) in [("1.2", "1.2.0.0"), ("01.02", "1,2"), ("v3.0", "3+build7"), ("1.0 Beta", "1.0-beta")] {
            assert_eq!(v(one), v(other), "{one} {other}");
        }
        assert!(Version::read("beta").is_none());
    }

    #[test]
    fn a_plugin_says_its_version_in_its_description() {
        let of = |text| Version::told_in(text);
        let is = |text| Version::read(text);
        assert_eq!(of("Unofficial Patch. Version: 4.3.6a"), is("4.3.6a"));
        assert_eq!(of("For Skyrim 1.5.97.\nv2.1"), is("2.1"), "what is called a version comes first");
        assert_eq!(of("[Version 3.0.13]"), is("3.0.13"));
        assert_eq!(of("My mod 1.4."), is("1.4"));
        assert_eq!(of("Made in 2019, 3 quests"), None);
        assert_eq!(of("Very nice"), None);
    }
}
