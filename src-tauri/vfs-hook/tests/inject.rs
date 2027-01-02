//! The VFS end to end without a game (docs/VFS.md milestone 2): an index compiled from a game folder and a mod,
//! `vfs-probe` started through `stroma_vfs::launch` with `StromaVFS.dll`, and what the probe saw.

use std::collections::HashMap;
use std::ffi::OsStr;
use std::path::{Path, PathBuf};
use std::sync::OnceLock;

use stroma_vfs::access::{Event, Loaded};
use stroma_vfs::launch::Machine;
use stroma_vfs::{Index, Layer};

fn files(root: &Path, paths: &[(&str, &str)]) {
    for (path, text) in paths {
        let path = root.join(path);
        std::fs::create_dir_all(path.parent().expect("(in a folder)")).expect("(a temp folder)");
        std::fs::write(path, text).expect("(a temp folder)");
    }
}

/// The folder with the DLLs and their loaders, for 64-bit and 32-bit programs, by the names Stroma gives them. `cargo
/// test` builds no cdylib for an integration test, so the test asks cargo for them, once.
fn dll_dir() -> &'static Path {
    static DIR: OnceLock<PathBuf> = OnceLock::new();
    DIR.get_or_init(|| {
        let dir = Path::new(env!("CARGO_TARGET_TMPDIR")).join("vfs");
        std::fs::create_dir_all(&dir).expect("(cargo's own folder)");
        let loader = env!("CARGO_MANIFEST_PATH").replace("vfs-hook", "vfs-load");
        let loader = ["--bin", "StromaLoad", "--manifest-path", &loader];
        let put = |from: PathBuf, name: &str| {
            std::fs::copy(from, dir.join(name)).expect("(a copy)");
        };
        put(built(env!("CARGO_MANIFEST_PATH"), "StromaVFS.dll"), Machine::X64.dll());
        put(x86(&["--lib"], "StromaVFS.dll"), Machine::X86.dll());
        put(built_with(&loader, "StromaLoad.exe"), Machine::X64.loader());
        let x86 = ["--target", "i686-pc-windows-msvc"];
        put(built_with(&[&loader[..], &x86].concat(), "StromaLoad.exe"), Machine::X86.loader());
        dir
    })
}

/// The DLL `file` of the crate at `manifest`, built for the test.
fn built(manifest: &str, file: &str) -> PathBuf {
    built_with(&["--lib", "--manifest-path", manifest], file)
}

/// The file `file` cargo builds of this crate with `args`, for x86.
fn x86(args: &[&str], file: &str) -> PathBuf {
    let of = ["--target", "i686-pc-windows-msvc", "--manifest-path", env!("CARGO_MANIFEST_PATH")];
    built_with(&[args, &of].concat(), file)
}

/// The probes to test with: built as the tests are, and for x86.
fn probes() -> [PathBuf; 2] {
    [PathBuf::from(env!("CARGO_BIN_EXE_vfs-probe")), x86(&["--bin", "vfs-probe"], "vfs-probe.exe")]
}

/// The file `file` cargo builds with `args`, built for the test.
fn built_with(args: &[&str], file: &str) -> PathBuf {
    let out = std::process::Command::new(env!("CARGO"))
        .args(["build", "--message-format=json"])
        .args(if cfg!(debug_assertions) { &[][..] } else { &["--release"] })
        .args(args)
        .output()
        .expect("(cargo runs)");
    assert!(out.status.success(), "{file} builds");
    String::from_utf8_lossy(&out.stdout)
        .lines()
        .filter_map(|l| serde_json::from_str::<serde_json::Value>(l).ok())
        .flat_map(|m| m["filenames"].as_array().cloned().unwrap_or_default())
        .filter_map(|f| f.as_str().map(PathBuf::from))
        .find(|f| f.file_name() == Some(OsStr::new(file)))
        .unwrap_or_else(|| panic!("cargo names {file}"))
}

/// Says what a .NET Framework program sees of `<folder>\data`: `<bits> <the text of new.txt> <how many files>`, a line in
/// the file named second; then it runs the programs named after it, which do the same (the probe in a
/// file of its own, its place in the list added to the name).
const FRAMEWORK: &str = r#"using System; using System.IO; using System.Diagnostics;
class P { static void Main(string[] a) {
    string made = Path.Combine(a[0], "data", "new.txt");
    File.AppendAllText(a[1], IntPtr.Size * 8 + " " + (File.Exists(made) ? File.ReadAllText(made) : "(none)") + " "
        + Directory.GetFiles(Path.Combine(a[0], "data")).Length + "\n");
    for (int i = 2; i < a.Length; i++) {
        bool probe = Path.GetFileName(a[i]) == "vfs-probe.exe";
        var child = new ProcessStartInfo(a[i], probe ? "\"" + a[1] + "." + i + "\" \"" + a[0] + "\" data\\new.txt"
            : "\"" + a[0] + "\" \"" + a[1] + "\"");
        child.UseShellExecute = false;
        Process.Start(child).WaitForExit();
    }
} }"#;

/// [`FRAMEWORK`] built for `platform` (`x64`, `x86` or `anycpu`) in `folder`, by the compiler Windows brings.
fn framework(folder: &Path, platform: &str) -> PathBuf {
    let windows = PathBuf::from(std::env::var_os("SystemRoot").expect("(Windows)"));
    let source = folder.join("P.cs");
    std::fs::create_dir_all(folder).expect("(a temp folder)");
    std::fs::write(&source, FRAMEWORK).expect("(a temp folder)");
    let exe = folder.join(format!("{platform}.exe"));
    let built = std::process::Command::new(windows.join(r"Microsoft.NET\Framework64\v4.0.30319\csc.exe"))
        .arg("-nologo")
        .arg(format!("-platform:{platform}"))
        .arg(format!("-out:{}", exe.display()))
        .arg(&source)
        .output()
        .expect("(Windows has it)");
    assert!(built.status.success(), "{}", String::from_utf8_lossy(&built.stdout));
    exe
}

#[test]
fn programs_of_net_framework_and_what_they_start_see_the_mods_files() {
    let tmp = tempfile::tempdir().expect("(a temp folder)");
    let root = tmp.path();
    let game = root.join("Game");
    files(&game, &[("data\\vanilla.txt", "vanilla")]);
    files(&root.join("Mod"), &[("data\\new.txt", "new"), ("tools\\say.bat", "@echo batch>>%2")]);
    let layers = [Layer { name: "Mod".into(), dir: root.join("Mod"), target: String::new(), skip: Vec::new() }];
    let index_path = root.join("Index.bin");
    std::fs::write(&index_path, Index::compile(&game, &layers).expect("(it compiles)").to_bytes()).expect("(written)");
    let platforms = [("x64", 64), ("x86", 32), ("anycpu", 64)];
    let programs = platforms.map(|(platform, _)| framework(&root.join("Tool"), platform));
    // (each kind starts each kind: .NET's, then ordinary ones, then a batch file only the mod has)
    let children = [&programs[..], &probes(), &[game.join("tools\\say.bat")]].concat();
    for ((platform, bits), exe) in platforms.into_iter().zip(&programs) {
        let seen = root.join(format!("{platform}.txt"));
        let (log, output) = (root.join("Access.log"), root.join("Game Output"));
        let vfs = stroma_vfs::launch::Vfs {
            dll_dir: dll_dir(),
            index: &index_path,
            game: &game,
            log: &log,
            output: &output,
            asi_exe: None,
        };
        let args: Vec<&OsStr> =
            [game.as_os_str(), seen.as_os_str()].into_iter().chain(children.iter().map(|c| c.as_os_str())).collect();
        let program = stroma_vfs::launch::launch(exe, &args, root, &[], &vfs).expect("(it starts)");
        assert_eq!(program.wait().expect("(it ends)"), 0, "{platform} runs to its end");
        let expected: String = [bits, 64, 32, 64].map(|bits| format!("{bits} new 2\n")).concat() + "batch\r\n";
        assert_eq!(std::fs::read_to_string(&seen).expect("(it wrote)"), expected, "{platform}, then what it started");
        for place in [5, 6] {
            let lines = std::fs::read_to_string(root.join(format!("{platform}.txt.{place}"))).expect("(it wrote)");
            assert!(
                lines.starts_with("vfs\t\tloaded") && lines.contains("std\tdata\\new.txt\t"),
                "{platform}: {lines}"
            );
        }
    }
}

/// The probe's lines for `paths`, by (way, path): started through the VFS with `index` (its access log and
/// `Game Output` beside it), or plainly.
fn probe(game: &Path, paths: &[&str], index: Option<&Path>) -> HashMap<(String, String), String> {
    probe_at(game, game, paths, index)
}

/// [`probe`], the probe opening the paths in `folder` (the game's folder written another way).
fn probe_at(game: &Path, folder: &Path, paths: &[&str], index: Option<&Path>) -> HashMap<(String, String), String> {
    probe_as(&PathBuf::from(env!("CARGO_BIN_EXE_vfs-probe")), None, game, folder, paths, index)
}

/// [`probe_at`] with the probe at `exe` (a copy in the game's folder), loading ASI mods when `asi_exe` names it.
fn probe_as(
    exe: &Path,
    asi_exe: Option<&str>,
    game: &Path,
    folder: &Path,
    paths: &[&str],
    index: Option<&Path>,
) -> HashMap<(String, String), String> {
    probe_with(exe, asi_exe, game, folder, paths, index, &[])
}

/// [`probe_as`] with these environment `vars` set too.
fn probe_with(
    exe: &Path,
    asi_exe: Option<&str>,
    game: &Path,
    folder: &Path,
    paths: &[&str],
    index: Option<&Path>,
    vars: &[(&str, &str)],
) -> HashMap<(String, String), String> {
    let out = tempfile::NamedTempFile::new().expect("(a temp file)");
    let mut args: Vec<&OsStr> = vec![out.path().as_os_str(), folder.as_os_str()];
    args.extend(paths.iter().map(OsStr::new));
    if let Some(index) = index {
        let (dll_dir, log, output) =
            (dll_dir(), index.with_file_name("Access.log"), index.with_file_name("Game Output"));
        let asi_exe = asi_exe.map(OsStr::new);
        let vfs = stroma_vfs::launch::Vfs { dll_dir, index, game, log: &log, output: &output, asi_exe };
        let child = stroma_vfs::launch::launch(exe, &args, game, vars, &vfs).expect("(it starts)");
        assert_eq!(child.wait().expect("(it ends)"), 0);
    } else {
        // (as Windows starts a game: no test folders in PATH, where the DLL would be found by chance)
        let system = PathBuf::from(std::env::var_os("SystemRoot").expect("(Windows)")).join("System32");
        let ran = std::process::Command::new(exe).args(&args).env("PATH", system).status();
        assert!(ran.expect("(it runs)").success());
    }
    let text = std::fs::read_to_string(out.path()).expect("(the probe wrote its lines)");
    // (shown when a test fails: what the probe saw, and the DLL's log; CI's Windows differs from ours, #49)
    eprintln!("probe {}:\n{text}", exe.display());
    if let Some(log) = index.and_then(|index| std::fs::read_to_string(index.with_file_name("Access.log")).ok()) {
        eprintln!("Access.log:\n{log}");
    }
    text.lines()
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
    let paths = ["data\\vanilla.txt", "data\\replaced.txt", "DATA\\NEW.TXT", "header:"];

    let plain = probe(&game, &paths, None);
    assert_eq!(plain[&("std".into(), "data\\replaced.txt".into())], "vanilla");
    assert_eq!(plain[&("std".into(), "DATA\\NEW.TXT".into())], "(none)");

    let seen = probe(&game, &paths, Some(&index_path));
    for way in ["createfile", "std"] {
        assert_eq!(seen[&(way.into(), "data\\vanilla.txt".into())], "vanilla", "{way}");
        assert_eq!(seen[&(way.into(), "data\\replaced.txt".into())], "from the mod", "{way}");
        assert_eq!(seen[&(way.into(), "DATA\\NEW.TXT".into())], "new", "{way}");
    }
    assert_eq!(seen[&("header".into(), String::new())], "ok", "as in its file (Steam's DRM wrapper checks it)");
    assert_eq!(seen[&("attributes".into(), "DATA\\NEW.TXT".into())], "found");
    assert_eq!(seen[&("attributesex".into(), "data\\replaced.txt".into())], "12");
    for (path, size) in [("data\\vanilla.txt", "7"), ("data\\replaced.txt", "12"), ("DATA\\NEW.TXT", "3")] {
        // (older versions of Windows don't have it)
        assert!([size, "(no such call)"].contains(&&*seen[&("byname".into(), path.into())]), "{path}");
    }
    let log = std::fs::read_to_string(root.join("Access.log")).expect("(the DLL wrote its access log)");
    let opened = |layer, path: &str| Event::Opened { layer, path: path.into() };
    assert_eq!(
        stroma_vfs::access::read(&log),
        [
            Event::Began("vfs-probe.exe".into()),
            Event::Step { part: false, done: [0, 0], doing: String::new() },
            opened(0, "data\\replaced.txt"),
            opened(0, "DATA\\NEW.TXT")
        ],
        "nothing more to mount, then each mod file once"
    );
    assert!(!game.join("data\\new.txt").exists(), "nothing was written into the game's folder");
}

#[test]
fn a_32_bit_program_gets_the_32_bit_dll() {
    // (The Witcher's exe is 32-bit: the probe and the DLL built for x86, the launcher 64-bit as Stroma is)
    const X86: [&str; 2] = ["--target", "i686-pc-windows-msvc"];
    let manifest = env!("CARGO_MANIFEST_PATH");
    let exe = built_with(&[&["--bin", "vfs-probe", "--manifest-path", manifest][..], &X86].concat(), "vfs-probe.exe");
    assert_eq!(Machine::of_exe(&exe).expect("(it reads)"), Machine::X86);
    let tmp = tempfile::tempdir().expect("(a temp folder)");
    let root = tmp.path();
    let game = root.join("Game");
    files(&game, &[("data\\replaced.txt", "vanilla")]);
    files(&root.join("Mod"), &[("data\\replaced.txt", "from the mod"), ("Override\\new.txt", "new")]);
    let layers = [Layer { name: "Mod".into(), dir: root.join("Mod"), target: String::new(), skip: Vec::new() }];
    let index_path = root.join("Index.bin");
    std::fs::write(&index_path, Index::compile(&game, &layers).expect("(it compiles)").to_bytes()).expect("(written)");
    let out = root.join("seen.txt");
    let paths = ["data\\replaced.txt", "Override\\new.txt", "header:"];
    let args: Vec<&OsStr> = [out.as_os_str(), game.as_os_str()].into_iter().chain(paths.map(OsStr::new)).collect();
    let (log, output) = (root.join("Access.log"), root.join("Game Output"));
    let dll_dir = dll_dir();
    let vfs =
        stroma_vfs::launch::Vfs { dll_dir, index: &index_path, game: &game, log: &log, output: &output, asi_exe: None };
    let child = stroma_vfs::launch::launch(&exe, &args, &game, &[], &vfs).expect("(it starts)");
    assert_eq!(child.wait().expect("(it ends)"), 0);
    let seen = std::fs::read_to_string(&out).expect("(the probe wrote its lines)");
    eprintln!("probe (x86):\n{seen}");
    assert!(seen.contains("header\t\tok"), "as in its file");
    for path in ["data\\replaced.txt", "Override\\new.txt"] {
        let line = seen.lines().find(|l| l.starts_with(&format!("std\t{path}\t"))).expect("(the probe read it)");
        assert!(line.ends_with(if path.starts_with("data") { "from the mod" } else { "new" }), "{line}");
    }
}

#[test]
fn a_32_bit_games_folder_dll_serves_the_mods_with_the_exe_as_it_is() {
    // (The Witcher: its DRM wrapper refuses a changed exe, so its folder DLL brings the VFS; all three built for x86)
    const X86: [&str; 2] = ["--target", "i686-pc-windows-msvc"];
    let manifest = env!("CARGO_MANIFEST_PATH");
    let proxy_manifest = manifest.replace("vfs-hook", "vfs-proxy");
    let probe = built_with(&[&["--bin", "vfs-probe", "--manifest-path", manifest][..], &X86].concat(), "vfs-probe.exe");
    let proxy = built_with(&[&["--lib", "--manifest-path", &proxy_manifest][..], &X86].concat(), "StromaFolder.dll");
    let tmp = tempfile::tempdir().expect("(a temp folder)");
    let root = tmp.path();
    let game = root.join("Game");
    files(&game, &[("Data\\replaced.txt", "vanilla")]);
    files(&root.join("Mod"), &[("Data\\replaced.txt", "from the mod"), ("Data\\Override\\new.2da", "new")]);
    let exe = game.join("System\\witcher.exe");
    std::fs::create_dir_all(game.join("System")).expect("(a temp folder)");
    std::fs::copy(probe, &exe).expect("(a copy)");
    std::fs::copy(proxy, game.join("System\\pdh.dll")).expect("(a copy)");
    let layers = [Layer { name: "Mod".into(), dir: root.join("Mod"), target: String::new(), skip: Vec::new() }];
    let index = root.join("Index.bin");
    std::fs::write(&index, Index::compile(&game, &layers).expect("(it compiles)").to_bytes()).expect("(written)");
    let note = stroma_vfs::folder::Note {
        game: game.clone(),
        index,
        vanilla: false,
        notice: None,
        output: root.join("Game Output"),
        log: root.join("Session.log"),
        vfs: dll_dir().join(Machine::X86.dll()),
        asi_exe: Some("System\\witcher.exe".into()),
        loader: None,
        folders: None,
    };
    std::fs::write(
        stroma_vfs::folder::Note::path(&game.join("System\\pdh.dll")),
        toml::to_string(&note).expect("(toml)"),
    )
    .expect("(written)");
    // (started plainly, as Steam would: no variables, nothing of the exe changed)
    let seen = probe_as(&exe, None, &game, &game, &["Data\\replaced.txt", "Data\\Override\\new.2da"], None);
    assert_eq!(seen[&("std".into(), "Data\\replaced.txt".into())], "from the mod");
    assert_eq!(seen[&("std".into(), "Data\\Override\\new.2da".into())], "new");
}

/// Sets a 64-bit program file's `DependentLoadFlags` (where its imports may load from), as .NET's launcher has it.
fn set_dependent_load_flags(exe: &Path, flags: u16) {
    let mut bytes = std::fs::read(exe).expect("(it reads)");
    let u16_at = |b: &[u8], at: usize| usize::from(u16::from_le_bytes([b[at], b[at + 1]]));
    let u32_at = |b: &[u8], at: usize| u32::from_le_bytes(b[at..at + 4].try_into().expect("(4 bytes)")) as usize;
    let nt = u32_at(&bytes, 0x3c);
    let (sections, optional) = (u16_at(&bytes, nt + 6), nt + 24);
    let config = u32_at(&bytes, optional + 112 + 10 * 8);
    assert!(config != 0, "(the probe has a load configuration)");
    let table = optional + u16_at(&bytes, nt + 20);
    let at = (0..sections)
        .map(|i| table + i * 40)
        .find_map(|s| {
            let (size, rva, raw) = (u32_at(&bytes, s + 8), u32_at(&bytes, s + 12), u32_at(&bytes, s + 20));
            (rva..rva + size).contains(&config).then(|| config - rva + raw)
        })
        .expect("(in a section)");
    bytes[at + 0x4E..at + 0x50].copy_from_slice(&flags.to_le_bytes());
    std::fs::write(exe, bytes).expect("(it writes)");
}

#[test]
fn a_program_that_loads_its_imports_from_system32_only_still_gets_the_dll() {
    // (.NET's launcher, as tools like a save editor have it: the DLL, found through PATH, would never load)
    let tmp = tempfile::tempdir().expect("(a temp folder)");
    let root = tmp.path();
    let game = root.join("Game");
    files(&game, &[("data\\replaced.txt", "vanilla")]);
    files(&root.join("Mod"), &[("data\\replaced.txt", "from the mod")]);
    let layers = [Layer { name: "Mod".into(), dir: root.join("Mod"), target: String::new(), skip: Vec::new() }];
    let index_path = root.join("Index.bin");
    std::fs::write(&index_path, Index::compile(&game, &layers).expect("(it compiles)").to_bytes()).expect("(written)");
    let exe = root.join("probe.exe");
    std::fs::copy(env!("CARGO_BIN_EXE_vfs-probe"), &exe).expect("(a copy)");
    set_dependent_load_flags(&exe, 0x800); // (LOAD_LIBRARY_SEARCH_SYSTEM32)
    let seen = probe_as(&exe, None, &game, &game, &["data\\replaced.txt"], Some(&index_path));
    assert_eq!(seen[&("std".into(), "data\\replaced.txt".into())], "from the mod");
}

#[test]
fn the_games_exe_loads_the_asi_mods_before_its_own_code() {
    let tmp = tempfile::tempdir().expect("(a temp folder)");
    let root = tmp.path();
    let game = root.join("Game");
    std::fs::create_dir_all(game.join("bin")).expect("(a temp folder)");
    // (any DLL stands for an ASI mod: a copy of one of Windows' own, by another name)
    let system = PathBuf::from(std::env::var_os("SystemRoot").expect("(Windows)")).join("System32\\version.dll");
    std::fs::copy(&system, game.join("bin\\b-game.asi")).expect("(a copy)");
    std::fs::create_dir_all(root.join("Mod\\bin")).expect("(a temp folder)");
    std::fs::copy(&system, root.join("Mod\\bin\\a-mod.asi")).expect("(a copy)");
    // (a DLL the exe imports itself, as Cyberpunk's version.dll and winmm.dll mods: Windows maps System32's first)
    std::fs::copy(&system, root.join("Mod\\bin\\version.dll")).expect("(a copy)");
    // (the game's own copy of one that Windows takes from System32 whatever lies beside the exe, as The Witcher 3's Wldap32.dll:
    // it stays unused, as without mods)
    std::fs::copy(system.with_file_name("oleaut32.dll"), game.join("bin\\oleaut32.dll")).expect("(a copy)");
    let exe = game.join("bin\\probe.exe");
    std::fs::copy(env!("CARGO_BIN_EXE_vfs-probe"), &exe).expect("(a copy)");
    let layers = [Layer { name: "Mod".into(), dir: root.join("Mod"), target: String::new(), skip: Vec::new() }];
    let index_path = root.join("Index.bin");
    std::fs::write(&index_path, Index::compile(&game, &layers).expect("(it compiles)").to_bytes()).expect("(written)");
    let paths = ["module:a-mod.asi", "module:b-game.asi", "import:bin\\version.dll", "entry:"];

    let seen = probe_as(&exe, Some("BIN\\Probe.exe"), &game, &game, &paths, Some(&index_path));
    assert_eq!(seen[&("module".into(), "a-mod.asi".into())], "ok", "the mod's ASI is loaded");
    assert_eq!(seen[&("module".into(), "b-game.asi".into())], "ok", "and the game's own");
    assert_eq!(seen[&("import".into(), "bin\\version.dll".into())], "ok", "its imports are the mod's DLL's");
    assert_eq!(seen[&("entry".into(), String::new())], "ok", "the exe's code untouched (a protected exe checks it)");
    let log = std::fs::read_to_string(root.join("Access.log")).expect("(the DLL wrote its log)");
    let loaded: Vec<Event> =
        stroma_vfs::access::read(&log).into_iter().filter(|e| matches!(e, Event::Asi { .. })).collect();
    let asi = |name: &str| Event::Asi { name: name.into(), loaded: Loaded::Yes };
    assert_eq!(loaded[1..], [asi("a-mod.asi"), asi("b-game.asi")], "after the DLL, in name order, once each");

    // (the store's overlay, named by the launch: before the mods' DLLs, as when the store starts the game)
    let overlay = root.join("overlay.dll");
    std::fs::copy(&system, &overlay).expect("(a copy)");
    std::fs::remove_file(root.join("Access.log")).expect("(there)");
    let vars = [(stroma_vfs::launch::OVERLAY_VAR, overlay.to_str().expect("(a temp path)"))];
    probe_with(&exe, Some("bin\\probe.exe"), &game, &game, &paths, Some(&index_path), &vars);
    let log = std::fs::read_to_string(root.join("Access.log")).expect("(the DLL wrote its log)");
    let first = stroma_vfs::access::read(&log).into_iter().find(|e| matches!(e, Event::Asi { .. }));
    assert_eq!(first, Some(asi("overlay.dll")), "{log}");

    let plain = probe_as(&exe, None, &game, &game, &paths[..1], Some(&index_path));
    assert_eq!(plain[&("module".into(), "a-mod.asi".into())], "failed", "no ASI mods unless asked for");
    // (another program, a crash reporter the game starts: the variable reaches it, but it isn't the game's exe)
    let other = game.join("bin\\reporter.exe");
    std::fs::copy(&exe, &other).expect("(a copy)");
    let seen = probe_as(&other, Some("bin\\probe.exe"), &game, &game, &paths[..1], Some(&index_path));
    assert_eq!(seen[&("module".into(), "a-mod.asi".into())], "failed", "only the game's exe loads them");
}

/// A DLL as the preloader of Skyrim's Engine Fixes: as it loads it puts a function of its own in the place of the exe's
/// `_initterm_e`, and that one loads `late.dll`.
const PRELOADER: &str = r#"#![allow(non_snake_case, static_mut_refs)]
use std::ffi::{c_char, c_void, CStr};
extern "system" {
    fn GetModuleHandleW(name: *const u16) -> *const u8;
    fn LoadLibraryA(name: *const c_char) -> *const c_void;
    fn VirtualProtect(at: *const c_void, size: usize, new: u32, old: *mut u32) -> i32;
}
type RunAll = extern "C" fn(*const c_void, *const c_void) -> i32;
static mut NEXT: Option<RunAll> = None;
extern "C" fn mine(first: *const c_void, last: *const c_void) -> i32 {
    unsafe {
        LoadLibraryA(c"late.dll".as_ptr());
        NEXT.unwrap()(first, last)
    }
}
#[no_mangle]
unsafe extern "system" fn DllMain(_: *const c_void, reason: u32, _: *const c_void) -> i32 {
    if reason != 1 { return 1 }
    let exe = GetModuleHandleW(std::ptr::null());
    let number = |at: usize| exe.add(at).cast::<u32>().read_unaligned() as usize;
    let mut table = number(number(0x3C) + 24 + 112 + 8);
    while number(table + 12) != 0 {
        let (mut names, mut slot) = (exe.add(number(table)).cast::<usize>(), exe.add(number(table + 16)).cast::<usize>().cast_mut());
        while *names != 0 {
            if *names >> 63 == 0 && CStr::from_ptr(exe.add(*names + 2).cast()) == c"_initterm_e" {
                let mut old = 0;
                VirtualProtect(slot.cast(), 8, 4, &mut old);
                NEXT = Some(std::mem::transmute(*slot));
                *slot = mine as *const () as usize;
            }
            (names, slot) = (names.add(1), slot.add(1));
        }
        table += 20;
    }
    1
}"#;

#[test]
fn a_mods_dll_that_waits_for_the_c_runtimes_start_is_in_before_it() {
    let tmp = tempfile::tempdir().expect("(a temp folder)");
    let root = tmp.path();
    files(root, &[("Game\\bin\\game.txt", ""), ("Mod\\bin\\mod.txt", ""), ("preloader.rs", PRELOADER)]);
    let game = root.join("Game");
    let built = std::process::Command::new(Path::new(env!("CARGO")).with_file_name("rustc.exe"))
        .args(["--edition=2021", "--crate-type=cdylib", "-o"])
        .args([root.join("Mod\\bin\\preloader.asi"), root.join("preloader.rs")])
        .output()
        .expect("(it comes with cargo)");
    assert!(built.status.success(), "{}", String::from_utf8_lossy(&built.stderr));
    let system = PathBuf::from(std::env::var_os("SystemRoot").expect("(Windows)")).join("System32\\version.dll");
    std::fs::copy(&system, root.join("Mod\\bin\\late.dll")).expect("(a copy)");
    let exe = game.join("bin\\probe.exe");
    std::fs::copy(env!("CARGO_BIN_EXE_vfs-probe"), &exe).expect("(a copy)");
    let layers = [Layer { name: "Mod".into(), dir: root.join("Mod"), target: String::new(), skip: Vec::new() }];
    let index_path = root.join("Index.bin");
    std::fs::write(&index_path, Index::compile(&game, &layers).expect("(it compiles)").to_bytes()).expect("(written)");
    let paths = ["module:preloader.asi", "module:late.dll"];
    let seen = probe_as(&exe, Some("bin\\probe.exe"), &game, &game, &paths, Some(&index_path));
    assert_eq!(seen[&("module".into(), "preloader.asi".into())], "ok", "it is loaded");
    assert_eq!(seen[&("module".into(), "late.dll".into())], "ok", "and the call it waits for reaches it");
}

#[test]
fn the_folder_dll_serves_the_mods_however_the_game_is_started() {
    let tmp = tempfile::tempdir().expect("(a temp folder)");
    // (by its long name: started by a short one, `RUNNER~1`, the game's folder is another to Windows' list of loaded DLLs)
    let resolved = std::fs::canonicalize(tmp.path()).expect("(there)");
    let root = Path::new(resolved.to_str().and_then(|path| path.strip_prefix(r"\\?\")).expect("(a full path)"));
    let game = root.join("Game");
    files(&game, &[("data\\replaced.txt", "vanilla")]);
    files(&root.join("Mod"), &[("data\\replaced.txt", "from the mod")]);
    let system = PathBuf::from(std::env::var_os("SystemRoot").expect("(Windows)")).join("System32\\version.dll");
    std::fs::create_dir_all(root.join("Mod\\bin")).expect("(a temp folder)");
    std::fs::copy(&system, root.join("Mod\\bin\\a-mod.asi")).expect("(a copy)");
    let exe = game.join("bin\\probe.exe");
    std::fs::create_dir_all(game.join("bin")).expect("(a temp folder)");
    std::fs::copy(env!("CARGO_BIN_EXE_vfs-probe"), &exe).expect("(a copy)");
    // (a DLL the exe imports itself, as ReShade's dxgi.dll: Windows takes System32's before the VFS is there)
    std::fs::copy(&system, root.join("Mod\\bin\\version.dll")).expect("(a copy)");
    let proxy = built(&env!("CARGO_MANIFEST_PATH").replace("vfs-hook", "vfs-proxy"), "StromaFolder.dll");
    std::fs::copy(proxy, game.join("bin\\pdh.dll")).expect("(a copy)");
    let layers = [Layer { name: "Mod".into(), dir: root.join("Mod"), target: String::new(), skip: Vec::new() }];
    let index = root.join("Index.bin");
    std::fs::write(&index, Index::compile(&game, &layers).expect("(it compiles)").to_bytes()).expect("(written)");
    let note = stroma_vfs::folder::Note {
        game: game.clone(),
        index,
        vanilla: false,
        notice: None,
        output: root.join("Game Output"),
        log: root.join("Session.log"),
        vfs: dll_dir().join(Machine::X64.dll()),
        asi_exe: Some("bin\\probe.exe".into()),
        loader: Some(root.join("missing.dll")),
        folders: None,
    };
    let text = toml::to_string(&note).expect("(it serializes)");
    std::fs::write(stroma_vfs::folder::Note::path(&game.join("bin\\pdh.dll")), text).expect("(written)");
    let paths = [
        "data\\replaced.txt",
        "module:a-mod.asi",
        "import:bin\\version.dll",
        "entry:",
        "write:data\\made.txt",
        "child:data\\replaced.txt",
    ];

    // (started plainly, as Steam or a shortcut would: no variables)
    let seen = probe_as(&exe, None, &game, &game, &paths, None);
    assert_eq!(seen[&("std".into(), "data\\replaced.txt".into())], "from the mod");
    assert_eq!(seen[&("child".into(), "data\\replaced.txt".into())], "ok", "a program it starts runs");
    assert_eq!(seen[&("child.std".into(), "data\\replaced.txt".into())], "from the mod");
    assert_eq!(seen[&("module".into(), "a-mod.asi".into())], "ok", "the ASI mods load");
    assert_eq!(seen[&("import".into(), "bin\\version.dll".into())], "ok", "its imports are the mod's DLL's");
    assert_eq!(seen[&("entry".into(), String::new())], "ok", "its code is untouched");
    assert!(root.join("Game Output\\data\\made.txt").is_file(), "what it makes goes to Game Output");
    assert!(!game.join("data\\made.txt").exists());
    let log = || std::fs::read_to_string(root.join("Session.log")).expect("(there)");
    let loaded: Vec<String> = stroma_vfs::access::read(&log())
        .into_iter()
        .filter_map(|e| if let Event::Asi { name, loaded: Loaded::Yes } = e { Some(name.to_lowercase()) } else { None })
        .collect();
    assert_eq!(loaded[..2], ["version.dll", "a-mod.asi"], "the DLL before the ASI mods (then its child's)");
    let failed = stroma_vfs::access::read(&log()).iter().any(|e| matches!(e, Event::Loader { ok: false, .. }));
    assert!(failed, "a loader that isn't there is said: {}", log());

    // (that DLL is in the game's folder too, left there by another mod manager: it is the mod's if it is the same one)
    let of_mod = root.join("Mod\\bin\\version.dll");
    std::fs::copy(&of_mod, game.join("bin\\version.dll")).expect("(a copy)");
    let says = || {
        std::fs::remove_file(root.join("Session.log")).expect("(there)");
        probe_as(&exe, None, &game, &game, &paths[..1], None);
        let said = |e| match e {
            Event::Asi { name, loaded } if name.eq_ignore_ascii_case("version.dll") => Some(loaded),
            _ => None,
        };
        stroma_vfs::access::read(&log()).into_iter().find_map(said)
    };
    assert_eq!(says(), Some(Loaded::Yes));
    let mut other = std::fs::read(&of_mod).expect("(there)");
    let head = u32::from_le_bytes(other[0x3C..0x40].try_into().expect("(four)")) as usize;
    other[head + 8] ^= 0xFF; // (made at another time)
    std::fs::write(&of_mod, other).expect("(written)");
    assert_eq!(says(), Some(Loaded::Theirs));
    std::fs::remove_file(game.join("bin\\version.dll")).expect("(there)");

    // (a game file the mods were made from changed: no mods, and the log says why)
    let gets =
        || probe_as(&exe, None, &game, &game, &paths[..1], None)[&("std".into(), "data\\replaced.txt".into())].clone();
    let stamps = stroma_vfs::made::describe(&game, ["data\\replaced.txt"]).expect("(read)");
    stroma_vfs::made::write(&note.index, &stamps).expect("(written)");
    assert_eq!(gets(), "from the mod");
    std::fs::write(game.join("data\\replaced.txt"), "vanilla, updated").expect("(written)");
    assert_eq!(gets(), "vanilla, updated");
    assert!(log().contains("the game was updated"), "{}", log());
    std::fs::write(game.join("data\\replaced.txt"), "vanilla").expect("(written)");

    // (Play Vanilla: the note stops it)
    let note = stroma_vfs::folder::Note { vanilla: true, ..note };
    let text = toml::to_string(&note).expect("(it serializes)");
    std::fs::write(stroma_vfs::folder::Note::path(&game.join("bin\\pdh.dll")), text).expect("(written)");
    let seen = probe_as(&exe, None, &game, &game, &paths[..1], None);
    assert_eq!(seen[&("std".into(), "data\\replaced.txt".into())], "vanilla");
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

/// A listing's sizes and times are read a folder at a time, few files by themselves: both have to be the files' own, also
/// after the game changed one.
#[test]
fn a_listing_has_the_details_of_the_files_themselves() {
    for exe in probes() {
        let tmp = tempfile::tempdir().expect("(a temp folder)");
        let root = tmp.path();
        let game = root.join("Game");
        let own: Vec<String> = (0..20).map(|n| format!("data\\own{n}.txt")).collect();
        let more: Vec<String> = (0..20).map(|n| format!("Data\\MOD{n}.txt")).collect();
        files(&game, &own.iter().map(|n| (n.as_str(), "of the game")).collect::<Vec<_>>());
        files(&game, &[("data\\sub\\a.txt", ""), ("data\\mod3.txt", "replaced")]);
        files(&root.join("Many"), &more.iter().map(|n| (n.as_str(), "of the mod")).collect::<Vec<_>>());
        files(&root.join("Few"), &[("data\\one.txt", "1"), ("data\\new\\b.txt", ""), ("data\\own4.txt", "another")]);
        for (path, days) in [("Many\\Data\\MOD7.txt", 40), ("Few\\data\\one.txt", 400), ("Game\\data\\own1.txt", 4000)]
        {
            let then = std::time::SystemTime::now() - std::time::Duration::from_secs(days * 86_400);
            let file = std::fs::OpenOptions::new().write(true).open(root.join(path)).expect("(there)");
            file.set_modified(then).expect("(its time is set)");
        }
        let layer =
            |name: &str| Layer { name: name.into(), dir: root.join(name), target: String::new(), skip: Vec::new() };
        let index = Index::compile(&game, &[layer("Many"), layer("Few")]).expect("(it compiles)");
        let index_path = root.join("Index.bin");
        std::fs::write(&index_path, index.to_bytes()).expect("(a temp folder)");

        let seen = probe_as(&exe, None, &game, &game, &["details:data", "data\\*"], Some(&index_path));
        assert_eq!(seen[&("details".into(), "data".into())], "right");
        let listed = &seen[&("find".into(), "data\\*".into())];
        assert_eq!(listed.split('|').count(), 2 + 20 + 20 + 3, "{listed}");
        assert!(listed.contains("own4.txt:7") && listed.contains("mod3.txt:10"), "the mods' own: {listed}");

        let paths = [
            "append:data\\mod7.txt",
            "write:data\\own2.txt",
            "write:data\\later.txt",
            "del:data\\own5.txt",
            "details:data",
        ];
        let seen = probe_as(&exe, None, &game, &game, &[&paths[..], &["data\\*"]].concat(), Some(&index_path));
        assert_eq!(seen[&("details".into(), "data".into())], "right", "after changes");
        let listed = seen[&("find".into(), "data\\*".into())].to_lowercase();
        for one in ["mod7.txt:15", "own2.txt:8", "later.txt:8"] {
            assert!(listed.contains(one), "{one}: {listed}");
        }
        assert!(!listed.contains("own5.txt"), "deleted: {listed}");
    }
}

/// A game that runs for hours doesn't grow by what it does with its files (#126).
#[test]
fn a_program_that_uses_files_for_long_does_not_grow() {
    for exe in probes() {
        let tmp = tempfile::tempdir().expect("(a temp folder)");
        let modded: Vec<String> = (0..40).map(|n| format!("data\\mod{n}.txt")).collect();
        let modded: Vec<_> = modded.iter().map(|path| (path.as_str(), "from the mod")).collect();
        let (game, index) = game_and_mod(tmp.path(), &[("data\\own.txt", "the game's")], &modded);
        let seen = probe_as(&exe, None, &game, &game, &["again:data"], Some(&index));
        let grown: i64 = seen[&("again".into(), "data".into())].parse().expect("(a number)");
        println!("{}: {grown} KB", exe.display());
        assert!(grown < 1024, "it grew by {grown} KB");
    }
}

/// How long it takes to list 25,000 files of 50 mods in 200 folders, with the mods in the game's folder and through the VFS
/// (#137): `cargo test --release -p stroma-vfs-hook --test inject -- --ignored --nocapture how_fast`.
#[test]
#[ignore = "a measurement"]
fn how_fast_folders_are_listed() {
    // (each mod's 500 files spread over all folders, and over ten of them)
    for (shape, folders) in [("2 or 3 files of a mod in a folder", 200), ("50 files of a mod in a folder", 10)] {
        let tmp = tempfile::tempdir().expect("(a temp folder)");
        let root = tmp.path();
        let (plain, game) = (root.join("Plain"), root.join("Game"));
        files(&game, &[("data\\own.txt", "")]);
        let mut layers = Vec::new();
        for one in 0..50 {
            let folder = |n: usize| (one * 4 + n % folders) % 200;
            let paths: Vec<String> = (0..500).map(|n| format!("data\\folder{}\\mod{one}-{n}.txt", folder(n))).collect();
            let paths: Vec<(&str, &str)> = paths.iter().map(|path| (path.as_str(), "some text")).collect();
            let name = format!("Mod {one}");
            files(&plain, &paths);
            files(&root.join(&name), &paths);
            layers.push(Layer { dir: root.join(&name), name, target: String::new(), skip: Vec::new() });
        }
        let index_path = root.join("Index.bin");
        let index = Index::compile(&game, &layers).expect("(it compiles)");
        std::fs::write(&index_path, index.to_bytes()).expect("(written)");
        for (what, folder, index) in
            [("in the folder", &plain, None), ("through the VFS", &game, Some(index_path.as_path()))]
        {
            for _ in 0..2 {
                let seen = probe(folder, &["walk:"], index);
                println!("{shape}, {what}: {}", seen[&("walk".into(), String::new())]);
            }
        }
    }
}

/// How long a program takes to start and end, plainly and through the VFS (#137), with the mods of
/// [`how_fast_folders_are_listed`]: `cargo test --release -p stroma-vfs-hook --test inject -- --ignored --nocapture how_fast`.
#[test]
#[ignore = "a measurement"]
fn how_fast_a_program_starts() {
    let tmp = tempfile::tempdir().expect("(a temp folder)");
    let root = tmp.path();
    let modded: Vec<String> = (0..25_000).map(|n| format!("data\\folder{}\\file{n}.txt", n % 200)).collect();
    let modded: Vec<(&str, &str)> = modded.iter().map(|path| (path.as_str(), "some text")).collect();
    let (game, index) = game_and_mod(root, &[("game.exe", "")], &modded);
    for (what, index) in [("plain", None), ("VFS", Some(index.as_path()))] {
        let mut took: Vec<f64> = (0..21)
            .map(|_| {
                let since = std::time::Instant::now();
                probe(&game, &[], index);
                since.elapsed().as_secs_f64() * 1000.0
            })
            .collect();
        took.sort_by(f64::total_cmp);
        println!("{what}: {:.1} ms (median of 21), fastest {:.1} ms", took[10], took[0]);
    }
}

#[test]
fn a_mods_file_is_named_by_its_place_in_the_games_folder() {
    // (Cyber Engine Tweaks loads a mod's init.lua only when std::filesystem::relative finds it inside the mod's
    // folder: a folder from Game Output and a file from a mod were two unrelated places)
    let tmp = tempfile::tempdir().expect("(a temp folder)");
    let root = tmp.path();
    let game = root.join("Game");
    files(&game, &[("data\\vanilla.txt", "vanilla")]);
    files(&root.join("Mod"), &[("mods\\shift\\init.lua", "-- lua")]);
    files(&root.join("Game Output"), &[("mods\\shift\\shift.log", "log")]);
    let layers = [
        Layer { name: "Mod".into(), dir: root.join("Mod"), target: String::new(), skip: Vec::new() },
        Layer { name: "Game Output".into(), dir: root.join("Game Output"), target: String::new(), skip: Vec::new() },
    ];
    let index = Index::compile(&game, &layers).expect("(it compiles)");
    let index_path = root.join("Index.bin");
    std::fs::write(&index_path, index.to_bytes()).expect("(a temp folder)");
    let paths =
        ["canon:mods\\shift\\init.lua", "canon:mods\\shift", "canon:mods\\shift\\shift.log", "canon:data\\vanilla.txt"];

    let seen = probe(&game, &paths, Some(&index_path));
    for path in ["mods\\shift\\init.lua", "mods\\shift", "mods\\shift\\shift.log", "data\\vanilla.txt"] {
        assert_eq!(seen[&("canon".into(), path.into())], path, "{path}");
    }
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
        "relwrite:relative.txt",
        "relwrite:data\\relative.txt",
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
    for path in ["relative.txt", "data\\relative.txt"] {
        // (relative to the current folder: a handle opened with the process, before the hooks were in)
        assert_eq!(seen[&("relwrite".into(), path.into())], "ok", "{path}");
        assert!(!game.join(path).exists(), "{path} stays out of the game's folder");
        assert_eq!(std::fs::read_to_string(root.join("Game Output").join(path)).ok().as_deref(), Some("written!"));
    }
    for path in ["data\\vanilla.txt", "data\\replaced.txt", "data\\created.txt", "made\\inside.txt"] {
        assert_eq!(seen[&("std".into(), path.into())], "written!", "{path}");
    }
    let find = |path: &str| seen[&("find".into(), path.into())].clone();
    assert_eq!(find("data\\*"), "./|../|created.txt:8|relative.txt:8|replaced.txt:8|vanilla.txt:8");
    assert_eq!(find("Made\\*"), "./|../|inside.txt:8");
    assert_eq!(find("*"), "./|../|data/|Made/|relative.txt:8");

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
fn a_program_started_from_a_mod_is_at_its_place_in_the_game() {
    let tmp = tempfile::tempdir().expect("(a temp folder)");
    let root = tmp.path();
    let game = root.join("Game");
    files(&game, &[("data\\vanilla.txt", "vanilla")]);
    // (the tool mod's program, and a file another mod puts beside it)
    let tool = root.join("Tool\\tools\\probe");
    std::fs::create_dir_all(&tool).expect("(a temp folder)");
    let exe = tool.join("vfs-probe.exe");
    std::fs::copy(env!("CARGO_BIN_EXE_vfs-probe"), &exe).expect("(copied)");
    files(&root.join("Other"), &[("tools\\probe\\extra.txt", "from another mod")]);
    let layer = |name: &str| Layer { name: name.into(), dir: root.join(name), target: String::new(), skip: Vec::new() };
    let index = Index::compile(&game, &[layer("Tool"), layer("Other")]).expect("(it compiles)");
    let index_path = root.join("Index.bin");
    std::fs::write(&index_path, index.to_bytes()).expect("(a temp folder)");
    let out = tempfile::NamedTempFile::new().expect("(a temp file)");
    let paths = [
        "where:self",
        "where:self-ansi",
        "where:cut",
        "where:command",
        "where:cwd",
        "beside:extra.txt",
        "relwrite:made.txt",
        "env:STROMA_VFS_SELF",
    ];
    let mut args: Vec<&OsStr> = vec![out.path().as_os_str(), game.as_os_str()];
    args.extend(paths.iter().map(OsStr::new));
    let (dll_dir, log, output) = (dll_dir(), root.join("Access.log"), root.join("Game Output"));
    let vfs =
        stroma_vfs::launch::Vfs { dll_dir, index: &index_path, game: &game, log: &log, output: &output, asi_exe: None };
    let place = game.join("tools\\probe\\vfs-probe.exe");
    let dir = game.join("tools\\probe");
    let vars = [
        (stroma_vfs::launch::SELF_VAR, place.to_str().expect("(a temp path)")),
        (stroma_vfs::launch::DIR_VAR, dir.to_str().expect("(a temp path)")),
    ];
    let child = stroma_vfs::launch::launch(&exe, &args, &tool, &vars, &vfs).expect("(it starts)");
    assert_eq!(child.wait().expect("(it ends)"), 0);
    let text = std::fs::read_to_string(out.path()).expect("(the probe wrote its lines)");
    eprintln!("probe:\n{text}");
    let seen: HashMap<_, _> = text
        .lines()
        .filter_map(|l| {
            let mut parts = l.splitn(3, '\t');
            Some(((parts.next()?.to_owned(), parts.next()?.to_owned()), parts.next()?.to_owned()))
        })
        .collect();
    let at = |way: &str, what: &str| seen[&(way.to_owned(), what.to_owned())].clone();
    assert_eq!(at("where", "self"), "tools\\probe\\vfs-probe.exe", "its own path is its place in the game");
    assert_eq!(at("where", "self-ansi"), at("where", "self"), "also asked by GetModuleFileNameA");
    let drive = place.to_string_lossy().chars().next().expect("(a full path)");
    assert_eq!(at("where", "cut"), format!(r"4 122 {drive}:\\\x00"), "cut as Windows cuts it");
    assert_eq!(at("where", "command"), at("where", "self"), "its command line names it there too");
    assert_eq!(at("where", "cwd"), "tools\\probe", "it starts in the game's folder, there only through the mods");
    assert_eq!(at("beside", "extra.txt"), "from another mod");
    assert_eq!(at("relwrite", "made.txt"), "ok");
    assert_eq!(std::fs::read_to_string(output.join("tools\\probe\\made.txt")).ok().as_deref(), Some("written!"));
    assert!(!tool.join("made.txt").exists(), "the mod's folder is untouched");
    assert_eq!(at("env", "STROMA_VFS_SELF"), "unset", "the programs it starts don't inherit its place");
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

/// A game folder with `own`, a mod with `modded`, and the index of both beside them in `root`.
fn game_and_mod(root: &Path, own: &[(&str, &str)], modded: &[(&str, &str)]) -> (PathBuf, PathBuf) {
    let game = root.join("Game");
    files(&game, own);
    files(&root.join("Mod"), modded);
    let layers = [Layer { name: "Mod".into(), dir: root.join("Mod"), target: String::new(), skip: Vec::new() }];
    let index = root.join("Index.bin");
    std::fs::write(&index, Index::compile(&game, &layers).expect("(it compiles)").to_bytes()).expect("(written)");
    (game, index)
}

/// Everything under `folder`: the paths in it, and what each file has.
fn contents(folder: &Path) -> std::collections::BTreeMap<PathBuf, Vec<u8>> {
    let mut found = std::collections::BTreeMap::new();
    let mut folders = vec![folder.to_path_buf()];
    while let Some(folder) = folders.pop() {
        for entry in std::fs::read_dir(folder).into_iter().flatten().flatten() {
            if entry.path().is_dir() {
                folders.push(entry.path());
            } else {
                found.insert(entry.path(), std::fs::read(entry.path()).expect("(it can be read)"));
            }
        }
    }
    found
}

/// One copy for all handles, threads and programs that write a file (#136).
#[test]
fn several_that_write_one_file_write_one_copy() {
    let long = "vanilla, twenty and more letters";
    for exe in probes() {
        let tmp = tempfile::tempdir().expect("(a temp folder)");
        let root = tmp.path();
        let own = [("two.txt", "vanilla"), ("threads.txt", long), ("helper.txt", "vanilla"), ("reused.txt", "vanilla")];
        let modded = [("mod two.txt", "vanilla"), ("mod threads.txt", long), ("reused.other", "another")];
        let (game, index) = game_and_mod(root, &own, &modded);
        let before = (contents(&game), contents(&root.join("Mod")));
        let paths = [
            "two:two.txt",
            "two:mod two.txt",
            "threads:threads.txt",
            "threads:mod threads.txt",
            "helper:helper.txt",
            "reused:reused.txt",
        ];
        // (not where the DLL is: what is started from there runs without the VFS)
        let tool = root.join("Tool\\tool.exe");
        std::fs::create_dir_all(root.join("Tool")).and_then(|()| std::fs::copy(&exe, &tool)).expect("(a copy)");
        let seen = probe_as(&tool, None, &game, &game, &paths, Some(&index));
        let said = |way: &str, path: &str| seen[&(way.into(), path.into())].clone();
        for file in ["two.txt", "mod two.txt"] {
            assert_eq!(said("two", file), "Aanilla|ABnilla|ABnilla", "{file}");
        }
        for file in ["threads.txt", "mod threads.txt"] {
            assert_eq!(said("threads", file), format!("16 abcdefghijklmnop{}", &long[16..]), "{file}");
        }
        assert_eq!(said("helper", "helper.txt"), "true vanilla+more|Panilla+more");
        assert_eq!(said("reused", "reused.txt"), "another", "the old handle's copy isn't the new one's");
        assert_eq!((contents(&game), contents(&root.join("Mod"))), before, "the real files are untouched");
        let made = contents(&root.join("Game Output"));
        assert_eq!(made[&root.join("Game Output\\helper.txt")], b"Panilla+more");
        assert_eq!(made.len(), 6, "only the files themselves: {:?}", made.keys());
    }
}

/// A program that ends while a file is copied leaves nothing the next one takes for the file (#136).
#[test]
fn a_copy_cut_short_is_never_served() {
    let tmp = tempfile::tempdir().expect("(a temp folder)");
    let root = tmp.path();
    let big = "0123456789abcdef".repeat(4 * 1024 * 1024);
    let (game, index) = game_and_mod(root, &[("big.txt", &big)], &[("one.txt", "")]);
    let output = root.join("Game Output");
    let exe = PathBuf::from(env!("CARGO_BIN_EXE_vfs-probe"));
    let log = root.join("Access.log");
    let vfs = stroma_vfs::launch::Vfs {
        dll_dir: dll_dir(),
        index: &index,
        game: &game,
        log: &log,
        output: &output,
        asi_exe: None,
    };
    let args = [OsStr::new("NUL"), game.as_os_str(), OsStr::new("cut:big.txt")];
    let child = stroma_vfs::launch::launch(&exe, &args, &game, &[], &vfs).expect("(it starts)");
    assert_eq!(child.wait().expect("(it ends)"), 7, "it ended in the middle");
    let left: Vec<_> = contents(&output).into_keys().collect();
    assert!(left.len() == 1 && left[0].to_string_lossy().ends_with(stroma_vfs::COPYING), "half a copy: {left:?}");

    let seen = probe(&game, &["*", "append:big.txt"], Some(&index));
    assert_eq!(seen[&("find".into(), "*".into())], format!("./|../|big.txt:{}|one.txt:0", big.len()));
    assert_eq!(seen[&("append".into(), "big.txt".into())], "ok");
    let made = contents(&output);
    assert_eq!(made.len(), 1, "the leftover is gone: {:?}", made.keys());
    assert_eq!(made[&output.join("big.txt")], (big + "+more").as_bytes());
}

/// The same work on files, by random steps, gives the same in a plain folder and through the VFS (#136). More of them:
/// `STROMA_SEEDS=500`; the failure names the seed.
#[test]
fn any_work_on_files_ends_as_without_the_vfs() {
    let seeds: usize = std::env::var("STROMA_SEEDS").ok().and_then(|n| n.parse().ok()).unwrap_or(40);
    let tmp = tempfile::tempdir().expect("(a temp folder)");
    let root = tmp.path();
    let of = |wanted: [usize; 3]| -> Vec<String> {
        (0..seeds).flat_map(|seed| wanted.map(|file| format!("{seed}\\f{file}.txt"))).collect()
    };
    let (own, modded) = (of([0, 1, 2]), of([2, 3, 4]));
    let own: Vec<_> = own.iter().map(|path| (path.as_str(), "the game's own text, a line of it")).collect();
    let modded: Vec<_> = modded.iter().map(|path| (path.as_str(), "from the mod")).collect();
    let (game, index) = game_and_mod(root, &own, &modded);
    let plain = root.join("Plain");
    files(&plain, &own);
    files(&plain, &modded);
    let before = (contents(&game), contents(&root.join("Mod")));

    let work: Vec<String> = (0..seeds).map(|seed| format!("work:{seed}")).collect();
    let work: Vec<&str> = work.iter().map(String::as_str).collect();
    let expected = probe(&plain, &work, None);
    let seen = probe(&game, &work, Some(&index));
    for seed in 0..seeds {
        let key = ("work".to_owned(), seed.to_string());
        let steps = |of: &str| of.split('|').map(str::to_owned).collect::<Vec<_>>();
        let (expected, seen) = (steps(&expected[&key]), steps(&seen[&key]));
        if let Some(at) = expected.iter().zip(&seen).position(|(plain, vfs)| plain != vfs) {
            let before = expected[at.saturating_sub(25)..at].join("\n");
            panic!("seed {seed}:\n{before}\nplain: {}\nVFS:   {}", expected[at], seen[at]);
        }
        assert_eq!(expected.len(), seen.len(), "seed {seed}");
    }
    assert_eq!((contents(&game), contents(&root.join("Mod"))), before, "the real files are untouched");
}

#[test]
fn deletes_and_renames_hide_and_copy_but_never_touch_the_real_files() {
    for exe in probes() {
        deletes_and_renames(&exe);
    }
}

fn deletes_and_renames(exe: &Path) {
    let tmp = tempfile::tempdir().expect("(a temp folder)");
    let root = tmp.path();
    let game = root.join("Game");
    let names = ["data\\vanilla.txt", "data\\keep.txt", "data\\gone.txt", "full\\x.txt"];
    files(&game, &names.map(|n| (n, "vanilla")));
    std::fs::create_dir_all(game.join("empty")).expect("(a temp folder)");
    files(&root.join("Mod"), &[("data\\modded.txt", "from the mod")]);
    let layers = [Layer { name: "Mod".into(), dir: root.join("Mod"), target: String::new(), skip: Vec::new() }];
    let index = Index::compile(&game, &layers).expect("(it compiles)");
    let index_path = root.join("Index.bin");
    std::fs::write(&index_path, index.to_bytes()).expect("(a temp folder)");
    let paths = [
        "del:data\\gone.txt",
        "del:data\\modded.txt",
        "rmdir:full",
        "rmdir:empty",
        "mv:data\\vanilla.txt>data\\renamed.txt",
        "write:data\\new.txt",
        "mv:data\\new.txt>data\\moved.txt",
        "write:data\\gone.txt",
        "data\\gone.txt",
        "data\\modded.txt",
        "data\\vanilla.txt",
        "data\\renamed.txt",
        "data\\new.txt",
        "data\\moved.txt",
        "empty",
        "data\\*",
        "*",
    ];

    let seen = probe_as(exe, None, &game, &game, &paths, Some(&index_path));
    for (way, path) in paths.iter().filter_map(|p| p.split_once(':')) {
        let expected = if path == "full" { "failed" } else { "ok" };
        assert_eq!(seen[&(way.into(), path.into())], expected, "{way}:{path}");
    }
    let std = |path: &str| seen[&("std".into(), path.into())].clone();
    assert_eq!(std("data\\gone.txt"), "written!", "(made again after it was deleted)");
    assert_eq!(std("data\\modded.txt"), "(none)");
    assert_eq!(std("data\\vanilla.txt"), "(none)");
    assert_eq!(std("data\\renamed.txt"), "vanilla");
    assert_eq!(std("data\\new.txt"), "(none)");
    assert_eq!(std("data\\moved.txt"), "written!");
    assert_eq!(seen[&("attributes".into(), "empty".into())], "(none)");
    let find = |path: &str| seen[&("find".into(), path.into())].clone();
    assert_eq!(find("data\\*"), "./|../|gone.txt:8|keep.txt:7|moved.txt:8|renamed.txt:7");
    assert_eq!(find("*"), "./|../|data/|full/");

    for name in names {
        assert!(game.join(name).is_file(), "the game's {name} is still there");
    }
    assert!(game.join("empty").is_dir(), "the game's empty folder is still there");
    assert!(root.join("Mod\\data\\modded.txt").is_file(), "the mod's file is still there");
    let output = root.join("Game Output");
    assert!(output.join("data\\renamed.txt").is_file() && output.join("data\\moved.txt").is_file());
    assert!(!output.join("data\\new.txt").exists(), "(moved within Game Output)");
    let log = std::fs::read_to_string(root.join("Access.log")).expect("(the DLL wrote its log)");
    let events = stroma_vfs::access::read(&log);
    for path in ["data\\gone.txt", "data\\modded.txt", "empty", "data\\vanilla.txt", "data\\new.txt"] {
        assert!(events.contains(&Event::Deleted(path.into())), "{path} deleted, in the log: {events:?}");
    }
    assert!(events.contains(&Event::Restored("data\\gone.txt".into())));
}

#[test]
fn what_is_moved_or_linked_into_the_games_folder_goes_to_game_output() {
    for exe in probes() {
        moved_in(&exe);
    }
}

fn moved_in(exe: &Path) {
    let tmp = tempfile::tempdir().expect("(a temp folder)");
    let root = tmp.path();
    let game = root.join("Game");
    files(&game, &[("data\\vanilla.txt", "vanilla"), ("data\\linked.txt", "vanilla"), ("data\\two.txt", "vanilla")]);
    files(&root.join("Mod"), &[("data\\modded.txt", "from the mod")]);
    let made = ["new.txt", "over.txt", "mod.txt", "at.txt", "link.txt", "tree\\deep\\a.txt"];
    files(&root.join("Work"), &made.map(|n| (n, "made")));
    let layers = [Layer { name: "Mod".into(), dir: root.join("Mod"), target: String::new(), skip: Vec::new() }];
    let index_path = root.join("Index.bin");
    std::fs::write(&index_path, Index::compile(&game, &layers).expect("(it compiles)").to_bytes()).expect("(written)");
    let paths = [
        "mv:Work\\new.txt>Game\\data\\new.txt",
        "mv:Work\\over.txt>Game\\data\\vanilla.txt",
        "mv:Work\\mod.txt>Game\\data\\modded.txt",
        "mvat:Work\\at.txt>Game\\data\\at.txt",
        "mvat:Game\\data\\two.txt>Game\\data\\moved.txt",
        "mv:Work\\tree>Game\\tree",
        "ln:Work\\link.txt>Game\\data\\link.txt",
        "ln:Game\\data\\linked.txt>Game\\data\\again.txt",
        "append:Game\\data\\again.txt",
        "ln:Game\\data\\linked.txt>Work\\out.txt",
        "append:Work\\out.txt",
        "mv:Work\\link.txt>Game\\none\\link.txt",
        "Game\\data\\vanilla.txt",
        "Game\\data\\modded.txt",
        "Game\\tree\\deep\\a.txt",
        "Game\\data\\*",
    ];
    let seen = probe_as(exe, None, &game, root, &paths, Some(&index_path));
    for (way, path) in paths.iter().filter_map(|p| p.split_once(':')) {
        let expected = if path.contains("none") { "failed" } else { "ok" };
        assert_eq!(seen[&(way.into(), path.into())], expected, "{way}:{path}");
    }
    for path in ["Game\\data\\vanilla.txt", "Game\\data\\modded.txt", "Game\\tree\\deep\\a.txt"] {
        assert_eq!(seen[&("std".into(), path.into())], "made", "{path}");
    }
    assert_eq!(
        seen[&("find".into(), "Game\\data\\*".into())],
        "./|../|again.txt:12|at.txt:4|link.txt:4|linked.txt:7|modded.txt:4|moved.txt:7|new.txt:4|vanilla.txt:4"
    );
    let text = |path: &str| std::fs::read_to_string(root.join(path)).unwrap_or_else(|_| "(none)".into());
    for path in ["Game\\data\\vanilla.txt", "Game\\data\\linked.txt", "Game\\data\\two.txt"] {
        assert_eq!(text(path), "vanilla", "{path} is as it was");
    }
    assert_eq!(text("Mod\\data\\modded.txt"), "from the mod");
    let folder = |path: &str| std::fs::read_dir(root.join(path)).expect("(there)").count();
    assert_eq!((folder("Game"), folder("Game\\data")), (1, 3), "nothing new in the game's folder");
    for path in ["data\\new.txt", "data\\at.txt", "data\\link.txt", "tree\\deep\\a.txt"] {
        assert_eq!(text(&format!("Game Output\\{path}")), "made", "{path}");
    }
    assert_eq!(text("Work\\out.txt"), "vanilla+more");
    assert_eq!(folder("Work"), 2, "what was moved is gone from where it was");
}

#[test]
fn a_mapped_folder_is_replaced_by_its_own_and_never_touched() {
    for exe in probes() {
        mapped_folder(&exe);
    }
}

#[test]
fn a_folder_mapped_into_the_games_has_what_the_mods_have_there() {
    for exe in probes() {
        let tmp = tempfile::tempdir().expect("(a temp folder)");
        let root = tmp.path();
        let game = root.join("Game");
        files(&game, &[("game.txt", "vanilla")]);
        files(&root.join("Documents"), &[(r"Content\theirs\pack.bin", "the user's")]);
        files(&root.join("One"), &[(r"Content\new\pack.bin", "one"), (r"Content\new\deep\a.txt", "one")]);
        files(&root.join("Two"), &[(r"Content\new\pack.bin", "two")]);
        let layer =
            |name: &str| Layer { name: name.into(), dir: root.join(name), target: String::new(), skip: Vec::new() };
        let index = Index::compile(&game, &[layer("One"), layer("Two")]).expect("(it compiles)");
        let index_path = root.join("Index.bin");
        std::fs::write(&index_path, index.to_bytes()).expect("(written)");
        let maps = stroma_vfs::launch::folders_value(&[stroma_vfs::launch::Mapping {
            from: root.join(r"Documents\Content\new").to_string_lossy().into_owned(),
            to: game.join(r"Content\new").to_string_lossy().into_owned(),
            file: false,
        }]);
        let paths = [
            r"Documents\Content\new\pack.bin",
            r"Documents\Content\new\deep\a.txt",
            r"Documents\Content\new\none.txt",
            r"Documents\Content\theirs\pack.bin",
            r"Documents\Content\new\*",
        ];
        let folders = maps.to_string_lossy();
        let vars = [(stroma_vfs::launch::FOLDERS_VAR, folders.as_ref())];
        let seen = probe_with(&exe, None, &game, root, &paths, Some(&index_path), &vars);
        let std = |path: &str| seen[&("std".into(), path.into())].clone();
        assert_eq!(std(paths[0]), "two", "(the mod that wins)");
        assert_eq!((std(paths[1]), std(paths[2])), ("one".to_owned(), "(none)".to_owned()));
        assert_eq!(std(paths[3]), "the user's", "(beside it)");
        assert_eq!(seen[&("find".into(), paths[4].into())], "./|../|deep/|pack.bin:3");
        assert!(!root.join(r"Documents\Content\new").exists() && !game.join("Content").exists());
    }
}

#[test]
fn only_the_file_made_for_one_start_is_not_forced_onto_the_disk() {
    for exe in probes() {
        let tmp = tempfile::tempdir().expect("(a temp folder)");
        let root = tmp.path();
        let game = root.join("Game");
        files(&game, &[("game.txt", "vanilla")]);
        files(root, &[(r"Generated\Launch Plugins.txt", "made"), (r"Own Settings\game.ini", "own")]);
        files(&root.join("Settings"), &[("Plugins.txt", "real"), ("game.ini", "real"), ("other.ini", "real")]);
        let index_path = root.join(r"Generated\Launch Index.bin");
        std::fs::write(&index_path, Index::compile(&game, &[]).expect("(it compiles)").to_bytes()).expect("(written)");
        let map = |from: &str, to: &str| stroma_vfs::launch::Mapping {
            from: root.join(from).to_string_lossy().into_owned(),
            to: root.join(to).to_string_lossy().into_owned(),
            file: true,
        };
        let maps = stroma_vfs::launch::folders_value(&[
            map(r"Settings\Plugins.txt", r"Generated\Launch Plugins.txt"),
            map(r"Settings\game.ini", r"Own Settings\game.ini"),
        ]);
        let paths = [r"flush:Settings\Plugins.txt", r"flush:Settings\game.ini", r"flush:Settings\other.ini"];
        let folders = maps.to_string_lossy();
        let vars = [(stroma_vfs::launch::FOLDERS_VAR, folders.as_ref())];
        let seen = probe_with(&exe, None, &game, root, &paths, Some(&index_path), &vars);
        let flushed = |path: &str| seen[&("flush".into(), path.into())].clone();
        assert_eq!(flushed(r"Settings\Plugins.txt"), "ok", "(made for this start)");
        assert_ne!(flushed(r"Settings\game.ini"), "ok", "(a profile's own settings go to Windows)");
        assert_ne!(flushed(r"Settings\other.ini"), "ok");
    }
}

fn mapped_folder(exe: &Path) {
    let tmp = tempfile::tempdir().expect("(a temp folder)");
    let root = tmp.path();
    let game = root.join("Game");
    files(&game, &[("game.txt", "vanilla")]);
    files(&root.join("Saves"), &[("a.sav", "shared"), ("only shared.sav", "shared")]);
    files(&root.join("Own"), &[("a.sav", "own")]);
    files(&root.join("Own Settings"), &[("game.ini", "own")]);
    files(&root.join("Settings"), &[("game.ini", "shared"), ("game.ini.bak", "shared"), ("game.inix", "shared")]);
    let index_path = root.join("Index.bin");
    std::fs::write(&index_path, Index::compile(&game, &[]).expect("(it compiles)").to_bytes()).expect("(written)");
    let map = |from: &str, to: &str, file| stroma_vfs::launch::Mapping {
        from: root.join(from).to_string_lossy().into_owned(),
        to: root.join(to).to_string_lossy().into_owned(),
        file,
    };
    let maps = stroma_vfs::launch::folders_value(&[
        map("Saves", "Own", false),
        map(r"Settings\game.ini", r"Own Settings\game.ini", true),
    ]);
    let paths = [
        "Settings\\game.ini",
        "write:Settings\\game.ini.tmp",
        "mv:Settings\\game.ini.tmp>Settings\\game.ini",
        "Saves\\a.sav",
        "Saves\\only shared.sav",
        "write:Saves\\new.sav",
        "mv:Saves\\new.sav>Saves\\moved.sav",
        "mkdir:Saves\\Slot 1",
        "Saves\\*",
    ];
    let folders = maps.to_string_lossy();
    let vars = [(stroma_vfs::launch::FOLDERS_VAR, folders.as_ref())];
    let seen = probe_with(exe, None, &game, root, &paths, Some(&index_path), &vars);
    let std = |path: &str| seen[&("std".into(), path.into())].clone();
    assert_eq!(std("Saves\\a.sav"), "own");
    assert_eq!(std("Settings\\game.ini"), "own", "(a mapped file)");
    assert_eq!(std("Saves\\only shared.sav"), "(none)", "(the real folder's files aren't seen)");
    for (way, path) in paths.iter().filter_map(|p| p.split_once(':')) {
        assert_eq!(seen[&(way.into(), path.into())], "ok", "{way}:{path}");
    }
    assert_eq!(seen[&("find".into(), "Saves\\*".into())], "./|../|a.sav:3|moved.sav:8|Slot 1/");
    let own = root.join("Own");
    assert!(own.join("moved.sav").is_file() && !own.join("new.sav").exists() && own.join("Slot 1").is_dir());
    let mut real: Vec<_> =
        std::fs::read_dir(root.join("Saves")).expect("(there)").map(|e| e.expect("(an entry)").file_name()).collect();
    real.sort();
    assert_eq!(real, ["a.sav", "only shared.sav"], "the real folder is as it was");
    assert_eq!(std::fs::read_to_string(root.join("Saves\\a.sav")).expect("(there)"), "shared");
    // (the file's sibling went with it, and the rename ended in its place: the real ones are as they were)
    let own_settings: Vec<_> = std::fs::read_dir(root.join("Own Settings"))
        .expect("(there)")
        .map(|e| e.expect("(an entry)").file_name())
        .collect();
    assert_eq!(own_settings, ["game.ini"]);
    for (name, text) in [("game.ini", "shared"), ("game.ini.bak", "shared"), ("game.inix", "shared")] {
        assert_eq!(std::fs::read_to_string(root.join("Settings").join(name)).expect("(there)"), text, "{name}");
    }
    assert!(!root.join(r"Settings\game.ini.tmp").exists());
}

#[test]
fn a_program_the_game_starts_sees_the_mods_files_too() {
    let tmp = tempfile::tempdir().expect("(a temp folder)");
    let root = tmp.path();
    let game = root.join("Game");
    files(&game, &[("data\\replaced.txt", "vanilla")]);
    files(&root.join("Mod"), &[("data\\replaced.txt", "from the mod")]);
    let layers = [Layer { name: "Mod".into(), dir: root.join("Mod"), target: String::new(), skip: Vec::new() }];
    let index = Index::compile(&game, &layers).expect("(it compiles)");
    let index_path = root.join("Index.bin");
    std::fs::write(&index_path, index.to_bytes()).expect("(a temp folder)");
    let paths = ["child:data\\replaced.txt", "childenv:data\\replaced.txt"];
    let exe = game.join("bin\\probe.exe");
    std::fs::create_dir_all(game.join("bin")).expect("(a temp folder)");
    std::fs::copy(env!("CARGO_BIN_EXE_vfs-probe"), &exe).expect("(a copy)");

    let seen = probe_as(&exe, None, &game, &game, &paths, Some(&index_path));
    for way in ["child", "childenv"] {
        assert_eq!(seen[&(way.into(), "data\\replaced.txt".into())], "ok", "{way}");
        assert_eq!(seen[&(format!("{way}.std"), "data\\replaced.txt".into())], "from the mod", "{way}");
    }
    // (each knows at once what the other made and deleted)
    let paths = [
        "write:data\\mine.txt",
        "child:data\\mine.txt",
        "childenv:write:data\\theirs.txt",
        "data\\theirs.txt",
        "child:del:data\\replaced.txt",
        "data\\replaced.txt",
        "data\\*",
    ];
    let seen = probe_as(&exe, None, &game, &game, &paths, Some(&index_path));
    let at = |way: &str, what: &str| seen.get(&(way.to_owned(), what.to_owned())).cloned().unwrap_or_default();
    assert_eq!(at("child.std", "data\\mine.txt"), "written!");
    assert_eq!(at("std", "data\\theirs.txt"), "written!");
    assert_eq!(at("std", "data\\replaced.txt"), "(none)");
    assert_eq!(std::fs::read_to_string(game.join("data\\replaced.txt")).expect("(there)"), "vanilla");
    // (a program outside the game's folder, Steam say, runs as it is, a console one too)
    let copy = |place: &str, console: bool| {
        let at = root.join(place);
        std::fs::create_dir_all(at.parent().expect("(in a folder)")).expect("(a temp folder)");
        let mut bytes = std::fs::read(env!("CARGO_BIN_EXE_vfs-probe")).expect("(the probe)");
        let nt = u32::from_le_bytes(bytes[0x3C..0x40].try_into().expect("(4 bytes)")) as usize;
        // (its PE header's Subsystem: 3 is a console program, 2 one with windows)
        bytes[nt + 0x5C] = if console { 3 } else { 2 };
        std::fs::write(&at, bytes).expect("(a copy)");
        at
    };
    let of = |parent: &Path, child: &Path| {
        let vars = [("PROBE_CHILD", child.to_str().expect("(a temp path)"))];
        let paths = ["childof:data\\replaced.txt"];
        let seen = probe_with(parent, None, &game, &game, &paths, Some(&index_path), &vars);
        seen[&("childof.std".into(), "data\\replaced.txt".into())].clone()
    };
    let (steam, console) = (copy(r"Steam\steam.exe", false), copy(r"dotnet\dotnet.exe", true));
    assert_eq!(of(&exe, &steam), "vanilla");
    assert_eq!(of(&exe, &console), "vanilla");
    // (a tool outside the game's folder: its own helpers and console programs work on the mods' files, #116)
    let tool = copy(r"Mods\Tool\tool.exe", false);
    assert_eq!(of(&tool, &copy(r"Mods\Tool\Scripts\helper.exe", false)), "from the mod");
    assert_eq!(of(&tool, &console), "from the mod");
    assert_eq!(of(&tool, &steam), "vanilla");
    assert_eq!(of(&tool, &copy(r"Mods\Tool 2\other.exe", false)), "vanilla");
}

#[test]
fn programs_only_the_mods_have_start_by_their_place_in_the_game() {
    let tmp = tempfile::tempdir().expect("(a temp folder)");
    let root = tmp.path();
    let game = root.join("Game");
    // (one of the game's own programs a mod replaces: this file isn't one, so it can't be the one that runs)
    files(&game, &[("data\\vanilla.txt", "vanilla"), ("bin\\replaced.exe", "not a program")]);
    let probe = |at: PathBuf| {
        std::fs::create_dir_all(at.parent().expect("(in a folder)")).expect("(a temp folder)");
        std::fs::copy(env!("CARGO_BIN_EXE_vfs-probe"), &at).expect("(a copy)");
        at
    };
    for place in ["Mod\\tools\\my probe.exe", "Mod\\bin\\replaced.exe", "Tool\\tool.exe"] {
        probe(root.join(place));
    }
    files(
        &root.join("Mod"),
        &[("data\\new.txt", "new"), ("tools\\run.bat", "@\".\\my probe.exe\" %1 %2 where:cwd\r\n")],
    );
    let layers = [Layer { name: "Mod".into(), dir: root.join("Mod"), target: String::new(), skip: Vec::new() }];
    let index_path = root.join("Index.bin");
    std::fs::write(&index_path, Index::compile(&game, &layers).expect("(it compiles)").to_bytes()).expect("(written)");

    // (a program with its path given, from one of the game's and from a tool elsewhere)
    for parent in [probe(game.join("bin\\game.exe")), root.join("Tool\\tool.exe")] {
        for place in ["tools\\my probe.exe", "bin\\replaced.exe"] {
            let child = game.join(place);
            let vars = [("PROBE_CHILD", child.to_str().expect("(a temp path)"))];
            let paths = ["childof:where:self", "childof:data\\new.txt", "childof:env:STROMA_VFS_SELF"];
            let seen = probe_with(&parent, None, &game, &game, &paths, Some(&index_path), &vars);
            let at = |way: &str, what: &str| seen.get(&(way.to_owned(), what.to_owned())).cloned().unwrap_or_default();
            assert_eq!(at("childof.where", "self"), place, "{}", parent.display());
            assert_eq!(at("childof.std", "data\\new.txt"), "new", "{place}");
            assert_eq!(at("childof.env", "STROMA_VFS_SELF"), "unset", "{place}");
        }
    }

    // (found by a command prompt in the mod's folder, by name and through a batch file, and started in that folder)
    let system = PathBuf::from(std::env::var_os("SystemRoot").expect("(Windows)")).join("System32");
    let (log, output) = (root.join("Access.log"), root.join("Game Output"));
    let vfs = stroma_vfs::launch::Vfs {
        dll_dir: dll_dir(),
        index: &index_path,
        game: &game,
        log: &log,
        output: &output,
        asi_exe: None,
    };
    std::fs::write(
        root.join("prompt.bat"),
        "@cd /d %1\\tools\r\n@\".\\my probe.exe\" %2 %1 where:cwd where:self\r\n@call .\\run.bat %3 %1\r\n",
    )
    .expect("(written)");
    let (first, second) = (root.join("first.txt"), root.join("second.txt"));
    let batch = root.join("prompt.bat");
    let args = [OsStr::new("/c"), batch.as_os_str(), game.as_os_str(), first.as_os_str(), second.as_os_str()];
    let prompt = stroma_vfs::launch::launch(&system.join("cmd.exe"), &args, root, &[], &vfs).expect("(it starts)");
    prompt.wait().expect("(it ends)");
    let first = std::fs::read_to_string(first).expect("(the program started by name wrote it)");
    assert!(first.contains("where\tcwd\ttools\n") && first.contains("where\tself\ttools\\my probe.exe\n"), "{first}");
    let second = std::fs::read_to_string(second).expect("(the one the batch file started wrote it)");
    assert!(second.contains("where\tcwd\ttools\n"), "{second}");
}

#[test]
fn removing_a_tree_works_through_opens_relative_to_a_folder() {
    let tmp = tempfile::tempdir().expect("(a temp folder)");
    let root = tmp.path();
    let game = root.join("Game");
    files(&game, &[("tree\\a.txt", "vanilla"), ("tree\\sub\\b.txt", "vanilla"), ("kept.txt", "vanilla")]);
    files(&root.join("Mod"), &[("tree\\m.txt", "from the mod"), ("tree\\sub\\c.txt", "from the mod")]);
    let layers = [Layer { name: "Mod".into(), dir: root.join("Mod"), target: String::new(), skip: Vec::new() }];
    let index = Index::compile(&game, &layers).expect("(it compiles)");
    let index_path = root.join("Index.bin");
    std::fs::write(&index_path, index.to_bytes()).expect("(a temp folder)");
    let paths = ["rmtree:tree", "tree", "tree\\sub\\c.txt", "*"];

    let seen = probe(&game, &paths, Some(&index_path));
    assert_eq!(seen[&("rmtree".into(), "tree".into())], "ok");
    assert_eq!(seen[&("attributes".into(), "tree".into())], "(none)");
    assert_eq!(seen[&("std".into(), "tree\\sub\\c.txt".into())], "(none)");
    assert_eq!(seen[&("find".into(), "*".into())], "./|../|kept.txt:7");
    for path in ["tree\\a.txt", "tree\\sub\\b.txt"] {
        assert!(game.join(path).is_file(), "the game's {path} is still there");
    }
    for path in ["tree\\m.txt", "tree\\sub\\c.txt"] {
        assert!(root.join("Mod").join(path).is_file(), "the mod's {path} is still there");
    }
}

/// The Witcher runs in its `System` folder: once a run had written a log there, that folder in `Game Output\` was the
/// current one, and none of the game's own files were found by their relative names.
#[test]
fn a_current_folder_also_in_game_output_still_has_the_games_files() {
    for exe in probes() {
        let tmp = tempfile::tempdir().expect("(a temp folder)");
        let root = tmp.path();
        let game = root.join("Game");
        files(
            &game,
            &[("System\\game.ini", "vanilla"), ("System\\deep\\x.txt", "vanilla"), ("bare\\y.txt", "vanilla")],
        );
        files(&root.join("Mod"), &[("System\\mod.ini", "from the mod")]);
        files(&root.join("Game Output"), &[("System\\run.log", "earlier")]);
        std::fs::create_dir_all(root.join("Game Output\\bare")).expect("(a temp folder)");
        let layers = [Layer { name: "Mod".into(), dir: root.join("Mod"), target: String::new(), skip: Vec::new() }];
        let index_path = root.join("Index.bin");
        std::fs::write(&index_path, Index::compile(&game, &layers).expect("(it compiles)").to_bytes())
            .expect("(written)");
        let paths = [
            "cd:System",
            "relread:game.ini",
            "relread:deep\\x.txt",
            "relread:mod.ini",
            "relread:run.log",
            "relread:none.txt",
            "relerror:none.txt",
            "relerror:deep\\none.txt",
            "relerror:nowhere\\none.txt",
            "rellist:*",
            "child:write:System\\other.txt",
            "relread:other.txt",
            "relwrite:new.txt",
            "relwrite:game.ini",
            "cd:bare",
            "relread:y.txt",
            "rellist:*",
            "bare\\*",
        ];

        // (`rellist:*` twice: the later answer is kept)
        let seen = probe_as(&exe, None, &game, &game, &paths, Some(&index_path));
        let read = |path: &str| seen[&("relread".into(), path.into())].clone();
        assert_eq!(read("game.ini"), "vanilla");
        assert_eq!(read("deep\\x.txt"), "vanilla");
        assert_eq!(read("mod.ini"), "from the mod");
        assert_eq!(read("run.log"), "earlier");
        assert_eq!(read("none.txt"), "(none)");
        assert_eq!(read("other.txt"), "written!", "(another program made it, after this one had started)");
        let error = |path: &str| seen[&("relerror".into(), path.into())].clone();
        assert_eq!(error("none.txt"), "2", "(no such file)");
        assert_eq!(error("deep\\none.txt"), "2", "(the game has the folder)");
        assert_eq!(error("nowhere\\none.txt"), "3", "(no such folder)");
        assert_eq!(read("y.txt"), "vanilla", "(its folder in Game Output is empty)");
        assert_eq!(seen[&("rellist".into(), "*".into())], "./|../|y.txt:7");
        assert_eq!(seen[&("find".into(), "bare\\*".into())], "./|../|y.txt:7");
        let own = std::fs::read_to_string(game.join("System\\game.ini")).expect("(there)");
        assert_eq!(own, "vanilla", "the game's file is untouched");
        assert!(!game.join("System\\new.txt").exists(), "nothing is written into the game");
        for name in ["new.txt", "game.ini"] {
            let made = std::fs::read_to_string(root.join("Game Output\\System").join(name)).expect("(made)");
            assert_eq!(made, "written!", "{name} is in Game Output");
        }
    }
}

/// Game Output can't be written (a full or read-only drive; here a file is in its place): the write fails, and isn't
/// done in the game's folder instead.
#[test]
fn a_write_game_output_cant_take_never_reaches_the_games_file() {
    for exe in probes() {
        let tmp = tempfile::tempdir().expect("(a temp folder)");
        let root = tmp.path();
        let game = root.join("Game");
        files(&game, &[("data\\own.txt", "vanilla")]);
        std::fs::write(root.join("Game Output"), "in the way").expect("(written)");
        let index_path = root.join("Index.bin");
        std::fs::write(&index_path, Index::compile(&game, &[]).expect("(it compiles)").to_bytes()).expect("(written)");
        let paths =
            ["write:data\\own.txt", "write:data\\new.txt", "cd:data", "relwrite:own.txt", "stdwrite:data\\own.txt"];

        let seen = probe_as(&exe, None, &game, &game, &paths, Some(&index_path));
        for (way, path) in paths.iter().filter_map(|p| p.split_once(':')).filter(|(way, _)| *way != "cd") {
            assert_eq!(seen[&(way.into(), path.into())], "failed", "{way}:{path}");
        }
        let own = std::fs::read_to_string(game.join("data\\own.txt")).expect("(there)");
        assert_eq!(own, "vanilla", "the game's file is untouched");
        assert!(!game.join("data\\new.txt").exists(), "nothing is written into the game");
    }
}

/// A folder no mod adds to isn't in the index: what the game wrote or deleted there was all its listing had.
#[test]
fn a_folder_the_game_changed_still_lists_its_own_files() {
    for exe in probes() {
        let tmp = tempfile::tempdir().expect("(a temp folder)");
        let root = tmp.path();
        let game = root.join("Game");
        let own = ["wrote\\a.txt", "wrote\\sub\\b.txt", "deleted\\c.txt", "deleted\\d.txt"];
        files(&game, &own.map(|n| (n, "vanilla")));
        let index_path = root.join("Index.bin");
        std::fs::write(&index_path, Index::compile(&game, &[]).expect("(it compiles)").to_bytes()).expect("(written)");
        let paths = [
            "write:wrote\\new.txt",
            "wrote\\*",
            "del:deleted\\c.txt",
            "deleted\\*",
            "rmdir:deleted",
            "write:wrote\\sub\\B.TXT",
            "wrote\\sub\\*",
        ];

        let seen = probe_as(&exe, None, &game, &game, &paths, Some(&index_path));
        let find = |path: &str| seen[&("find".into(), path.into())].clone();
        assert_eq!(find("wrote\\*"), "./|../|a.txt:7|new.txt:8|sub/");
        assert_eq!(find("deleted\\*"), "./|../|d.txt:7");
        assert_eq!(seen[&("rmdir".into(), "deleted".into())], "failed", "(it still has a file)");
        assert_eq!(find("wrote\\sub\\*"), "./|../|b.txt:8", "(replaced: once, with the new size)");
        for name in own {
            let text = std::fs::read_to_string(game.join(name)).expect("(there)");
            assert_eq!(text, "vanilla", "the game's {name} is untouched");
        }
    }
}

/// Windows' 8.3 short form of `path`; None when its drive makes no short names.
fn short_path(path: &Path) -> Option<PathBuf> {
    use std::os::windows::ffi::{OsStrExt as _, OsStringExt as _};
    let wide: Vec<u16> = path.as_os_str().encode_wide().chain([0]).collect();
    let mut buffer = vec![0u16; 32_768];
    // SAFETY: `wide` is NUL-terminated and outlives the call; `buffer` is writable for its whole length.
    let length = unsafe {
        windows::Win32::Storage::FileSystem::GetShortPathNameW(windows::core::PCWSTR(wide.as_ptr()), Some(&mut buffer))
    } as usize;
    buffer.truncate(length);
    let short = PathBuf::from(std::ffi::OsString::from_wide(&buffer));
    (length > 0 && short != path).then_some(short)
}

#[test]
fn short_names_reach_the_mods_files() {
    let tmp = tempfile::tempdir().expect("(a temp folder)");
    let root = tmp.path();
    let game = root.join("Game Folder With Spaces");
    files(&game, &[("Real Data Folder\\vanilla.txt", "vanilla")]);
    files(&root.join("Mod"), &[("Real Data Folder\\new.txt", "new")]);
    let Some(short_game) = short_path(&game) else {
        eprintln!("(the temp folder's drive makes no 8.3 names: nothing to check)");
        return;
    };
    let short_data = short_path(&game.join("Real Data Folder")).expect("(the same drive)");
    let data = short_data.file_name().expect("(a folder)").to_string_lossy().into_owned();
    let layers = [Layer { name: "Mod".into(), dir: root.join("Mod"), target: String::new(), skip: Vec::new() }];
    let index = Index::compile(&game, &layers).expect("(it compiles)");
    let index_path = root.join("Index.bin");
    std::fs::write(&index_path, index.to_bytes()).expect("(a temp folder)");
    let new = format!("{data}\\new.txt");
    let vanilla = format!("{data}\\vanilla.txt");

    let seen = probe_at(&game, &short_game, &[&new, &vanilla], Some(&index_path));
    for way in ["createfile", "std"] {
        assert_eq!(seen[&(way.into(), new.clone())], "new", "{way}: a mod's file through short names");
        assert_eq!(seen[&(way.into(), vanilla.clone())], "vanilla", "{way}: the game's own still opens");
    }
    // (and a launch given the short form matches the long paths a program opens)
    let seen = probe_at(&short_game, &game, &["Real Data Folder\\new.txt"], Some(&index_path));
    assert_eq!(seen[&("std".into(), "Real Data Folder\\new.txt".into())], "new");
}

/// #172: a function that can't be hooked, as where a security program guards it.
#[test]
fn a_hook_that_cant_go_in_keeps_the_mods_out_whole() {
    use stroma_vfs::launch::{GAME_VAR, INDEX_VAR, LOG_VAR, OUTPUT_VAR};
    for (exe, machine) in probes().iter().zip([Machine::X64, Machine::X86]) {
        let tmp = tempfile::tempdir().expect("(a temp folder)");
        let root = tmp.path();
        let (game, index) = game_and_mod(root, &[("data\\own.txt", "own")], &[("data\\new.txt", "new")]);
        let load = format!("vfs:{}", dll_dir().join(machine.dll()).display());
        let run = |guarded: &str| {
            let (out, log) = (root.join("Out.txt"), root.join("Access.log"));
            let _ = std::fs::remove_file(&log);
            let guard = format!("guard:{guarded}");
            let ways = (!guarded.is_empty()).then_some(guard.as_str()).into_iter();
            let ways = ways.chain([load.as_str(), "relread:data\\new.txt", "write:data\\made.txt"]);
            let ran = std::process::Command::new(exe)
                .args([out.as_os_str(), game.as_os_str()])
                .args(ways)
                .current_dir(&game)
                .envs([(INDEX_VAR, &index), (GAME_VAR, &game), (LOG_VAR, &log), (OUTPUT_VAR, &root.join("Output"))])
                .status();
            assert!(ran.expect("(it runs)").success(), "{guarded}");
            let lines = std::fs::read_to_string(&out).expect("(the probe wrote its lines)");
            let log = std::fs::read_to_string(&log).expect("(the DLL wrote its log)");
            eprintln!("{guarded}:\n{lines}{log}");
            assert!(!lines.contains("failed"), "{guarded}: {lines}");
            let made_in_game = std::fs::remove_file(game.join("data\\made.txt")).is_ok();
            (lines.contains("relread\tdata\\new.txt\tnew"), made_in_game, log)
        };
        let said = |log: &str| -> Vec<String> {
            let events = stroma_vfs::access::read(log).into_iter();
            events.filter_map(|e| if let Event::Loader { ok: false, text } = e { Some(text) } else { None }).collect()
        };

        let (sees, made_in_game, log) = run("");
        assert!(sees && !made_in_game && said(&log).is_empty(), "all in");
        assert_eq!(stroma_vfs::access::arrived(&log), Some(true));

        // (the program uses neither: one is needed, the other only where Windows has it, which this one does)
        for guarded in ["NtLockFile", "NtQueryInformationByName"] {
            let (sees, made_in_game, log) = run(guarded);
            assert!(!sees && made_in_game, "{guarded}: as without Stroma, not half of it");
            assert_eq!(stroma_vfs::access::arrived(&log), Some(false), "{guarded}");
            let said = said(&log);
            assert!(said.len() == 1 && said[0].contains(guarded) && said[0].contains("ran without them"), "{said:?}");
            assert!(log.ends_with(&stroma_vfs::access::step(0, 0, "")), "who follows the log stops there");
        }

        let (sees, made_in_game, log) = run("NtCreateUserProcess");
        assert!(sees && !made_in_game, "the mods are in without it");
        assert_eq!(stroma_vfs::access::arrived(&log), Some(true));
        assert!(said(&log).iter().any(|text| text.contains("NtCreateUserProcess")), "and the log says what isn't");
    }
}
