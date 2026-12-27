//! What DMM gives taken apart under names of its own where the game's data has none: a condition, and how an item is used.
//!
//! ```json
//! { "kind": "decoded", "tail_a": 0, "tail_b": 0, "tail_c": 1, "tree": { "case": "UnaryOp", "child":
//!   { "case": "ConditionData", "data": { "base": { "tag": 39 }, "option_block": { "option_present": 0 }, "variant":
//!     { "type": "ConditionData_CheckHaveItem", "body": { "item_key": 14510, "count": 1, ... } } } } } }
//! ```
//!
//! Which byte each is was tried in DMM 5.6.5, a value of its own under every name. Whether the game reads what comes of it
//! is seen as with any other value.

use std::borrow::Cow;

use base64::Engine as _;
use serde_json::{json, Map, Value};

use super::record::{decoded, number_bytes, Why};

/// What each kind of condition asks, in the game's order: DMM's names, and how many bytes.
const ASKED: &[(&str, &[(&str, usize)])] = &[
    ("ConditionData_CheckHaveItem", &[("item_key", 4), ("count", 8), ("slot_index", 2), ("secondary_key", 2)]),
    ("ConditionData_CheckEquipItem", &[("f0", 4), ("f1", 2)]),
    ("ConditionData_CheckKnowledge", &[("knowledge_key", 4), ("field_at_28", 4), ("field_at_32", 1)]),
];

/// How an item is used, before what depends on its kind and before the conditions for it.
pub const USE: &[(&str, usize)] = &[
    ("flag_a", 1),
    ("flag_b", 1),
    ("flag_c", 1),
    ("flag_d", 1),
    ("group_lookup_a", 4),
    ("group_lookup_b", 4),
    ("flag_e", 1),
    ("flag_f", 1),
    ("group_id", 4),
];

/// The names a use is given under, together all of the game's `_itemUseInfoData`.
const PARTS: [&str; 3] = ["discriminator", "base", "_variant_tail_b64"];

/// The numbers in `of`, one after the other: it has these and, but for `beside`, no others.
fn numbers(of: &Value, names: &[(&str, usize)], beside: &[&str]) -> Result<Vec<u8>, Why> {
    let all = of.as_object().ok_or("it lacks what it asks")?;
    if let Some(other) = all.keys().find(|k| !beside.contains(&&***k) && !names.iter().any(|n| n.0 == **k)) {
        return Err(format!("{other} isn't known to this version of Stroma"));
    }
    let each = |(name, len): &(&str, usize)| {
        let number = all.get(*name).and_then(Value::as_number).ok_or_else(|| format!("it lacks {name}"))?;
        number_bytes(number, *len).ok_or_else(|| format!("{number} doesn't fit in {name}"))
    };
    names.iter().map(each).collect::<Result<Vec<_>, _>>().map(|all| all.concat())
}

/// The condition `given`: DMM's tree of it, and three values after that. (That it is there is said before it.)
///
/// # Errors
/// It is of a kind that isn't known.
pub fn condition(given: &Value) -> Result<Vec<u8>, Why> {
    let after = numbers(given, &[("tail_a", 1), ("tail_b", 1), ("tail_c", 1)], &["kind", "tree"])?;
    Ok([tree(&given["tree"])?, after].concat())
}

/// A condition as a tree of what it asks.
///
/// # Errors
/// It is of a kind that isn't known.
pub fn tree(of: &Value) -> Result<Vec<u8>, Why> {
    let both = |kind: u8| Ok([vec![kind], tree(&of["left"])?, tree(&of["right"])?].concat());
    match of["case"].as_str() {
        Some("BinaryOpA") => both(0),
        Some("BinaryOpB") => both(1),
        Some("UnaryOp") => Ok([vec![2], tree(&of["child"])?].concat()),
        Some("ConditionData") => {
            let data = &of["data"];
            let kind = data["variant"]["type"].as_str().unwrap_or("one without a type");
            let asked = ASKED.iter().find(|asked| asked.0 == kind);
            let (_, names) = asked.ok_or_else(|| format!("{kind} isn't a condition this version of Stroma knows"))?;
            if !matches!(&data["option_block"]["option_present"], Value::Null | Value::Bool(false))
                && data["option_block"]["option_present"].as_u64() != Some(0)
            {
                return Err(format!("the option of a {kind} isn't known to this version of Stroma"));
            }
            let tag = numbers(&data["base"], &[("tag", 2)], &[])?;
            Ok([vec![3], tag, numbers(&data["variant"]["body"], names, &[])?, vec![0]].concat())
        }
        _ => Err("it has a condition this version of Stroma doesn't know".into()),
    }
}

/// A new record's values, with how an item is used ([`PARTS`]) as the one the game has.
///
/// # Errors
/// It has something that isn't known.
pub fn joined(whole: &Map<String, Value>) -> Result<Cow<'_, Map<String, Value>>, Why> {
    if !PARTS.iter().all(|name| whole.contains_key(*name)) {
        return Ok(Cow::Borrowed(whole));
    }
    let [kind, base, tail] = PARTS.map(|name| &whole[name]);
    let mut bytes = kind.as_number().and_then(|kind| number_bytes(kind, 1)).ok_or("its discriminator isn't a kind")?;
    bytes.extend(numbers(base, USE, &["elements"])?);
    let elements = base["elements"].as_array().ok_or("its elements aren't a list")?;
    bytes.extend(u32::try_from(elements.len()).map_err(|_| "it has too many elements")?.to_le_bytes());
    for element in elements {
        match &element["key_lookup"] {
            Value::Null => bytes.push(0),
            asked => bytes.extend([vec![1, 1], condition(asked)?].concat()),
        }
        bytes.extend(numbers(element, &[("flag", 1), ("tail_lookup", 4)], &["key_lookup"])?);
    }
    bytes.extend(decoded(tail.as_str().ok_or("its _variant_tail_b64 isn't a text")?)?);
    let mut whole = whole.clone();
    whole.retain(|name, _| !PARTS.contains(&&**name));
    let text = base64::engine::general_purpose::STANDARD.encode(bytes);
    whole.insert("item_use_info_data".into(), json!({"kind": "raw", "raw_b64": text}));
    Ok(Cow::Owned(whole))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn asks(kind: &str, tag: u64, body: &Value) -> Value {
        json!({"case": "ConditionData", "data": {"base": {"tag": tag}, "option_block": {"option_data": null,
            "option_present": 0}, "variant": {"body": body, "type": format!("ConditionData_{kind}")}}})
    }

    /// The bytes DMM 5.6.5 made of the same.
    #[test]
    fn conditions_and_uses_are_as_dmm_makes_them() {
        let equip = asks("CheckEquipItem", 11, &json!({"f0": 0x4142_4344, "f1": 0x4546}));
        let whole = |tree: &Value| json!({"kind": "decoded", "tail_a": 2, "tail_b": 3, "tail_c": 4, "tree": tree});
        let worn = [3, 11, 0, 0x44, 0x43, 0x42, 0x41, 0x46, 0x45, 0];
        assert_eq!(condition(&whole(&equip)).unwrap(), [&worn[..], &[2, 3, 4]].concat());
        let body = json!({"count": 0x31, "item_key": 0x3233_3435, "secondary_key": 0x36, "slot_index": 0x3738});
        let have = asks("CheckHaveItem", 39, &body);
        let had = [3, 39, 0, 0x35, 0x34, 0x33, 0x32, 0x31, 0, 0, 0, 0, 0, 0, 0, 0x38, 0x37, 0x36, 0, 0];
        for (case, kind) in [("BinaryOpA", 0), ("BinaryOpB", 1)] {
            let both = json!({"case": case, "left": equip, "right": {"case": "UnaryOp", "child": have}});
            assert_eq!(condition(&whole(&both)).unwrap(), [&[kind][..], &worn, &[2], &had, &[2, 3, 4]].concat());
        }
        let mut option = equip.clone();
        for there in [json!(1), json!(true), json!("1")] {
            option["data"]["option_block"]["option_present"] = there;
            assert!(condition(&whole(&option)).unwrap_err().contains("the option of"));
        }
        assert!(condition(&whole(&asks("CheckMoon", 9, &json!({})))).unwrap_err().contains("CheckMoon"));
        assert_eq!(condition(&whole(&asks("CheckEquipItem", 11, &json!({"f0": 1})))).unwrap_err(), "it lacks f1");

        let mut item = json!({"_variant_tail_b64": "AXc=", "discriminator": 2, "string_key": "x", "base": {"flag_a": 11,
            "flag_b": 12, "flag_c": 13, "flag_d": 14, "flag_e": 15, "flag_f": 16, "group_id": 0x21,
            "group_lookup_a": 0x2223_2425, "group_lookup_b": 0x2627_2829, "elements": [
            {"flag": 17, "key_lookup": whole(&equip), "tail_lookup": 0x6162_6364},
            {"flag": 17, "key_lookup": null, "tail_lookup": 0x6162_6364}]}});
        let made = joined(item.as_object().unwrap()).unwrap().into_owned();
        assert_eq!(made.keys().collect::<Vec<_>>(), ["item_use_info_data", "string_key"]);
        let bytes = decoded(made["item_use_info_data"]["raw_b64"].as_str().unwrap()).unwrap();
        let base = [2, 11, 12, 13, 14, 0x25, 0x24, 0x23, 0x22, 0x29, 0x28, 0x27, 0x26, 15, 16, 0x21, 0, 0, 0];
        let last = [17, 0x64, 0x63, 0x62, 0x61];
        let each = [&[2, 0, 0, 0, 1, 1][..], &worn, &[2, 3, 4], &last, &[0], &last, &[1, 0x77]].concat();
        assert_eq!(bytes, [&base[..], &each].concat());
        let mut other = item.clone();
        other["base"]["elements"] = item["base"]["elements"][0].clone();
        assert!(joined(other.as_object().unwrap()).unwrap_err().contains("elements"));
        item["base"]["flag_g"] = 1.into();
        assert!(joined(item.as_object().unwrap()).unwrap_err().contains("flag_g"));
    }
}
