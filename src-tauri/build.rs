//! Build script: generates Tauri's context (config, icons, capabilities) at compile time, and builds the two DLLs
//! Stroma.exe carries (`folder_dll.rs` writes them out): `StromaVFS.dll` and the folder DLL `StromaFolder.dll`.
//! Carried inside the exe, every update of Stroma brings the DLLs that match it.

use std::path::Path;

fn main() {
    tauri_build::build();
    for path in ["vfs", "vfs-hook", "vfs-proxy"] {
        println!("cargo:rerun-if-changed={path}");
    }
    let workspace = std::env::var("CARGO_MANIFEST_DIR").expect("cargo sets it");
    stroma_embed::dlls(
        Path::new(&workspace),
        &["stroma-vfs-hook", "stroma-vfs-proxy"],
        &["StromaVFS.dll", "StromaFolder.dll"],
    );
}
