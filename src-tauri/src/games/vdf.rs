//! A reader for Valve's text `KeyValues` format (`.vdf`, `.acf`), which Steam uses for its library list and each
//! game's manifest:
//!
//! ```text
//! "AppState"
//! {
//!     "appid"      "3321460"
//!     "name"       "Crimson Desert"
//! }
//! ```
//!
//! Keys and values are quoted strings (backslash escapes `\\`, `\"`, `\n`, `\t`); a key followed by `{` opens a
//! block. `//` starts a comment to the end of the line. Unquoted tokens are accepted too, as Steam's own reader does.

/// A value: a string, or a block of key/value pairs in file order.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Value {
    /// A string value.
    Str(String),
    /// A block: `{ "key" value ... }`.
    Block(Vec<(String, Value)>),
}

impl Value {
    /// The value under `key` in a block (keys compare without regard to case, as Steam's do).
    pub fn get(&self, key: &str) -> Option<&Value> {
        match self {
            Self::Block(pairs) => pairs.iter().find(|(k, _)| k.eq_ignore_ascii_case(key)).map(|(_, v)| v),
            Self::Str(_) => None,
        }
    }

    /// The string under `key` in a block.
    pub fn str(&self, key: &str) -> Option<&str> {
        match self.get(key)? {
            Self::Str(s) => Some(s),
            Self::Block(_) => None,
        }
    }

    /// The pairs of a block (none for a string).
    pub fn pairs(&self) -> &[(String, Value)] {
        match self {
            Self::Block(pairs) => pairs,
            Self::Str(_) => &[],
        }
    }
}

/// Reads a whole file's text: the top level is a block of its key/value pairs. `None` when the text is broken
/// (an unclosed block or string, a key without a value).
pub fn parse(text: &str) -> Option<Value> {
    let mut tokens = Tokens::new(text);
    let pairs = block(&mut tokens, true)?;
    Some(Value::Block(pairs))
}

enum Token {
    Text(String),
    Open,
    Close,
    /// The text is over.
    End,
}

struct Tokens<'a> {
    text: &'a str,
    chars: std::iter::Peekable<std::str::CharIndices<'a>>,
    /// Where the last token starts.
    from: usize,
}

impl<'a> Tokens<'a> {
    fn new(text: &'a str) -> Self {
        Self { text, chars: text.char_indices().peekable(), from: 0 }
    }

    /// How far the text is read.
    fn at(&mut self) -> usize {
        self.chars.peek().map_or(self.text.len(), |(at, _)| *at)
    }

    fn peek(&mut self) -> Option<char> {
        self.chars.peek().map(|(_, c)| *c)
    }

    fn take(&mut self) -> Option<char> {
        self.chars.next().map(|(_, c)| c)
    }

    /// The next token; `None` for broken text (an unclosed string, a stray `/`).
    fn next(&mut self) -> Option<Token> {
        loop {
            self.from = self.at();
            match self.peek() {
                None => return Some(Token::End),
                Some(c) if c.is_whitespace() => {
                    self.take();
                }
                Some('/') => {
                    self.take();
                    if self.peek() != Some('/') {
                        return None;
                    }
                    while self.take().is_some_and(|c| c != '\n') {}
                }
                Some('{') => {
                    self.take();
                    return Some(Token::Open);
                }
                Some('}') => {
                    self.take();
                    return Some(Token::Close);
                }
                Some('"') => {
                    self.take();
                    let mut s = String::new();
                    loop {
                        match self.take()? {
                            '"' => return Some(Token::Text(s)),
                            '\\' => s.push(match self.take()? {
                                'n' => '\n',
                                't' => '\t',
                                other => other,
                            }),
                            c => s.push(c),
                        }
                    }
                }
                Some(_) => {
                    let mut s = String::new();
                    while let Some(c) = self.peek().filter(|&c| !c.is_whitespace() && !matches!(c, '{' | '}' | '"')) {
                        s.push(c);
                        self.take();
                    }
                    return Some(Token::Text(s));
                }
            }
        }
    }
}

/// `text` with the string at `path` (keys, from the top level down) set to `value`, and every other byte as it was. A key
/// that isn't there is added at the end of its block, blocks on the way to it from `made` keys down too. `None` when the
/// text is broken or isn't shaped like that: then it is better left alone.
pub fn set(text: &str, path: &[&str], made: usize, value: &str) -> Option<String> {
    parse(text)?;
    let quoted = |s: &str| {
        format!("\"{}\"", s.replace('\\', "\\\\").replace('"', "\\\"").replace('\n', "\\n").replace('\t', "\\t"))
    };
    let mut tokens = Tokens::new(text);
    let mut depth = 0;
    let (from, to, put) = loop {
        let key = match tokens.next()? {
            Token::Text(key) => key,
            // (the end of the block it should be in: what is missing goes before its brace)
            Token::Close if depth >= made => {
                let line = text[..tokens.from].rfind('\n').map_or(0, |at| at + 1);
                let brace = &text[line..tokens.from];
                let (at, indent) = if brace.trim().is_empty() { (line, brace) } else { (tokens.from, "") };
                let end = if text[..at].ends_with("\r\n") { "\r\n" } else { "\n" };
                let tabs = |more: usize| format!("{indent}{}", "\t".repeat(more));
                let blocks = &path[depth..path.len() - 1];
                let mut lines = Vec::new();
                for (i, block) in blocks.iter().enumerate() {
                    lines.extend([format!("{}{}", tabs(i + 1), quoted(block)), format!("{}{{", tabs(i + 1))]);
                }
                let last = quoted(path[path.len() - 1]);
                lines.push(format!("{}{last}\t\t{}", tabs(blocks.len() + 1), quoted(value)));
                lines.extend((0..blocks.len()).rev().map(|i| format!("{}}}", tabs(i + 1))));
                let before = if at == line { "" } else { end };
                let put = format!("{before}{}{end}", lines.join(end));
                break (at, at, put);
            }
            Token::Open | Token::Close | Token::End => return None,
        };
        let is_it = key.eq_ignore_ascii_case(path[depth]);
        match tokens.next()? {
            Token::Text(_) if is_it && depth + 1 == path.len() => break (tokens.from, tokens.at(), quoted(value)),
            Token::Open if is_it && depth + 1 < path.len() => depth += 1,
            Token::Text(_) if !is_it => {}
            Token::Open if !is_it => drop(block(&mut tokens, false)?),
            _ => return None,
        }
    };
    let changed = [&text[..from], &put, &text[to..]].concat();
    let root = parse(&changed)?;
    let (key, blocks) = path.split_last()?;
    let is_set = blocks.iter().try_fold(&root, |at, key| at.get(key))?.str(key) == Some(value);
    is_set.then_some(changed)
}

fn block(tokens: &mut Tokens, top: bool) -> Option<Vec<(String, Value)>> {
    let mut pairs = Vec::new();
    loop {
        let key = match tokens.next()? {
            Token::End => return top.then_some(pairs),
            Token::Close => return (!top).then_some(pairs),
            Token::Open => return None,
            Token::Text(key) => key,
        };
        let value = match tokens.next()? {
            Token::Text(s) => Value::Str(s),
            Token::Open => Value::Block(block(tokens, false)?),
            Token::Close | Token::End => return None,
        };
        pairs.push((key, value));
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const LIBRARY: &str = r#"
"libraryfolders"
{
	"0"
	{
		"path"		"C:\\Program Files (x86)\\Steam"
		"apps"
		{
			"228980"		"427143820"
		}
	}
	"1"   // a comment
	{
		"path"		"D:\\SteamLibrary"
		"apps" { "3321460" "1" }
	}
}
"#;

    #[test]
    fn reads_steams_library_list() {
        let root = parse(LIBRARY).unwrap();
        let folders = root.get("libraryfolders").unwrap();
        let paths: Vec<_> = folders.pairs().iter().filter_map(|(_, v)| v.str("path")).collect();
        assert_eq!(paths, [r"C:\Program Files (x86)\Steam", r"D:\SteamLibrary"]);
        assert_eq!(folders.get("1").unwrap().get("apps").unwrap().str("3321460"), Some("1"));
        assert_eq!(folders.get("1").unwrap().get("APPS").unwrap().pairs().len(), 1);
    }

    #[test]
    fn a_value_is_set_and_nothing_else_changes() {
        let path = ["a", "apps", "7", "LaunchOptions"];
        let text = "// kept\r\n\"a\"\r\n{\r\n\t\"7\" { \"LaunchOptions\" \"not this\" }\r\n\t\"Apps\"\r\n\t{\r\n\t\t\"7\"\r\n\t\t{\r\n\t\t\t\"LaunchOptions\"\t\t\"-old\"\r\n\t\t\t\"Name\" \"ä\"\r\n\t\t}\r\n\t\t\"8\"\r\n\t\t{\r\n\t\t}\r\n\t}\r\n}\r\n";
        let value = r#""C:\new folder\Stroma.exe" --launch %command%"#;
        let changed = set(text, &path, 2, value).unwrap();
        assert_eq!(changed, text.replace("-old", r#"\"C:\\new folder\\Stroma.exe\" --launch %command%"#));
        assert_eq!(set(&changed, &path, 2, "-old").unwrap(), text, "and back");

        // (a game without any, and one Steam has nothing about)
        let added = set(text, &["a", "apps", "8", "LaunchOptions"], 2, "-x").unwrap();
        let line = "\t\t\t\"LaunchOptions\"\t\t\"-x\"\r\n";
        assert_eq!(added, text.replace("\"8\"\r\n\t\t{\r\n", &format!("\"8\"\r\n\t\t{{\r\n{line}")));
        let added = set(text, &["a", "apps", "9", "LaunchOptions"], 2, "-x").unwrap();
        let block = format!("\t\t\"9\"\r\n\t\t{{\r\n{line}\t\t}}\r\n\t}}\r\n}}\r\n");
        assert_eq!(added, text.replace("\t}\r\n}\r\n", &block));

        assert_eq!(set(text, &["b", "apps", "9", "LaunchOptions"], 2, "-x"), None, "not such a file");
        assert_eq!(set(text, &["a", "none", "9", "LaunchOptions"], 2, "-x"), None);
        assert_eq!(set(&text[..text.len() - 4], &path, 2, "-x"), None, "cut short");
        assert_eq!(set("\"a\" { \"apps\" { } }", &path, 2, "-x").as_deref().and_then(parse).map(|_| ()), Some(()));
    }

    #[test]
    fn escapes_unquoted_tokens_and_broken_text() {
        let v = parse("key \"a \\\"quoted\\\" \\\\ word\"\nbare value").unwrap();
        assert_eq!(v.str("key"), Some(r#"a "quoted" \ word"#));
        assert_eq!(v.str("bare"), Some("value"));
        for broken in ["\"a\" {", "\"a\"", "}", "\"a\" \"unclosed", "{ \"a\" \"b\" }"] {
            assert_eq!(parse(broken), None, "{broken:?}");
        }
    }
}
