//! Writing a mod's value (JSON, under DMM's names) as the bytes a data table's record has there.
//!
//! Nothing here knows a table. What a field looks like is read off the game's own data ([`crate::exe::run`]): a record
//! as a tree of named parts ([`Part`]). A value is written in the shape the same field already has; a list that is
//! empty there borrows the shape of one of another record ([`Like`]). A value that doesn't fit its shape exactly, a
//! name too many or one missing is refused with the reason.

use std::borrow::Cow;
use std::cell::RefCell;
use std::collections::{HashMap, HashSet};

use base64::Engine as _;
use serde_json::{Map, Value};

use super::{buffs, forms};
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
pub type Like<'a> = &'a dyn Elsewhere;

/// What of the rest of the game a value is written with.
pub trait Elsewhere {
    /// A record that has something in this field: see [`Like`].
    fn like(&self, field: &Field) -> Option<(Vec<Part>, Vec<u8>)>;

    /// The condition with this number, as the game has one in place (a byte says first whether there is one).
    ///
    /// # Errors
    /// The game has none.
    fn condition(&self, key: u64) -> Result<Vec<u8>, Why>;
}

/// Why a value can't be written.
pub type Why = String;

/// Names by the game's class they are fields of.
type ByClass<T> = &'static [(&'static str, &'static [T])];

/// DMM's names for fields that aren't the game's. Each was found by comparing a mod's values with the game's data: what
/// Heroine of Pywel copies of Damiane's row, where Camp Happens goes on with a shop's numbers. "" stands for something
/// the game's data doesn't have; `a.b[1]` for the second of the values the game has as `b` in its group `a`.
const NAMES: ByClass<(&str, &str)> = &[
    (
        "CharacterInfo",
        &[
            // (all tried in DMM 5.6.5, a value of its own set under each: it takes some of the game's names for others)
            ("f36", "gender"),
            ("lookup22", "appearancename"),
            ("lookup23", "characterprefabpath"),
            ("lookup24", "skeletonname"),
            ("lookup25", "skeletonvariationname"),
            ("appearancename", "upperactionchartpackagegroupname"),
            ("characterprefabpath", "loweractionchartpackagegroupname"),
            ("skeletonname", "charactergameplaydataname"),
            ("charactergameplaydataname", "factioninfo"),
            // (the names Pack Leader gives are made of the character's key as the game's there)
            ("name", "charactername"),
            ("oforiginskills", "characterinfooverridableflagsorigin.aliveskillinfolist"),
        ],
    ),
    // (Useful Loot's 5756 chances are 0.3, 0.4 or 0.5 of the game's there, each pair alike; Specialized Bags' seven are put
    // so by DMM)
    (
        "CharacterEquipmentData",
        &[
            ("p0", "deaddroppercent"),
            ("p1", "throwdroppercent"),
            ("p2", "minendurancepercent"),
            ("p3", "maxendurancepercent"),
            ("p4", "enhancedpercent"),
            ("p5", "minenhancedendurancepercent"),
            ("p6", "maxenhancedendurancepercent"),
        ],
    ),
    ("EquipInfo", &[("entries", "list")]),
    ("EquipInfoData", &[("etlhashes", "equiptypelist")]),
    (
        "StockData",
        &[
            // (the first is the shop's own key in every mod's rows; `rawc` to `flagc` and `lookupc` by mods' rows beside the game's of
            // the same item; the others tried in DMM 5.6.5, a value of its own set under each)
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
            // (`disc`, `rawe` and `rawq` by mods' rows beside the game's; the others tried in DMM 5.6.5, each with its own value)
            ("disc", "dropresulttype"),
            ("type", ""),
            ("dispatchtag", "dropresulttype"),
            ("tag", ""),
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
            // (in a drop set of its own, DMM names the same for where they are in the game's memory: all tried there)
            ("lookup4", "ownercondition"),
            ("lookup6", "playercondition"),
            ("lookup8", "gimmickcachedtargetcondition"),
            ("raw12", "droptagnamehash"),
            ("raw16", "percent"),
            ("raw32", "subpercent"),
            ("raw40", "minvalue"),
            ("raw48", "maxvalue"),
            ("raw56", "enchantlevel"),
            ("rawat120", "keyraw"),
        ],
    ),
    // (tried in DMM 5.6.5, a value of its own set under each)
    (
        "ItemInfo",
        &[
            ("destroyeffecinfo", "destroyeffectinfo"),
            ("unktexturepath", "defaulttexturepath"),
            ("pushinventorytype0116", "itempushinventorycontentstype[0]"),
            ("pushinventorytype1116", "itempushinventorycontentstype[1]"),
            ("pushinventorytype2116", "itempushinventorycontentstype[2]"),
            ("pushinventorytype3116", "itempushinventorycontentstype[3]"),
            ("pushinventorytype4116", "itempushinventorycontentstype[4]"),
            ("pushinventorytype5116", "itempushinventorycontentstype[5]"),
            ("pushinventorytype6116", "itempushinventorycontentstype[6]"),
            ("pushinventorytype7116", "itempushinventorycontentstype[7]"),
            ("itempushinventorycontentstype113", "itempushinventorycontentstype[8]"),
            ("pushinventorytype8203", "itempushinventorycontentstype[9]"),
            ("pushinventorytype9204", "itempushinventorycontentstype[10]"),
            ("pushinventorytype10204", "itempushinventorycontentstype[11]"),
        ],
    ),
    // (Grey-0 Fast Production's 160 of the work, and 4000, 3600 and 2400 of what it takes)
    ("FactionScheduleInfo", &[("scheduleplayinfolist", "scheduleplaylist")]),
    ("FixedMaterialData", &[("amount", "count")]),
    // (where DMM 5.6.5 puts what Corogast's levels and Residents set)
    ("SubLevelInfo", &[("expa", "exp.minvalue"), ("expb", "exp.maxvalue"), ("expc", "exp.valueperlevel")]),
    (
        "MissionUIDesc",
        &[
            ("lookupb", "conditioninfo"),
            ("vec3", "pivotposition"),
            ("rawa", "uisize"),
            ("flaga", "uitype"),
            ("lista", "targetstageinfolist"),
            ("listb", "schedulenpcaliasnamelist"),
        ],
    ),
    // (DMM calls the missions that may come next by the name the game has for the list before it)
    ("MissionInfo", &[("executestagelist", "branchmissionlist")]),
    ("MissionBranchData", &[("rawa", "fromdelaytime"), ("rawb", "todelaytime")]),
    (
        "UseResourceStat",
        &[
            ("kind", "stattype"),
            ("resourcestat", "statusinfo"),
            ("flag", "isregen"),
            ("d", "varystatamount"),
            ("lookupa", "increasestatusinfo"),
            ("lookupb", "decreasestatusinfo"),
        ],
    ),
    ("DyeColorData", &[("rawcolor", "color"), ("texturelookup", "condition")]),
    ("DyeTextureSetData", &[("texturesetlookup", "dyetexturesetkey"), ("dyetargetkey", "condition")]),
    ("DyeColorGroupData", &[("dyecolorgroupkey", "dyecolorgroupinfo"), ("dyetargetkey", "condition")]),
    (
        "ConditionOptionData",
        &[("lookupa", "condition"), ("flag", "failtype"), ("lookupb", "message"), ("lookupc", "summarymessage")],
    ),
    ("InteractionInfo", &[("conddatalist", "interactionconditiondatalist")]),
    ("InteractionConditionData", &[("conda", "conditionlogic"), ("condb", "targetconditionlogic")]),
    // (the game's own slips)
    ("DockingChildData", &[("characterkey", "charcaterkey")]),
    ("MultiChangeInfo", &[("completedescription", "compltedescription")]),
    (
        "EnchantStatData",
        &[
            ("maxstatlist", "maxstatlistdatadefinedregenerate"),
            ("regenstatlist", "regenstatlistdatadefinedregenerate"),
            ("statliststatic", "statlistdatadefinedstatic"),
            ("statliststaticlevel", "statlistdatadefinedstaticlevel"),
        ],
    ),
    // (the only one of the game's that mods give no other name for)
    ("EnchantData", &[("unku32112", "itemeffectinfo")]),
    // (36 sub-meshes in mods are the game's own, byte for byte, in this order and in no other)
    (
        "PartSubMeshDyeData",
        &[
            ("name", "submeshname"),
            ("flaga", "dyeslotno[0]"),
            ("flagb", "dyeslotno[1]"),
            ("flagc", "dyeslotno[2]"),
            ("texturea", "default.tag[0]"),
            ("textureb", "default.tag[1]"),
            ("texturec", "default.tag[2]"),
            ("flagd", "default.usedyegrime[0]"),
            ("flage", "default.usedyegrime[1]"),
            ("flagf", "default.usedyegrime[2]"),
            ("usedyegrime3", "default.usedyegrime[3]"),
            ("usedyegrime4", "default.usedyegrime[4]"),
            ("usedyegrime5", "default.usedyegrime[5]"),
            ("usedyegrime6", "default.usedyegrime[6]"),
            ("usedyegrime7", "default.usedyegrime[7]"),
            ("usedyegrime8", "default.usedyegrime[8]"),
            ("usedyegrime9", "default.usedyegrime[9]"),
            ("usedyegrime10", "default.usedyegrime[10]"),
            ("usedyegrime11", "default.usedyegrime[11]"),
            ("flagg112", "default.modelpropertyindex"),
            ("modelpropertylist", "modelpropertydyeinfolist"),
        ],
    ),
];

/// What DMM has beside the game's own, by class: as long as it is 0, it says nothing. (Half of an item's type of inventory;
/// what a drop had in an older version of the game.)
const NOTHING: ByClass<&str> = &[
    ("ItemInfo", &["trailingu8113", "isimportantitem"]),
    ("DropInfoData", &["rawc", "rawh"]),
    ("DockingChildData", &["isnpconly"]),
];

/// What mods made for an older version of the game don't say, as it had nothing there: 0 for them, as DMM has it.
const UNSAID: ByClass<&str> = &[
    ("StockData", &["maxrefillcondition"]),
    ("DockingChildData", &["playercondition", "ownercondition", "usecooltime"]),
];

/// Where the game has a condition in place that it had the number of before 2.06, and mods say so still.
const CONDITIONS: ByClass<&str> = &[
    ("DyeColorData", &["_condition"]),
    ("ConditionOptionData", &["_condition"]),
    ("DropInfoData", &["_ownerCondition", "_playerCondition", "_gimmickCachedTargetCondition"]),
];

/// Where the game has the key of a text that was the text itself before; and the key of the empty one.
const KEYS_OF_TEXTS: ByClass<&str> = &[("DropSetInfo", &["_dropConditionString"])];
const NO_TEXT: u32 = 0xeac5_e173;

/// What a copy of a record doesn't take over, as DMM has it: what the camp makes of an item is for the game's own alone.
const NOT_COPIED: ByClass<&str> = &[("ItemInfo", &["faction_management_data"])];

/// The fields a copy of a record of `class` has nothing in, by DMM's names, as long as the mod doesn't say so.
pub fn not_copied(class: &str) -> &'static [&'static str] {
    of_class(NOT_COPIED, class)
}

/// Whether `field` is one of `list`.
fn is_one_of(list: ByClass<&str>, field: &Field) -> bool {
    of_class(list, &field.class).contains(&&*field.name)
}

/// Whether `name` of a `class` says nothing the game would have to be told.
pub fn says_nothing(class: &str, name: &str, value: &Value) -> bool {
    value.as_u64() == Some(0) && of_class(NOTHING, class).contains(&&*plain(name))
}

/// What each record has that a mod doesn't have to give: Stroma sets it.
const OWN: &[&str] = &["_key", "_staticInfoIndex"];

/// How many items of a list a new one is tried in the form of.
const FORMS: usize = 64;

/// Groups DMM makes of a class's own fields, which the game doesn't have: what is in one is beside it there. (A price's
/// has the name of a field in it.)
const GROUPS: ByClass<&str> = &[("DropInfoData", &["payload", "variant"]), ("PriceFloor", &["price"])];

/// What DMM gives as bytes, what it knows no form of: how an item is used, from where that depends on its kind. (Pack
/// Leader's 20 are the game's own but for the key of the drop.)
const RAW: (&str, &str) = ("ItemUseInfo", "_variant_tail_b64");

fn is_raw(field: &Field) -> bool {
    field.class == RAW.0 && field.name == "_itemUseInfoData"
}

/// `text` as the bytes it stands for.
///
/// # Errors
/// It isn't base64.
pub fn decoded(text: &str) -> Result<Vec<u8>, Why> {
    base64::engine::general_purpose::STANDARD.decode(text).map_err(|e| format!("its bytes: {e}"))
}

/// The bytes a condition was given as (`{"kind": "raw", "raw_b64": …}`, or taken apart: [`forms`]), as the game has them: it
/// says first that there is one. (Collector's Second Chance's have the codes and places the game's own conditions of the same words have.)
/// Whether they fit is seen when the record is read with them, as what comes after them moves.
fn condition(values: &Map<String, Value>, field: Option<&Field>) -> Option<Result<Vec<u8>, Why>> {
    let field = field?;
    // (in what a shop asks for its goods, nothing says that it is one)
    let kind = values.get("kind").map_or(values.contains_key("tree").then_some("decoded"), Value::as_str)?;
    let is_one = field.name == "_gameCondition";
    // (that there is one: said once, or twice where the game had its number)
    let there = if is_one { 1 } else { 2 };
    match kind {
        "raw" if (is_one || is_raw(field)) && values.len() == 2 => {
            let text = values.get("raw_b64")?.as_str()?;
            Some(decoded(text).map(|bytes| [&[1][..usize::from(is_one)], &bytes].concat()))
        }
        "decoded" if is_one || is_one_of(CONDITIONS, field) => {
            Some(forms::condition(&Value::Object(values.clone())).map(|bytes| [&[1, 1][..there], &bytes].concat()))
        }
        _ => None,
    }
}

/// Whether `name` only says that another value of `given` is there (`has_game_condition` beside `game_condition`).
pub fn says_there(name: &str, value: &Value, given: &Map<String, Value>) -> bool {
    let other = name.strip_prefix("has_").and_then(|other| given.get(other));
    other.is_some_and(|other| value.as_u64() == Some(u64::from(!other.is_null() && other.as_u64() != Some(0))))
}

/// What DMM calls the only value without a name among a class's fields.
const UNNAMED: ByClass<&str> = &[("PriceFloor", &["key"]), ("DropInfoData", &["lookup", "body"])];

/// What DMM calls values the game has no names for, in the order the game has them. "" isn't given: it stays as it is
/// (whether the three times are there).
const NAMELESS: &[&[&str]] = &[
    &["category", "index", "default"],
    &["skill", "value"],
    &["skill", "level"],
    &["buff", "level"],
    &["stat", "change_mb"],
    &["key"],
    &["body"],
    &["lookup"],
    &["a", "b", "c"],
    &["", "a", "b", "c"],
    // (what an item has in it by itself, by kind; and what can be sealed in it)
    &["type_id", "value"],
    &["type_tag", "item_key", "unknown0", "value"],
    // (where an interaction takes place, as far as mods change it)
    &[
        "",
        "",
        "",
        "",
        "",
        "",
        "",
        "target_goto_offset_radius",
        "",
        "",
        "raw_a",
        "raw_b",
        "raw_c",
        "vec_e",
        "vec_e",
        "vec_e",
        "",
        "",
        "",
        "",
        "",
        "",
        "",
        "",
        "",
        "",
        "",
        "",
        "",
    ],
];

/// `value` for the place `path`: DMM's `vec3` and `vec_e[0]` are decimals, however they are written.
pub fn for_place<'v>(path: &str, value: &'v Value) -> Cow<'v, Value> {
    let decimal = |value: &Value| value.as_i64().and(value.as_f64()).map(Value::from);
    if !path.rsplit('.').next().unwrap_or(path).starts_with("vec") {
        return Cow::Borrowed(value);
    }
    match value {
        Value::Array(all) => Cow::Owned(all.iter().map(|one| decimal(one).unwrap_or_else(|| one.clone())).collect()),
        one => decimal(one).map_or(Cow::Borrowed(value), Cow::Owned),
    }
}

/// A name in the form names are compared in: DMM writes `prefab_data_list` for the game's `_prefabDataList`.
pub fn plain(name: &str) -> String {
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
    let mut steps = path.split('.').peekable();
    while let Some(step) = steps.next() {
        let (name, numbers) = step.find('[').map_or((step, ""), |at| step.split_at(at));
        // (a group only DMM has, as `find` leaves it out; and its names for the one value without one)
        if numbers.is_empty() && steps.peek().is_some() && of_class(GROUPS, class.unwrap_or_default()).contains(&name) {
            continue;
        }
        let unnamed = of_class(UNNAMED, class.unwrap_or_default());
        if unnamed.contains(&name) {
            all.push(unnamed[0].to_owned() + numbers);
            class = None;
            continue;
        }
        let game = Some(meant(class.unwrap_or_default(), name)).filter(|game| !game.is_empty());
        let game = game.unwrap_or_else(|| plain(name));
        // (a list is named for the class of its items, or is just the `list` of its own)
        let items = match (class, game.strip_suffix("list")) {
            (None, Some("")) if table == "dropsetinfo" => "DropInfoData".to_owned(),
            (Some(class), Some("")) => format!("{class}Data"),
            (_, items) => items.unwrap_or(&game).to_owned(),
        };
        class = class_of(&items);
        all.push(game + numbers);
    }
    all.join(".")
}

/// How a field is called to the user: the game's name without its underscore.
pub fn shown(field: Option<&Field>) -> &str {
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
        // (what is in a buff has no names: it goes with the number before it)
        if part.field.is_none() && all.last().and_then(|last| last.field.as_ref()).is_some_and(buffs::is_apart) {
            if let Some(last) = all.last_mut().filter(|_| grouped) {
                last.end = part.end;
                last.parts.push(part);
                continue;
            }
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

/// What is in `shape` when it is a group that may be missing, and is there: a byte says so.
pub fn optional<'a>(shape: &'a [Part], record: &[u8]) -> Option<&'a [Part]> {
    match shape {
        [there, group] if there.number(1, record) == Some(1) && !group.single() => Some(&group.parts),
        _ => None,
    }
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
    match (value, field) {
        (Value::Number(key), Some(field)) if is_one_of(CONDITIONS, field) => {
            let key = key.as_u64().ok_or_else(|| format!("{key} isn't a condition's number"))?;
            return if key == 0 { Ok(vec![0]) } else { like.condition(key) };
        }
        (Value::String(text), Some(field)) if text.is_empty() && is_one_of(KEYS_OF_TEXTS, field) => {
            return Ok(NO_TEXT.to_le_bytes().to_vec());
        }
        (Value::Object(values), None) if values.contains_key("case") => return forms::tree(value),
        _ => {}
    }
    if let [only] = shape {
        if let Some(bytes) = value.as_object().and_then(|values| condition(values, field)) {
            return bytes;
        }
        if !only.single() {
            return write(value, &only.parts, record, only.field.as_ref().or(field), like);
        }
    }
    let named = shown(field);
    let size = range(shape).len();
    let all_single = shape.iter().all(Part::single);
    match value {
        Value::Null if shape.len() < 3 && shape[0].number(1, record).is_some() => Ok(vec![0]),
        // (what may be missing, a condition say, and is here in the record its form is from)
        Value::Number(none) if none.as_i64() == Some(0) && optional(shape, record).is_some() => Ok(vec![0]),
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
            if field.is_some_and(is_raw) {
                let bytes = decoded(text)?;
                // (that they are laid out alike is seen when the record is read with them)
                let fits = bytes.len() == size;
                fits.then_some(bytes).ok_or_else(|| format!("{named} has {size} bytes in this version of the game"))
            } else if is_text {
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
        // (always as many: four names a thing is found by)
        Value::Array(values)
            if values.len() == shape.len()
                && shape.iter().all(|p| p.field.is_none() && p.single() && p.len() == shape[0].len())
                && list(shape, record).is_none() =>
        {
            let all = values.iter().zip(shape);
            all.map(|(v, p)| write(v, std::slice::from_ref(p), record, field, like))
                .collect::<Result<Vec<_>, _>>()
                .map(|all| all.concat())
        }
        Value::Array(values) => write_list(values, &[], shape, record, field, like),
        Value::Object(values) => match condition(values, field) {
            Some(bytes) => bytes,
            None => write_object(values, shape, record, field, like),
        },
    }
}

/// How many, as the game writes it.
fn count(len: usize) -> Result<[u8; 4], Why> {
    u32::try_from(len).map(u32::to_le_bytes).map_err(|_| "it is too long".into())
}

/// `number` in `size` bytes, when it fits: a whole one as such, any other as a float.
pub fn number_bytes(number: &serde_json::Number, size: usize) -> Option<Vec<u8>> {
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
        // (that it is there and empty isn't that it is missing)
        return Ok(if own.optional { vec![1, 0, 0, 0, 0] } else { vec![0; 4] });
    }
    let mut bytes = if own.optional { vec![1] } else { Vec::new() };
    bytes.extend(count(before.len() + values.len())?);
    bytes.extend(before.concat());
    if let Some(of) = field.and_then(buffs::list_of) {
        for value in values {
            bytes.extend(buffs::buff(value, of, like).map_err(|why| format!("a buff of {named}: {why}"))?);
        }
        return Ok(bytes);
    }
    let empty = own.items.is_empty().then(|| field.and_then(|field| like.like(field))).flatten();
    let (items, record) = match &empty {
        Some((shape, record)) => (list(shape, record).map_or_else(Vec::new, |l| l.items), &record[..]),
        None => (own.items, record),
    };
    for value in values {
        // (which form an item has depends on its kind, as a drop's: the first it fits is one of its kind; what is wrong
        // with it is said for the first of all)
        let mut tried = items.iter().take(FORMS).map(|item| write(value, item, record, field, like));
        let first =
            tried.next().ok_or_else(|| format!("what an item of {named} is made of isn't known: the game has none"))?;
        bytes.extend(first.or_else(|why| tried.find_map(Result::ok).ok_or(why))?);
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

/// The list with only the items `kept`.
///
/// # Errors
/// It isn't a list.
pub fn keep(kept: &[&[u8]], shape: &[Part], record: &[u8], field: Option<&Field>, like: Like) -> Result<Vec<u8>, Why> {
    match shape {
        [only] if !only.single() => keep(kept, &only.parts, record, only.field.as_ref().or(field), like),
        _ => write_list(&[], kept, shape, record, field, like),
    }
}

/// The list with `values` in it: each in the place of the first item with the same `by`, or after the others.
///
/// # Errors
/// It isn't a list, or something in it or in `values` has no `by`.
pub fn merge(
    values: &[Value],
    by: &str,
    shape: &[Part],
    record: &[u8],
    field: Option<&Field>,
    like: Like,
) -> Result<Vec<u8>, Why> {
    if let [only] = shape {
        if !only.single() {
            return merge(values, by, &only.parts, record, only.field.as_ref().or(field), like);
        }
    }
    let lacks = || format!("what is in {} has no {by}", shown(field));
    let own = list(shape, record).ok_or_else(|| format!("{} isn't a list", shown(field)))?;
    let mut all: Vec<(Value, Vec<u8>)> = Vec::new();
    for item in &own.items {
        let read = Finder::new(item, record);
        let key = read.number(by).map(Value::from).or_else(|| read.text(by).map(Value::from));
        all.push((key.ok_or_else(lacks)?, record[range(item)].to_vec()));
    }
    for value in values {
        let key = value.get(by).filter(|key| key.is_u64() || key.is_string()).ok_or_else(lacks)?;
        let alone = write_list(std::slice::from_ref(value), &[], shape, record, field, like)?;
        let new = alone[if own.optional { 5 } else { 4 }..].to_vec();
        match all.iter_mut().find(|(other, _)| other == key) {
            Some((_, item)) => *item = new,
            None => all.push((key.clone(), new)),
        }
    }
    let all: Vec<&[u8]> = all.iter().map(|(_, item)| &item[..]).collect();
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
    // (of a kind that has nothing more, the game has the kind alone; of any other, all of it has to be there)
    if let (Some(kind), Some(Value::Null), 2) = (values.get("type_id"), values.get("value"), values.len()) {
        return match shape {
            [only] if only.single() => write(kind, shape, record, field, like),
            _ => Err(format!("{named} lacks its value")),
        };
    }
    match (shape[0].number(1, record), shape) {
        // (it may be missing: a byte says so)
        (Some(0), [_]) => {
            let found = field.and_then(|field| like.like(field)).filter(|(shape, _)| shape.len() > 1);
            let (shape, record) =
                found.ok_or_else(|| format!("what {named} is made of isn't known: the game has none"))?;
            return write_object(values, &shape, &record, field, like);
        }
        (Some(1), [_, rest]) if !rest.single() => {
            return Ok([&[1][..], &write_object(values, &rest.parts, record, field, like)?].concat());
        }
        _ => {}
    }
    let class = class(shape).unwrap_or_default();
    // (a place in a group is for the group)
    let is_for = |part: &Part, name: &str| {
        let name = name.split(['.', '[']).next().unwrap_or(name);
        part.field.as_ref().is_some_and(|f| is_plain(&f.name, name))
    };
    // (what DMM puts in a group the game doesn't have is taken out of it)
    let mut given: Vec<(String, &str, &Value)> = Vec::new();
    let mut open: Vec<(&str, &Value)> = values.iter().map(|(name, value)| (name.as_str(), value)).collect();
    while let Some((name, value)) = open.pop() {
        let meant = meant(class, name);
        let part = shape.iter().find(|p| is_for(p, &meant));
        if part.is_none() && says_nothing(class, name, value) {
            continue;
        }
        match value {
            Value::Object(inner)
                if part.is_none_or(Part::single)
                    && condition(inner, part.and_then(|part| part.field.as_ref())).is_none() =>
            {
                open.extend(inner.iter().map(|(name, value)| (name.as_str(), value)));
            }
            // (what a drop has beside that depends on its kind: only one of the same shows its form)
            _ if meant.is_empty() && kind(value).is_some_and(|kind| Some(kind) == kind_of(shape, record)) => {}
            _ if meant.is_empty() => {
                return Err(format!("what {name} {value} has isn't known: the game has none there"))
            }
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
            if given.iter().any(|g| g.0 != name && is_for(part, &g.0)) {
                if let Some(unknown) = given.iter().find(|g| is_for(part, &g.0) && at(&g.0, shape).is_none()) {
                    return Err(format!("{named} has no {}", unknown.1));
                }
                bytes.extend(write_group(&given, &name, part, record, like)?);
                continue;
            }
            (shown(part.field.as_ref()), given.iter().filter(|g| g.0 == name).map(|g| g.2).collect())
        } else {
            let name = next.next().copied().unwrap_or("a value");
            (name, given.iter().filter(|g| g.1 == name).map(|g| g.2).collect())
        };
        fits.dedup();
        match fits[..] {
            [value] => {
                let name = given.iter().find(|g| std::ptr::eq(g.2, value)).map_or("", |g| g.1);
                bytes.extend(write(&for_place(name, value), part.inside(), record, part.field.as_ref(), like)?);
            }
            [] if what.is_empty() => bytes.extend(&record[part.start..part.end]),
            [] if of_class(UNSAID, class).contains(&&*plain(what)) => bytes.extend(vec![0; part.len()]),
            [] => return Err(format!("{named} lacks {what}")),
            _ => return Err(format!("{what} of {named} is given twice, differently")),
        }
    }
    Ok(bytes)
}

/// The kind of drop `value` says: `Disc1`, or the number.
fn kind(value: &Value) -> Option<u64> {
    value.as_u64().or_else(|| value.as_str()?.strip_prefix("Disc")?.parse().ok())
}

/// The kind the drop laid out as `shape` is.
fn kind_of(shape: &[Part], record: &[u8]) -> Option<u64> {
    number_in(at("dropresulttype", shape)?.shape, record)
}

/// The group `part`, `name` in the game, whose values were `given` one by one, by their places in it.
fn write_group(
    given: &[(String, &str, &Value)],
    name: &str,
    part: &Part,
    record: &[u8],
    like: Like,
) -> Result<Vec<u8>, Why> {
    if let Some((_, own, value)) = given.iter().find(|g| g.0 == name) {
        return write(&for_place(own, value), part.inside(), record, part.field.as_ref(), like);
    }
    let within = |sign: char| given.iter().any(|g| g.0.strip_prefix(name).is_some_and(|rest| rest.starts_with(sign)));
    let (numbered, grouped) = (within('['), within('.'));
    if !numbered && !grouped {
        return Err(format!("{} is missing", shown(part.field.as_ref())));
    }
    let mut bytes = Vec::new();
    for (i, inner) in part.parts.iter().enumerate() {
        let inner_name = match &inner.field {
            Some(field) if grouped => format!("{name}.{}", plain(&field.name)),
            None if numbered => format!("{name}[{i}]"),
            _ => return Err(format!("{} is laid out in another way now", shown(part.field.as_ref()))),
        };
        bytes.extend(write_group(given, &inner_name, inner, record, like)?);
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

/// Whether `given`, in DMM's names, has a value for everything in `record`, and nothing else; what the game sets itself aside.
///
/// # Errors
/// What it doesn't say, or what the game doesn't have.
pub fn says_all(record: &[Part], given: &Map<String, Value>) -> Result<(), Why> {
    if !given.contains_key("string_key") {
        return Err("it doesn't say its string_key".into());
    }
    let own = |field: &Field| OWN.contains(&&field.name[..]);
    for part in record {
        let Some(field) = &part.field else { return Err("it doesn't say a value whose name isn't known".into()) };
        // (of what is given one by one, all has to be: `itempushinventorycontentstype[3]`)
        let is_given = || {
            let meant = given.keys().map(|name| meant(&field.class, name));
            let of_it = meant.filter(|name| is_plain(&field.name, name.split(['.', '[']).next().unwrap_or(name)));
            let of_it: HashSet<String> = of_it.collect();
            of_it.iter().any(|name| !name.contains(['.', '['])) || !of_it.is_empty() && of_it.len() >= part.parts.len()
        };
        if !own(field) && !is_given() {
            return Err(format!("it doesn't say its {}", shown(Some(field))));
        }
    }
    // (said at once: no other record of the table has it either)
    let has = |name: &str| {
        record.iter().filter_map(|part| part.field.as_ref()).any(|field| {
            let meant = meant(&field.class, name);
            (&field.class[..], name) == RAW || is_plain(&field.name, meant.split(['.', '[']).next().unwrap_or(&meant))
        })
    };
    let class = class(record).unwrap_or_default();
    let asked = |(name, value): &(&String, &Value)| {
        !matches!(&name[..], "key" | "string_key")
            && !says_there(name, value, given)
            && !says_nothing(class, name, value)
            && !has(name)
    };
    match given.iter().find(asked) {
        Some((name, _)) => Err(format!("the game has no field {name} there")),
        None => Ok(()),
    }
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

/// Where the items of the list at `path` are.
pub fn items(path: &str, record: &[Part], bytes: &[u8]) -> Vec<std::ops::Range<usize>> {
    let list = find(path, record, bytes).ok().and_then(|place| list(place.shape, bytes));
    list.map_or_else(Vec::new, |list| list.items.iter().map(|item| range(item)).collect())
}

/// The place `path` names in a record: `prefab_data_list`, `entries[3].etl_hashes`.
///
/// # Errors
/// The record has no such place.
pub fn find<'a>(path: &str, record: &'a [Part], bytes: &[u8]) -> Result<Place<'a>, Why> {
    let mut place = Place { shape: record, field: None };
    let mut steps = path.split('.').peekable();
    while let Some(step) = steps.next() {
        let (name, numbers) = step.split_once('[').map_or((step, None), |(name, rest)| (name, Some(rest)));
        let group = numbers.is_none() && steps.peek().is_some() && {
            let class = class(fields(place.shape, bytes));
            class.is_some_and(|class| of_class(GROUPS, class).contains(&name))
        };
        if group {
            continue;
        }
        if let ("base", Some(value), true) = (step, steps.peek(), class(place.shape) == Some(RAW.0)) {
            return used(place.shape, value).ok_or_else(|| format!("{} has no field {path}", RAW.0));
        }
        place = named(place.shape, name, bytes)?;
        for number in numbers.into_iter().flat_map(|n| n.trim_end_matches(']').split("][")) {
            let number: usize = number.parse().map_err(|_| format!("{path} isn't a field's name"))?;
            // (a list in a list, with a name of its own: `buff_level_list[0][0]`)
            if let [Part { field: Some(field), parts, .. }] = place.shape {
                if !parts.is_empty() {
                    place = Place { shape: parts, field: Some(field) };
                }
            }
            let several = place.field.is_none() && place.shape.len() > 1 && place.shape.iter().all(Part::single);
            let item = match list(place.shape, bytes) {
                Some(list) => list.items.get(number).copied(),
                None if several => place.shape.get(number..=number),
                None => None,
            };
            place.shape = item.ok_or_else(|| format!("{name} has no number {number}"))?;
        }
        if let (Some(of), true, true) =
            (place.field.and_then(buffs::list_of), numbers.is_some(), steps.peek().is_some())
        {
            let rest: Vec<&str> = steps.collect();
            return buffs::at(&rest.join("."), place.shape, of, bytes);
        }
    }
    Ok(place)
}

/// The value DMM calls `name` among what every use of an item has first.
fn used<'a>(shape: &'a [Part], name: &str) -> Option<Place<'a>> {
    let data = shape.iter().find(|part| part.field.as_ref().is_some_and(is_raw))?;
    let first = data.parts.get(1)?.parts.first()?;
    let value = first.parts.get(forms::USE.iter().position(|(of, _)| *of == name)?)?;
    Some(Place { shape: value.inside(), field: data.field.as_ref() })
}

/// The list DMM calls `knowledge_list_1` of the three that a character's friends' knowledge is, one after the other.
fn one_of_lists<'a>(mut shape: &'a [Part], name: &str, bytes: &[u8]) -> Option<&'a [Part]> {
    let which: usize = name.strip_prefix("knowledge_list_")?.parse().ok()?;
    for before in 0..=which {
        let len = 1 + usize::try_from(shape.first().filter(|count| count.len() == 4)?.number(4, bytes)?).ok()?;
        let (list, rest) = shape.split_at_checked(len)?;
        if before == which {
            return Some(list);
        }
        shape = rest;
    }
    None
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
        number_in(self.place(path)?, self.bytes)
    }

    /// The text at `path`; None when there is none.
    pub fn text(&self, path: &str) -> Option<Cow<'a, str>> {
        match self.place(path)? {
            [len, text] if text.single() && len.number(4, self.bytes) == u64::try_from(text.len()).ok() => {
                self.bytes.get(text.start..text.end).map(String::from_utf8_lossy)
            }
            _ => None,
        }
    }

    /// How many items the list at `path` has; None when there is none.
    pub fn count(&self, path: &str) -> Option<u64> {
        list(self.place(path)?, self.bytes).and_then(|list| u64::try_from(list.items.len()).ok())
    }

    /// What is at `path`.
    fn place(&self, path: &str) -> Option<&'a [Part]> {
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
        find(name, shape, self.bytes).ok().map(|place| place.shape)
    }
}

/// The fields in `shape`, out of what is around them.
fn fields<'a>(mut shape: &'a [Part], bytes: &[u8]) -> &'a [Part] {
    loop {
        shape = match shape {
            [only] if !only.single() => &only.parts,
            _ => match optional(shape, bytes) {
                Some(group) => group,
                None => return shape,
            },
        };
    }
}

/// The class the fields of `shape` are of, when they have names.
pub fn class(shape: &[Part]) -> Option<&str> {
    shape.iter().find_map(|part| part.field.as_ref()).map(|field| &field.class[..])
}

/// The field DMM calls `name` among `shape`'s.
fn named<'a>(shape: &'a [Part], name: &str, bytes: &[u8]) -> Result<Place<'a>, Why> {
    if name == "tree" {
        // (the condition itself: what is before it says that there is one, and three values come after it)
        let group = optional(shape, bytes).unwrap_or(shape);
        let tree = match group {
            [.., tree, a, b, c] if !tree.single() && [a, b, c].iter().all(|part| part.len() == 1) => tree,
            _ => return Err("there is no condition there".into()),
        };
        return Ok(Place { shape: tree.inside(), field: None });
    }
    if let Some(list) = one_of_lists(shape, name, bytes) {
        return Ok(Place { shape: list, field: None });
    }
    let shape = fields(shape, bytes);
    let Some(class) = class(shape) else {
        // (`item_name.index`)
        let order = NAMELESS.iter().find(|names| names.len() == shape.len() && names.contains(&name));
        let at = order.and_then(|names| names.iter().position(|one| *one == name));
        let part = at.ok_or_else(|| format!("the game has no field {name} there"))?;
        // (one of several values)
        let several = order.map_or(1, |names| names.iter().filter(|one| **one == name).count());
        let shape = if several > 1 { &shape[part..part + several] } else { shape[part].inside() };
        return Ok(Place { shape, field: None });
    };
    if (class, name) == RAW {
        // (what each use has first is alike in all; the rest is by its kind)
        let data = shape.iter().find(|p| p.field.as_ref().is_some_and(is_raw));
        let rest = data.and_then(|data| data.parts.get(1)?.parts.get(1..)).filter(|rest| !rest.is_empty());
        let shape = rest.ok_or_else(|| format!("{class} has no field {name}"))?;
        return Ok(Place { shape, field: data.and_then(|data| data.field.as_ref()) });
    }
    if of_class(UNNAMED, class).contains(&name) {
        let mut unnamed = shape.iter().filter(|p| p.field.is_none());
        let (Some(only), None) = (unnamed.next(), unnamed.next()) else {
            return Err(format!("{class} has no field {name} there"));
        };
        return Ok(Place { shape: only.inside(), field: None });
    }
    at(&meant(class, name), shape).ok_or_else(|| format!("{class} has no field {name}"))
}

/// The place `path`, in the game's names, has in `shape`.
fn at<'a>(path: &str, shape: &'a [Part]) -> Option<Place<'a>> {
    let mut place = Place { shape, field: None };
    for step in path.split('.') {
        let (step, number) = step.split_once('[').map_or((step, None), |(step, number)| (step, Some(number)));
        let part = place.shape.iter().find(|p| p.field.as_ref().is_some_and(|f| is_plain(&f.name, step)));
        let one = part.and_then(|part| match number {
            Some(number) => part.parts.get(number.trim_end_matches(']').parse::<usize>().ok()?),
            None => Some(part),
        });
        let (part, one) = part.zip(one)?;
        place = Place { shape: one.inside(), field: part.field.as_ref() };
    }
    Some(place)
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;
    use serde_json::json;

    /// Nothing but the record at hand.
    pub(crate) struct Alone;

    impl Elsewhere for Alone {
        fn like(&self, _: &Field) -> Option<(Vec<Part>, Vec<u8>)> {
            None
        }

        fn condition(&self, key: u64) -> Result<Vec<u8>, Why> {
            Err(format!("no {key} here"))
        }
    }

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

    /// The other of the two records.
    struct Other(Vec<Part>, Vec<u8>);
    impl Elsewhere for Other {
        fn like(&self, field: &Field) -> Option<(Vec<Part>, Vec<u8>)> {
            let part = self.0.iter().find(|p| p.field.as_ref() == Some(field))?;
            Some((part.inside().to_vec(), self.1.clone())).filter(|(s, r)| filled(s, r))
        }

        fn condition(&self, key: u64) -> Result<Vec<u8>, Why> {
            Alone.condition(key)
        }
    }

    #[test]
    fn values_take_the_shape_the_game_has() {
        let [empty, full] = records();
        let (shape, other) = (parts(&read(&empty).unwrap()), parts(&read(&full).unwrap()));
        let like = Other(other, full.clone());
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
        assert_eq!(put("use_list", json!([])).unwrap(), [1, 0, 0, 0, 0], "there, and empty");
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
            add(values, union, place.shape, &full, place.field, &Alone).unwrap()
        };
        assert_eq!(more("use_list", &[json!(3), json!(4)], true), [1, 2, 0, 0, 0, 3, 0, 0, 0, 4, 0, 0, 0]);
        assert_eq!(more("use_list", &[json!(3)], false), [1, 2, 0, 0, 0, 3, 0, 0, 0, 3, 0, 0, 0]);
        assert_eq!(more("icon_list[0].state_list", &[json!(6)], false), [2, 0, 0, 0, 5, 0, 0, 0, 6, 0, 0, 0]);
        assert!(find("icon_list[1]", &shape, &full).unwrap_err().contains("no number 1"));
    }

    /// Fields of `class`, each of so many bytes ("" for one without a name).
    fn fields_of(class: &str, all: &[(&str, usize)], at: &mut usize) -> Vec<Node> {
        all.iter().map(|(name, len)| one(&format!("{class}.{name}"), at, *len)).map(unnamed).collect()
    }

    fn unnamed(node: Node) -> Node {
        Node { field: node.field.filter(|f| !f.name.is_empty()), ..node }
    }

    #[test]
    fn a_drop_is_written_in_dmms_names_for_it() {
        // (a condition that may be missing, there in the first drop; then what only a drop of one item has)
        let drop = |condition: bool, at: &mut usize| {
            let mut nodes = fields_of("DropInfoData", &[("_keyRaw", 8), ("_dropResultType", 1)], at);
            let mut owner = vec![one("", at, 1)];
            if condition {
                owner.push(call("", vec![one("", at, 1), one("", at, 4)]));
            }
            nodes.push(call("DropInfoData._ownerCondition", owner));
            nodes.extend(fields_of("DropInfoData", &[("_percent", 8), ("", 4)], at));
            call("", nodes)
        };
        let mut at = 0;
        let key = one("Set._key", &mut at, 4);
        let nodes = vec![one("Set._list", &mut at, 4), drop(true, &mut at), drop(false, &mut at)];
        let nodes = nodes.into_iter().map(|n| Node { field: field("Set._list"), ..n });
        let nodes: Vec<Node> = std::iter::once(key).chain(nodes).collect();
        let mut record = vec![0; at];
        (record[4], record[17]) = (2, 1);
        let shape = parts(&nodes);
        let new = |tag: u64, owner: u64| json!({"dispatch_tag": tag, "lookup_4": owner, "raw_16": 5, "raw_at_120": 7, "variant": {"lookup": 7, "tag": tag}});
        let place = find("list", &shape, &record).unwrap();
        let put = |value: Value| write(&json!([value]), place.shape, &record, place.field, &Alone);
        let whole = vec![1, 0, 0, 0, 7, 0, 0, 0, 0, 0, 0, 0, 0, 0, 5, 0, 0, 0, 0, 0, 0, 0, 7, 0, 0, 0];
        assert_eq!(put(new(0, 0)).unwrap(), whole, "0 is no condition");
        assert!(put(new(0, 1_000_681)).is_err(), "a condition is no number any more");
        assert!(put(new(1, 0)).unwrap_err().contains("the game has none there"), "another kind of drop");
        let mut other = record.clone();
        other[16] = 1; // (the first drop's kind)
        let put = |value: Value| write(&json!([value]), place.shape, &other, place.field, &Alone);
        assert_eq!(put(new(1, 0)).unwrap()[12], 1, "in the form of one of its kind");
        assert_eq!(put(new(0, 0)).unwrap()[12], 0);
        assert!(put(new(2, 0)).is_err());
        let range = |path: &str| find(path, &shape, &record).map(|place| place.range());
        assert_eq!(range("list[1].raw_at_120").unwrap(), 35..43);
        assert_eq!(range("list[1].variant.lookup").unwrap(), 53..57, "the only one without a name");
        assert!(range("list[1].raw_16.lookup").is_err() && range("variant.list").is_err());
    }

    #[test]
    fn what_mods_give_as_bytes_is_taken_as_it_is() {
        let bytes = base64::engine::general_purpose::STANDARD.encode([3, 70, 0]);
        let field = field("ConditionInfo._gameCondition");
        let raw = json!({"kind": "raw", "raw_b64": bytes});
        let none = parts(&[one("", &mut 0, 1)]);
        let put = |value: &Value, field| write(value, &none, &[0], field, &Alone);
        assert_eq!(put(&raw, field.as_ref()).unwrap(), [1, 3, 70, 0], "also where the record had none");
        // (in a value made of fields, whose form has none there)
        let mut at = 0;
        let item = parts(&fields_of("ConditionInfo", &[("_isBlocked", 1), ("_gameCondition", 1)], &mut at));
        let whole = write(&json!({"is_blocked": 2, "game_condition": raw}), &item, &[0, 0], None, &Alone);
        assert_eq!(whole.unwrap(), [2, 1, 3, 70, 0]);
        assert!(put(&json!({"kind": "raw", "raw_b64": "?"}), field.as_ref()).is_err());
        assert!(put(&raw, None).is_err(), "nowhere else");
        let whole = json!({"game_condition": raw, "other": 0});
        let says = |name: &str, value: u64| says_there(name, &json!(value), whole.as_object().unwrap());
        assert!(says("has_game_condition", 1) && says("has_other", 0));
        assert!(!says("has_game_condition", 0) && !says("has_other", 1) && !says("has_more", 0));

        // (how an item is used: what is alike in all, then what depends on the kind)
        let mut at = 0;
        let key = one("ItemUseInfo._key", &mut at, 4);
        let kind = one("", &mut at, 1);
        let base = call("", vec![one("", &mut at, 1), one("", &mut at, 2)]);
        let data = vec![kind, call("", vec![base, one("", &mut at, 1), one("", &mut at, 2)])];
        let shape = parts(&[key, call("ItemUseInfo._itemUseInfoData", data)]);
        let record = vec![0; at];
        let place = find("_variant_tail_b64", &shape, &record).unwrap();
        assert_eq!(place.range(), 8..11);
        let put = |value: Value| write(&value, place.shape, &record, place.field, &Alone);
        assert_eq!(put(json!(bytes)).unwrap(), [3, 70, 0]);
        assert!(put(json!("AQI=")).unwrap_err().contains("has 3 bytes"));
    }

    #[test]
    fn lists_one_after_the_other_conditions_and_uses_have_places() {
        // (three lists: of two, of none, of one)
        let mut at = 0;
        let mut lists = Vec::new();
        for items in [2, 0, 1] {
            lists.push(one("", &mut at, 4));
            lists.extend((0..items).map(|_| call("", fields_of("K", &[("_reward", 1), ("_kind", 1)], &mut at))));
        }
        let knows = parts(&[call("C._knowledge", lists), one("C._last", &mut at, 1)]);
        let bytes = [&[2, 0, 0, 0, 1, 2, 3, 4][..], &[0; 4], &[1, 0, 0, 0, 5, 6], &[7]].concat();
        let place = |path: &str| find(path, &knows, &bytes).map(|place| place.range());
        assert_eq!(place("knowledge.knowledge_list_0[1].reward").unwrap(), 6..7);
        assert_eq!(place("knowledge.knowledge_list_2[0].kind").unwrap(), 17..18);
        assert!(place("knowledge.knowledge_list_1[0].kind").is_err() && place("knowledge.knowledge_list_3").is_err());
        assert_eq!(items("knowledge.knowledge_list_0", &knows, &bytes), [4..6, 6..8]);

        // (a condition in place: that there is one, once more, the tree, three values)
        let mut at = 0;
        let mut asks = vec![one("", &mut at, 1)];
        let tree = call("", vec![one("", &mut at, 1), one("", &mut at, 2)]);
        asks.push(call("", [vec![one("", &mut at, 0), tree], (0..3).map(|_| one("", &mut at, 1)).collect()].concat()));
        let asks = parts(&[call("I._logic", asks), one("I._last", &mut at, 1)]);
        assert_eq!(find("logic.tree", &asks, &[1, 3, 0, 0, 0, 0, 1, 0]).unwrap().range(), 1..4);
        assert!(find("last.tree", &asks, &[1, 3, 0, 0, 0, 0, 1, 0]).is_err());

        // (what every use of an item has first)
        let mut at = 0;
        let kind = one("ItemUseInfo._itemUseInfoData", &mut at, 1);
        let first = [1, 1, 1, 1, 4, 4, 1, 1, 4].map(|len| one("", &mut at, len)).to_vec();
        let data = vec![call("", first), one("", &mut at, 3)];
        let item = parts(&[kind, call("ItemUseInfo._itemUseInfoData", data), one("ItemUseInfo._last", &mut at, 1)]);
        assert_eq!(find("base.group_id", &item, &[0; 23]).unwrap().range(), 15..19);
        assert!(find("base.elements", &item, &[0; 23]).is_err());
    }

    #[test]
    fn a_shops_condition_and_what_a_copy_leaves_out() {
        let worn = json!({"case": "ConditionData", "data": {"base": {"tag": 11}, "option_block": {"option_present": 0},
            "variant": {"type": "ConditionData_CheckEquipItem", "body": {"f0": 1, "f1": 2}}}});
        let mut asked = json!({"tail_a": 0, "tail_b": 0, "tail_c": 1, "tree": worn});
        let of = |asked: &Value, name: &str| condition(asked.as_object().unwrap(), field(name).as_ref());
        let bytes = [1, 1, 3, 11, 0, 1, 0, 0, 0, 2, 0, 0, 0, 0, 1];
        assert_eq!(of(&asked, "ConditionOptionData._condition").unwrap().unwrap(), bytes);
        assert!(of(&asked, "ConditionOptionData._message").is_none());
        asked["kind"] = "decoded".into();
        assert_eq!(of(&asked, "ItemUseInfo._gameCondition").unwrap().unwrap(), bytes[1..]);
        assert_eq!((not_copied("ItemInfo"), not_copied("StoreInfo").len()), (&["faction_management_data"][..], 0));
    }

    #[test]
    fn the_buffs_of_a_skills_level_have_places() {
        // (one level, of two buffs)
        let mut at = 0;
        let mut levels = vec![one("", &mut at, 4)];
        let mut buffs = vec![one("", &mut at, 4)];
        buffs
            .extend((0..2).map(|_| {
                call("", vec![one("", &mut at, 1), call("", vec![one("", &mut at, 1), one("", &mut at, 4)])])
            }));
        levels.push(call("BuffLevelData._buffDataList", buffs));
        let skill = parts(&[call("SkillInfo._buffLevelList", levels), one("SkillInfo._last", &mut at, 1)]);
        let bytes = [&[1, 0, 0, 0, 2, 0, 0, 0][..], &[0; 13]].concat();
        let place = |path: &str| find(path, &skill, &bytes).map(|place| place.range());
        assert_eq!(place("buff_level_list[0]").unwrap(), 4..20);
        assert_eq!(place("buff_level_list[0][1]").unwrap(), 14..20);
        assert_eq!(place("buff_level_list[0][1].absent_flag").unwrap(), 14..15);
        assert!(place("buff_level_list[0][2]").is_err() && place("buff_level_list[1][0]").is_err());
    }

    #[test]
    fn a_name_can_be_for_a_place_in_a_group() {
        let mut at = 0;
        let mut nodes = fields_of("PartSubMeshDyeData", &[("_dyeSlotNo", 1); 3], &mut at);
        let mut dye = fields_of("PartModelPropertyDyeInfo", &[("_useDyeGrime", 1); 12], &mut at);
        dye.push(one("PartModelPropertyDyeInfo._modelPropertyIndex", &mut at, 1));
        nodes.push(call("PartSubMeshDyeData._default", dye));
        let (shape, record) = (parts(&nodes), vec![0; at]);
        let mut given =
            json!({"flag_a": 1, "flag_b": 2, "flag_c": 3, "flag_d": 4, "flag_e": 5, "flag_f": 6, "flag_g_112": 255});
        for i in 3..12 {
            given[format!("use_dye_grime_{i}")] = json!(i + 4);
        }
        let put = |value: &Value| write(value, &shape, &record, None, &Alone);
        assert_eq!(put(&given).unwrap(), [1, 2, 3, 4, 5, 6, 7, 8, 9, 10, 11, 12, 13, 14, 15, 255]);
        assert_eq!(find("use_dye_grime_4", &shape, &record).unwrap().range(), 7..8);
        given.as_object_mut().unwrap().remove("use_dye_grime_4");
        assert!(put(&given).is_err(), "each is given");
    }

    #[test]
    fn whole_numbers_of_a_place_are_written_as_decimals() {
        let mut at = 0;
        let place = call("MissionUIDesc._pivotPosition", (0..3).map(|_| one("", &mut at, 4)).collect());
        let nodes = vec![place, one("MissionUIDesc._uiType", &mut at, 1)];
        let (shape, record) = (parts(&nodes), vec![0; at]);
        let made = write(&json!({"vec3": [120, 5, -40], "flag_a": 3}), &shape, &record, None, &Alone).unwrap();
        let want: Vec<u8> = [120f32, 5.0, -40.0].iter().flat_map(|n| n.to_le_bytes()).chain([3]).collect();
        assert_eq!(made, want);
    }

    #[test]
    fn prices_and_times_are_written() {
        let mut at = 0;
        let nodes = fields_of("PriceFloor", &[("", 4), ("_price", 8), ("_symNo", 4)], &mut at);
        let (shape, record) = (parts(&nodes), vec![0; at]);
        assert_eq!(find("price.price", &shape, &record).unwrap().range(), 4..12);
        assert_eq!(find("key", &shape, &record).unwrap().range(), 0..4);
        assert!(find("sym_no.key", &shape, &record).is_err(), "no group of DMM's");
        // (whether they are there, then three of them)
        let mut at = 0;
        let nodes = vec![one("", &mut at, 1), one("", &mut at, 8), one("", &mut at, 8), one("", &mut at, 8)];
        let times =
            write(&json!({"a": 1, "b": 2, "c": 3}), &parts(&nodes), &[&[1][..], &[0; 24]].concat(), None, &Alone);
        assert_eq!(times.unwrap()[..10], [1, 1, 0, 0, 0, 0, 0, 0, 0, 2]);
    }

    #[test]
    fn two_paths_of_one_place_are_the_same() {
        let same = |one: &str, other: &str| {
            assert_eq!(path_in("dropsetinfo", one), path_in("dropsetinfo", other));
        };
        same("list[0].payload.raw_16", "list[0].raw_16");
        same("list[0].raw_16", "list[0].percent");
        same("list[0].variant.lookup", "list[0].payload.body");
        assert_ne!(path_in("dropsetinfo", "list[0].raw_16"), path_in("dropsetinfo", "list[1].raw_16"));
        assert_ne!(path_in("dropsetinfo", "list[0].raw_16"), path_in("dropsetinfo", "list[0].raw_32"));
    }

    #[test]
    fn dmms_own_names_are_known() {
        assert_eq!(meant("CharacterInfo", "f36"), "gender");
        assert_eq!(meant("CharacterInfo", "lookup_22"), "appearancename");
        assert_eq!(meant("ItemInfo", "prefab_data_list"), "prefabdatalist");
        assert_eq!(meant("CharacterInfo", "skeleton_name"), "charactergameplaydataname");
        assert_eq!(meant("CharacterInfo", "skeleton_variation_name"), "skeletonvariationname");
        assert!(says_nothing("DropInfoData", "raw_c", &json!(0)) && !says_nothing("DropInfoData", "raw_c", &json!(1)));
        assert!(!says_nothing("StockData", "raw_c", &json!(0)), "how many a shop gets");
    }
}
