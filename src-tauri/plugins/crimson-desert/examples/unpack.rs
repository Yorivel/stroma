//! Unpacks files of the game by name (`*.paloc`: all that end so), for a look at them. They are the game's:
//! never commit or share them.
//!
//! `cargo run --release -p stroma-crimson-desert --example unpack -- <game folder> <into> <name>...`
//! (`-` for `<into>`: only says where each lies)

use std::path::PathBuf;

fn main() {
    let mut args = std::env::args().skip(1);
    let (game, into) = (PathBuf::from(args.next().expect("<game>")), PathBuf::from(args.next().expect("<into>")));
    let found = stroma_crimson_desert::packs::find(&game, &args.collect(), &|_, _| Ok(())).expect("(the packs)");
    for file in found.into_values().flatten() {
        if into.as_os_str() == "-" {
            println!("{file:?}");
            continue;
        }
        let path = into.join(&file.path);
        std::fs::create_dir_all(path.parent().expect("(in a folder)")).expect("(made)");
        let bytes = file.read().expect("(read)");
        println!("{} {}", file.path, bytes.len());
        std::fs::write(path, bytes).expect("(written)");
    }
}
