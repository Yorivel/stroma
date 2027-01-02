//! Where `ReShade` goes in a game and as which DLL, worked out as its own setup does (`MainWindow.xaml.cs`): by the setup's
//! compatibility list where that knows the game's exe, else by what the exe asks Windows for.

use std::collections::BTreeMap;
use std::path::Path;

use stroma_vfs::launch::Machine;

use super::ini::Ini;

/// Where `ReShade` goes.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Place {
    /// Its DLL's path in the game's folder.
    pub file: String,
    /// The game is a 64-bit program.
    pub is_64: bool,
}

/// What the setup's list says of the exe called `exe`.
pub fn known<'a>(list: &'a Ini, exe: &str) -> BTreeMap<&'a str, &'a str> {
    let name = exe.rsplit('\\').next().unwrap_or(exe);
    let found = list.sections().into_iter().find(|(of, _)| of.eq_ignore_ascii_case(name));
    found.map_or_default(|(_, keys)| keys)
}

/// Where it goes for the game in `folder` with its `exe`, by the setup's `list`; else why it can't be a mod there, in words
/// for the user.
pub fn find(folder: &Path, exe: &str, list: &Ini) -> Result<Place, String> {
    let at = folder.join(exe);
    let unread = |e: std::io::Error| format!("The game's program {exe} can't be read: {e}.");
    let is_64 = Machine::of_exe(&at).map_err(unread)? == Machine::X64;
    let asks = stroma_vfs::image::imports(&at).map_err(unread)?;
    let known = known(list, exe);
    let dll = dll(known.get("RenderApi").copied(), known.get("ForceInstallApi") == Some(&"1"), &asks)?;
    let beside = exe.rsplit_once('\\').map_or("", |(folder, _)| folder);
    let inside = known.get("InstallTarget").copied().unwrap_or_default();
    let inside: Vec<&str> = inside.split(['\\', '/']).filter(|part| !matches!(*part, "" | ".")).collect();
    if inside.iter().any(|part| *part == ".." || part.contains(':')) {
        return Err(
            "ReShade goes into another folder there, which Stroma can't do. Use ReShade's own setup.".to_owned()
        );
    }
    let parts = std::iter::once(beside).chain(inside).chain([dll]);
    let file = parts.filter(|part| !part.is_empty()).collect::<Vec<_>>().join("\\");
    Ok(Place { file, is_64 })
}

/// The DLL it stands in for: by the list's `api` (the very one where the list `forces` it), else by the DLLs the exe `asks`
/// for.
fn dll(api: Option<&str>, forces: bool, asks: &[String]) -> Result<&'static str, String> {
    let has = |start: &str| asks.iter().any(|dll| dll.to_ascii_lowercase().starts_with(start));
    let api = api.map_or_else(
        || {
            let dxgi = has("dxgi") || has("d3d1") || asks.iter().any(|dll| dll.to_ascii_uppercase().contains("GFSDK"));
            // (the setup's order where an exe asks for several)
            let found = [
                (has("vulkan-1"), "VULKAN"),
                (dxgi, "DXGI"),
                (has("d3d8"), "D3D8"),
                (has("d3d9"), "D3D9"),
                (has("opengl32"), "OPENGL"),
                (has("ddraw"), "DDRAW"),
            ];
            found.iter().find(|(is, _)| *is).map_or_else(String::new, |(_, api)| (*api).to_owned())
        },
        str::to_ascii_uppercase,
    );
    Ok(match (api.as_str(), forces) {
        ("D3D9", _) => "d3d9.dll",
        ("D3D10", true) => "d3d10.dll",
        ("D3D11", true) => "d3d11.dll",
        ("D3D12", true) => "d3d12.dll",
        ("D3D10" | "D3D11" | "D3D12" | "DXGI", _) => "dxgi.dll",
        ("OPENGL", _) => "opengl32.dll",
        ("DDRAW", _) => "ddraw.dll",
        ("VULKAN", _) => {
            return Err("This game draws with Vulkan. ReShade is installed for the whole system there, which a mod \
                        can't do. Use ReShade's own setup."
                .to_owned())
        }
        ("D3D8", _) => {
            return Err("This game draws with Direct3D 8. ReShade needs another program for that (d3d8to9), which \
                        Stroma doesn't set up. Use ReShade's own setup."
                .to_owned())
        }
        _ => return Err("Stroma can't tell what this game draws with. Use ReShade's own setup.".to_owned()),
    })
}

/// The latest year in the text of a copyright.
pub fn newest_year(copyright: &str) -> Option<u16> {
    let numbers = copyright.split(|c: char| !c.is_ascii_digit()).filter(|part| part.len() == 4);
    numbers.filter_map(|year| year.parse().ok()).filter(|year| (1980..2100).contains(year)).max()
}

/// The `ReShade.ini` its setup writes for a game it installs into first (`ReShade` fills in the rest itself). `made`: the
/// year in the exe's copyright, by which the setup guesses how a game it doesn't know keeps its depth.
pub fn first_settings(known: &BTreeMap<&str, &str>, made: Option<u16>) -> String {
    let or_none = |key: &str| known.get(key).copied().unwrap_or("0").to_owned();
    let reversed = known.get("DepthReversed").map_or_else(
        || if made.is_some_and(|year| year >= 2012) { "1".to_owned() } else { "0".to_owned() },
        |is| (*is).to_owned(),
    );
    let depth: String =
        ["DepthCopyBeforeClears", "DepthCopyAtClearIndex", "DrawStatsHeuristic", "UseAspectRatioHeuristics"]
            .iter()
            .filter_map(|key| Some(format!("{key}={}\n", known.get(key)?)))
            .collect();
    let depth = if depth.is_empty() { depth } else { format!("[DEPTH]\n{depth}\n") };
    format!(
        "[GENERAL]\n\
         EffectSearchPaths=.\\reshade-shaders\\Shaders\\**\n\
         TextureSearchPaths=.\\reshade-shaders\\Textures\\**\n\
         PreprocessorDefinitions=RESHADE_DEPTH_LINEARIZATION_FAR_PLANE=1000.0,\
         RESHADE_DEPTH_INPUT_IS_UPSIDE_DOWN={},RESHADE_DEPTH_INPUT_IS_REVERSED={reversed},\
         RESHADE_DEPTH_INPUT_IS_LOGARITHMIC={}\n\n\
         {depth}[INPUT]\nKeyOverlay=36,0,0,0\nGamepadNavigation=0\n",
        or_none("DepthUpsideDown"),
        or_none("DepthLogarithmic"),
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    fn asks(dlls: &[&str]) -> Vec<String> {
        dlls.iter().map(|dll| (*dll).to_owned()).collect()
    }

    #[test]
    fn the_list_says_what_a_game_draws_with_else_its_exe() {
        assert_eq!(dll(Some("D3D12"), false, &[]), Ok("dxgi.dll"));
        assert_eq!(dll(Some("D3D11"), true, &[]), Ok("d3d11.dll"));
        assert_eq!(dll(Some("OpenGL"), false, &[]), Ok("opengl32.dll"));
        assert_eq!(dll(None, false, &asks(&["d3d9.dll", "D3D11.dll"])), Ok("dxgi.dll"));
        assert_eq!(dll(None, false, &asks(&["KERNEL32.dll", "d3d9.dll", "OPENGL32.dll"])), Ok("d3d9.dll"));
        assert!(dll(None, false, &asks(&["vulkan-1.dll", "dxgi.dll"])).unwrap_err().contains("Vulkan"));
        assert!(dll(Some("D3D8"), false, &[]).unwrap_err().contains("Direct3D 8"));
        assert!(dll(None, false, &asks(&["KERNEL32.dll"])).is_err());
    }

    #[test]
    fn it_goes_beside_the_exe_or_where_the_list_says() {
        let tmp = tempfile::tempdir().unwrap();
        std::fs::create_dir(tmp.path().join("bin")).unwrap();
        let mut exe = stroma_vfs::image::made_up(1, &["d3d9.dll"]);
        exe[0x44..0x46].copy_from_slice(&0x8664_u16.to_le_bytes());
        std::fs::write(tmp.path().join(r"bin\Game.exe"), exe).unwrap();
        let find = |list: &str| find(tmp.path(), r"bin\Game.exe", &Ini::parse(list)).map(|place| place.file);
        assert_eq!(find(""), Ok(r"bin\d3d9.dll".to_owned()));
        let list = "[other.exe]\nRenderApi=D3D9\n[game.exe]\nRenderApi=D3D11\nInstallTarget=sub\n";
        assert_eq!(find(list), Ok(r"bin\sub\dxgi.dll".to_owned()));
        assert!(find("[game.exe]\nRenderApi=D3D11\nInstallTarget=..\\..\\x\n").is_err());
    }

    #[test]
    fn the_first_settings_are_the_setups() {
        let list = Ini::parse("[a.exe]\nDepthReversed=1\nDepthCopyBeforeClears=2\n");
        let ini = Ini::parse(&first_settings(&known(&list, r"bin\A.exe"), None));
        assert!(ini.get("GENERAL", "PreprocessorDefinitions").unwrap().contains("IS_REVERSED=1"));
        assert_eq!(ini.get("DEPTH", "DepthCopyBeforeClears"), Some("2"));
        let unknown = |year| first_settings(&BTreeMap::new(), year);
        assert!(unknown(Some(2007)).contains("IS_REVERSED=0") && unknown(Some(2020)).contains("IS_REVERSED=1"));
        assert!(!unknown(None).contains("[DEPTH]"));
        assert_eq!(newest_year("(c) 2007-2021 CD PROJEKT"), Some(2021));
    }
}
