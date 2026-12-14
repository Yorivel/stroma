//! The VFS end to end without a game (docs/VFS.md milestone 2): an index compiled from a game folder and a mod,
//! `vfs-probe` started through `stroma_vfs::launch` with `StromaVFS.dll`, and what the probe saw.

use std::collections::HashMap;
use std::ffi::OsStr;
use std::path::{Path, PathBuf};

use stroma_vfs::{Index, Layer};

fn files(root: &Path, paths: &[(&str, &str)]) {
    for (path, text) in paths {
        let path = root.join(path);
        std::fs::create_dir_all(path.parent().expect("(in a folder)")).expect("(a temp folder)");
        std::fs::write(path, text).expect("(a temp folder)");
    }
}

/// The folder `StromaVFS.dll` is built in. `cargo test` builds no cdylib for an integration test, so the test asks
/// cargo for it, the way `cargo build` reports its artifacts.
fn dll_dir() -> PathBuf {
    let out = std::process::Command::new(env!("CARGO"))
        .args(["build", "--lib", "--message-format=json", "--manifest-path", env!("CARGO_MANIFEST_PATH")])
        .output()
        .expect("(cargo runs)");
    assert!(out.status.success(), "StromaVFS.dll builds");
    String::from_utf8_lossy(&out.stdout)
        .lines()
        .filter_map(|l| serde_json::from_str::<serde_json::Value>(l).ok())
        .flat_map(|m| m["filenames"].as_array().cloned().unwrap_or_default())
        .filter_map(|f| f.as_str().map(PathBuf::from))
        .find(|f| f.file_name() == Some(OsStr::new(stroma_vfs::launch::DLL)))
        .and_then(|f| f.parent().map(Path::to_path_buf))
        .expect("cargo names StromaVFS.dll")
}

/// The probe's lines for `paths`, by (way, path): started through the VFS with `index`, or plainly.
fn probe(game: &Path, paths: &[&str], index: Option<&Path>) -> HashMap<(String, String), String> {
    let exe = PathBuf::from(env!("CARGO_BIN_EXE_vfs-probe"));
    let out = tempfile::NamedTempFile::new().expect("(a temp file)");
    let mut args: Vec<&OsStr> = vec![out.path().as_os_str(), game.as_os_str()];
    args.extend(paths.iter().map(OsStr::new));
    match index {
        Some(index) => {
            let child = stroma_vfs::launch::launch(&exe, &args, game, &dll_dir(), index, game).expect("(it starts)");
            assert_eq!(child.wait().expect("(it ends)"), 0);
        }
        None => assert!(std::process::Command::new(&exe).args(&args).status().expect("(it runs)").success()),
    }
    std::fs::read_to_string(out.path())
        .expect("(the probe wrote its lines)")
        .lines()
        .filter_map(|l| {
            let mut parts = l.splitn(3, '\t');
            Some(((parts.next()?.to_owned(), parts.next()?.to_owned()), parts.next()?.to_owned()))
        })
        .collect()
}

#[test]
fn a_program_started_through_the_vfs_sees_the_mods_files() {
    let tmp = tempfile::tempdir().expect("(a temp folder)");
    let root = tmp.path();
    let game = root.join("Game");
    files(&game, &[("data\\vanilla.txt", "vanilla"), ("data\\replaced.txt", "vanilla")]);
    files(&root.join("Mod"), &[("data\\replaced.txt", "from the mod"), ("data\\new.txt", "new")]);
    let layers = [Layer { name: "Mod".into(), dir: root.join("Mod"), target: String::new(), skip: Vec::new() }];
    let index = Index::compile(&game, &layers).expect("(it compiles)");
    let index_path = root.join("Index.bin");
    std::fs::write(&index_path, index.to_bytes()).expect("(a temp folder)");
    let paths = ["data\\vanilla.txt", "data\\replaced.txt", "DATA\\NEW.TXT"];

    let plain = probe(&game, &paths, None);
    assert_eq!(plain[&("std".into(), "data\\replaced.txt".into())], "vanilla");
    assert_eq!(plain[&("std".into(), "DATA\\NEW.TXT".into())], "(none)");

    let seen = probe(&game, &paths, Some(&index_path));
    for way in ["createfile", "std"] {
        assert_eq!(seen[&(way.into(), "data\\vanilla.txt".into())], "vanilla", "{way}");
        assert_eq!(seen[&(way.into(), "data\\replaced.txt".into())], "from the mod", "{way}");
        assert_eq!(seen[&(way.into(), "DATA\\NEW.TXT".into())], "new", "{way}");
    }
    assert_eq!(seen[&("attributes".into(), "DATA\\NEW.TXT".into())], "found");
    assert_eq!(seen[&("attributesex".into(), "data\\replaced.txt".into())], "12");
    assert!(!game.join("data\\new.txt").exists(), "nothing was written into the game's folder");
}
