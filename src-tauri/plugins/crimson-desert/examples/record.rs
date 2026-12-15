//! What each byte of a record in one of the game's tables is, as the game itself reads it, for finding what a mod's
//! name for a field means. The table's two files have to be unpacked first (the `unpack` example).
//!
//! `cargo run --release -p stroma-crimson-desert --example record -- <exe> <table, without its ending>
//! <class, as ItemInfo> <bytes of the count, 2 or 4> <bytes of a key, 2 or 4> <record>`

use std::path::Path;

use stroma_crimson_desert::exe::{run, Exe};

fn show(nodes: &[run::Node], record: &[u8], depth: usize) {
    for node in nodes {
        let name = node.field.as_ref().map_or("-".to_owned(), |f| format!("{}.{}", f.class, f.name));
        let bytes = &record[node.start..node.end.min(node.start + 24)];
        println!("{:depth$}{name} [{}] {bytes:02x?}", "", node.end - node.start);
        show(node.parts.as_deref().unwrap_or_default(), record, depth + 2);
    }
}

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let [exe, table, class, count, key, wanted] = &args[..] else { panic!("(six arguments, see the top)") };
    let size = |text: &str| text.parse::<usize>().expect("(a size)");
    let file = |end: &str| std::fs::read(format!("{table}.staticinfo{end}")).expect("(the table)");
    let (header, body) = (file("header"), file("body"));
    let word = |at: usize| u32::from_le_bytes(header[at..at + 4].try_into().expect("(four)")) as usize;
    let mut at = size(count);
    let record = loop {
        assert!(at < header.len(), "no record {wanted}");
        let name = at + size(key) + 4;
        let end = name + word(name - 4);
        if header[name..end] == *wanted.as_bytes() {
            break &body[word(end)..word(end) + word(end + 4)];
        }
        at = end + 8;
    };
    let exe = Exe::read(Path::new(exe)).expect("(the exe)");
    for (_, reader) in exe.record_readers().iter().filter(|(c, _)| c == class) {
        match run::read(&exe, &mut run::Known::default(), *reader, record) {
            Ok(nodes) => show(&nodes, record, 0),
            Err(why) => println!("{why}"),
        }
    }
}
