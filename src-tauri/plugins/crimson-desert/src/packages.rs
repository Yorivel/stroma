//! The game's list of action packages (`characteractionpackagedescription.paacdesc`): which file of actions a character has
//! for which slot, and the ones beside it (a weapon's, say). Read as a document, so that mods' whole copies of it come
//! together, and are compared, as those of an XML file are.
//!
//! The file, all numbers little-endian: how many texts (`u16`), each with its length and a 0 at its end (both counted, `u8`);
//! how many packages and how many files beside them (`u32` each); the packages in the order of their names, each how many
//! beside it, which of all is its first, and which texts are its file, slot and name (`u16` each); what is beside them: the
//! texts of file and slot (`u16` each).

use std::collections::HashMap;

use crate::xml::{Doc, TOP};

const PACKAGE: &str = "Package";
const BESIDE: &str = "SubPackage";
const NAME: &str = "Name";
const FILE: &str = "File";
const SLOT: &str = "SlotName";

/// Whether the packed file at `path` is such a list.
pub fn is_list(path: &str) -> bool {
    path.rsplit('.').next().is_some_and(|end| end.eq_ignore_ascii_case("paacdesc"))
}

struct Bytes<'a>(&'a [u8]);

impl<'a> Bytes<'a> {
    fn take(&mut self, len: usize) -> Option<&'a [u8]> {
        let (taken, rest) = self.0.split_at_checked(len)?;
        self.0 = rest;
        Some(taken)
    }

    fn short(&mut self) -> Option<usize> {
        Some(u16::from_le_bytes(self.take(2)?.try_into().ok()?).into())
    }

    fn long(&mut self) -> Option<usize> {
        usize::try_from(u32::from_le_bytes(self.take(4)?.try_into().ok()?)).ok()
    }
}

/// The list in `bytes`; None when it isn't laid out as known.
pub fn read(bytes: &[u8]) -> Option<Doc> {
    let mut bytes = Bytes(bytes);
    let mut texts = Vec::new();
    for _ in 0..bytes.short()? {
        let len = usize::from(bytes.take(1)?[0]);
        texts.push(std::str::from_utf8(bytes.take(len)?.strip_suffix(&[0])?).ok()?);
    }
    let text = |at: usize| texts.get(at).map(|text| (*text).to_owned());
    let (packages, files) = (bytes.long()?, bytes.long()?);
    let mut packages = Bytes(bytes.take(packages.checked_mul(10)?)?);
    let files = bytes.take(files.checked_mul(4)?).filter(|_| bytes.0.is_empty())?;
    let mut doc = Doc::default();
    while !packages.0.is_empty() {
        let (len, first) = (packages.short()?, packages.short()?);
        let (file, slot, name) = (packages.short()?, packages.short()?, packages.short()?);
        let own = vec![(NAME.into(), text(name)?), (FILE.into(), text(file)?), (SLOT.into(), text(slot)?)];
        doc.push(TOP, PACKAGE, own, String::new());
        let package = *doc.children(TOP).last()?;
        let mut beside = Bytes(files.get(first * 4..(first + len) * 4)?);
        for _ in 0..len {
            let (file, slot) = (beside.short()?, beside.short()?);
            doc.push(package, BESIDE, vec![(FILE.into(), text(file)?), (SLOT.into(), text(slot)?)], String::new());
        }
    }
    Some(doc)
}

/// The file for the list `doc`; None when it has grown over what one can hold.
pub fn write(doc: &Doc) -> Option<Vec<u8>> {
    let mut texts: Vec<&str> = Vec::new();
    let mut known: HashMap<&str, u16> = HashMap::new();
    let mut text = |text| {
        let next = u16::try_from(texts.len()).ok()?;
        Some(*known.entry(text).or_insert_with(|| {
            texts.push(text);
            next
        }))
    };
    let mut all = doc.children(TOP).to_vec();
    all.sort_by_key(|package| doc.attribute(*package, NAME));
    let (mut packages, mut files) = (Vec::new(), Vec::new());
    for &package in &all {
        let beside = doc.children(package);
        let own = |name| doc.attribute(package, name);
        let first = files.len() / 4;
        let numbers = [
            u16::try_from(beside.len()).ok()?,
            u16::try_from(first).ok()?,
            text(own(FILE)?)?,
            text(own(SLOT)?)?,
            text(own(NAME)?)?,
        ];
        packages.extend(numbers.into_iter().flat_map(u16::to_le_bytes));
        for &one in beside {
            files.extend(text(doc.attribute(one, FILE)?)?.to_le_bytes());
            files.extend(text(doc.attribute(one, SLOT)?)?.to_le_bytes());
        }
    }
    let mut bytes = u16::try_from(texts.len()).ok()?.to_le_bytes().to_vec();
    for text in texts {
        bytes.push(u8::try_from(text.len() + 1).ok()?);
        bytes.extend(text.as_bytes());
        bytes.push(0);
    }
    bytes.extend(u32::try_from(all.len()).ok()?.to_le_bytes());
    bytes.extend(u32::try_from(files.len() / 4).ok()?.to_le_bytes());
    bytes.extend(packages);
    bytes.extend(files);
    Some(bytes)
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;

    /// A list of these packages: name, file, and the files beside it (all for one slot).
    pub(crate) fn list(packages: &[(&str, &str, &[&str])]) -> Vec<u8> {
        let mut doc = Doc::default();
        for (name, file, beside) in packages {
            let own =
                [(NAME, name), (FILE, file), (SLOT, &"Main")].map(|(is, what)| (is.to_owned(), (*what).to_owned()));
            doc.push(TOP, PACKAGE, own.into(), String::new());
            let package = *doc.children(TOP).last().unwrap();
            for file in *beside {
                let one = [(FILE, *file), (SLOT, "Fist")].map(|(is, what)| (is.to_owned(), what.to_owned()));
                doc.push(package, BESIDE, one.into(), String::new());
            }
        }
        write(&doc).unwrap()
    }

    #[test]
    fn a_list_is_read_and_written() {
        let bytes = list(&[("B", "b", &["x", "y"]), ("A", "b", &[])]);
        #[rustfmt::skip]
        let expected = [
            7, 0, 2, b'b', 0, 5, b'M', b'a', b'i', b'n', 0, 2, b'A', 0, 2, b'B', 0, 2, b'x', 0, 5, b'F', b'i', b's', b't', 0,
            2, b'y', 0, 2, 0, 0, 0, 2, 0, 0, 0,
            0, 0, 0, 0, 0, 0, 1, 0, 2, 0, 2, 0, 0, 0, 0, 0, 1, 0, 3, 0,
            4, 0, 5, 0, 6, 0, 5, 0,
        ];
        assert_eq!(bytes, expected, "in the order of their names, each text once");
        assert_eq!(write(&read(&bytes).unwrap()).unwrap(), bytes);
        for len in 0..bytes.len() {
            assert!(read(&bytes[..len]).is_none(), "cut short at {len}");
        }
        assert!(read(&[&bytes[..], &[0]].concat()).is_none());
        assert!(write(&{
            let mut doc = Doc::default();
            let long = "x".repeat(255);
            doc.push(
                TOP,
                PACKAGE,
                [NAME, FILE, SLOT].map(|name| (name.to_owned(), long.clone())).into(),
                String::new(),
            );
            doc
        })
        .is_none());
    }
}
