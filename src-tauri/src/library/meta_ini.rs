//! `meta.ini`: what Mod Organizer 2 knows about a mod, in the mod's folder. A mod folder copied from there has its Nexus
//! Mods page and file in it, which Stroma would otherwise have to be told.

use std::path::Path;

use super::mod_info::{MergedFile, ModInfo};

const FILE: &str = "meta.ini";

/// Files a mod manager keeps in a mod's folder for itself.
pub const OF_MANAGERS: &[&str] = &[FILE, "__folder_managed_by_vortex"];

/// An INI file as Qt writes it, which Mod Organizer 2 is made with.
#[derive(Debug, Default)]
pub struct Ini(Vec<(String, String, String)>);

impl Ini {
    /// Reads `text`; lines that are neither a section nor a value are passed over.
    pub fn parse(text: &str) -> Self {
        let (mut section, mut values) = ("", Vec::new());
        for line in text.trim_start_matches('\u{feff}').lines().map(str::trim) {
            if let Some(name) = line.strip_prefix('[').and_then(|l| l.strip_suffix(']')) {
                section = name;
            } else if let Some((key, value)) = line.split_once('=') {
                values.push((section.to_owned(), key.trim().to_owned(), plain(value.trim())));
            }
        }
        Self(values)
    }

    /// The values of `section`, in order.
    pub fn section<'a>(&'a self, section: &'a str) -> impl DoubleEndedIterator<Item = (&'a str, &'a str)> {
        let of = move |(s, _, _): &&(String, String, String)| s.eq_ignore_ascii_case(section);
        self.0.iter().filter(of).map(|(_, key, value)| (key.as_str(), value.as_str()))
    }

    /// The value of `key` in `section`; none when it is empty.
    pub fn get(&self, section: &str, key: &str) -> Option<String> {
        let value = self.section(section).find(|(k, _)| k.eq_ignore_ascii_case(key))?.1;
        (!value.is_empty()).then(|| value.to_owned())
    }

    fn number(&self, section: &str, key: &str) -> Option<u64> {
        self.get(section, key)?.parse().ok().filter(|&n| n > 0)
    }
}

/// A value without Qt's writing around it: quotes, `@ByteArray(...)`, `\\` and `\x41`.
fn plain(value: &str) -> String {
    let value = value.strip_prefix('"').and_then(|v| v.strip_suffix('"')).unwrap_or(value);
    let bytes = value.strip_prefix("@ByteArray(").and_then(|v| v.strip_suffix(')'));
    let (mut out, mut rest) = (Vec::new(), bytes.unwrap_or(value));
    while let Some(at) = rest.find('\\') {
        out.extend_from_slice(&rest.as_bytes()[..at]);
        rest = &rest[at + 1..];
        let hex =
            rest.strip_prefix('x').map(|r| &r[..r.len() - r.trim_start_matches(|c: char| c.is_ascii_hexdigit()).len()]);
        if let Some((code, digits)) = hex.and_then(|h| Some((u32::from_str_radix(h, 16).ok()?, h))) {
            // (in a byte array they are the text's UTF-8 bytes)
            match (bytes.is_some(), u8::try_from(code)) {
                (true, Ok(byte)) => out.push(byte),
                _ => out.extend(char::from_u32(code).unwrap_or('\u{fffd}').to_string().bytes()),
            }
            rest = &rest[1 + digits.len()..];
            continue;
        }
        let Some(c) = rest.chars().next() else { break };
        match c {
            'n' => out.push(b'\n'),
            'r' => {}
            't' => out.push(b'\t'),
            '\\' | '"' => out.extend(c.to_string().bytes()),
            // (a path someone typed in, `C:\Games`: only a doubled one is Qt's)
            c => out.extend(format!("\\{c}").bytes()),
        }
        rest = &rest[c.len_utf8()..];
    }
    out.extend_from_slice(rest.as_bytes());
    String::from_utf8_lossy(&out).into_owned()
}

/// The `meta.ini` in the mod folder `dir`.
pub fn file(dir: &Path) -> Option<Ini> {
    Some(Ini::parse(&String::from_utf8_lossy(&std::fs::read(dir.join(FILE)).ok()?)))
}

/// The page, file and version the `meta.ini` in the mod folder `dir` gives; none: it has none, or names no page.
pub fn read(dir: &Path) -> Option<ModInfo> {
    info(&file(dir)?)
}

fn info(ini: &Ini) -> Option<ModInfo> {
    // (other sites' mods have a number of that site's)
    if ini.get("General", "repository").is_some_and(|r| !r.eq_ignore_ascii_case("Nexus")) {
        return None;
    }
    let nexus_id = ini.number("General", "modid")?;
    // (`1\modid=107`, `1\fileid=9`: Merge adds an entry, every other way of installing starts the list anew. The newest
    // of this page's is taken as the mod's file, the rest as merged into it)
    let number = |at: &str| ini.number("installedFiles", &format!(r"{at}\fileid")).unwrap_or_default();
    let mut merged: Vec<MergedFile> = ini
        .section("installedFiles")
        .filter_map(|(key, page)| Some((key.strip_suffix(r"\modid")?, page.parse().unwrap_or_default())))
        .map(|(at, page)| MergedFile { nexus_id: page, nexus_file_id: number(at) })
        .collect();
    // (none of this page's: the mod's own archive came without a page, which was chosen later)
    let own = merged.iter().rposition(|f| f.nexus_id == nexus_id).or(merged.len().checked_sub(1));
    let own = own.map(|at| merged.remove(at)).filter(|f| f.nexus_id == nexus_id && f.nexus_file_id > 0);
    let nexus_file_id = own.map(|f| f.nexus_file_id);
    Some(ModInfo {
        nexus_id: Some(nexus_id),
        nexus_file_id,
        merged,
        version: ini.get("General", "version"),
        ..ModInfo::default()
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn parse(text: &str) -> Option<ModInfo> {
        info(&Ini::parse(text))
    }

    #[test]
    fn values_are_read_as_qt_writes_them() {
        assert_eq!(plain(r"@ByteArray(C:\\Games\\Night City)"), r"C:\Games\Night City");
        assert_eq!(plain(r"@ByteArray(D:\\Jeux\\Pok\xc3\xa9)"), r"D:\Jeux\Poké");
        assert_eq!(plain(r#""a, b \x2764""#), "a, b ❤");
        assert_eq!(plain(r"C:\Mods\new"), "C:\\Mods\new", "(Qt writes it doubled; \\n is a line's end)");
        assert_eq!(plain(r"C:\Mods\"), "C:\\Mods");
        assert_eq!(plain(""), "");
    }

    #[test]
    fn reads_the_page_and_its_file() {
        let text = "[General]\r\ngameName=Cyberpunk2077\r\nmodid=107\r\nversion=1.31.0.0\r\nrepository=Nexus\r\nnotes=\"a=b\"\r\n\r\n\
                    [installedFiles]\r\n1\\modid=107\r\n1\\fileid=55\r\nsize=1\r\n";
        let info = parse(text).unwrap();
        assert_eq!((info.nexus_id, info.nexus_file_id), (Some(107), Some(55)));
        assert_eq!(info.version.as_deref(), Some("1.31.0.0"));
        // (put together from two pages: the file of its own)
        let two = text.replace("size=1", "2\\modid=9\r\n2\\fileid=77\r\nsize=2");
        assert_eq!(parse(&two).unwrap().nexus_file_id, Some(55));
        assert_eq!(parse(&two).unwrap().merged, [MergedFile { nexus_id: 9, nexus_file_id: 77 }]);
        assert_eq!(parse("[General]\nmodid=107\n").unwrap().nexus_file_id, None);
    }

    #[test]
    fn what_was_merged_into_a_mod_is_kept() {
        let read = |files: &str| {
            let info = parse(&format!("[General]\nmodid=107\n[installedFiles]\n{files}")).unwrap();
            (info.nexus_file_id, info.merged.iter().map(|f| (f.nexus_id, f.nexus_file_id)).collect::<Vec<_>>())
        };
        assert_eq!(read("1\\modid=107\n1\\fileid=55\nsize=1\n"), (Some(55), vec![]));
        // (the main file, then an optional one)
        let two = "1\\modid=107\n1\\fileid=55\n2\\modid=107\n2\\fileid=60\nsize=2\n";
        assert_eq!(read(two), (Some(60), vec![(107, 55)]));
        // (an archive from elsewhere merged in; the mod's own archive without a page)
        assert_eq!(
            read(&two.replace("2\\modid=107\n2\\fileid=60", "2\\modid=0\n2\\fileid=0")),
            (Some(55), vec![(0, 0)])
        );
        assert_eq!(read("1\\modid=0\n1\\fileid=0\nsize=1\n"), (None, vec![]));
        assert_eq!(read("size=0\n"), (None, vec![]));
    }

    #[test]
    fn a_mod_of_no_page_has_none() {
        assert!(parse("[General]\nmodid=0\nversion=1\n").is_none());
        assert!(parse("[General]\nmodid=5\nrepository=LoversLab\n").is_none());
        assert!(parse("[Other]\nmodid=5\n").is_none());
        assert!(parse("").is_none());
    }
}
