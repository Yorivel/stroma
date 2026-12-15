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
    /// folder found by its name) become some before a launch (`make.rs`); a prebuilt pack, nothing can use.
    Unready,
    /// A readme, a picture: nothing the game reads.
    Document,
}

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
    let pack_group = top.len() == 4 && top.bytes().all(|b| b.is_ascii_digit());
    if is(top, &["bin64", "meta", "dlc"]) {
        Place::GameFolder
    } else if pack_group || is(extension, &["merge", "patch"]) {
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
