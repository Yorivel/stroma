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

/// The probe's lines for `paths`, by (way, path): started through the VFS with `index` (its access log and
/// `Game Output` beside it), or plainly.
fn probe(game: &Path, paths: &[&str], index: Option<&Path>) -> HashMap<(String, String), String> {
    let exe = PathBuf::from(env!("CARGO_BIN_EXE_vfs-probe"));
    let out = tempfile::NamedTempFile::new().expect("(a temp file)");
    let mut args: Vec<&OsStr> = vec![out.path().as_os_str(), game.as_os_str()];
    args.extend(paths.iter().map(OsStr::new));
    match index {
        Some(index) => {
            let (dll_dir, log, output) =
                (dll_dir(), index.with_file_name("Access.log"), index.with_file_name("Game Output"));
            let vfs = stroma_vfs::launch::Vfs { dll_dir: &dll_dir, index, game, log: &log, output: &output };
            let child = stroma_vfs::launch::launch(&exe, &args, game, &vfs).expect("(it starts)");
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
    let log = std::fs::read_to_string(root.join("Access.log")).expect("(the DLL wrote its access log)");
    let logged: Vec<_> = stroma_vfs::access::read(&log).into_iter().map(|a| (a.layer, a.path)).collect();
    assert_eq!(logged, [(0, "data\\replaced.txt".into()), (0, "DATA\\NEW.TXT".into())], "each mod file once");
    assert!(!game.join("data\\new.txt").exists(), "nothing was written into the game's folder");
}

#[test]
fn a_program_started_through_the_vfs_lists_the_merged_folders() {
    let tmp = tempfile::tempdir().expect("(a temp folder)");
    let root = tmp.path();
    let game = root.join("Game");
    files(&game, &[("data\\vanilla.txt", "vanilla"), ("data\\replaced.txt", "vanilla"), ("game.exe", "")]);
    files(
        &root.join("Mod"),
        &[("data\\replaced.txt", "from the mod"), ("data\\new.txt", "new"), ("Extra\\deep.txt", "deep")],
    );
    let layers = [Layer { name: "Mod".into(), dir: root.join("Mod"), target: String::new(), skip: Vec::new() }];
    let index = Index::compile(&game, &layers).expect("(it compiles)");
    let index_path = root.join("Index.bin");
    std::fs::write(&index_path, index.to_bytes()).expect("(a temp folder)");
    let paths = ["data\\*", "*", "Extra\\*", "data\\re*", "data\\*.TXT", "data\\nothing*", "extra\\deep.txt"];

    let plain = probe(&game, &paths, None);
    assert_eq!(plain[&("find".into(), "data\\*".into())], "./|../|replaced.txt:7|vanilla.txt:7");
    assert_eq!(plain[&("find".into(), "Extra\\*".into())], "(none)");

    let seen = probe(&game, &paths, Some(&index_path));
    let find = |path: &str| seen[&("find".into(), path.into())].clone();
    assert_eq!(find("data\\*"), "./|../|new.txt:3|replaced.txt:12|vanilla.txt:7");
    assert_eq!(find("*"), "./|../|data/|Extra/|game.exe:0");
    assert_eq!(find("Extra\\*"), "./|../|deep.txt:4");
    assert_eq!(find("data\\re*"), "replaced.txt:12");
    assert_eq!(find("data\\*.TXT"), "new.txt:3|replaced.txt:12|vanilla.txt:7");
    assert_eq!(find("data\\nothing*"), "(none)");
    assert_eq!(seen[&("readdir".into(), "data".into())], "new.txt|replaced.txt|vanilla.txt");
    assert_eq!(seen[&("readdir".into(), "Extra".into())], "deep.txt");
    assert_eq!(seen[&("std".into(), "extra\\deep.txt".into())], "deep");
    assert!(!game.join("Extra").exists(), "nothing was written into the game's folder");
}

#[test]
fn what_a_program_makes_goes_to_game_output() {
    let tmp = tempfile::tempdir().expect("(a temp folder)");
    let root = tmp.path();
    let game = root.join("Game");
    files(&game, &[("data\\vanilla.txt", "vanilla")]);
    files(&root.join("Mod"), &[("data\\replaced.txt", "from the mod")]);
    let layers = [Layer { name: "Mod".into(), dir: root.join("Mod"), target: String::new(), skip: Vec::new() }];
    let index = Index::compile(&game, &layers).expect("(it compiles)");
    let index_path = root.join("Index.bin");
    std::fs::write(&index_path, index.to_bytes()).expect("(a temp folder)");
    let paths = [
        "write:data\\vanilla.txt",
        "write:data\\replaced.txt",
        "write:data\\created.txt",
        "mkdir:Made",
        "write:Made\\inside.txt",
        "write:nowhere\\x.txt",
        "data\\vanilla.txt",
        "data\\replaced.txt",
        "data\\created.txt",
        "made\\inside.txt",
        "data\\*",
        "Made\\*",
        "*",
    ];

    let seen = probe(&game, &paths, Some(&index_path));
    for path in ["data\\vanilla.txt", "data\\replaced.txt", "data\\created.txt", "Made\\inside.txt"] {
        assert_eq!(seen[&("write".into(), path.into())], "ok", "{path}");
    }
    assert_eq!(seen[&("mkdir".into(), "Made".into())], "ok");
    assert_eq!(seen[&("write".into(), "nowhere\\x.txt".into())], "failed", "(no such folder, as without the VFS)");
    for path in ["data\\vanilla.txt", "data\\replaced.txt", "data\\created.txt", "made\\inside.txt"] {
        assert_eq!(seen[&("std".into(), path.into())], "written!", "{path}");
    }
    let find = |path: &str| seen[&("find".into(), path.into())].clone();
    assert_eq!(find("data\\*"), "./|../|created.txt:8|replaced.txt:8|vanilla.txt:8");
    assert_eq!(find("Made\\*"), "./|../|inside.txt:8");
    assert_eq!(find("*"), "./|../|data/|Made/");

    let read = |path: &Path| std::fs::read_to_string(path).expect("(it is there)");
    assert_eq!(read(&game.join("data\\vanilla.txt")), "vanilla", "the game's file is untouched");
    assert_eq!(read(&root.join("Mod\\data\\replaced.txt")), "from the mod", "the mod's file is untouched");
    assert!(!game.join("data\\created.txt").exists() && !game.join("Made").exists() && !game.join("nowhere").exists());
    let output = root.join("Game Output");
    for path in ["data\\vanilla.txt", "data\\replaced.txt", "data\\created.txt", "Made\\inside.txt"] {
        assert_eq!(read(&output.join(path)), "written!", "{path}");
    }
}

#[test]
fn a_file_that_exists_is_copied_to_game_output_on_the_first_real_write() {
    let tmp = tempfile::tempdir().expect("(a temp folder)");
    let root = tmp.path();
    let game = root.join("Game");
    let names = ["std.txt", "append.txt", "rw.txt", "map.txt", "touch.txt"];
    files(&game, &names.map(|n| (n, "vanilla")));
    files(&root.join("Mod"), &[("modded.txt", "from the mod")]);
    let layers = [Layer { name: "Mod".into(), dir: root.join("Mod"), target: String::new(), skip: Vec::new() }];
    let index = Index::compile(&game, &layers).expect("(it compiles)");
    let index_path = root.join("Index.bin");
    std::fs::write(&index_path, index.to_bytes()).expect("(a temp folder)");
    let paths = [
        "stdwrite:std.txt",
        "append:append.txt",
        "append:modded.txt",
        "rw:rw.txt",
        "map:map.txt",
        "touch:touch.txt",
        "std.txt",
        "append.txt",
        "modded.txt",
        "rw.txt",
        "map.txt",
        "touch.txt",
    ];

    let seen = probe(&game, &paths, Some(&index_path));
    for (way, path) in paths.iter().filter_map(|p| p.split_once(':')) {
        assert_eq!(seen[&(way.into(), path.into())], "ok", "{way}:{path}");
    }
    let expected = [
        ("std.txt", "written!"),
        ("append.txt", "vanilla+more"),
        ("modded.txt", "from the mod+more"),
        ("rw.txt", "vanilla!"),
        ("map.txt", "Vanilla"),
    ];
    let output = root.join("Game Output");
    let read = |path: &Path| std::fs::read_to_string(path).expect("(it is there)");
    for (path, text) in expected {
        assert_eq!(seen[&("std".into(), path.into())], text, "{path}, as the program sees it");
        assert_eq!(read(&output.join(path)), text, "{path}, in Game Output");
    }
    for name in names {
        assert_eq!(read(&game.join(name)), "vanilla", "the game's {name} is untouched");
    }
    assert_eq!(read(&root.join("Mod\\modded.txt")), "from the mod", "the mod's file is untouched");
    assert_eq!(seen[&("std".into(), "touch.txt".into())], "vanilla");
    assert!(!output.join("touch.txt").exists(), "opened for writing but never written: not copied");
}
