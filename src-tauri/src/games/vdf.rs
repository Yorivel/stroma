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
    let mut tokens = Tokens { chars: text.chars().peekable() };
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
    chars: std::iter::Peekable<std::str::Chars<'a>>,
}

impl Tokens<'_> {
    /// The next token; `None` for broken text (an unclosed string, a stray `/`).
    fn next(&mut self) -> Option<Token> {
        loop {
            match self.chars.peek().copied() {
                None => return Some(Token::End),
                Some(c) if c.is_whitespace() => {
                    self.chars.next();
                }
                Some('/') => {
                    self.chars.next();
                    if self.chars.peek() != Some(&'/') {
                        return None;
                    }
                    for c in self.chars.by_ref() {
                        if c == '\n' {
                            break;
                        }
                    }
                }
                Some('{') => {
                    self.chars.next();
                    return Some(Token::Open);
                }
                Some('}') => {
                    self.chars.next();
                    return Some(Token::Close);
                }
                Some('"') => {
                    self.chars.next();
                    let mut s = String::new();
                    loop {
                        match self.chars.next()? {
                            '"' => return Some(Token::Text(s)),
                            '\\' => s.push(match self.chars.next()? {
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
                    while let Some(&c) = self.chars.peek() {
                        if c.is_whitespace() || matches!(c, '{' | '}' | '"') {
                            break;
                        }
                        s.push(c);
                        self.chars.next();
                    }
                    return Some(Token::Text(s));
                }
            }
        }
    }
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
    fn escapes_unquoted_tokens_and_broken_text() {
        let v = parse("key \"a \\\"quoted\\\" \\\\ word\"\nbare value").unwrap();
        assert_eq!(v.str("key"), Some(r#"a "quoted" \ word"#));
        assert_eq!(v.str("bare"), Some("value"));
        for broken in ["\"a\" {", "\"a\"", "}", "\"a\" \"unclosed", "{ \"a\" \"b\" }"] {
            assert_eq!(parse(broken), None, "{broken:?}");
        }
    }
}
