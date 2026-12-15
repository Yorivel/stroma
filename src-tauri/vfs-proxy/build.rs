//! Turns `pdh.exports` into the DLL's exports: a jump stub per export (through the table `REAL`, filled from the
//! system's pdh.dll as the DLL loads) and the linker's `.def` file naming them, at the system DLL's ordinals.
//! It gives the DLL its file properties too.

use std::fmt::Write as _;
use std::path::PathBuf;

include!("../vfs/version_info.rs");

fn main() {
    version_info("Stroma VFS loader: starts a game with its Stroma mods", "StromaFolder.dll");
    println!("cargo:rerun-if-changed=pdh.exports");
    let list = std::fs::read_to_string("pdh.exports").expect("pdh.exports is beside build.rs");
    let exports: Vec<(u16, Option<&str>)> = list
        .lines()
        .filter(|l| !l.starts_with('#') && !l.trim().is_empty())
        .map(|l| {
            let (ordinal, name) = l.split_once(' ').expect("ordinal and name");
            (ordinal.parse().expect("an ordinal"), Some(name.trim()).filter(|n| *n != "-"))
        })
        .collect();
    let out = PathBuf::from(std::env::var("OUT_DIR").expect("cargo sets OUT_DIR"));
    let mut def = String::from("EXPORTS\n");
    let mut rust = format!(
        "/// The exports, as the system DLL has them.\npub(crate) const EXPORTS: [(u16, Option<&str>); {}] = [\n",
        exports.len()
    );
    let mut asm = String::new();
    for (i, (ordinal, name)) in exports.iter().enumerate() {
        let _ = writeln!(rust, "    ({ordinal}, {name:?}),");
        let _ = writeln!(
            asm,
            "    \".globl stroma_stub_{i}\", \"stroma_stub_{i}:\", \"jmp qword ptr [rip + {{real}} + {}]\",",
            i * 8
        );
        match name {
            Some(name) => {
                let _ = writeln!(def, "    {name}=stroma_stub_{i} @{ordinal}");
            }
            None => {
                let _ = writeln!(def, "    stroma_ordinal_{ordinal}=stroma_stub_{i} @{ordinal} NONAME");
            }
        }
    }
    rust.push_str("];\n\n");
    let _ = writeln!(rust, "core::arch::global_asm!(\n{asm}    real = sym crate::REAL,\n);");
    std::fs::write(out.join("stubs.rs"), rust).expect("OUT_DIR is writable");
    let def_path = out.join("pdh.def");
    std::fs::write(&def_path, def).expect("OUT_DIR is writable");
    println!("cargo:rustc-cdylib-link-arg=/DEF:{}", def_path.display());
}
