//! A script's functions, as far as putting scripts together needs them: where each is, and whether it still holds together.

use std::collections::{BTreeSet, HashSet};
use std::ops::Range;

use crate::merge::plain;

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

/// A class, state or struct as annotations name it (a state: `CPlayerStateSwimming`).
fn as_annotated(class: &str) -> String {
    class.split_once(" in ").map_or_else(|| class.to_owned(), |(state, of)| format!("{of}State{state}"))
}

/// The classes, states and structs that `text` has, [`as_annotated`].
pub fn classes(text: &str) -> HashSet<String> {
    let mut code = Code::default();
    let named = text.lines().filter_map(|line| class(&code.of(line)));
    named.map(|name| as_annotated(&name)).collect()
}

/// The functions within classes that `text` has itself: the class [`as_annotated`], and the name.
pub fn methods(text: &str) -> BTreeSet<Key> {
    let within = functions(text).into_iter().filter(|function| !function.key.0.is_empty());
    within.map(|function| (as_annotated(&function.key.0), function.key.1)).collect()
}

/// The functions that `text` adds to classes by annotations (`@addMethod(CR4Player) function Name(...)`).
pub fn added(text: &str) -> BTreeSet<Key> {
    let mut code = Code::default();
    let (mut class, mut all) = (None, BTreeSet::new());
    for line in text.lines().map(|line| code.of(line)) {
        let its = line.trim();
        let mut rest = its;
        if let Some((of, after)) =
            its.strip_prefix("@addMethod").and_then(|after| after.trim_start().strip_prefix('(')?.split_once(')'))
        {
            (class, rest) = (Some(of.trim().to_owned()), after);
        } else if its.starts_with('@') {
            class = None;
        }
        if let Some(name) = head(rest) {
            all.extend(class.take().map(|class| (class, name.to_owned())));
        }
    }
    all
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

/// The functions outside of all classes that `text` changes by annotations (`@wrapMethod function Name(...)`), in lower case.
pub fn wrapped(text: &str) -> BTreeSet<String> {
    let mut code = Code::default();
    let (mut is_next, mut all) = (false, BTreeSet::new());
    for line in text.lines().map(|line| code.of(line)) {
        let its = line.trim();
        let after = ["@wrapMethod", "@replaceMethod"].iter().find_map(|what| its.strip_prefix(what));
        let after = after.map(|rest| rest.trim_start().strip_prefix("()").unwrap_or(rest));
        is_next |= after.is_some_and(|rest| !rest.trim_start().starts_with('('));
        if let Some(name) = head(after.unwrap_or(its)).filter(|_| is_next) {
            all.insert(name.to_lowercase());
            is_next = false;
        } else if !its.is_empty() && after.is_none() {
            is_next = false;
        }
    }
    all
}

/// The script's functions, in order.
pub fn functions(text: &str) -> Vec<Function> {
    let (mut code, mut within, mut all) = (Code::default(), String::new(), Vec::new());
    // (how deep it is in the class, and whether that one's first brace came)
    let mut of_class = (0, false);
    // (the one that isn't over: its start, how deep it is in, and whether its first brace came)
    let mut now: Option<(Key, usize, i64, bool)> = None;
    for (at, line) in text.lines().enumerate() {
        let line = code.of(line);
        if now.is_none() {
            if let Some(name) = head(&line) {
                now = Some(((within.clone(), name.to_owned()), at, 0, false));
            } else {
                if let Some(name) = class(&line) {
                    (within, of_class) = (name, (0, false));
                }
                of_class = (of_class.0 + opened(&line), of_class.1 || line.contains('{'));
                // (one of the game's own may be only named)
                if of_class.0 <= 0 && (of_class.1 || line.trim_end().ends_with(';')) {
                    within.clear();
                }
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

/// What a function is called with and gives back: its head, up to its body.
pub fn head_of(function: &str) -> String {
    let mut code = Code::default();
    let code = function.lines().map(|line| code.of(line)).collect::<Vec<_>>().join(" ");
    let head = code.split_once('{').map_or(code.as_str(), |(head, _)| head);
    head.split_whitespace().collect::<Vec<_>>().join(" ")
}

/// A function's parameters, each with its type, from its [`head_of`].
pub fn parameters(head: &str) -> Vec<(String, String)> {
    let Some((_, list)) = head.split_once('(') else { return Vec::new() };
    let (mut all, mut open) = (Vec::new(), 0);
    for part in list.rsplit_once(')').map_or(list, |(inside, _)| inside).split(',') {
        let (names, of) = part.split_once(':').unwrap_or((part, ""));
        all.extend(words(names).last().map(|name| (name.to_owned(), String::new())));
        // (`a, b : int`: the type is that of all before it that have none yet)
        if !of.is_empty() {
            all[open..].iter_mut().for_each(|(_, its)| of.trim().clone_into(its));
            open = all.len();
        }
    }
    all
}

/// A class, state, struct or enum, and its place in a script.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Block {
    /// Its name; an enum's after `enum `.
    pub name: String,
    /// Its lines, from its head to its last brace.
    pub lines: Range<usize>,
    /// The line of its first brace.
    pub opens: usize,
}

/// The script's classes, states, structs and enums, in order.
pub fn blocks(text: &str) -> Vec<Block> {
    let (mut code, mut all) = (Code::default(), Vec::new());
    // (the one that isn't over, and how deep it is in)
    let mut now: Option<(Block, i64)> = None;
    for (at, line) in text.lines().enumerate() {
        let line = code.of(line);
        if now.is_none() {
            let list = line.trim_start().strip_prefix("enum ").and_then(|rest| words(rest).next());
            let name = list.map(|name| format!("enum {name}")).or_else(|| class(&line));
            now = name.map(|name| (Block { name, lines: at..at, opens: usize::MAX }, 0));
        }
        let Some((block, deep)) = &mut now else { continue };
        if line.contains('{') {
            block.opens = block.opens.min(at);
        }
        *deep += opened(&line);
        if *deep <= 0 && (block.opens < usize::MAX || line.trim_end().ends_with(';')) {
            let block = now.take().map(|(block, _)| Block { lines: block.lines.start..at + 1, ..block });
            all.extend(block.filter(|block| block.opens < usize::MAX));
        }
    }
    all
}

/// The script without its comments, line by line.
pub fn code_lines(text: &str) -> Vec<String> {
    let mut code = Code::default();
    text.lines().map(|line| code.of(line)).collect()
}

/// Of each of a script's lines, whether it starts within a comment of several lines.
pub fn in_comments(lines: &[&str]) -> Vec<bool> {
    let mut code = Code::default();
    let mut of = |line: &&str| {
        let starts_within = code.in_comment;
        code.of(line);
        starts_within
    };
    lines.iter().map(&mut of).collect()
}

/// Where the comments of a script are, in bytes.
pub fn comments(text: &str) -> Vec<Range<usize>> {
    let (mut all, mut at) = (Vec::new(), 0);
    while let Some(next) = text[at..].find(['"', '\'', '/']).map(|next| at + next) {
        let rest = &text[next..];
        // (a text ends with its line at the latest)
        let long = if rest.starts_with("//") {
            rest.find('\n').unwrap_or(rest.len())
        } else if let Some(comment) = rest.strip_prefix("/*") {
            comment.find("*/").map_or(rest.len(), |end| end + 4)
        } else if rest.starts_with('/') {
            1
        } else {
            rest[1..]
                .find([&rest[..1], "\n"].concat().chars().collect::<Vec<_>>().as_slice())
                .map_or(rest.len(), |end| end + 2)
        };
        if rest.starts_with("//") || rest.starts_with("/*") {
            all.push(next..next + long);
        }
        at = next + long;
    }
    all
}

/// The names that `text` uses: all its words but for those in comments and the functions' own names where they are written.
/// Names in quotes count, as functions are also called by those (`AddTimer('Blink', 1)`).
pub fn used(text: &str) -> HashSet<String> {
    let (mut all, mut before, mut at) = (HashSet::new(), "", 0);
    let silent = comments(text);
    for part in silent.iter().map(|one| one.start..one.end).chain(std::iter::once(text.len()..text.len())) {
        let code = text.get(at..part.start).unwrap_or_default();
        for word in code.split(|c: char| !c.is_alphanumeric() && c != '_').filter(|word| !word.is_empty()) {
            if !["function", "event"].contains(&before) {
                all.insert(word.to_owned());
            }
            before = word;
        }
        at = part.end;
    }
    all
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

/// The words of a line of code, but for those that name a part of something else (`its.name`).
fn not_of_another(code: &str) -> impl Iterator<Item = &str> {
    let is_part = |word: &str| {
        let at = word.as_ptr() as usize - code.as_ptr() as usize;
        code[..at].trim_end().ends_with('.')
    };
    words(code).filter(move |word| !is_part(word))
}

/// The functions of `made` that don't hold together though they do in the `texts` it was put together from: one uses a
/// variable that it declares in one of those and here no more, declares one twice, or has words that it has in none of them.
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
        let said = |code: &Vec<String>| code.iter().map(|line| plain(line)).filter(|line| !line.is_empty()).collect();
        let its: Vec<String> = said(code);
        if versions.iter().any(|code| said(code) == its) {
            return false; // (as one of them has it)
        }
        let names: HashSet<String> = declared(code).into_iter().collect();
        let theirs: HashSet<String> = versions.iter().flat_map(|code| declared(code)).collect();
        let used: HashSet<&str> = code.iter().flat_map(|line| words(line)).collect();
        let alone: HashSet<&str> = code.iter().flat_map(|line| not_of_another(line)).collect();
        let lost = theirs
            .iter()
            .any(|name| alone.contains(name.as_str()) && !names.contains(name) && !members.contains(name.as_str()));
        // (lines of another function, where the changes of two mods lie across both)
        let known: HashSet<&str> = versions.iter().flat_map(|code| code.iter()).flat_map(|line| words(line)).collect();
        let strays = !versions.is_empty() && !used.is_subset(&known);
        lost || strays || twice(code) && !versions.iter().any(|code| twice(code))
    };
    functions.iter().filter(is_broken).map(|(key, _)| key.clone()).collect()
}

/// The first function of `made` after which it goes on otherwise than any of the `texts` it was put together from: it closes too
/// early or too late, which another one further on may make up for, so that the braces are in pairs all the same.
pub fn out_of_place(made: &str, texts: &[&str]) -> Option<Key> {
    let of: Vec<_> = texts.iter().map(|text| code_of(text)).collect();
    let known: HashSet<&Key> = of.iter().flat_map(|(functions, _)| functions).map(|(key, _)| key).collect();
    let outside: HashSet<&str> = of.iter().flat_map(|(_, outside)| outside).flat_map(|line| words(line)).collect();
    let lines = code_lines(made);
    let heads = |code: &[String]| code.iter().filter(|line| head(line).is_some()).count();
    let has_others = |key: &Key, code: &[String]| {
        let same = of.iter().flat_map(|(functions, _)| functions).filter(|(other, _)| other == key);
        heads(code) > same.map(|(_, code)| heads(code)).max().unwrap_or(1).max(1)
    };
    let (mut before, mut done) = (None, 0);
    for Function { key, lines: its } in functions(made) {
        let between = &lines[done.min(its.start)..its.start];
        let strays = between.iter().flat_map(|line| words(line)).any(|word| !outside.contains(word));
        if strays || !known.contains(&key) {
            return before.or(Some(key));
        }
        if has_others(&key, &lines[its.clone()]) {
            return Some(key);
        }
        (before, done) = (Some(key), its.end);
    }
    let strays = lines[done..].iter().flat_map(|line| words(line)).any(|word| !outside.contains(word));
    before.filter(|_| strays)
}

#[cfg(test)]
mod tests {
    use super::*;

    const SCRIPT: &str = "import class CThing\n{\n\timport final function Own( a : int );\n\tvar member : int; // function No()\n\n\t/* event\n\t{ */\n\tpublic function One( a, b : int, optional c : bool ) : bool\n\t{\n\t\tvar d, e : array< int >;\n\t\tvar f : int; f = a ? 1 : 2;\n\t\tif( x ) { Say( \"}\" ); }\n\t}\n}\nstate Two in CThing\n{\n\tevent OnOne() { y = '{'; }\n}\n";

    #[test]
    fn what_a_script_uses_is_told_from_what_it_has() {
        let text = "function A() // B\n{\n\tC(); /* D */ AddTimer('E', 1);\n}\nevent F() {}\n";
        let used = used(text);
        for (name, is_used) in [("A", false), ("B", false), ("C", true), ("D", false), ("E", true), ("F", false)] {
            assert_eq!(used.contains(name), is_used, "{name}");
        }
    }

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
    fn a_class_ends_where_its_last_brace_is() {
        let text = "import class CNone extends CThing;\nclass A {}\nclass B\n{\n\tfunction In()\n\t{\n\t}\n}\nfunction G()\n{\n}\n";
        let found: Vec<_> = functions(text).into_iter().map(|function| function.key).collect();
        assert_eq!(found, [("B".to_owned(), "In".to_owned()), (String::new(), "G".to_owned())]);
    }

    #[test]
    fn annotations_name_functions_outside_of_classes() {
        let text =
            "@wrapMethod\nfunction One( a : int )\n{\n}\n@wrapMethod() function Two() {}\n@wrapMethod(CR4Player)\n\
                    function Of() {}\n// @wrapMethod\nfunction Own() {}\n@replaceMethod\n\n\tfunction Three() {}\n";
        assert_eq!(wrapped(text), ["one", "three", "two"].map(str::to_owned).into());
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
        assert_eq!(
            broken(&SCRIPT.replace("var f : int;", "").replace("var member", "var f : int; var member"), &[SCRIPT]),
            [],
            "it moved out"
        );
        assert_eq!(broken(&SCRIPT.replace("Say(", "Tell("), &[SCRIPT]), one, "a line of another function");
        // (as a mod has it but for its spaces, and a part of something else that has the name)
        let (other, spaced) = (SCRIPT.replace("var f : int;", "var g : int;"), "var g : int; ");
        assert_eq!(
            broken(&SCRIPT.replace("var f : int;", spaced).replace("\t\t", "\t\t\n\t\t"), &[SCRIPT, &other]),
            []
        );
        let part = SCRIPT.replace("var f : int; f =", "b = a.f; a . f =");
        assert_eq!(broken(&part, &[SCRIPT]), []);
    }
}
