//! The conditions of LOOT's masterlist (`active("A.esp") and not file("skse/plugins/b.dll")`): read and answered by what its
//! documentation says of them ("Condition Strings" in libloot's documentation), with code of Stroma's own.
//!
//! An answer can be "unknown" (None): a function Stroma doesn't know, a file it can't read. A message with such a
//! condition isn't shown, so nothing uncertain is told as a fact.

use std::cell::RefCell;
use std::collections::{HashMap, HashSet};
use std::path::{Path, PathBuf};
use std::rc::Rc;

use regex::Regex;

use super::version::Version;
use crate::files::name_key;
use crate::plugin_files::Plugin;

/// How deep a condition may nest: none comes near it, and a damaged list can't exhaust the stack.
const DEEPEST: usize = 50;

/// The game as the conditions ask about it: its folder with the mods' files over it, and its plugins.
pub struct Game<'a> {
    folder: &'a Path,
    /// The folder of the plugins, which the conditions' paths start from.
    data: &'a str,
    index: &'a stroma_vfs::Index,
    /// The plugins that are on, by name.
    active: HashMap<String, &'a Plugin>,
    /// The other plugins that are there.
    all: HashMap<String, &'a Plugin>,
    /// The names in the folders read so far.
    listed: RefCell<HashMap<String, Rc<Vec<String>>>>,
}

impl<'a> Game<'a> {
    pub fn new(folder: &'a Path, data: &'a str, index: &'a stroma_vfs::Index, plugins: &'a [Plugin]) -> Self {
        let by_name = |on: bool| {
            plugins.iter().filter(|p| !on || p.enabled).map(|p| (name_key(&p.found.name), p)).collect::<HashMap<_, _>>()
        };
        Self { folder, data, index, active: by_name(true), all: by_name(false), listed: RefCell::default() }
    }

    /// The game's path of a condition's one, which starts from the plugins' folder. None: it leads out of the game.
    fn path(&self, path: &str) -> Option<String> {
        let mut parts: Vec<&str> = self.data.split('\\').collect();
        for part in path.split(['/', '\\']).filter(|p| !p.is_empty() && *p != ".") {
            if part == ".." {
                parts.pop()?;
            } else if part.contains(':') {
                return None;
            } else {
                parts.push(part);
            }
        }
        Some(parts.join("\\"))
    }

    /// The real file or folder at a condition's path.
    fn find(&self, path: &str) -> Option<PathBuf> {
        let path = self.path(path)?;
        if let Some(provided) = self.index.file(&path) {
            return Some(provided.source.clone());
        }
        let own = self.folder.join(&path);
        own.exists().then_some(own).or_else(|| self.index.folder_source(&path).map(Path::to_owned))
    }

    /// The names in a folder, mods' and game's.
    fn names(&self, folder: &str) -> Rc<Vec<String>> {
        let key = folder.to_lowercase();
        if let Some(known) = self.listed.borrow().get(&key) {
            return known.clone();
        }
        let names: Vec<String> = match self.index.list(folder) {
            Some(children) => children.iter().map(|c| c.name.clone()).collect(),
            None => std::fs::read_dir(self.folder.join(folder))
                .map_or_default(|all| all.flatten().map(|e| e.file_name().to_string_lossy().into_owned()).collect()),
        };
        let names = Rc::new(names);
        self.listed.borrow_mut().insert(key, names.clone());
        names
    }

    /// How many files match a path whose last part is a regular expression. None: it can't be read.
    fn matching(&self, path: &str) -> Option<usize> {
        let (folder, name) = path.rsplit_once('/').unwrap_or(("", path));
        let name = whole(name)?;
        let Some(folder) = self.path(folder) else { return Some(0) };
        Some(self.names(&folder).iter().filter(|n| name.is_match(n)).count())
    }

    /// Whether the plugin `name` is on.
    pub fn is_active(&self, name: &str) -> bool {
        self.active.contains_key(&name_key(name))
    }

    /// Whether what the masterlist calls `file` is there: a plugin has to be on. None: unknown.
    pub fn has(&self, file: &str) -> Option<bool> {
        if self.is_plugin(file) {
            Some(self.is_active(file))
        } else if is_pattern(file) {
            Some(self.matching(file)? > 0)
        } else {
            Some(self.find(file).is_some())
        }
    }

    fn is_plugin(&self, file: &str) -> bool {
        self.all.contains_key(&name_key(file))
            || (!file.contains(['/', '\\'])
                && [".esp", ".esm", ".esl"].iter().any(|end| file.to_ascii_lowercase().ends_with(end)))
    }

    /// The answer to `condition`. None: unknown.
    pub fn answer(&self, condition: &str) -> Option<bool> {
        let tokens = tokens(condition)?;
        let mut reader = Reader { tokens: &tokens, at: 0, game: self };
        let answer = reader.either(0)?;
        // (something is left: it isn't what it seemed)
        if reader.at < tokens.len() {
            None
        } else {
            answer
        }
    }

    fn call(&self, name: &str, given: &[Token]) -> Option<bool> {
        use Token::{Compare, Text, Word};
        match (name, given) {
            ("file", [Text(path)]) if is_pattern(path) => Some(self.matching(path)? > 0),
            ("file", [Text(path)]) => Some(self.find(path).is_some()),
            ("many", [Text(path)]) => Some(self.matching(path)? > 1),
            ("readable", [Text(path)]) => {
                Some(self.find(path).is_some_and(|f| f.is_dir() || std::fs::File::open(f).is_ok()))
            }
            ("active", [Text(name)]) if is_pattern(name) => Some(self.active_like(name)? > 0),
            ("active", [Text(name)]) => Some(self.is_active(name)),
            ("many_active", [Text(name)]) => Some(self.active_like(name)? > 1),
            ("is_master", [Text(name)]) => Some(self.all.get(&name_key(name)).is_some_and(|p| p.header.master)),
            ("checksum", [Text(path), Word(sum)]) => {
                let sum = u32::from_str_radix(sum, 16).ok()?;
                let Some(file) = self.find(path) else { return Some(false) };
                Some(super::checksum(&file)? == sum)
            }
            (
                "version" | "product_version",
                [Text(path), Compare(by), Text(than)] | [Text(path), Text(than), Compare(by)],
            ) => self.version(name, path, *by, than),
            _ => None,
        }
    }

    fn active_like(&self, name: &str) -> Option<usize> {
        let name = whole(name)?;
        Some(self.active.values().filter(|p| name.is_match(&p.found.name)).count())
    }

    fn version(&self, which: &str, path: &str, by: Compare, than: &str) -> Option<bool> {
        let than = Version::read(than)?;
        let is = if let Some(plugin) = self.all.get(&name_key(path)) {
            // (one without a version, or with one that isn't recognised: which of them can't be told)
            Version::told_in(&plugin.header.description)?
        } else {
            let Some(file) = self.find(path) else { return Some(false) };
            let product = which == "product_version";
            let read =
                if product { crate::desktop::product_version(&file) } else { crate::desktop::exe_version(&file) };
            let Some(read) = read else { return Some(false) };
            Version::read(&read)?
        };
        Some(by.holds(is.cmp(&than)))
    }
}

/// Whether the text is a regular expression: LOOT tells it by these characters.
pub fn is_pattern(text: &str) -> bool {
    text.contains([':', '\\', '*', '?', '|'])
}

/// The regular expression `text` for a whole name, in any case. None: it can't be read.
pub fn whole(text: &str) -> Option<Regex> {
    regex::RegexBuilder::new(&format!("^(?:{text})$")).case_insensitive(true).build().ok()
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Compare {
    Is,
    IsNot,
    Below,
    Above,
    AtMost,
    AtLeast,
}

impl Compare {
    fn holds(self, order: std::cmp::Ordering) -> bool {
        match self {
            Self::Is => order.is_eq(),
            Self::IsNot => order.is_ne(),
            Self::Below => order.is_lt(),
            Self::Above => order.is_gt(),
            Self::AtMost => order.is_le(),
            Self::AtLeast => order.is_ge(),
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
enum Token {
    Open,
    Close,
    Comma,
    /// `"..."`, without its quotes: nothing in it is escaped.
    Text(String),
    /// A name, `and`, `or`, `not`, a checksum.
    Word(String),
    Compare(Compare),
}

/// The parts of a condition. None: something else is in it.
fn tokens(text: &str) -> Option<Vec<Token>> {
    const COMPARES: [(&str, Compare); 6] = [
        ("==", Compare::Is),
        ("!=", Compare::IsNot),
        ("<=", Compare::AtMost),
        (">=", Compare::AtLeast),
        ("<", Compare::Below),
        (">", Compare::Above),
    ];
    let mut rest = text.trim_start();
    let mut all = Vec::new();
    while let Some(first) = rest.chars().next() {
        let (token, used) = match first {
            '(' => (Token::Open, 1),
            ')' => (Token::Close, 1),
            ',' => (Token::Comma, 1),
            '"' => {
                let end = rest[1..].find('"')?;
                (Token::Text(rest[1..=end].to_owned()), end + 2)
            }
            c if c.is_ascii_alphanumeric() || c == '_' => {
                let end = rest.find(|c: char| !c.is_ascii_alphanumeric() && c != '_').unwrap_or(rest.len());
                (Token::Word(rest[..end].to_owned()), end)
            }
            _ => {
                let (sign, by) = COMPARES.into_iter().find(|(sign, _)| rest.starts_with(sign))?;
                (Token::Compare(by), sign.len())
            }
        };
        all.push(token);
        rest = rest[used..].trim_start();
    }
    Some(all)
}

/// Goes through a condition's parts and answers them. The outer None of its answers: it can't be read; the inner: unknown.
struct Reader<'a> {
    tokens: &'a [Token],
    at: usize,
    game: &'a Game<'a>,
}

#[allow(clippy::option_option)] // (see above: the two say different things)
impl Reader<'_> {
    fn next(&mut self) -> Option<&Token> {
        self.at += 1;
        self.tokens.get(self.at - 1)
    }

    fn word(&mut self, word: &str) -> bool {
        let is = matches!(self.tokens.get(self.at), Some(Token::Word(w)) if w == word);
        self.at += usize::from(is);
        is
    }

    /// Conditions with `or` between them: one that holds is enough, whatever the others are.
    fn either(&mut self, deep: usize) -> Option<Option<bool>> {
        let mut answer = self.all(deep)?;
        while self.word("or") {
            answer = match (answer, self.all(deep)?) {
                (Some(true), _) | (_, Some(true)) => Some(true),
                (Some(false), Some(false)) => Some(false),
                _ => None,
            };
        }
        Some(answer)
    }

    /// Conditions with `and` between them, which goes before `or`: one that doesn't hold is enough.
    fn all(&mut self, deep: usize) -> Option<Option<bool>> {
        let mut answer = self.one(deep)?;
        while self.word("and") {
            answer = match (answer, self.one(deep)?) {
                (Some(false), _) | (_, Some(false)) => Some(false),
                (Some(true), Some(true)) => Some(true),
                _ => None,
            };
        }
        Some(answer)
    }

    fn one(&mut self, deep: usize) -> Option<Option<bool>> {
        if deep > DEEPEST {
            return None;
        }
        if self.word("not") {
            return Some(self.one(deep + 1)?.map(|is| !is));
        }
        let name = match self.next()? {
            Token::Open => {
                let answer = self.either(deep + 1)?;
                return (self.next()? == &Token::Close).then_some(answer);
            }
            Token::Word(name) => name.clone(),
            _ => return None,
        };
        if self.next()? != &Token::Open {
            return None;
        }
        let mut given = Vec::new();
        loop {
            match self.next()? {
                Token::Close => break,
                Token::Comma => {}
                token => given.push(token.clone()),
            }
        }
        Some(self.game.call(&name, &given))
    }
}

/// The functions named in a condition.
pub fn functions(condition: &str) -> HashSet<String> {
    let tokens = tokens(condition).unwrap_or_default();
    let names = tokens.windows(2).filter_map(|two| match two {
        [Token::Word(name), Token::Open] if !matches!(name.as_str(), "not" | "and" | "or") => Some(name.clone()),
        _ => None,
    });
    names.collect()
}

#[cfg(test)]
pub(super) mod tests {
    use super::*;
    use crate::plugin_files::{Found, Header};

    /// A plugin that is on, or not.
    pub fn plugin(name: &str, enabled: bool, file: &Path, header: Header) -> Plugin {
        let found = Found { name: name.to_owned(), file: file.to_owned(), owner: None };
        Plugin { found, enabled, fixed: false, header, damaged: None }
    }

    #[test]
    fn conditions_are_answered_by_the_game_with_its_mods() {
        let tmp = tempfile::tempdir().unwrap();
        let (game, mods) = (tmp.path().join("Game"), tmp.path().join("Mod"));
        std::fs::create_dir_all(game.join(r"Data\Meshes")).unwrap();
        std::fs::create_dir_all(mods.join(r"Data\SKSE\Plugins")).unwrap();
        std::fs::write(game.join("Game.exe"), "").unwrap();
        std::fs::write(game.join(r"Data\Meshes\table.nif"), "123456789").unwrap();
        for name in ["one.dll", "two.dll"] {
            std::fs::write(mods.join(r"Data\SKSE\Plugins").join(name), "").unwrap();
        }
        let layer = stroma_vfs::Layer { name: "Mod".into(), dir: mods, target: String::new(), skip: Vec::new() };
        let index = stroma_vfs::Index::compile(&game, &[layer]).unwrap();
        let header =
            |master, description: &str| Header { master, description: description.into(), ..Header::default() };
        let plugins = [
            plugin("Main.esm", true, Path::new(""), header(true, "")),
            plugin("Patch A.esp", true, Path::new(""), header(false, "Version 1.2.3")),
            plugin("Patch B.esp", true, Path::new(""), header(false, "")),
            plugin("Off.esp", false, Path::new(""), header(false, "")),
        ];
        let game = Game::new(&game, "Data", &index, &plugins);
        for (condition, answer) in [
            (r#"file("skse/plugins/ONE.dll")"#, Some(true)),
            (r#"file("skse/plugins/three.dll")"#, Some(false)),
            (r#"file("../Game.exe") and file("meshes/table.nif") and file("skse")"#, Some(true)),
            (r#"file("../../Mod/Data/SKSE/Plugins/one.dll")"#, Some(false)),
            (r#"file("SKSE/Plugins/(one|three)\.dll")"#, Some(true)),
            (r#"many("SKSE/Plugins/\w+\.dll")"#, Some(true)),
            (r#"many("SKSE/Plugins/o\w+\.dll")"#, Some(false)),
            (r#"active("patch a.esp") and not active("Off.esp")"#, Some(true)),
            (r#"active("Patch .*\.esp") and many_active("Patch .*\.esp")"#, Some(true)),
            (r#"active("Patch")"#, Some(false)),
            (r#"is_master("Main.esm") and not is_master("Patch A.esp")"#, Some(true)),
            (r#"checksum("Meshes/table.nif", CBF43926)"#, Some(true)),
            (r#"checksum("Meshes/none.nif", CBF43926)"#, Some(false)),
            (r#"version("Patch A.esp", >=, "1.2") and version("Patch A.esp", "1.3", <)"#, Some(true)),
            (r#"version("none.dll", <, "9")"#, Some(false)),
            (r#"readable("../Game.exe") and readable("Meshes")"#, Some(true)),
            // ("and" goes before "or")
            (r#"active("Main.esm") or active("Off.esp") and active("Off.esp")"#, Some(true)),
            (r#"(active("Main.esm") or active("Off.esp")) and active("Off.esp")"#, Some(false)),
            (r#"not (active("Off.esp") or not active("Main.esm"))"#, Some(true)),
            // (what isn't known decides only where it matters)
            (r#"version("Patch B.esp", <, "2")"#, None),
            (r#"brand_new("x") and active("Off.esp")"#, Some(false)),
            (r#"brand_new("x") or active("Main.esm")"#, Some(true)),
            (r#"not brand_new("x")"#, None),
            (r#"active("Main.esm") and"#, None),
            (r#"active("Main.esm") active("Main.esm")"#, None),
            (r#"active("Main.esm""#, None),
            (r#"file("(")"#, Some(false)),
            (r#"file("(*")"#, None),
            ("", None),
        ] {
            assert_eq!(game.answer(condition), answer, "{condition}");
        }
        assert_eq!(game.answer(&"(".repeat(10_000)), None);
        assert_eq!(functions(r#"not (a("x") and b("c(", <))"#), ["a", "b"].map(str::to_owned).into());
    }
}
