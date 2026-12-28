//! Turns `exports\<system DLL>.exports` (`<system DLL>.x86.exports` for the 32-bit build: Windows' 32-bit DLLs export
//! other functions) into the DLL's exports: a jump stub per export (through the table `REAL`, filled from the system's
//! DLL as it loads) and the linker's `.def` file naming them, at the system DLL's ordinals. Which system DLL it is built
//! as: `STROMA_FOLDER_DLL` (`pdh`, the default, `powrprof`, `dbghelp` or `wtsapi32`; `stroma_embed::variant` builds each, for
//! 64-bit and 32-bit games, `stroma_game_api::FOLDER_DLLS` names them). It gives the DLL its file properties too.

use std::fmt::Write as _;
use std::path::PathBuf;

include!("../vfs/version_info.rs");

fn main() {
    version_info("Stroma VFS loader: starts a game with its Stroma mods", "StromaFolder.dll");
    println!("cargo:rerun-if-env-changed=STROMA_FOLDER_DLL");
    println!("cargo:rerun-if-changed=exports");
    let system = std::env::var("STROMA_FOLDER_DLL").unwrap_or_else(|_| "pdh".into());
    println!("cargo:rustc-env=STROMA_SYSTEM_DLL={system}.dll");
    let x86 = std::env::var("CARGO_CFG_TARGET_ARCH").is_ok_and(|arch| arch == "x86");
    let list = std::fs::read_to_string(format!("exports/{system}{}.exports", if x86 { ".x86" } else { "" }))
        .expect("exports\\<system DLL>.exports");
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
    // (32-bit: absolute addresses, 4-byte slots, and C names with the linker's leading underscore)
    let (prefix, jump, slot) =
        if x86 { ("_", "jmp dword ptr [{real} + ", 4) } else { ("", "jmp qword ptr [rip + {real} + ", 8) };
    for (i, (ordinal, name)) in exports.iter().enumerate() {
        let _ = writeln!(rust, "    ({ordinal}, {name:?}),");
        let _ = writeln!(
            asm,
            "    \".globl {prefix}stroma_stub_{i}\", \"{prefix}stroma_stub_{i}:\", \"{jump}{}]\",",
            i * slot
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
    let def_path = out.join("exports.def");
    std::fs::write(&def_path, def).expect("OUT_DIR is writable");
    println!("cargo:rustc-cdylib-link-arg=/DEF:{}", def_path.display());
}
