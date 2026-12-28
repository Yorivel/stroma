//! For build scripts: builds the DLLs (and programs) a crate carries inside itself (`include_bytes!` from its `OUT_DIR`). The app
//! carries the virtual file system's, a game's plugin its loader.

use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};

/// Builds the workspace `packages`' libraries in this build's profile and copies their `dlls` into `OUT_DIR`; their
/// file properties get this package's version. `workspace`: the workspace's folder. They build in a target folder of
/// their own: the build running this script holds cargo's lock on the usual one.
///
/// # Panics
/// When a DLL doesn't build: so does the crate that carries it.
pub fn dlls(workspace: &Path, packages: &[&str], dlls: &[&str]) {
    let names: Vec<(&str, String)> = dlls.iter().map(|dll| (*dll, (*dll).to_owned())).collect();
    build(workspace, packages, None, None, &names);
}

/// Builds `package`'s program `exe` as [`dlls`] does, for this machine or for another `target`, and copies it
/// into `OUT_DIR` as `name`.
///
/// # Panics
/// As [`dlls`].
pub fn program(workspace: &Path, package: &str, exe: &str, target: Option<&str>, name: &str) {
    build(workspace, &[package], target, None, &[(exe, name.to_owned())]);
}

/// Builds `package`'s `dll` as [`dlls`] does, for another `target` (a target triple: `i686-pc-windows-msvc`, the
/// 32-bit DLL for 32-bit games; the toolchain file installs it), and copies it into `OUT_DIR` as `name`.
///
/// # Panics
/// As [`dlls`].
pub fn dll_for(workspace: &Path, package: &str, dll: &str, target: &str, name: &str) {
    build(workspace, &[package], Some(target), None, &[(dll, name.to_owned())]);
}

/// Builds `package`'s `dll` as [`dlls`] does, with the variable `var` set to `value` (which the package's build script
/// reads), and copies it into `OUT_DIR` as `<dll's stem>.<value>.dll`: a crate built in several forms
/// (`StromaFolder.pdh.dll`). The forms share the target folder: a change of `value` builds only the package again,
/// and each is copied out before the next is built. With a `target` (as [`dll_for`]), `<dll's stem>.<value>.x86.dll`.
///
/// # Panics
/// As [`dlls`].
pub fn variant(workspace: &Path, package: &str, dll: &str, var: &str, value: &str, target: Option<&str>) {
    let stem = dll.strip_suffix(".dll").unwrap_or(dll);
    let name = format!("{stem}.{value}{}.dll", if target.is_some() { ".x86" } else { "" });
    build(workspace, &[package], target, Some((var, value)), &[(dll, name)]);
}

/// Builds `packages` in `target\embedded`, for `triple` (None: this machine's) with `var_set` set, and copies each
/// built DLL (or program: `.exe`) into `OUT_DIR` under its name.
fn build(
    workspace: &Path,
    packages: &[&str],
    triple: Option<&str>,
    var_set: Option<(&str, &str)>,
    dlls: &[(&str, String)],
) {
    let var = |name: &str| std::env::var(name).expect("cargo sets it");
    let release = var("PROFILE") == "release";
    let target = workspace.join("target").join("embedded");
    let what = if dlls.iter().any(|(file, _)| Path::new(file).extension().is_some_and(|e| e == "exe")) {
        "--bins"
    } else {
        "--lib"
    };
    let mut cargo = Command::new(var("CARGO"));
    cargo
        .args(["build", what, "--target-dir"])
        .arg(&target)
        .args(packages.iter().flat_map(|p| ["-p", p]))
        .current_dir(workspace)
        .env("STROMA_VERSION", var("CARGO_PKG_VERSION"))
        .stdout(Stdio::null());
    if release {
        cargo.arg("--release");
    }
    if let Some(triple) = triple {
        cargo.args(["--target", triple]);
    }
    if let Some((name, value)) = var_set {
        cargo.env(name, value);
    }
    // (this build's own flags aren't the DLLs')
    for name in ["CARGO_ENCODED_RUSTFLAGS", "RUSTFLAGS", "CARGO_TARGET_DIR", "CARGO_BUILD_TARGET_DIR"] {
        cargo.env_remove(name);
    }
    let built = cargo.status().expect("cargo runs");
    let names: Vec<&str> = dlls.iter().map(|(dll, _)| *dll).collect();
    assert!(built.success(), "{} build", names.join(" and "));
    let from =
        triple.map_or_else(|| target.clone(), |t| target.join(t)).join(if release { "release" } else { "debug" });
    let out = PathBuf::from(var("OUT_DIR"));
    for (dll, name) in dlls {
        std::fs::copy(from.join(dll), out.join(name)).expect("it was built");
    }
}
