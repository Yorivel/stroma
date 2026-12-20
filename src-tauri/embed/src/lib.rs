//! For build scripts: builds the DLLs a crate carries inside itself (`include_bytes!` from its `OUT_DIR`). The app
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
    build(workspace, packages, None, &names);
}

/// Builds `package`'s `dll` as [`dlls`] does, with the variable `var` set to `value` (which the package's build script
/// reads), and copies it into `OUT_DIR` as `<dll's stem>.<value>.dll`: a crate built in several forms
/// (`StromaFolder.pdh.dll`). The forms share the target folder: a change of `value` builds only the package again,
/// and each is copied out before the next is built.
///
/// # Panics
/// As [`dlls`].
pub fn variant(workspace: &Path, package: &str, dll: &str, var: &str, value: &str) {
    let stem = dll.strip_suffix(".dll").unwrap_or(dll);
    build(workspace, &[package], Some((var, value)), &[(dll, format!("{stem}.{value}.dll"))]);
}

/// Builds `packages` in `target\embedded`, with `var_set` set, and copies each built DLL into `OUT_DIR` under its name.
fn build(workspace: &Path, packages: &[&str], var_set: Option<(&str, &str)>, dlls: &[(&str, String)]) {
    let var = |name: &str| std::env::var(name).expect("cargo sets it");
    let release = var("PROFILE") == "release";
    let target = workspace.join("target").join("embedded");
    let mut cargo = Command::new(var("CARGO"));
    cargo
        .args(["build", "--lib", "--target-dir"])
        .arg(&target)
        .args(packages.iter().flat_map(|p| ["-p", p]))
        .current_dir(workspace)
        .env("STROMA_VERSION", var("CARGO_PKG_VERSION"))
        .stdout(Stdio::null());
    if release {
        cargo.arg("--release");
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
    let from = target.join(if release { "release" } else { "debug" });
    let out = PathBuf::from(var("OUT_DIR"));
    for (dll, name) in dlls {
        std::fs::copy(from.join(dll), out.join(name)).expect("the DLL was built");
    }
}
