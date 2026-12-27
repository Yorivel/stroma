//! A script's functions, as far as putting scripts together needs them: where each is, and whether it still holds together.

use std::collections::{BTreeSet, HashSet};
use std::ops::Range;

/// A function: the class (or state) it is in, and its name.
pub type Key = (String, String);

/// A function's place in a script.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Function {
    /// Which one.
    pub key: Key,
    /// Its lines, from its head to its last brace.
    pub lines: Range<usize>,
}

/// Goes through a script line by line, past its comments and texts.
#[derive(Default)]
struct Code {
    in_comment: bool,
}

impl Code {
    /// What of the line is code (a text in it becomes `""`).
    fn of(&mut self, line: &str) -> String {
        let (mut code, mut rest) = (String::new(), line);
        loop {
            if self.in_comment {
                let Some((_, after)) = rest.split_once("*/") else { return code };
                (self.in_comment, rest) = (false, after);
            }
            let Some(at) = rest.find(['"', '\'', '/']) else {
                code.push_str(rest);
                return code;
            };
            code.push_str(&rest[..at]);
            let (sign, after) = rest[at..].split_at(1);
            rest = match (sign, after.as_bytes().first()) {
                ("/", Some(b'/')) => return code,
                ("/", Some(b'*')) => {
                    self.in_comment = true;
                    &after[1..]
                }
                ("/", _) => {
                    code.push('/');
                    after
                }
                (quote, _) => {
                    code.push_str("\"\"");
                    after.split_once(quote).map_or("", |(_, after)| after)
                }
            };
        }
    }
}

/// How many braces the line of code opens, less those it closes.
fn opened(code: &str) -> i64 {
    code.bytes().map(|byte| i64::from(byte == b'{') - i64::from(byte == b'}')).sum()
}

/// How many braces of the script stay open (fewer than 0: too many close).
pub fn depth(text: &str) -> i64 {
    let mut code = Code::default();
    text.lines().map(|line| opened(&code.of(line))).sum()
}

/// The words of a line of code.
fn words(code: &str) -> impl Iterator<Item = &str> {
    code.split(|c: char| !c.is_alphanumeric() && c != '_').filter(|word| !word.is_empty())
}

/// The function whose head this line of code is.
fn head(code: &str) -> Option<&str> {
    let mut words = words(code);
    words.find(|word| ["function", "event"].contains(word)).and_then(|_| words.next())
}

/// The class, state or struct that starts in this line of code.
fn class(code: &str) -> Option<String> {
    let mut words = words(code);
    let kind = words.find(|word| !["statemachine", "abstract", "import", "storyscene", "quest"].contains(word))?;
    let name = words.next().filter(|_| ["class", "state", "struct"].contains(&kind))?;
    let of = words.next().filter(|word| *word == "in").and_then(|_| words.next());
    Some(of.map_or_else(|| name.to_owned(), |of| format!("{name} in {of}")))
}

/// The classes, states and structs that `text` has, as annotations name them (a state: `CPlayerStateSwimming`).
pub fn classes(text: &str) -> HashSet<String> {
    let mut code = Code::default();
    let named = text.lines().filter_map(|line| class(&code.of(line)));
    named
        .map(|name| name.split_once(" in ").map_or_else(|| name.clone(), |(state, of)| format!("{of}State{state}")))
        .collect()
}

/// The classes that `text` adds to or changes by annotations (`@wrapMethod(CR4Player)`).
pub fn annotated(text: &str) -> BTreeSet<String> {
    let mut code = Code::default();
    let class = |line: &str| {
        let code = code.of(line);
        let (what, of) = code.trim_start().strip_prefix('@')?.split_once('(')?;
        let known = ["wrapMethod", "replaceMethod", "addMethod", "addField"].contains(&what.trim());
        Some(of.split_once(')')?.0.trim().to_owned()).filter(|class| known && !class.is_empty())
    };
    text.lines().filter_map(class).collect()
}

/// The script's functions, in order.
pub fn functions(text: &str) -> Vec<Function> {
    let (mut code, mut within, mut all) = (Code::default(), String::new(), Vec::new());
    // (the one that isn't over: its start, how deep it is in, and whether its first brace came)
    let mut now: Option<(Key, usize, i64, bool)> = None;
    for (at, line) in text.lines().enumerate() {
        let line = code.of(line);
        if now.is_none() {
            if let Some(name) = head(&line) {
                now = Some(((within.clone(), name.to_owned()), at, 0, false));
            } else if let Some(name) = class(&line) {
                within = name;
            }
        }
        let Some((_, _, deep, begun)) = &mut now else { continue };
        *deep += opened(&line);
        *begun |= line.contains('{');
        // (one of the game's own has no body)
        let over = if *begun { *deep <= 0 } else { line.trim_end().ends_with(';') };
        if over {
            all.extend(now.take().map(|(key, start, ..)| Function { key, lines: start..at + 1 }));
        }
    }
    all
}

/// The function the line `at` is in, or the last one before it.
pub fn function_at(lines: &[&str], at: usize) -> Option<String> {
    let before = &lines[..lines.len().min(at + 1)];
    before.iter().rev().find_map(|line| head(line.split("//").next().unwrap_or_default()).map(str::to_owned))
}

/// The text of the function `key` in the script `text`.
pub fn text_of_function(text: &str, key: &Key) -> Option<String> {
    let function = functions(text).into_iter().find(|function| function.key == *key)?;
    Some(text.lines().skip(function.lines.start).take(function.lines.len()).collect::<Vec<_>>().join("\n"))
}

/// The names of the functions that `text` calls.
pub fn called(text: &str) -> HashSet<String> {
    let mut code = Code::default();
    let lines: Vec<String> = text.lines().map(|line| code.of(line)).collect();
    let before = |line: &String| -> Vec<String> {
        let is_name = |c: char| c.is_alphanumeric() || c == '_';
        let parts = line.match_indices('(').map(|(at, _)| line[..at].trim_end());
        parts.map(|part| part[part.trim_end_matches(is_name).len()..].to_owned()).collect()
    };
    let words = ["", "if", "while", "for", "switch", "return", "function", "event"];
    lines.iter().flat_map(before).filter(|name| !words.contains(&name.as_str())).collect()
}

/// The names of all functions, classes and variables in `text`.
pub fn names(text: &str) -> HashSet<String> {
    let mut code = Code::default();
    text.lines().flat_map(|line| words(&code.of(line)).map(str::to_owned).collect::<Vec<_>>()).collect()
}

/// The variables a function's text declares: those in its head, and its `var`s.
fn declared(code: &[String]) -> Vec<String> {
    let mut all = Vec::new();
    let mut names = |list: &str| {
        // (`a, b : int, c : bool`: what stands before a type's colon, past the type before it)
        for (at, part) in list.split(':').take(list.matches(':').count()).enumerate() {
            let listed = part.split(',').skip(usize::from(at > 0));
            all.extend(listed.filter_map(|name| words(name).last()).map(str::to_owned));
        }
    };
    let joined = code.join("\n");
    let (head, body) = joined.split_once('{').unwrap_or((&joined, ""));
    if let Some((_, parameters)) = head.split_once('(') {
        names(parameters.rsplit_once(')').map_or(parameters, |(inside, _)| inside));
    }
    for statement in body.split([';', '{', '}']) {
        if let Some(list) =
            statement.trim_start().strip_prefix("var").filter(|rest| rest.starts_with(char::is_whitespace))
        {
            names(&list[..list.find(':').map_or(0, |at| at + 1)]);
        }
    }
    all
}

/// The code of each function of `text`, by its key, and what stands outside of all of them.
fn code_of(text: &str) -> (Vec<(Key, Vec<String>)>, Vec<String>) {
    let mut code = Code::default();
    let lines: Vec<String> = text.lines().map(|line| code.of(line)).collect();
    let (mut all, mut outside, mut done) = (Vec::new(), Vec::new(), 0);
    for Function { key, lines: its } in functions(text) {
        outside.extend(lines[done.min(its.start)..its.start].iter().cloned());
        all.push((key, lines[its.clone()].to_vec()));
        done = its.end;
    }
    outside.extend(lines[done..].iter().cloned());
    (all, outside)
}

/// The functions of `made` that don't hold together though they do in the `texts` it was put together from: one uses a
/// variable that it declares in one of those and here no more, or declares one twice.
pub fn broken(made: &str, texts: &[&str]) -> Vec<Key> {
    let (functions, outside) = code_of(made);
    let before: Vec<_> = texts.iter().map(|text| code_of(text).0).collect();
    let members: HashSet<&str> = outside.iter().flat_map(|line| words(line)).collect();
    let twice = |code: &[String]| {
        let names = declared(code);
        let once: HashSet<&String> = names.iter().collect();
        once.len() < names.len()
    };
    let is_broken = |(key, code): &&(Key, Vec<String>)| {
        let versions: Vec<&Vec<String>> =
            before.iter().flatten().filter(|(other, _)| other == key).map(|(_, code)| code).collect();
        if versions.contains(&code) {
            return false; // (as one of them has it)
        }
        let names: HashSet<String> = declared(code).into_iter().collect();
        let theirs: HashSet<String> = versions.iter().flat_map(|code| declared(code)).collect();
        let used: HashSet<&str> = code.iter().flat_map(|line| words(line)).collect();
        let lost = theirs
            .iter()
            .any(|name| used.contains(name.as_str()) && !names.contains(name) && !members.contains(name.as_str()));
        lost || twice(code) && !versions.iter().any(|code| twice(code))
    };
    functions.iter().filter(is_broken).map(|(key, _)| key.clone()).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    const SCRIPT: &str = "import class CThing\n{\n\timport final function Own( a : int );\n\tvar member : int; // function No()\n\n\t/* event\n\t{ */\n\tpublic function One( a, b : int, optional c : bool ) : bool\n\t{\n\t\tvar d, e : array< int >;\n\t\tvar f : int; f = a ? 1 : 2;\n\t\tif( x ) { Say( \"}\" ); }\n\t}\n}\nstate Two in CThing\n{\n\tevent OnOne() { y = '{'; }\n}\n";

    #[test]
    fn functions_are_found_with_their_classes() {
        let found = functions(SCRIPT);
        let shown: Vec<_> = found.iter().map(|f| (f.key.0.as_str(), f.key.1.as_str(), f.lines.clone())).collect();
        assert_eq!(shown, [("CThing", "Own", 2..3), ("CThing", "One", 7..13), ("Two in CThing", "OnOne", 16..17)]);
        assert_eq!(depth(SCRIPT), 0);
        assert_eq!(called("if( a.B( c ) ) { D (1); } // E()"), ["B".to_owned(), "D".to_owned()].into());
        assert_eq!(declared(&code_of(SCRIPT).0[1].1), ["a", "b", "c", "d", "e", "f"]);
    }

    #[test]
    fn annotations_name_classes_and_states() {
        assert_eq!(classes(SCRIPT), ["CThing".to_owned(), "CThingStateTwo".to_owned()].into());
        let text = "@wrapMethod( CThing ) function One()\n// @addField( CNo )\n @addField(CThingStateTwo)\n@other(X)\n@replaceMethod function Own()\n";
        assert_eq!(annotated(text), ["CThing".to_owned(), "CThingStateTwo".to_owned()].into());
    }

    #[test]
    fn a_variable_that_is_gone_or_there_twice_breaks_its_function() {
        let one = [("CThing".to_owned(), "One".to_owned())];
        let made = SCRIPT.replace("var f : int;", "var g : int;");
        assert_eq!(broken(&made, &[SCRIPT]), one);
        assert_eq!(broken(&made, &[SCRIPT, &made]), [], "one mod has it so");
        assert_eq!(broken(&SCRIPT.replace("var f : int;", "var f : int; var f : int;"), &[SCRIPT]), one);
        assert_eq!(broken(&made.replace("var member", "var f : int; var member"), &[SCRIPT]), [], "it moved out");
        assert_eq!(broken(&SCRIPT.replace("Say(", "Tell("), &[SCRIPT]), []);
    }
}
