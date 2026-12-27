//! The buffs of a level (`buff_data_list`). The game's exe has no names for what is in one, and reads them one
//! after the other behind their number: for each, a value ahead of it, whether it is missing, what all kinds have ([`BASE`]),
//! and what only its kind has.

use serde_json::{Map, Value};

use super::record::{number_bytes, Like, Part, Place, Why};
use crate::exe::Field;

/// Whose buffs a list has.
#[derive(Clone, Copy)]
pub enum Of {
    /// A buff's level's, in `buffinfo`: each has a value ahead of it.
    Level,
    /// A skill's level's, in `skill`.
    Skill,
}

/// Whose buffs `field` is the list of, when it is one.
pub fn list_of(field: &Field) -> Option<Of> {
    match (&*field.class, &*field.name) {
        ("BuffInfo", "_buffDataList") => Some(Of::Level),
        ("BuffLevelData", "_buffDataList") => Some(Of::Skill),
        _ => None,
    }
}

/// Whether the game reads what is in the list `field` apart from it, as if it had no field.
pub fn is_apart(field: &Field) -> bool {
    matches!(list_of(field), Some(Of::Level))
}

/// How a value of [`BASE`] is laid out.
#[derive(Clone, Copy)]
enum Form {
    /// A number of so many bytes.
    Number(usize),
    /// A text with its length.
    Text,
    /// Numbers of so many bytes, with how many there are.
    Numbers(usize),
    /// What may be missing. (Only that it is can be told.)
    Missing,
}
use Form::{Missing, Number, Numbers, Text};

/// What every buff has, by DMM's names, in the game's order: where DMM 5.6.5 puts a value of its own under each.
const BASE: &[(&str, Form)] = &[
    ("tag", Number(1)),
    ("id", Number(4)),
    ("name_id", Number(4)),
    ("flags_a", Number(1)),
    ("flags_b", Number(1)),
    ("qword_a", Number(8)),
    ("qword_b", Number(8)),
    ("qword_c", Number(8)),
    ("asset_path", Text),
    ("category", Number(4)),
    ("by58", Number(1)),
    ("", Missing),
    ("lookup_b_62", Number(4)),
    ("lookup_c_64", Number(4)),
    ("lookup_d_66", Number(4)),
    ("by68", Number(1)),
    ("by69", Number(1)),
    ("lookup_88", Number(4)),
    ("lookup_90", Number(4)),
    ("carray_u16", Numbers(4)),
    ("u32_at128", Number(4)),
    ("u32_at72", Number(4)),
    ("u32_at76", Number(4)),
    ("u32_at80", Number(4)),
    ("u32_at84", Number(4)),
    ("carray_u32", Numbers(4)),
    ("by132", Number(1)),
    ("u32_at136", Number(4)),
];

/// DMM's name for the condition a buff may ask, given by its number.
const ASKS: &str = "lookup_a_60";

/// What only a buff of its kind has: DMM's name for the kind, its number, and what it is made of.
type Kind = (&'static str, u64, fn(&Value) -> Result<Vec<u8>, Why>);

/// The kinds mods add. (Any other the game has can be changed in place.)
const KINDS: &[Kind] = &[("VoidPassiveBuffData", 17, nothing), ("AdditionalUseResourceStatBuffData", 114, resources)];

/// The kinds with lists among what only they have, and how many values come before the first: in all others of the game's
/// 2.07 each value is always in the same place.
const LISTS: &[(u64, usize)] = &[(103, 2), (114, 0)];

/// Of a kind that has nothing more than all have.
fn nothing(body: &Value) -> Result<Vec<u8>, Why> {
    match body {
        Value::Null => Ok(Vec::new()),
        Value::Object(all) if all.is_empty() => Ok(Vec::new()),
        _ => Err(format!("{body} isn't known to this version of Stroma")),
    }
}

/// Every name in `all` is one of `names`.
fn known(all: &Map<String, Value>, names: &[&str]) -> Result<(), Why> {
    match all.keys().find(|name| !names.contains(&&***name)) {
        Some(other) => Err(format!("{other} isn't known to this version of Stroma")),
        None => Ok(()),
    }
}

/// What a use of `f00` (skills) takes more or less of (`f01_entries`).
fn resources(body: &Value) -> Result<Vec<u8>, Why> {
    const ENTRY: &[(&str, usize)] =
        &[("kind", 1), ("resource_stat", 4), ("flag", 1), ("d", 8), ("lookup_a", 4), ("lookup_b", 4)];
    known(body.as_object().ok_or("it lacks what it is for")?, &["f00", "f01_entries"])?;
    let (skills, entries) = (body["f00"].as_array(), body["f01_entries"].as_array());
    let (skills, entries) = skills.zip(entries).ok_or("it lacks what it is for")?;
    let mut bytes = numbers(skills, 4)?;
    bytes.extend(count(entries.len())?);
    for entry in entries {
        let entry = entry.as_object().filter(|entry| entry.len() == ENTRY.len()).ok_or("an entry isn't as known")?;
        for (name, size) in ENTRY {
            bytes.extend(
                number(entry.get(*name).unwrap_or(&Value::Null), *size).map_err(|why| format!("{name}: {why}"))?,
            );
        }
    }
    Ok(bytes)
}

fn number(value: &Value, size: usize) -> Result<Vec<u8>, Why> {
    let bytes = value.as_number().and_then(|number| number_bytes(number, size));
    bytes.ok_or_else(|| format!("{value} isn't a number of {size} bytes"))
}

fn count(len: usize) -> Result<[u8; 4], Why> {
    u32::try_from(len).map(u32::to_le_bytes).map_err(|_| "it is too long".into())
}

fn numbers(values: &[Value], size: usize) -> Result<Vec<u8>, Why> {
    let mut bytes = count(values.len())?.to_vec();
    for value in values {
        bytes.extend(number(value, size)?);
    }
    Ok(bytes)
}

/// The buff `given`, all of it, for a list of `of`'s.
///
/// # Errors
/// Something of it is missing or isn't known.
pub fn buff(given: &Value, of: Of, elsewhere: Like) -> Result<Vec<u8>, Why> {
    let given = given.as_object().ok_or("it isn't given by its values")?;
    let (mut bytes, data) = match of {
        Of::Level => {
            known(given, &["leading_lookup", "absent_flag", "data"])?;
            let ahead = number(given.get("leading_lookup").unwrap_or(&Value::Null), 4)?;
            (ahead, given.get("data").and_then(Value::as_object).ok_or("it lacks its data")?)
        }
        Of::Skill => {
            known(given, &["absent_flag", "base", "variant"])?;
            (Vec::new(), given)
        }
    };
    if given.get("absent_flag").is_some_and(|absent| absent.as_u64() != Some(0)) {
        return Err("it is said to be missing".into());
    }
    bytes.push(0);
    let base = data.get("base").and_then(Value::as_object).ok_or("it lacks its base")?;
    let names: Vec<&str> = BASE.iter().map(|b| if b.0.is_empty() { ASKS } else { b.0 }).collect();
    known(base, &names)?;
    for (name, form) in names.iter().zip(BASE.iter().map(|b| b.1)) {
        let value = base.get(*name).ok_or_else(|| format!("it lacks {name}"))?;
        let made = match (form, value) {
            (Number(size), value) => number(value, size),
            (Text, Value::String(text)) => count(text.len()).map(|len| [&len[..], text.as_bytes()].concat()),
            (Numbers(size), Value::Array(values)) => numbers(values, size),
            (Missing, value) => match value.as_u64() {
                None if !value.is_null() => Err("its condition isn't given by number".into()),
                None | Some(0) => Ok(vec![0]),
                Some(key) => elsewhere.condition(key),
            },
            _ => Err(format!("{value} doesn't fit")),
        };
        bytes.extend(made.map_err(|why| format!("{name}: {why}"))?);
    }
    let own = data.get("variant").and_then(Value::as_object).ok_or("it lacks what is its kind's")?;
    known(own, &["type", "body"])?;
    let name = own.get("type").and_then(Value::as_str).unwrap_or("one without a type");
    let (_, tag, body) = KINDS
        .iter()
        .find(|kind| kind.0 == name)
        .ok_or_else(|| format!("{name} isn't known to this version of Stroma"))?;
    if base["tag"].as_u64() != Some(*tag) {
        return Err(format!("{name} has another tag in this version of the game"));
    }
    bytes.extend(body(own.get("body").unwrap_or(&Value::Null))?);
    Ok(bytes)
}

/// The place `path` names in a buff laid out as `shape`: `data.base.qword_a`, `data.variant.body.f01`.
///
/// # Errors
/// It has no such place, or it isn't known where that is.
pub fn at<'a>(path: &str, shape: &'a [Part], of: Of, record: &[u8]) -> Result<Place<'a>, Why> {
    let unknown = || format!("a buff has no {path} that this version of Stroma knows");
    let place = |shape| Ok(Place { shape, field: None });
    let [ahead @ .., buff] = shape else { return Err(unknown()) };
    if path == "leading_lookup" && !ahead.is_empty() {
        return place(ahead);
    }
    let [absent, data] = &buff.parts[..] else { return Err("there is no buff there".into()) };
    if path == "absent_flag" {
        return place(std::slice::from_ref(absent));
    }
    let path = match of {
        Of::Level => path.strip_prefix("data.").ok_or_else(unknown)?,
        Of::Skill => path,
    };
    let base = data.parts.get(..BASE.len()).ok_or("it isn't laid out as this version of Stroma knows")?;
    if let Some(name) = path.strip_prefix("base.") {
        let at = BASE.iter().position(|b| b.0 == name && !name.is_empty()).ok_or_else(unknown)?;
        // (its kind says how the rest is read)
        return if at == 0 {
            Err("what kind a buff is can't be changed alone".into())
        } else {
            place(base[at].inside())
        };
    }
    let number =
        path.strip_prefix("variant.body.f").and_then(|number| number.parse::<usize>().ok()).ok_or_else(unknown)?;
    let kind = record.get(base[0].start).copied().map_or(0, u64::from);
    if LISTS.iter().any(|(tag, first)| *tag == kind && number >= *first) {
        return Err(unknown());
    }
    let own = data.parts.get(BASE.len()).and_then(|own| own.inside().get(number)).ok_or_else(unknown)?;
    place(own.inside())
}

#[cfg(test)]
mod tests {
    use super::super::record::tests::Alone;
    use super::*;
    use serde_json::json;

    /// Every value of [`BASE`] with nothing in it, of the kind `tag`.
    fn base(tag: u64) -> Value {
        let each = BASE.iter().map(|(name, form)| {
            let value = match form {
                Number(_) => json!(0),
                Text => json!(""),
                Numbers(_) => json!([]),
                Missing => Value::Null,
            };
            (if name.is_empty() { ASKS } else { name }.to_owned(), value)
        });
        let mut base: Map<String, Value> = each.collect();
        base["tag"] = json!(tag);
        base.into()
    }

    #[test]
    fn a_buff_is_written_in_the_games_order() {
        let mut all = base(17);
        (all["id"], all["asset_path"], all["carray_u16"], all["u32_at136"]) =
            (json!(5), json!("ab"), json!([6]), json!(8));
        let void = json!({"base": all, "variant": {"type": "VoidPassiveBuffData", "body": {}}});
        let made = buff(&void, Of::Skill, &Alone).unwrap();
        assert_eq!((&made[..6], made.len()), (&[0, 17, 5, 0, 0, 0][..], 107));
        assert_eq!((&made[36..42], &made[70..78]), (&[2, 0, 0, 0, b'a', b'b'][..], &[1, 0, 0, 0, 6, 0, 0, 0][..]));
        assert_eq!(made[103..], [8, 0, 0, 0]);
        for (name, more) in [("body", json!({"f00": 5})), ("more", json!(1))] {
            let mut other = void.clone();
            other["variant"][name] = more;
            assert!(
                buff(&other, Of::Skill, &Alone).unwrap_err().contains("isn't known"),
                "nothing is left out silently"
            );
        }
        let level = json!({"leading_lookup": 3, "absent_flag": 0, "data": void});
        assert_eq!(buff(&level, Of::Level, &Alone).unwrap(), [&[3, 0, 0, 0][..], &made].concat());
        let entry = json!({"kind": 1, "resource_stat": 2, "flag": 1, "d": -1, "lookup_a": 0, "lookup_b": 0});
        let body = json!({"f00": [7], "f01_entries": [entry]});
        let uses = json!({"base": base(114), "variant": {"type": "AdditionalUseResourceStatBuffData", "body": body}});
        let made = buff(&uses, Of::Skill, &Alone).unwrap();
        assert_eq!(
            made[101..],
            [&[1, 0, 0, 0, 7, 0, 0, 0, 1, 0, 0, 0, 1, 2, 0, 0, 0, 1][..], &[255; 8], &[0; 8]].concat()
        );
    }

    #[test]
    fn a_buff_that_isnt_known_in_full_isnt_made() {
        let void = |base: Value, more: &str| {
            let mut all = json!({"base": base, "variant": {"type": "VoidPassiveBuffData", "body": {}}});
            all[more] = json!(0);
            buff(&all, Of::Skill, &Alone).unwrap_err()
        };
        let mut less = base(17);
        less.as_object_mut().unwrap().remove("by69");
        assert_eq!(void(less, "absent_flag"), "it lacks by69");
        assert!(void(base(17), "new").contains("new isn't known"));
        assert!(void(base(18), "absent_flag").contains("another tag"));
        let mut asks = base(17);
        asks[ASKS] = json!(12);
        assert_eq!(void(asks, "absent_flag"), "lookup_a_60: no 12 here");
    }
}
