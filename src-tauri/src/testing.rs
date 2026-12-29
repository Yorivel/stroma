//! Helpers the crate's tests share (games set up for tests: `games::tests`).

use std::path::Path;

#[cfg(windows)]
use stroma_game_api::{GamePlugin, ProfileFolders};

/// Puts files under `root`, each with its content, making their folders.
pub fn files<C: AsRef<[u8]>>(root: &Path, files: &[(&str, C)]) {
    for (path, content) in files {
        let path = root.join(path);
        std::fs::create_dir_all(path.parent().unwrap()).unwrap();
        std::fs::write(path, content).unwrap();
    }
}

/// Puts files under `root` whose content doesn't matter (`x`).
pub fn touch(root: &Path, paths: &[&str]) {
    for path in paths {
        files(root, &[(path, "x")]);
    }
}

/// A game with the profile folders it is given.
#[cfg(windows)]
pub struct Keeps(pub ProfileFolders);

#[cfg(windows)]
impl GamePlugin for Keeps {
    fn game(&self) -> &stroma_game_api::Game {
        &stroma_crimson_desert::GAME
    }
    fn profile_folders(&self) -> ProfileFolders {
        self.0
    }
}

/// A game whose saves are the folder `Saves` in `dir`, and whose settings the file `Settings\a.ini`. None: `dir` isn't
/// under `%LOCALAPPDATA%` (the temp folder is elsewhere), and a plugin can't name it.
#[cfg(windows)]
pub fn keeps_under_local(dir: &Path) -> Option<Keeps> {
    let local = crate::desktop::known_folder("%LOCALAPPDATA%").expect("(Windows has one)");
    let rel = dir.strip_prefix(local).ok()?.display();
    let leak = |text: String| -> &'static str { Box::leak(text.into_boxed_str()) };
    let saves = leak(format!(r"%LOCALAPPDATA%\{rel}\Saves"));
    let settings = leak(format!(r"%LOCALAPPDATA%\{rel}\Settings\a.ini"));
    Some(Keeps(ProfileFolders {
        saves: Box::leak(Box::new([saves])),
        settings: Box::leak(Box::new([settings])),
        optional: &[],
        save: None,
    }))
}
