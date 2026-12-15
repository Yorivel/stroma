//! Builds the loader's DLL (`loader\`), which the plugin carries inside itself.

use std::path::Path;

fn main() {
    let dir = std::env::var("CARGO_MANIFEST_DIR").expect("cargo sets it");
    let workspace = Path::new(&dir).ancestors().nth(2).expect("(src-tauri\\plugins\\crimson-desert)");
    println!("cargo:rerun-if-changed=build.rs");
    println!("cargo:rerun-if-changed=loader");
    println!("cargo:rerun-if-changed={}", workspace.join("vfs").display());
    stroma_embed::dlls(workspace, &["stroma-crimson-desert-loader"], &["StromaCrimsonDesert.dll"]);
}
