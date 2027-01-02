//! Build script: generates Tauri's context (config, icons, capabilities) at compile time, and builds the DLLs
//! Stroma.exe carries (`folder_dll.rs` writes them out): `StromaVFS.dll` and its loader `StromaLoad.exe` (each for
//! 64-bit and 32-bit programs), and the folder DLL
//! `StromaFolder.dll` once per system DLL a game takes it as (`stroma_game_api::FOLDER_DLLS`: `StromaFolder.pdh.dll`,
//! ...) and per kind of game (`StromaFolder.pdh.x86.dll` for 32-bit ones).
//! Carried inside the exe, every update of Stroma brings the DLLs that match it.

use std::path::Path;

fn main() {
    tauri_build::build();
    for path in ["vfs", "vfs-hook", "vfs-load", "vfs-proxy", "reshade-banner"] {
        println!("cargo:rerun-if-changed={path}");
    }
    let workspace = std::env::var("CARGO_MANIFEST_DIR").expect("cargo sets it");
    let workspace = Path::new(&workspace);
    stroma_embed::dlls(workspace, &["stroma-vfs-hook"], &["StromaVFS.dll"]);
    // (32-bit games, The Witcher's: the DLL in a game must be its kind)
    stroma_embed::dll_for(workspace, "stroma-vfs-hook", "StromaVFS.dll", "i686-pc-windows-msvc", "StromaVFS.x86.dll");
    stroma_embed::program(workspace, "stroma-vfs-load", "StromaLoad.exe", None, "StromaLoad.exe");
    let x86 = Some("i686-pc-windows-msvc");
    stroma_embed::program(workspace, "stroma-vfs-load", "StromaLoad.exe", x86, "StromaLoad.x86.exe");
    // (what hides ReShade's banner, for 64-bit and 32-bit games: src/reshade)
    let (package, dll) = ("stroma-reshade-banner", "StromaReShadeBanner.dll");
    stroma_embed::dlls(workspace, &[package], &[dll]);
    stroma_embed::dll_for(workspace, package, dll, "i686-pc-windows-msvc", "StromaReShadeBanner.x86.dll");
    // (the folder DLL as each system DLL a game takes it as, for 64-bit and 32-bit games)
    for system in stroma_game_api::FOLDER_DLLS.map(|dll| dll.trim_end_matches(".dll")) {
        for target in [None, x86] {
            stroma_embed::variant(
                workspace,
                "stroma-vfs-proxy",
                "StromaFolder.dll",
                "STROMA_FOLDER_DLL",
                system,
                target,
            );
        }
    }
}
