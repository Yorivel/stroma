//! Gives `StromaLoad.exe` its file properties.

include!("../vfs/version_info.rs");

fn main() {
    version_info("Stroma VFS: serves a program its mods", "StromaLoad.exe");
}
