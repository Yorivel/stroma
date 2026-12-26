//! Writing a mod's value (JSON, under DMM's names) as the bytes a data table's record has there.
//!
//! Nothing here knows a table. What a field looks like is read off the game's own data ([`crate::exe::run`]): a record
//! as a tree of named parts ([`Part`]). A value is written in the shape the same field already has; a list that is
//! empty there borrows the shape of one of another record ([`Like`]). A value that doesn't fit its shape exactly, a
//! name too many or one missing is refused with the reason.

use std::cell::RefCell;
use std::collections::HashMap;

use serde_json::{Map, Value};

use crate::exe::run::Node;
use crate::exe::Field;

/// A part of a record: what the game's code reads for one field, wrappers taken off.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Part {
    /// The field; None for what has no name of its own (a list's count, its items).
    pub field: Option<Field>,
    /// Its first byte in the record.
    pub start: usize,
    /// Its end.
    pub end: usize,
    /// What it is made of; nothing for a single value.
    pub parts: Vec<Part>,
}

/// Where a field's shape is found when the record at hand has nothing there: the parts of one that has, and the record
/// they are in.
pub type Like<'a> = &'a dyn Fn(&Field) -> Option<(Vec<Part>, Vec<u8>)>;

/// Why a value can't be written.
pub type Why = String;

/// Names by the game's class they are fields of.
type ByClass<T> = &'static [(&'static str, &'static [T])];

/// DMM's names for fields that aren't the game's. Each was found by comparing a mod's values with the game's data: what
/// Heroine of Pywel copies of Damiane's row, where Camp Happens goes on with a shop's numbers. "" stands for something
/// the game's data doesn't have.
const NAMES: ByClass<(&str, &str)> = &[
    (
        "CharacterInfo",
        &[
            ("f36", "gender"),
            ("lookup22", "appearancename"),
            ("lookup25", "skeletonvariationname"),
            ("oforiginskills", "characterinfooverridableflagsorigin.aliveskillinfolist"),
        ],
    ),
    ("EquipInfo", &[("entries", "list")]),
    ("EquipInfoData", &[("etlhashes", "equiptypelist")]),
    (
        "StockData",
        &[
            ("lookupa", "storeinfo"),
            ("rawa", "minpricepercent"),
            ("rawb", "maxpricepercent"),
            ("rawc", "maxrefillcount"),
            ("rawd", "stockindex"),
            ("rawe", "importantsaveindex"),
            ("flaga", "refillbyresetstore"),
            ("flagb", "isstocksellable"),
            ("flagc", "isstockbuyable"),
            ("lookupb", "playerconditioninfo"),
            ("lookupc", "targetconditioninfo"),
            ("orderindex113", "orderindex"),
            ("lowpricethresholdcount116", "lowpricethresholdcount"),
            ("maxrefillcondition201", "maxrefillcondition"),
            ("subdata", "conditionoption"),
            ("effectlist", "ordercountdatalist"),
            ("value", "dropinfodata"),
        ],
    ),
    (
        "DropInfoData",
        &[
            ("disc", "dropresulttype"),
            ("type", ""),
            ("lookupa", "ownercondition"),
            ("lookupb", "playercondition"),
            ("lookupc", "gimmickcachedtargetcondition"),
            ("rawa", "droptagnamehash"),
            ("rawb", "percent"),
            ("rawd", "subpercent"),
            ("rawe", "minvalue"),
            ("rawf", "maxvalue"),
            ("rawg", "enchantlevel"),
            ("rawq", "keyraw"),
        ],
    ),
];

/// What the names mean in mods DMM's newer builder made, which calls a character's charts and skeleton differently;
/// the first two, the older one doesn't have.
const NEWER: &[(&str, &str)] = &[
    ("appearancename", "upperactionchartpackagegroupname"),
    ("characterprefabpath", "loweractionchartpackagegroupname"),
    ("skeletonname", "charactergameplaydataname"),
    ("lookup24", "skeletonname"),
];

/// The game's names for what is around those: which fields the newer builder means by them isn't known.
const DOUBTFUL: &[&str] = &[
    "loweractionchartpackagegroupname",
    "upperactionchartpackagegroupname",
    "charactertribeandgenderstring",
    "skeletonvariationname",
    "socketfilename",
    "charactergameplaydataname",
    "uidisplaylevelicontexture",
    "projectileinfopackage",
    "uiiconpath",
];

/// What DMM calls values the game has no names for, in the order the game has them.
const NAMELESS: &[&[&str]] = &[&["category", "index", "default"], &["skill", "value"], &["key"], &["body"]];

/// A name in the form names are compared in: DMM writes `prefab_data_list` for the game's `_prefabDataList`.
fn plain(name: &str) -> String {
    name.chars().filter(|c| *c != '_').map(|c| c.to_ascii_lowercase()).collect()
}

/// Whether the game's `name` is `plain` in that form. (Nothing is made for it: one mod's changes ask it for millions of names.)
fn is_plain(name: &str, plain: &str) -> bool {
    name.bytes().filter(|b| *b != b'_').map(|b| b.to_ascii_lowercase()).eq(plain.bytes())
}

fn of_class<T>(list: ByClass<T>, class: &str) -> &'static [T] {
    list.iter().find(|l| l.0 == class).map_or(&[], |l| l.1)
}

/// The field of `class` that DMM's `name` is for, plain (with a `.` for one in another).
fn meant(class: &str, name: &str) -> String {
    let plain = plain(name);
    let game = of_class(NAMES, class).iter().find(|n| n.0 == plain).map(|n| n.1.to_owned());
    game.unwrap_or(plain)
}

/// The place DMM's `path` names in a record of `table`, under the game's names as far as they are known without the record:
/// two paths of one place come to the same.
pub fn path_in(table: &str, path: &str) -> String {
    let class_of = |name: &str| NAMES.iter().map(|n| n.0).find(|class| class.eq_ignore_ascii_case(name));
    // (the slots' table is the only one its class isn't named like)
    let mut class = class_of(if table == "equipslotinfo" { "equipinfo" } else { table });
    let mut all = Vec::new();
    for step in path.split('.') {
        let (name, numbers) = step.find('[').map_or((step, ""), |at| step.split_at(at));
        let game = Some(meant(class.unwrap_or_default(), name)).filter(|game| !game.is_empty());
        let game = game.unwrap_or_else(|| plain(name));
        // (a list is named for the class of its items, or is just the `list` of its own)
        let items = match (class, game.strip_suffix("list")) {
            (Some(class), Some("")) => format!("{class}Data"),
            (_, items) => items.unwrap_or(&game).to_owned(),
        };
        class = class_of(&items);
        all.push(game + numbers);
    }
    all.join(".")
}

/// Whether the characters' fields `names` are the ones of DMM's newer builder ([`newer`]).
pub fn are_newer<'n>(mut names: impl Iterator<Item = &'n str>) -> bool {
    names.any(|name| NEWER[..2].iter().any(|n| n.0 == plain(name)))
}

/// The game's name for what the newer builder calls `name`.
///
/// # Errors
/// That isn't known.
pub fn newer(name: &str) -> Result<&str, Why> {
    let plain = plain(name);
    if let Some((_, game)) = NEWER.iter().find(|n| n.0 == plain) {
        return Ok(game);
    }
    if DOUBTFUL.contains(&plain.as_str()) {
        return Err(format!("which of the game's fields DMM means by {name} isn't known"));
    }
    Ok(name)
}

/// How a field is called to the user: the game's name without its underscore.
fn shown(field: Option<&Field>) -> &str {
    field.map_or("it", |f| f.name.trim_start_matches('_'))
}

/// The record's parts as they are named.
pub fn parts(nodes: &[Node]) -> Vec<Part> {
    let mut all: Vec<Part> = Vec::new();
    let mut grouped = false;
    for node in nodes {
        let mut part = Part {
            field: node.field.clone(),
            start: node.start,
            end: node.end,
            parts: node.parts.as_deref().map_or_else(Vec::new, parts),
        };
        // (a function around one value is that value)
        while let [only] = &part.parts[..] {
            if only.field.is_some() && only.field != part.field {
                break;
            }
            let inner = only.parts.clone();
            part.parts = inner;
        }
        // (a list's count and its items are read one after the other for the same field)
        let Some(last) = all.last_mut().filter(|last| last.field.is_some() && last.field == part.field) else {
            all.push(part);
            grouped = false;
            continue;
        };
        if !grouped {
            last.parts = vec![Part { field: None, ..last.clone() }];
            grouped = true;
        }
        last.end = part.end;
        last.parts.push(Part { field: None, ..part });
    }
    all
}

impl Part {
    fn len(&self) -> usize {
        self.end - self.start
    }

    fn single(&self) -> bool {
        self.parts.is_empty()
    }

    /// What it is made of, itself when it is a single value.
    pub fn inside(&self) -> &[Part] {
        if self.single() {
            std::slice::from_ref(self)
        } else {
            &self.parts
        }
    }

    /// Its value, when it is a single one of `len` bytes.
    fn number(&self, len: usize, record: &[u8]) -> Option<u64> {
        let bytes = record.get(self.start..self.end).filter(|b| self.single() && b.len() == len)?;
        Some(bytes.iter().rev().fold(0, |all, byte| all << 8 | u64::from(*byte)))
    }
}

/// The bytes `shape` covers.
fn range(shape: &[Part]) -> std::ops::Range<usize> {
    shape.first().map_or(0, |p| p.start)..shape.last().map_or(0, |p| p.end)
}

/// A list as a record has it.
struct List<'a> {
    /// Whether a byte before it says if it is there at all.
    optional: bool,
    /// Its items, each made of one or more parts.
    items: Vec<&'a [Part]>,
}

/// `shape` as a list, when it can be one.
fn list<'a>(shape: &'a [Part], record: &[u8]) -> Option<List<'a>> {
    let (first, rest) = shape.split_first()?;
    if let Some(count) = first.number(4, record) {
        let count = usize::try_from(count).ok()?;
        let items = match rest.len().checked_div(count) {
            None if rest.is_empty() => Vec::new(),
            Some(len) if len > 0 && rest.len() == len * count => rest.chunks(len).collect(),
            _ => return None,
        };
        return Some(List { optional: false, items });
    }
    let inner = match (first.number(1, record)?, rest) {
        (0, []) => return Some(List { optional: true, items: Vec::new() }),
        (1, [only]) => only.inside(),
        (1, rest) => rest,
        _ => return None,
    };
    list(inner, record).filter(|l| !l.optional).map(|l| List { optional: true, ..l })
}

/// Whether something is in `shape`, so that an empty one can take its form from it.
pub fn filled(shape: &[Part], record: &[u8]) -> bool {
    list(shape, record).map_or(shape.len() > 1, |list| !list.items.is_empty())
}

/// `value` in the form `shape` (of `record`, `field`'s) has.
///
/// # Errors
/// It doesn't fit that form.
pub fn write(value: &Value, shape: &[Part], record: &[u8], field: Option<&Field>, like: Like) -> Result<Vec<u8>, Why> {
    if let [only] = shape {
        if !only.single() {
            return write(value, &only.parts, record, only.field.as_ref().or(field), like);
        }
    }
    let named = shown(field);
    let size = range(shape).len();
    let all_single = shape.iter().all(Part::single);
    match value {
        Value::Null if shape.len() < 3 && shape[0].number(1, record).is_some() => Ok(vec![0]),
        Value::Null if all_single => Ok(vec![0; size]),
        Value::Null => Err(format!("{named} can't be nothing")),
        Value::Bool(on) => write(&Value::from(u8::from(*on)), shape, record, field, like),
        Value::Number(number) => {
            let (first, beside) = (&shape[0], shape[0].end..range(shape).end);
            // (more than a number: nothing at all, or with what the game has beside it, which is nothing everywhere)
            let fits = shape.len() == 1
                || number.as_i64() == Some(0) && all_single
                || first.single() && first.len() > 1 && record[beside].iter().all(|b| *b == 0);
            if !fits {
                return Err(format!("{named} is more than a number"));
            }
            let mut bytes =
                number_bytes(number, first.len()).ok_or_else(|| format!("{number} doesn't fit in {named}"))?;
            bytes.resize(size, 0);
            Ok(bytes)
        }
        Value::String(text) => {
            let len = shape[0].number(4, record).and_then(|len| usize::try_from(len).ok());
            let is_text = match shape {
                [_] => len == Some(0),
                [_, text] => text.single() && len == Some(text.len()),
                _ => false,
            };
            if is_text {
                Ok([&count(text.len())?[..], text.as_bytes()].concat())
            } else {
                Err(format!("{named} isn't a text"))
            }
        }
        // (a fixed number of them, as a size's three)
        Value::Array(values) if shape.len() == 1 && ![1, 4].contains(&size) => {
            let each = size.checked_div(values.len()).filter(|each| each * values.len() == size);
            let bytes = |v: &Value| number_bytes(v.as_number()?, each?);
            let all: Option<Vec<Vec<u8>>> = values.iter().map(bytes).collect();
            all.filter(|all| !all.is_empty())
                .map(|all| all.concat())
                .ok_or_else(|| format!("{named} takes {size} bytes of numbers"))
        }
        Value::Array(values) => write_list(values, &[], shape, record, field, like),
        Value::Object(values) => write_object(values, shape, record, field, like),
    }
}

/// How many, as the game writes it.
fn count(len: usize) -> Result<[u8; 4], Why> {
    u32::try_from(len).map(u32::to_le_bytes).map_err(|_| "it is too long".into())
}

/// `number` in `size` bytes, when it fits: a whole one as such, any other as a float.
fn number_bytes(number: &serde_json::Number, size: usize) -> Option<Vec<u8>> {
    let whole = number.as_i64().map(i128::from).or_else(|| number.as_u64().map(i128::from));
    let Some(whole) = whole else {
        let float = number.as_f64()?;
        #[allow(clippy::cast_possible_truncation)] // (the game's floats have 4 bytes)
        return match size {
            4 => Some((float as f32).to_le_bytes().to_vec()),
            8 => Some(float.to_le_bytes().to_vec()),
            _ => None,
        };
    };
    let bits = u32::try_from(size * 8).ok().filter(|b| (1..=64).contains(b))?;
    let fits = (-(1_i128 << (bits - 1))..1_i128 << bits).contains(&whole);
    fits.then(|| whole.to_le_bytes()[..size].to_vec())
}

/// A list of `before` (items as they are), then `values`.
fn write_list(
    values: &[Value],
    before: &[&[u8]],
    shape: &[Part],
    record: &[u8],
    field: Option<&Field>,
    like: Like,
) -> Result<Vec<u8>, Why> {
    let named = shown(field);
    let own = list(shape, record).ok_or_else(|| format!("{named} isn't a list"))?;
    if values.is_empty() && before.is_empty() {
        return Ok(if own.optional { vec![0] } else { vec![0; 4] });
    }
    let mut bytes = if own.optional { vec![1] } else { Vec::new() };
    bytes.extend(count(before.len() + values.len())?);
    bytes.extend(before.concat());
    let mut write_all = |item: &[Part], record: &[u8]| {
        values.iter().try_for_each(|value| write(value, item, record, field, like).map(|b| bytes.extend(b)))
    };
    if let Some(first) = own.items.first() {
        write_all(first, record)?;
    } else if !values.is_empty() {
        let (shape, record) = field
            .and_then(like)
            .ok_or_else(|| format!("what an item of {named} is made of isn't known: the game has none"))?;
        let item = list(&shape, &record).and_then(|l| l.items.first().copied());
        write_all(item.ok_or_else(|| format!("{named} isn't a list"))?, &record)?;
    }
    Ok(bytes)
}

/// The list `shape` with `values` after what is in it; with `union`, only those it hasn't.
///
/// # Errors
/// It isn't a list, or they don't fit in it.
pub fn add(
    values: &[Value],
    union: bool,
    shape: &[Part],
    record: &[u8],
    field: Option<&Field>,
    like: Like,
) -> Result<Vec<u8>, Why> {
    if let [only] = shape {
        if !only.single() {
            return add(values, union, &only.parts, record, only.field.as_ref().or(field), like);
        }
    }
    let own = list(shape, record).ok_or_else(|| format!("{} isn't a list", shown(field)))?;
    let mut new = Vec::new();
    for value in values {
        // (each as the only one of a list, to have its bytes)
        let alone = write_list(std::slice::from_ref(value), &[], shape, record, field, like)?;
        new.push(alone[if own.optional { 5 } else { 4 }..].to_vec());
    }
    let mut all: Vec<&[u8]> = own.items.iter().map(|item| &record[range(item)]).collect();
    for item in &new {
        if !union || !all.contains(&&item[..]) {
            all.push(item);
        }
    }
    write_list(&[], &all, shape, record, field, like)
}

/// A value made of fields.
fn write_object(
    values: &Map<String, Value>,
    shape: &[Part],
    record: &[u8],
    field: Option<&Field>,
    like: Like,
) -> Result<Vec<u8>, Why> {
    let named = shown(field);
    match (shape[0].number(1, record), shape) {
        // (it may be missing: a byte says so)
        (Some(0), [_]) => {
            let found = field.and_then(like).filter(|(shape, _)| shape.len() > 1);
            let (shape, record) =
                found.ok_or_else(|| format!("what {named} is made of isn't known: the game has none"))?;
            return write_object(values, &shape, &record, field, like);
        }
        (Some(1), [_, rest]) if !rest.single() => {
            return Ok([&[1][..], &write_object(values, &rest.parts, record, field, like)?].concat());
        }
        _ => {}
    }
    let class = shape.iter().find_map(|p| p.field.as_ref()).map_or("", |f| &f.class);
    let is_for = |part: &Part, name: &str| part.field.as_ref().is_some_and(|f| plain(&f.name) == name);
    // (what DMM puts in a group the game doesn't have is taken out of it)
    let mut given: Vec<(String, &str, &Value)> = Vec::new();
    let mut open: Vec<(&str, &Value)> = values.iter().map(|(name, value)| (name.as_str(), value)).collect();
    while let Some((name, value)) = open.pop() {
        let meant = meant(class, name);
        let part = shape.iter().find(|p| is_for(p, &meant));
        match value {
            Value::Object(inner) if part.is_none_or(Part::single) => {
                open.extend(inner.iter().map(|(name, value)| (name.as_str(), value)));
            }
            _ if meant.is_empty() && value.as_str() == Some("Disc0") => {} // (a drop of one item, the only kind known)
            _ if meant.is_empty() => return Err(format!("{name} {value} isn't known")),
            _ => given.push((meant, name, value)),
        }
    }
    let nameless = shape.iter().filter(|p| p.field.is_none()).count();
    let others: Vec<&str> =
        given.iter().filter(|(meant, ..)| !shape.iter().any(|p| is_for(p, meant))).map(|g| g.1).collect();
    let order = NAMELESS.iter().find(|n| n.len() == nameless && others.iter().all(|o| n.contains(o)));
    if order.is_none() && !others.is_empty() {
        return Err(format!("{named} has no {}", others[0]));
    }
    let mut next = order.into_iter().copied().flatten();
    let mut bytes = Vec::new();
    for part in shape {
        let (what, mut fits): (&str, Vec<&Value>) = if let Some(of) = &part.field {
            let name = plain(&of.name);
            (shown(part.field.as_ref()), given.iter().filter(|g| g.0 == name).map(|g| g.2).collect())
        } else {
            let name = next.next().copied().unwrap_or("a value");
            (name, given.iter().filter(|g| g.1 == name).map(|g| g.2).collect())
        };
        fits.dedup();
        match fits[..] {
            [value] => bytes.extend(write(value, part.inside(), record, part.field.as_ref(), like)?),
            [] => return Err(format!("{named} lacks {what}")),
            _ => return Err(format!("{what} of {named} is given twice, differently")),
        }
    }
    Ok(bytes)
}

/// `shape`'s number times `factor`.
///
/// # Errors
/// It isn't a number, or too small for what comes of it.
pub fn scale(factor: f64, shape: &[Part], record: &[u8], field: Option<&Field>) -> Result<Vec<u8>, Why> {
    let [only] = shape else { return Err(format!("{} isn't a number", shown(field))) };
    let now = only.number(only.len(), record).filter(|_| only.len() <= 8);
    let now = now.ok_or_else(|| format!("{} isn't a number", shown(field)))?;
    #[allow(clippy::cast_precision_loss, clippy::cast_possible_truncation, clippy::cast_sign_loss)]
    // (a number in the game, and what comes of it checked for its size)
    let new = (now as f64 * factor).round().max(0.0) as u64;
    number_bytes(&new.into(), only.len()).ok_or_else(|| format!("{new} doesn't fit in {}", shown(field)))
}

/// `shape`'s number with `value` added (or, below 0, taken away).
///
/// # Errors
/// It isn't a whole number, or what comes of it doesn't fit.
pub fn plus(value: &Value, shape: &[Part], record: &[u8], field: Option<&Field>) -> Result<Vec<u8>, Why> {
    let by = value.as_i64().ok_or("what it adds isn't a whole number")?;
    let only = single(shape).filter(|only| only.len() <= 8);
    let now = only.and_then(|only| Some((only.len(), only.number(only.len(), record)?)));
    let (len, now) = now.ok_or_else(|| format!("{} isn't a number", shown(field)))?;
    let new = now.checked_add_signed(by).and_then(|new| number_bytes(&new.into(), len));
    new.ok_or_else(|| format!("{now} and {by} doesn't fit in {}", shown(field)))
}

/// The number `shape` is.
pub fn number_in(shape: &[Part], record: &[u8]) -> Option<u64> {
    let only = single(shape).filter(|only| only.len() <= 8)?;
    let bytes = record.get(only.start..only.end)?;
    Some(bytes.iter().rev().fold(0, |all, byte| all << 8 | u64::from(*byte)))
}

/// The only value of `shape`, when it is one.
fn single(shape: &[Part]) -> Option<&Part> {
    match shape {
        [only] if only.single() => Some(only),
        [only] => single(&only.parts),
        _ => None,
    }
}

/// A place in a record that a mod names.
#[derive(Debug, PartialEq, Eq)]
pub struct Place<'a> {
    /// What is there.
    pub shape: &'a [Part],
    /// The field it belongs to.
    pub field: Option<&'a Field>,
}

impl Place<'_> {
    /// Its bytes in the record.
    pub fn range(&self) -> std::ops::Range<usize> {
        range(self.shape)
    }
}

/// How many items the list at `path` has.
pub fn length(path: &str, record: &[Part], bytes: &[u8]) -> usize {
    find(path, record, bytes).ok().and_then(|place| list(place.shape, bytes)).map_or(0, |l| l.items.len())
}

/// The place `path` names in a record: `prefab_data_list`, `entries[3].etl_hashes`.
///
/// # Errors
/// The record has no such place.
pub fn find<'a>(path: &str, record: &'a [Part], bytes: &[u8]) -> Result<Place<'a>, Why> {
    let mut place = Place { shape: record, field: None };
    for step in path.split('.') {
        let (name, numbers) = step.split_once('[').map_or((step, None), |(name, rest)| (name, Some(rest)));
        place = named(place.shape, name)?;
        for number in numbers.into_iter().flat_map(|n| n.trim_end_matches(']').split("][")) {
            let number: usize = number.parse().map_err(|_| format!("{path} isn't a field's name"))?;
            let item = list(place.shape, bytes).and_then(|l| l.items.get(number).copied());
            place.shape = item.ok_or_else(|| format!("{name} has no number {number}"))?;
        }
    }
    Ok(place)
}

/// Finds the numbers at many paths in one record: what those in the same place share is looked for once.
pub struct Finder<'a> {
    record: &'a [Part],
    bytes: &'a [u8],
    /// The places by their path; None: the record has none there.
    places: RefCell<HashMap<String, Option<&'a [Part]>>>,
}

impl<'a> Finder<'a> {
    /// For the record of these `bytes`, laid out as `record`.
    pub fn new(record: &'a [Part], bytes: &'a [u8]) -> Self {
        Self { record, bytes, places: RefCell::default() }
    }

    /// The number at `path`; None when there is none.
    pub fn number(&self, path: &str) -> Option<u64> {
        let (place, name) = path.rsplit_once('.').unwrap_or(("", path));
        let known = self.places.borrow().get(place).copied();
        let shape = known.unwrap_or_else(|| {
            let found = if place.is_empty() {
                Some(self.record)
            } else {
                find(place, self.record, self.bytes).ok().map(|place| place.shape)
            };
            self.places.borrow_mut().insert(place.to_owned(), found);
            found
        })?;
        number_in(find(name, shape, self.bytes).ok()?.shape, self.bytes)
    }
}

/// The field DMM calls `name` among `shape`'s.
fn named<'a>(mut shape: &'a [Part], name: &str) -> Result<Place<'a>, Why> {
    while let [only] = shape {
        if only.single() {
            break;
        }
        shape = &only.parts;
    }
    let Some(class) = shape.iter().find_map(|p| p.field.as_ref()).map(|f| &f.class) else {
        // (`item_name.index`)
        let order = NAMELESS.iter().find(|names| names.len() == shape.len() && names.contains(&name));
        let at = order.and_then(|names| names.iter().position(|one| *one == name));
        let part = at.ok_or_else(|| format!("the game has no field {name} there"))?;
        return Ok(Place { shape: shape[part].inside(), field: None });
    };
    let mut place = Place { shape, field: None };
    for step in meant(class, name).split('.') {
        let part = place.shape.iter().find(|p| p.field.as_ref().is_some_and(|f| is_plain(&f.name, step)));
        let part = part.ok_or_else(|| format!("{class} has no field {name}"))?;
        place = Place { shape: part.inside(), field: part.field.as_ref() };
    }
    Ok(place)
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;
    use serde_json::json;

    fn field(name: &str) -> Option<Field> {
        let (class, name) = name.split_once('.')?;
        Some(Field { class: class.into(), name: name.into() })
    }

    /// A read of `len` bytes.
    fn one(name: &str, at: &mut usize, len: usize) -> Node {
        *at += len;
        Node { field: field(name), start: *at - len, end: *at, parts: None }
    }

    fn call(name: &str, parts: Vec<Node>) -> Node {
        let (start, end) = (parts[0].start, parts[parts.len() - 1].end);
        Node { field: field(name), start, end, parts: Some(parts) }
    }

    /// Reads a record of the tests' own table: `_key` 4, `_staticInfoIndex` 4, `_isOn` 1, `_itemMemo` (a text),
    /// `_iconList` (items of `_iconPath` 4 and `_stateList`, of 4 each), `_useList` (may be missing, of 4 each),
    /// `_size` (three floats), `_name` (a text's place).
    pub(crate) fn read(record: &[u8]) -> Result<Vec<Node>, String> {
        let count = |at: usize| record.get(at..at + 4).map(|b| usize::from(b[0])).ok_or("too short");
        let text = |at: &mut usize| -> Result<Vec<Node>, &str> {
            let len = count(*at)?;
            let mut text = vec![one("", at, 4)];
            text.extend((len > 0).then(|| one("", at, len)));
            Ok(text)
        };
        let mut at = 0;
        let mut nodes =
            vec![one("T._key", &mut at, 4), one("T._staticInfoIndex", &mut at, 4), one("T._isOn", &mut at, 1)];
        nodes.push(call("T._itemMemo", text(&mut at)?));
        let icons = count(at)?;
        nodes.push(one("T._iconList", &mut at, 4));
        for _ in 0..icons {
            let path = call("Icon._iconPath", vec![one("", &mut at, 4)]);
            let states = count(at)?;
            let states = (0..=states).map(|_| one("", &mut at, 4)).collect();
            nodes.push(call("T._iconList", vec![path, call("Icon._stateList", states)]));
        }
        let there = *record.get(at).ok_or("too short")?;
        let mut uses = vec![one("", &mut at, 1)];
        if there == 1 {
            let len = count(at)?;
            uses.push(call("", (0..=len).map(|_| one("", &mut at, 4)).collect()));
        }
        nodes.push(call("T._useList", uses));
        nodes.push(one("T._size", &mut at, 12));
        let mut name = vec![one("", &mut at, 1), one("", &mut at, 8)];
        name.push(call("", text(&mut at)?));
        nodes.push(call("T._name", name));
        if at == record.len() {
            Ok(nodes)
        } else {
            Err(format!("stopped at byte {at} of {}", record.len()))
        }
    }

    /// A record with nothing in its lists, and one with something in each.
    pub(crate) fn records() -> [Vec<u8>; 2] {
        let empty: [&[u8]; 8] =
            [&[1, 0, 0, 0, 0, 0, 0, 0, 1], &[0; 4], &[0; 4], &[0], &[0; 12], &[7], &[0; 8], &[0; 4]];
        let full: [&[u8]; 8] = [
            &[2, 0, 0, 0, 1, 0, 0, 0, 0],
            &[2, 0, 0, 0, b'h', b'i'],
            &[1, 0, 0, 0, 9, 9, 0, 0, 1, 0, 0, 0, 5, 0, 0, 0],
            &[1, 1, 0, 0, 0, 3, 0, 0, 0],
            &[0; 12],
            &[7],
            &[8; 8],
            &[1, 0, 0, 0, b'8'],
        ];
        [empty.concat(), full.concat()]
    }

    #[test]
    fn values_take_the_shape_the_game_has() {
        let [empty, full] = records();
        let (shape, other) = (parts(&read(&empty).unwrap()), parts(&read(&full).unwrap()));
        let like = |field: &Field| {
            let part = other.iter().find(|p| p.field.as_ref() == Some(field))?;
            Some((part.inside().to_vec(), full.clone())).filter(|(s, r)| filled(s, r))
        };
        let put = |path: &str, value: Value| {
            let place = find(path, &shape, &empty)?;
            write(&value, place.shape, &empty, place.field, &like)
        };
        assert_eq!(put("is_on", json!(true)).unwrap(), [1]);
        assert_eq!(put("is_on", json!(256)).unwrap_err(), "256 doesn't fit in isOn");
        assert_eq!(put("item_memo", json!("hé")).unwrap(), [3, 0, 0, 0, b'h', 0xC3, 0xA9]);
        assert_eq!(put("size", json!([1.0, 0.5, 0.0])).unwrap()[..8], [0, 0, 0x80, 0x3F, 0, 0, 0, 0x3F]);
        assert!(put("size", json!([1.0, 1.0, 1.0, 1.0, 1.0])).unwrap_err().contains("12 bytes"));
        assert_eq!(put("use_list", json!([4, 5])).unwrap(), [1, 2, 0, 0, 0, 4, 0, 0, 0, 5, 0, 0, 0]);
        assert_eq!(put("use_list", json!([])).unwrap(), [0]);
        assert_eq!(
            put("icon_list", json!([{"state_list": [1], "icon_path": 2}])).unwrap(),
            [1, 0, 0, 0, 2, 0, 0, 0, 1, 0, 0, 0, 1, 0, 0, 0]
        );
        assert_eq!(put("icon_list", json!([{"icon_path": 2}])).unwrap_err(), "iconList lacks stateList");
        assert_eq!(
            put("icon_list", json!([{"icon_path": 2, "state_list": [], "x": 1}])).unwrap_err(),
            "iconList has no x"
        );
        assert_eq!(
            put("name", json!({"category": 3, "default": "a", "index": 258})).unwrap(),
            [3, 2, 1, 0, 0, 0, 0, 0, 0, 1, 0, 0, 0, b'a']
        );
        assert_eq!(put("name.index", json!(258)).unwrap(), [2, 1, 0, 0, 0, 0, 0, 0]);
        assert_eq!(put("name.default", json!("a")).unwrap(), [1, 0, 0, 0, b'a']);
        assert_eq!(put("name.text", json!("a")).unwrap_err(), "the game has no field text there");
        assert_eq!(put("nope", json!(1)).unwrap_err(), "T has no field nope");
    }

    #[test]
    fn lists_grow() {
        let [_, full] = records();
        let shape = parts(&read(&full).unwrap());
        let more = |path: &str, values: &[Value], union| {
            let place = find(path, &shape, &full).unwrap();
            add(values, union, place.shape, &full, place.field, &|_| None).unwrap()
        };
        assert_eq!(more("use_list", &[json!(3), json!(4)], true), [1, 2, 0, 0, 0, 3, 0, 0, 0, 4, 0, 0, 0]);
        assert_eq!(more("use_list", &[json!(3)], false), [1, 2, 0, 0, 0, 3, 0, 0, 0, 3, 0, 0, 0]);
        assert_eq!(more("icon_list[0].state_list", &[json!(6)], false), [2, 0, 0, 0, 5, 0, 0, 0, 6, 0, 0, 0]);
        assert!(find("icon_list[1]", &shape, &full).unwrap_err().contains("no number 1"));
    }

    #[test]
    fn dmms_own_names_are_known() {
        assert_eq!(meant("CharacterInfo", "f36"), "gender");
        assert_eq!(meant("CharacterInfo", "lookup_22"), "appearancename");
        assert_eq!(meant("ItemInfo", "prefab_data_list"), "prefabdatalist");
        assert!(are_newer(["f36", "appearance_name"].into_iter()) && !are_newer(["skeleton_name"].into_iter()));
        assert_eq!(newer("skeleton_name").unwrap(), "charactergameplaydataname");
        assert_eq!(newer("inventory_info_list").unwrap(), "inventory_info_list");
        assert!(newer("skeleton_variation_name").is_err());
    }
}
