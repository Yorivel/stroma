//! The game's table of part prefabs, `character\bin__\partprefabtable.pappt`: every head, beard and piece of clothing
//! a character can be put together from. Mods with new ones add them to its first list (DMM's `primary`).
//!
//! ```text
//! 8 bytes
//! list     u32 count, then each: text key_a, key_b, key_c, u8 bool_flag, text asset_id, u8 flag,
//!          u8 count, then each: text sub_key, u8 sub_flag
//! list     the same (left as it is)
//! text     u8 bytes with the 0 at its end, then those
//! ```

use serde_json::{json, Value};

const HEADER: usize = 8;

/// The table with each of `new` ([`entry`]) at the end of its first list, unless it is in it already; None when it
/// isn't laid out as known.
pub fn add(table: &[u8], new: &[Vec<u8>]) -> Option<Vec<u8>> {
    let (mut entries, rest) = entries(table)?;
    for entry in new {
        if !entries.contains(&&entry[..]) {
            entries.push(entry);
        }
    }
    let count = u32::try_from(entries.len()).ok()?;
    Some([&table[..HEADER], &count.to_le_bytes(), &entries.concat(), &table[rest..]].concat())
}

/// The first list's entries and where what follows it starts.
fn entries(table: &[u8]) -> Option<(Vec<&[u8]>, usize)> {
    let count = u32::from_le_bytes(table.get(HEADER..HEADER + 4)?.try_into().ok()?);
    let mut at = HEADER + 4;
    let text = |at: &mut usize| {
        let end = *at + 1 + usize::from(*table.get(*at)?);
        let is_text = table.get(*at + 1..end)?.ends_with(&[0]);
        *at = end;
        is_text.then_some(())
    };
    let mut entries = Vec::new();
    for _ in 0..count {
        let start = at;
        for _ in 0..3 {
            text(&mut at)?;
        }
        at += 1;
        text(&mut at)?;
        at += 2;
        for _ in 0..*table.get(at - 1)? {
            text(&mut at)?;
            at += 1;
        }
        entries.push(table.get(start..at)?);
    }
    Some((entries, at))
}

/// A mod's entry in the table's form.
///
/// # Errors
/// What is wrong with it.
pub fn entry(new: &Value) -> Result<Vec<u8>, String> {
    let name = new["key_a"].as_str().unwrap_or_default();
    let text = |of: &Value, key: &str| {
        let text = of[key].as_str().unwrap_or_default();
        let len = u8::try_from(text.len() + 1).map_err(|_| format!("{name}: its {key} is too long"))?;
        Ok::<_, String>([&[len], text.as_bytes(), &[0]].concat())
    };
    let byte = |of: &Value, key: &str| {
        let value = of[key].as_u64().or_else(|| of[key].as_bool().map(u64::from)).unwrap_or_default();
        u8::try_from(value).map_err(|_| format!("{name}: its {key} is too much"))
    };
    if name.is_empty() {
        return Err("an entry without a key_a".into());
    }
    let children = new["children"].as_array().map_or(&[][..], Vec::as_slice);
    let mut bytes = [text(new, "key_a")?, text(new, "key_b")?, text(new, "key_c")?].concat();
    bytes.push(byte(new, "bool_flag")?);
    bytes.extend(text(new, "asset_id")?);
    bytes.push(byte(new, "flag")?);
    bytes.push(u8::try_from(children.len()).map_err(|_| format!("{name} has too many parts"))?);
    for child in children {
        // (the game's own have no `CD_` before them)
        let part = child["sub_key"].as_str().unwrap_or_default();
        bytes.extend(text(&json!({ "sub_key": part.strip_prefix("CD_").unwrap_or(part) }), "sub_key")?);
        bytes.push(byte(child, "sub_flag")?);
    }
    Ok(bytes)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn entries_are_added_once() {
        let head = json!({"key_a": "head", "key_b": "1/head", "key_c": "", "bool_flag": 1, "asset_id": "", "flag": 0,
                          "children": [{"sub_key": "CD_Eye", "sub_flag": 1}]});
        let bytes = entry(&head).unwrap();
        assert_eq!(bytes, b"\x05head\x00\x071/head\x00\x01\x00\x01\x01\x00\x00\x01\x04Eye\x00\x01");
        let table = [&[9; 8][..], &[1, 0, 0, 0], &bytes, b"the second list"].concat();
        let other = entry(&json!({"key_a": "beard"})).unwrap();
        assert!(entry(&json!({})).is_err());
        let after = add(&table, &[bytes.clone(), other]).unwrap();
        let (entries, rest) = entries(&after).unwrap();
        assert_eq!((entries.len(), entries[0], &after[rest..]), (2, &bytes[..], &b"the second list"[..]));
        assert!(add(&table[..20], &[]).is_none());
    }
}
