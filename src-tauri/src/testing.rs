//! Helpers the crate's tests share (games set up for tests: `games::tests`).

use std::path::Path;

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
