//! Gives `StromaVFS.dll` its file properties.

include!("../vfs/version_info.rs");

fn main() {
    version_info("Stroma VFS: serves a game its mods", "StromaVFS.dll");
    // (a package with a program in it, as this one has for its tests: the resource goes into that alone by itself)
    let out = std::env::var("OUT_DIR").expect("cargo sets OUT_DIR");
    println!("cargo:rustc-cdylib-link-arg={out}\\resource.lib");
}
