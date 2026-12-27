//! Where a mod's file belongs in Crimson Desert, by its game path (`\` between parts, any case). The plugin asks it for
//! each file of a launch, the in-game loader (`loader\`, which includes this file) for each file of the index.

/// Where a mod's file belongs.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Place {
    /// The game's own folder (`bin64\`, `meta\`, `dlc\`): a real file, the virtual file system's.
    GameFolder,
    /// The packed data, at this path in the packs: the loader's.
    Packed,
    /// Not packed data as it is: DMM's partial files (`.merge`, `.patch`, JSON) and a game file at the mod's top (its
    /// folder found by its name) become some before a launch (`make.rs`); a prebuilt pack or a list of the game's packs
    /// (`meta\0.papgt`), nothing can use: laid over the game's own, it could no longer find its files.
    Unready,
    /// A readme, a picture: nothing the game reads.
    Document,
}

/// The game's list of its packs.
pub const PACK_LIST: &str = r"meta\0.papgt";

/// Where the folders are that script mods find through DMM's list (`by_group.rs`), among the made files: what is in them may
/// change while the game runs.
pub const MOD_FOLDERS: &str = r"bin64\dmm\mods";

/// Where the file at `path` belongs.
pub fn of(path: &str) -> Place {
    let is = |name: &str, of: &[&str]| of.iter().any(|n| name.eq_ignore_ascii_case(n));
    let extension = path.rsplit(['\\', '.']).next().filter(|e| e.len() < path.len()).unwrap_or_default();
    let Some((top, _)) = path.split_once('\\') else {
        // (the one file the game has at its packs' top)
        return if path.eq_ignore_ascii_case("paconfig.txt") {
            Place::Packed
        } else if is(extension, &["txt", "md", "rtf", "pdf", "url", "png", "jpg", "jpeg", "gif", "webp", "ini", "log"])
            || !path.contains('.')
        {
            Place::Document
        } else {
            Place::Unready
        };
    };
    let is_group = |name: &str| name.len() == 4 && name.bytes().all(|b| b.is_ascii_digit());
    let of_a_dlc = is(top, &["dlc"]) && path.split('\\').nth(2).is_some_and(is_group);
    let pack_group = is_group(top) || of_a_dlc || path.eq_ignore_ascii_case(PACK_LIST);
    if pack_group {
        Place::Unready
    } else if is(top, &["bin64", "meta", "dlc"]) {
        Place::GameFolder
    } else if is(extension, &["merge", "patch"]) {
        Place::Unready
    } else {
        Place::Packed
    }
}

#[cfg(test)]
mod tests {
    use super::{of, Place};

    #[test]
    fn each_file_has_its_place() {
        for (path, place) in [
            (r"bin64\OutfitManager.asi", Place::GameFolder),
            (r"BIN64\sub\x.ini", Place::GameFolder),
            (r"meta\0.pathc", Place::GameFolder),
            (r"character\texture\x.dds", Place::Packed),
            (r"ui\hud.css", Place::Packed),
            (r"UI\hud.css.merge", Place::Unready),
            (r"ui\menu.xml.patch", Place::Unready),
            (r"0036\0.paz", Place::Unready),
            (r"Meta\0.papgt", Place::Unready),
            (r"dlc\dlc_01\0020\0.pamt", Place::Unready),
            (r"dlc\dlc_01\x.bin", Place::GameFolder),
            ("paconfig.txt", Place::Packed),
            ("README.txt", Place::Document),
            ("LICENSE", Place::Document),
            ("preview.png", Place::Document),
            ("No Pointing.json", Place::Unready),
            ("phm_description_player_kliff.xml", Place::Unready),
        ] {
            assert_eq!(of(path), place, "{path}");
        }
    }
}
