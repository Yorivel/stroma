//! The mods' packed files, by the path the game asks for: what the hooks answer with.

use std::collections::HashMap;
use std::sync::atomic::AtomicBool;

use stroma_vfs::name::upcase_unit;
use stroma_vfs::stored::Stored;

use crate::place::{self, Place};

/// The engine's string: a pointer to this. A negative count of references is never counted nor freed.
#[repr(C)]
pub struct Text {
    data: *const u8,
    length: u32,
    _hash: u32,
    references: i32,
    _rest: [u32; 5],
}

/// A mod's file the game gets in place of (or beside) its packed one.
pub struct Served {
    /// Its real path, as the engine opens it.
    pub text: Text,
    /// Its size as the game started.
    size: u32,
    /// Its path, when a script mod may write another file into it while the game runs (`place::MOD_FOLDERS`).
    changing: Option<String>,
    /// The layer that won it (for the session log).
    pub layer: u32,
    /// Whether the session log has it.
    pub told: AtomicBool,
}

/// A file's size, if the engine can take it: its sizes are 32 bits, and signed in places.
fn size_of(path: &str) -> Result<u32, &'static str> {
    let length = std::fs::metadata(path).map_err(|_| "it isn't there any more")?.len();
    u32::try_from(length).ok().filter(|&s| i32::try_from(s).is_ok()).ok_or("it is over 2 GB")
}

impl Served {
    /// Its size, as it is now.
    pub fn size(&self) -> u32 {
        self.changing.as_deref().and_then(|path| size_of(path).ok()).unwrap_or(self.size)
    }
}

// SAFETY: the text points at memory never freed nor written again.
unsafe impl Send for Served {}
// SAFETY: as above.
unsafe impl Sync for Served {}

/// The files, by upcased path with `/` between its parts.
#[derive(Default)]
pub struct Files {
    by_path: HashMap<Vec<u8>, Served>,
    /// Those that can't be served, and why.
    pub left_out: Vec<String>,
}

impl Files {
    /// Every packed file of the index. What it holds lives as long as the game.
    pub fn of(index: &Stored) -> Self {
        let mut files = Self::default();
        for (path, hit) in index.files().filter(|(path, _)| place::of(path) == Place::Packed) {
            let source = String::from_utf16_lossy(&hit.source);
            match size_of(&source) {
                Ok(size) => {
                    // (the engine's paths: UTF-8, `/` between the parts, a zero at the end)
                    let bytes = format!("{}\0", source.replace('\\', "/")).leak().as_bytes();
                    let length = u32::try_from(bytes.len() - 1).unwrap_or_default();
                    let text = Text { data: bytes.as_ptr(), length, _hash: u32::MAX, references: -1, _rest: [0; 5] };
                    let changing = source.contains(&format!(r"\{}\", place::MOD_FOLDERS)).then(|| source.clone());
                    let served = Served { text, size, changing, layer: hit.layer, told: AtomicBool::new(false) };
                    files.by_path.insert(path.replace('\\', "/").into_bytes(), served);
                }
                Err(why) => files.left_out.push(format!("{source}: {why}")),
            }
        }
        files
    }

    /// How many there are.
    pub fn len(&self) -> usize {
        self.by_path.len()
    }

    /// The file for `path` as the game asks for it: UTF-8, any case, perhaps a `/` in front.
    pub fn get(&self, path: &[u8]) -> Option<&Served> {
        let path = &path[path.iter().take_while(|&&b| b == b'/').count()..];
        if path.is_ascii() {
            let mut upper = [0; 512];
            let upper = upper.get_mut(..path.len())?;
            upper.copy_from_slice(path);
            upper.make_ascii_uppercase();
            self.by_path.get(&*upper)
        } else {
            let units: Vec<u16> = std::str::from_utf8(path).ok()?.encode_utf16().map(upcase_unit).collect();
            self.by_path.get(String::from_utf16(&units).ok()?.as_bytes())
        }
    }
}

#[cfg(test)]
mod tests {
    use stroma_vfs::{Index, Layer};

    use super::*;

    #[test]
    fn the_packed_files_answer_to_the_paths_the_game_asks_for() {
        let tmp = tempfile::tempdir().expect("(a temp folder)");
        let root = tmp.path();
        for (path, text) in [("ui\\Hud.css", "abc"), ("bin64\\x.asi", "x"), ("ui\\É.xml", "four"), ("readme.txt", "r")]
        {
            let path = root.join("Mod").join(path);
            std::fs::create_dir_all(path.parent().expect("(in a folder)")).expect("(made)");
            std::fs::write(path, text).expect("(written)");
        }
        let layer = Layer { name: "Mod".into(), dir: root.join("Mod"), target: String::new(), skip: Vec::new() };
        let bytes = Index::compile(&root.join("Game"), &[layer]).expect("(it compiles)").to_bytes();
        let files = Files::of(&Stored::new(&bytes).expect("(it reads back)"));
        assert_eq!(files.len(), 2, "not the ASI nor the readme");
        let hud = files.get(b"ui/hud.css").expect("there");
        assert_eq!(hud.size(), 3);
        // (a script mod's own file is as long as it is now)
        let own = root.join("Made").join(place::MOD_FOLDERS).join("Mod").join("Hud.css");
        std::fs::create_dir_all(own.parent().expect("(in a folder)")).expect("(made)");
        std::fs::write(&own, "abcde").expect("(written)");
        let layer = Layer { name: "Mod".into(), dir: root.join("Mod"), target: String::new(), skip: Vec::new() };
        let mut index = Index::compile(&root.join("Game"), &[layer]).expect("(it compiles)");
        index.point(r"ui\hud.css", own.clone());
        let changing = Files::of(&Stored::new(&index.to_bytes()).expect("(it reads back)"));
        let changing = changing.get(b"ui/hud.css").expect("there");
        assert_eq!(changing.size(), 5);
        std::fs::write(&own, "another scene").expect("(written)");
        assert_eq!(changing.size(), 13);
        // SAFETY: the text's bytes are never freed.
        let path = unsafe { std::slice::from_raw_parts(hud.text.data, hud.text.length as usize) };
        assert!(path.ends_with(b"/Mod/ui/Hud.css") && !path.contains(&b'\\'));
        assert!(files.get(b"/UI/HUD.css").is_some(), "a slash in front, any case");
        assert_eq!(files.get("ui/é.xml".as_bytes()).map(Served::size), Some(4));
        assert!(files.get(b"ui/none.css").is_none() && files.get(&[b'a'; 600]).is_none());
        assert!(files.get(b"bin64/x.asi").is_none());
    }
}
