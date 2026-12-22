//! Build script: generates Tauri's context (config, icons, capabilities) at compile time, and builds the DLLs
//! Stroma.exe carries (`folder_dll.rs` writes them out): `StromaVFS.dll` (and its 32-bit build), and the folder DLL `StromaFolder.dll` once per
//! system DLL a game takes it as (`stroma_game_api::FOLDER_DLLS`: `StromaFolder.pdh.dll`, ...).
//! Carried inside the exe, every update of Stroma brings the DLLs that match it.

use std::path::Path;

fn main() {
    tauri_build::build();
    for path in ["vfs", "vfs-hook", "vfs-proxy"] {
        println!("cargo:rerun-if-changed={path}");
    }
    let workspace = std::env::var("CARGO_MANIFEST_DIR").expect("cargo sets it");
    let workspace = Path::new(&workspace);
    stroma_embed::dlls(workspace, &["stroma-vfs-hook"], &["StromaVFS.dll"]);
    // (32-bit games, The Witcher's: the DLL in a game must be its kind)
    stroma_embed::dll_for(workspace, "stroma-vfs-hook", "StromaVFS.dll", "i686-pc-windows-msvc", "StromaVFS.x86.dll");
    for system in ["pdh", "powrprof"] {
        stroma_embed::variant(workspace, "stroma-vfs-proxy", "StromaFolder.dll", "STROMA_FOLDER_DLL", system);
    }
}
