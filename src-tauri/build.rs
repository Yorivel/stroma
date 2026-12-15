//! Build script: generates Tauri's context (config, icons, capabilities) at compile time, and builds the two DLLs
//! Stroma.exe carries (`folder_dll.rs` writes them out): `StromaVFS.dll` and the folder DLL `StromaFolder.dll`.
//! Carried inside the exe, every update of Stroma brings the DLLs that match it.

use std::path::PathBuf;
use std::process::{Command, Stdio};

fn main() {
    tauri_build::build();
    embed_vfs();
}

/// Builds the VFS's DLLs in this build's profile and copies them into `OUT_DIR`. They build in a target folder of
/// their own: this build holds cargo's lock on the usual one.
fn embed_vfs() {
    for path in ["vfs", "vfs-hook", "vfs-proxy"] {
        println!("cargo:rerun-if-changed={path}");
    }
    let var = |name: &str| std::env::var(name).expect("cargo sets it");
    let dir = PathBuf::from(var("CARGO_MANIFEST_DIR"));
    let release = var("PROFILE") == "release";
    let target = dir.join("target").join("embedded");
    let mut cargo = Command::new(var("CARGO"));
    cargo
        .args(["build", "--lib", "-p", "stroma-vfs-hook", "-p", "stroma-vfs-proxy", "--target-dir"])
        .arg(&target)
        .current_dir(&dir)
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
    assert!(built.success(), "StromaVFS.dll and StromaFolder.dll build");
    let from = target.join(if release { "release" } else { "debug" });
    let out = PathBuf::from(var("OUT_DIR"));
    for dll in ["StromaVFS.dll", "StromaFolder.dll"] {
        std::fs::copy(from.join(dll), out.join(dll)).expect("the DLL was built");
    }
}
