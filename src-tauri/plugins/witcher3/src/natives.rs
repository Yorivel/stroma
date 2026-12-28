//! Functions that mods' scripts call in programs (`import function TW3SE_GetVar(...)`): the Script Extender's, or an ASI
//! plugin's of the mod's own. Without the program the game can't use the mod's scripts, and while it looks for the mod to blame, it
//! switches others off too. A program has the names of its functions in it, so whether one is there can be known before.

use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::sync::{LazyLock, Mutex, PoisonError};

use stroma_game_api::{ModFile, Unfit};

use crate::functions::code_lines;
use crate::versions;
use stroma_game_api::text::text_of;

/// Where programs go that the game loads.
const PLACE: &str = r"bin\x64_dx12";
/// The start of the Script Extender's functions.
const EXTENDER: &str = "tw3se_";

/// The functions `text` takes from programs, outside of any class.
fn imported(text: &str) -> Vec<String> {
    let mut depth = 0_i64;
    let mut all = Vec::new();
    for line in code_lines(text) {
        let mut words = line.split(|c: char| !(c.is_alphanumeric() || c == '_')).filter(|word| !word.is_empty());
        if depth == 0 && words.next() == Some("import") {
            let mut words = words.skip_while(|word| *word == "latent");
            if words.next() == Some("function") {
                all.extend(words.next().map(str::to_owned));
            }
        }
        for c in line.chars() {
            depth += i64::from(c == '{') - i64::from(c == '}');
        }
    }
    all
}

fn is_program(path: &str) -> bool {
    path.rsplit_once('.')
        .is_some_and(|(_, end)| ["dll", "asi", "addon64"].iter().any(|kind| end.eq_ignore_ascii_case(kind)))
}

/// The programs there are: those of the mods, and those in the game's folder, its own exe the last.
fn programs(game: &Path, files: &[ModFile]) -> Vec<PathBuf> {
    let of_mods =
        files.iter().filter(|file| is_program(file.path)).filter_map(|file| Some(file.copies.last()?.source.clone()));
    let mut all: Vec<PathBuf> = of_mods.collect();
    let place = game.join(PLACE);
    for dir in [place.join("tw3se"), place.join("plugins"), place.clone()] {
        let there = std::fs::read_dir(dir).into_iter().flatten().flatten().map(|entry| entry.path());
        all.extend(there.filter(|path| is_program(&path.to_string_lossy())));
    }
    all.push(place.join("witcher3.exe"));
    all
}

/// Whether `program` has the text `name` in it, of 1- or 2-byte letters.
fn has(program: &[u8], name: &str) -> bool {
    let wide: Vec<u8> = name.encode_utf16().flat_map(u16::to_le_bytes).collect();
    let there = |name: &[u8]| memchr::memmem::find(program, name).is_some();
    there(name.as_bytes()) || there(&wide)
}

/// The first of `names` that no program has. None too when one can't be read: it may have it.
fn missing(names: &[String], programs: &[PathBuf]) -> Option<String> {
    let mut left: Vec<&String> = names.iter().collect();
    for path in programs {
        let program = match std::fs::read(path) {
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => continue,
            program => program.ok()?,
        };
        left.retain(|name| !has(&program, name));
        if left.is_empty() {
            return None;
        }
    }
    left.first().map(|name| (*name).clone())
}

/// The function that is missing (if one is), by the programs' stamp and the functions wanted.
type Kept = HashMap<(u64, Vec<String>), Option<String>>;

/// The mods' scripts that call a function in a program that isn't there.
pub fn unfit(game: &Path, files: &[ModFile]) -> Vec<Unfit> {
    // (kept, as the mod list asks after each change, and the programs are large: by what they and the names are)
    static KEPT: LazyLock<Mutex<Kept>> = LazyLock::new(Mutex::default);
    let mut wanted = Vec::new();
    for file in files {
        let lower = file.path.to_ascii_lowercase();
        // (a copy of one of the game's own scripts takes them from the game)
        let is_games =
            [r"\scripts\game\", r"\scripts\engine\", r"\scripts\core\"].iter().any(|own| lower.contains(own));
        let is_script = lower.rsplit_once('.').is_some_and(|(_, end)| end == "ws");
        let Some(copy) = file.copies.last().filter(|_| is_script && !is_games) else { continue };
        let Ok(bytes) = std::fs::read(&copy.source) else { continue };
        let names = imported(&text_of(&bytes));
        if !names.is_empty() {
            wanted.push((file.path, copy.order, names));
        }
    }
    if wanted.is_empty() {
        return Vec::new();
    }
    let programs = programs(game, files);
    let named: Vec<(String, PathBuf)> =
        programs.iter().map(|path| (path.to_string_lossy().into_owned(), path.clone())).collect();
    let stamp = versions::stamp(&named);
    let mut kept = KEPT.lock().unwrap_or_else(PoisonError::into_inner);
    kept.retain(|(of, _), _| *of == stamp);
    let mut all = Vec::new();
    for (path, order, names) in wanted {
        let lost = kept.entry((stamp, names)).or_insert_with_key(|(_, names)| missing(names, &programs));
        let Some(lost) = lost else { continue };
        let what = if lost.to_ascii_lowercase().starts_with(EXTENDER) {
            "needs The Witcher 3 Script Extender (TW3SE), which isn't there or is off".to_owned()
        } else {
            format!("needs a program (an ASI plugin) with {lost}, which isn't there or is off")
        };
        let why = format!("{what}. Without it the game switches the mod's scripts off, and often other mods' too");
        let file = path.rsplit('\\').next().unwrap_or(path).to_owned();
        all.push(Unfit { order: Some(order), file, why, needed: String::new() });
    }
    all
}

#[cfg(test)]
mod tests {
    use super::*;
    use stroma_game_api::ModCopy;

    #[test]
    fn only_functions_outside_of_classes_are_a_programs() {
        let text =
            "import function A_One() : bool;\r\n// import function No();\nimport latent function A_Two( a : int );\n\
                    import class CThing\n{\n\timport function Inside();\n}\nfunction Own() {}\n";
        assert_eq!(imported(text), ["A_One", "A_Two"]);
    }

    #[test]
    fn a_script_without_its_program_is_told() {
        let dir = tempfile::tempdir().unwrap();
        let write = |name: &str, bytes: &[u8]| {
            let path = dir.path().join(name);
            std::fs::create_dir_all(path.parent().unwrap()).unwrap();
            std::fs::write(&path, bytes).unwrap();
            path
        };
        let script = write("a.ws", b"import function TW3SE_GetVar( key : string ) : string;\n");
        let other = write("b.ws", b"import function Fog_Set();\n");
        let wide: Vec<u8> = "Fog_Set".encode_utf16().flat_map(u16::to_le_bytes).collect();
        let program = write("fog.asi", &[b"MZ..", &wide[..]].concat());
        let file = |path, order, source: &Path| ModFile {
            path,
            copies: vec![ModCopy { order, from: "", source: source.to_owned(), over: &[] }],
        };
        let mut files = vec![
            file(r"Mods\modA\content\scripts\a.ws", 0, &script),
            file(r"Mods\modB\content\scripts\b.ws", 1, &other),
            file(r"Mods\modC\content\scripts\game\r4game.ws", 2, &script),
        ];
        let game = dir.path().join("game");
        let told = |files: &[ModFile]| unfit(&game, files).iter().map(|one| one.order).collect::<Vec<_>>();
        assert_eq!(told(&files), [Some(0), Some(1)]);
        assert!(unfit(&game, &files)[0].why.starts_with("needs The Witcher 3 Script Extender"));
        files.push(file(r"bin\x64_dx12\fog.asi", 1, &program));
        assert_eq!(told(&files), [Some(0)]);
        // (put into the game's folder by hand)
        write(r"game\bin\x64_dx12\tw3se\tw3se.dll", b"..TW3SE_GetVar..");
        assert_eq!(told(&files), []);
    }
}
