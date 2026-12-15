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
    // (this build's own flags aren't the DLLs')
    for name in ["CARGO_ENCODED_RUSTFLAGS", "RUSTFLAGS", "CARGO_TARGET_DIR", "CARGO_BUILD_TARGET_DIR"] {
        cargo.env_remove(name);
    }
    let built = cargo.status().expect("cargo runs");
    assert!(built.success(), "{} build", dlls.join(" and "));
    let from = target.join(if release { "release" } else { "debug" });
    let out = PathBuf::from(var("OUT_DIR"));
    for dll in dlls {
        std::fs::copy(from.join(dll), out.join(dll)).expect("the DLL was built");
    }
}
