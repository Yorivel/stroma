//! What Stroma makes from mods, and where they contradict each other, without launching anything: a dry run on real mods, after a game update for one.
//!
//! `cargo run --release -p stroma-crimson-desert --example make -- <game folder> <folder for the made files> <mod folder>...`
//! (the mod folders as they are in `Mods\\`, lowest in the load order first).

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

use stroma_crimson_desert::{clashes::find, make::make};
use stroma_game_api::{Content, ModCopy, ModFile};

fn walk(dir: &Path, found: &mut Vec<PathBuf>) {
    for entry in std::fs::read_dir(dir).expect("(a folder)").flatten() {
        let path = entry.path();
        if path.is_dir() {
            walk(&path, found);
        } else {
            found.push(path);
        }
    }
}

fn main() {
    let args: Vec<PathBuf> = std::env::args_os().skip(1).map(PathBuf::from).collect();
    let [game, into, mods @ ..] = &args[..] else {
        panic!("<game folder> <folder for the made files> <mod folder>...")
    };
    let mut files: BTreeMap<String, (String, Vec<ModCopy>)> = BTreeMap::new();
    let names: Vec<String> =
        mods.iter().map(|m| m.file_name().unwrap_or_default().to_string_lossy().into_owned()).collect();
    for (order, dir) in mods.iter().enumerate() {
        let mut found = Vec::new();
        walk(dir, &mut found);
        for source in found {
            let path = source.strip_prefix(dir).expect("(in it)").display().to_string();
            let entry = files.entry(path.to_lowercase()).or_insert_with(|| (path, Vec::new()));
            entry.1.push(ModCopy { order, from: &names[order], source, over: &[] });
        }
    }
    let files: Vec<ModFile> = files.values().map(|(path, copies)| ModFile { path, copies: copies.clone() }).collect();
    for _ in 0..2 {
        let start = std::time::Instant::now();
        let made = make(game, &files, into, &|_, _| Ok(()));
        println!("{} paths in {:?}", files.len(), start.elapsed()); // (the second time the packs' names are known)
        let Err(error) = made else { continue };
        panic!("{error}");
    }
    let start = std::time::Instant::now();
    let last = std::sync::Mutex::new(String::new());
    let tell = |done: f32, doing: &str| {
        let mut last = last.lock().expect("(one thread)");
        if *last != doing {
            println!("{:>6.2} s {:>3.0}% {doing}", start.elapsed().as_secs_f32(), done * 100.0);
            doing.clone_into(&mut last);
        }
        Ok(())
    };
    let making = make(game, &files, into, &tell).expect("(made twice already)");
    for made in &making.made {
        let path = into.join(&made.path);
        std::fs::create_dir_all(path.parent().expect("(in a folder)")).expect("(made)");
        match &made.content {
            Content::Bytes(bytes) => {
                println!("made   {} ({} bytes)", made.path, bytes.len());
                std::fs::write(&path, bytes).expect("(written)");
            }
            Content::Same(source) | Content::Copy(source) => println!("placed {} <- {}", made.path, source.display()),
            Content::Made(other) => println!("placed {} <- {other}", made.path),
        }
    }
    making.unready.iter().for_each(|path| println!("UNREADY {path}"));
    making.notes.iter().for_each(|note| println!("NOTE {note}"));
    making.told.iter().for_each(|told| println!("TOLD {told}"));
    let start = std::time::Instant::now();
    let clashes = find(game, &files);
    println!("{} clashes in {:?}", clashes.found.len(), start.elapsed());
    for clash in &clashes.found {
        let (loser, winner) = (&names[clash.lost.order], &names[clash.won.order]);
        let at = clash.at.as_deref().unwrap_or("whole");
        println!("CLASH {}: {at}: {winner} {} / {loser} {} {:?}", clash.file, clash.gets, clash.instead, clash.settled);
    }
    clashes.unread.iter().for_each(|why| println!("UNREAD {why}"));
}
