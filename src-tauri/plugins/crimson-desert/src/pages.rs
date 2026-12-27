//! Changes to the interface's pages (`.html`, `.thtml`): DMM's **`<name>.html.patch`**, in our own reading of it.
//!
//! ```text
//! <xml-patch>
//!     <set at="Clock" css="small" />                   attributes of the element with this id
//!     <insert into="Clock"><div id="Mine"/></insert>   at the end of what is in it
//!     <insert-before at="Clock">...</insert-before>    beside it, or insert-after
//! </xml-patch>
//! ```
//!
//! The element is named by its id, with a `#` or without, as `at`, `into` or `find="#..."`; of several with the id it is the
//! first. A page is changed as text, so all else in it stays as it was. As in DMM, each change that fits is made. Unlike in
//! DMM, an element that is commented out isn't one.

use std::ops::Range;

use crate::partial::RULE;
use crate::xml::{Doc, TOP};

/// A tag, and where it stands in its text.
#[derive(Debug)]
struct Tag<'a> {
    /// Nothing in a `</>`.
    name: &'a str,
    at: Range<usize>,
    kind: Kind,
    /// Their names, and where the values stand (without quotes).
    attributes: Vec<(&'a str, Range<usize>)>,
}

#[derive(Debug, PartialEq, Eq, Clone, Copy)]
enum Kind {
    Opens,
    Closes,
    /// `<br/>`
    Whole,
}

fn is_name(sign: char) -> bool {
    sign.is_alphanumeric() || "_-.:".contains(sign)
}

/// The next tag of `text` from `at` on, past comments and what is in a `<style>` or `<script>`.
fn next_tag(text: &str, mut at: usize) -> Option<Tag<'_>> {
    loop {
        at += text[at..].find('<')?;
        let rest = &text[at..];
        let past = |end: &str| rest.find(end).map(|n| at + n + end.len());
        if rest.starts_with("<!--") {
            at = past("-->")?;
        } else if rest.starts_with("<![CDATA[") {
            at = past("]]>")?;
        } else if rest.starts_with("<!") || rest.starts_with("<?") {
            at = past(">")?;
        } else if let Some(tag) = read_tag(text, at) {
            return Some(tag);
        } else {
            at += 1; // (a sign in a text)
        }
    }
}

/// The tag that starts at `start`; None: none does.
fn read_tag(text: &str, start: usize) -> Option<Tag<'_>> {
    let name_at = |at: usize| at..text[at..].find(|c| !is_name(c)).map_or(text.len(), |n| at + n);
    let past_spaces = |at: usize| text.len() - text[at..].trim_start().len();
    let closes = text[start + 1..].starts_with('/');
    let name = name_at(start + 1 + usize::from(closes));
    if name.is_empty() && !closes {
        return None;
    }
    let (mut at, mut attributes) = (name.end, Vec::new());
    let kind = loop {
        at = past_spaces(at);
        let rest = &text[at..];
        if rest.starts_with('>') {
            at += 1;
            break if closes { Kind::Closes } else { Kind::Opens };
        }
        if rest.starts_with("/>") {
            at += 2;
            break Kind::Whole;
        }
        let attribute = name_at(at);
        if attribute.is_empty() {
            at += rest.chars().next()?.len_utf8(); // (a stray sign)
            continue;
        }
        at = past_spaces(attribute.end);
        let value = if let Some(after) = text[at..].strip_prefix('=') {
            let from = past_spaces(text.len() - after.len());
            if let quote @ ('"' | '\'') = text[from..].chars().next()? {
                let end = from + 1 + text[from + 1..].find(quote)?;
                at = end + 1;
                from + 1..end
            } else {
                at = from + text[from..].find(|c: char| c.is_whitespace() || c == '>')?;
                from..at
            }
        } else {
            attribute.end..attribute.end
        };
        attributes.push((&text[attribute], value));
    };
    Some(Tag { name: &text[name], at: start..at, kind, attributes })
}

/// All tags of `text`, in order.
fn tags(text: &str) -> impl Iterator<Item = Tag<'_>> {
    let mut at = 0;
    std::iter::from_fn(move || {
        let tag = next_tag(text, at)?;
        at = tag.at.end;
        let is_other = ["style", "script"].iter().any(|name| tag.name.eq_ignore_ascii_case(name));
        if is_other && tag.kind == Kind::Opens {
            at = text[at..].find("</").map_or(text.len(), |n| at + n);
        }
        Some(tag)
    })
}

/// The tag that closes the open `tag` of `text`. (`</>` closes the last one open, and one closed closes those in it.)
fn closing<'a>(text: &'a str, tag: &Tag<'a>) -> Option<Tag<'a>> {
    let mut open = vec![tag.name];
    for next in tags(&text[tag.at.end..]) {
        match next.kind {
            Kind::Whole => {}
            Kind::Opens => open.push(next.name),
            Kind::Closes => {
                let is_it = |name: &&str| next.name.is_empty() || name.eq_ignore_ascii_case(next.name);
                open.truncate(open.iter().rposition(is_it).unwrap_or(open.len()));
                if open.is_empty() {
                    let at = tag.at.end + next.at.start..tag.at.end + next.at.end;
                    return Some(Tag { at, attributes: Vec::new(), ..next });
                }
            }
        }
    }
    None
}

/// The first element of `page` with this id: its tag.
fn with_id<'a>(page: &'a str, id: &str) -> Option<Tag<'a>> {
    tags(page).find(|tag| tag.attributes.iter().any(|(name, value)| *name == "id" && &page[value.clone()] == id))
}

/// `page` with the changes of the `.patch` file `changes`.
pub fn patch(page: &str, changes: &str, notes: &mut Vec<String>) -> String {
    let (mut page, mut at, mut all, mut failed) = (page.to_owned(), 0, 0, Vec::new());
    while let Some(step) = next_tag(changes, at) {
        at = step.at.end;
        let name = step.name.to_ascii_lowercase();
        if step.kind == Kind::Closes || name.ends_with("-patch") {
            continue;
        }
        all += 1;
        let mut new = "";
        if step.kind == Kind::Opens {
            let Some(end) = closing(changes, &step) else {
                failed.push(format!("<{name}> isn't closed"));
                break;
            };
            new = changes[step.at.end..end.at.start].trim();
            at = end.at.end;
        }
        match step_of(&page, changes, &step, &name, new) {
            Ok(after) => page = after,
            Err(why) => failed.push(format!("<{name}> {why}")),
        }
    }
    if all == 0 {
        notes.push("it has no changes for a page".into());
    } else if let Some(first) = failed.first() {
        notes.push(format!("{} of its {all} changes don't fit the game's page (the first: {first})", failed.len()));
    }
    page
}

/// `page` after the change `step` of the file `changes`, which adds `new`.
fn step_of(page: &str, changes: &str, step: &Tag, name: &str, new: &str) -> Result<String, String> {
    if !["set", "insert", "insert-before", "insert-after"].contains(&name) {
        return Err("isn't a change that can be made to a page".into());
    }
    let place = step.attributes.iter().find_map(|(name, value)| {
        let value = changes[value.clone()].trim();
        let id = value.strip_prefix('#');
        let id = if *name == "find" { id } else { ["at", "into"].contains(name).then(|| id.unwrap_or(value)) };
        id.filter(|id| !id.is_empty()).map(|id| (*name, id))
    });
    let (by, id) = place.ok_or("doesn't say where: at=\"...\", with the id of an element")?;
    let tag = with_id(page, id).ok_or_else(|| format!("finds no element with the id {id}"))?;
    let put = |at: Range<usize>, new: &str| [&page[..at.start], new, &page[at.end..]].concat();
    let end = || match tag.kind {
        Kind::Whole => Ok(None),
        _ => closing(page, &tag).map(Some).ok_or_else(|| format!("needs the end of {id}, which isn't closed")),
    };
    Ok(match name {
        "set" => {
            let new = step.attributes.iter().filter(|(name, _)| *name != by);
            with_attributes(page, &tag, new.map(|(name, value)| (*name, &changes[value.start..value.end])))
        }
        "insert-before" => put(tag.at.start..tag.at.start, new),
        "insert-after" => {
            let at = end()?.map_or(tag.at.end, |end| end.at.end);
            put(at..at, new)
        }
        _ => match end()? {
            Some(end) => put(end.at.start..end.at.start, new),
            None => put(tag.at.end - 2..tag.at.end, &format!(">{new}</{}>", tag.name)),
        },
    })
}

/// `page` with these attributes in its tag `tag`.
fn with_attributes<'a>(page: &str, tag: &Tag, new: impl Iterator<Item = (&'a str, &'a str)>) -> String {
    let (mut cuts, mut added) = (Vec::new(), String::new());
    for (name, value) in new {
        let quote = if value.contains('"') { "'" } else { "\"" };
        match tag.attributes.iter().find(|(known, _)| *known == name) {
            Some((_, old)) => {
                // (with its quotes, as the new value may have the same in it)
                let before = page[..old.start].ends_with(['"', '\'']);
                let at = old.start - usize::from(before)..old.end + usize::from(before);
                let sign = if old.is_empty() && !before { "=" } else { "" };
                cuts.push((at, format!("{sign}{quote}{value}{quote}")));
            }
            None => added.extend([" ", name, "=", quote, value, quote]),
        }
    }
    // (as in DMM: behind its id)
    let id = tag.attributes.iter().find(|(name, _)| *name == "id").map_or(tag.at.start, |(_, id)| id.end);
    let at = id + usize::from(page[id..].starts_with(['"', '\'']));
    cuts.push((at..at, added));
    cuts.sort_by_key(|(at, _)| std::cmp::Reverse(at.start));
    let mut page = page.to_owned();
    for (at, new) in cuts {
        page.replace_range(at, &new);
    }
    page
}

/// The page as a document, to compare: an element for each id, with its attributes.
pub fn page_doc(page: &str) -> Doc {
    let mut doc = Doc::default();
    let mut known = std::collections::HashSet::new();
    for tag in tags(page) {
        let mut all: Vec<(String, String)> =
            tag.attributes.iter().map(|(name, value)| ((*name).to_owned(), page[value.clone()].to_owned())).collect();
        let Some(id) = all.iter().position(|(name, _)| name == "id") else { continue };
        let (_, id) = all.remove(id);
        if known.insert(id.clone()) {
            all.insert(0, ("Name".to_owned(), format!("#{id}")));
            doc.push(TOP, RULE, all, String::new());
        }
    }
    doc
}

#[cfg(test)]
mod tests {
    use super::*;

    /// What DMM 5.6.5 made of such a page (`testing/data/dmm-probes/h5.py`), but for the comment.
    #[test]
    fn a_page_is_changed_where_its_patch_says() {
        let page = "<html>\r\n<!-- <div id=\"Top\"></div> -->\r\n<style>a > b { x: '<div id=\"Top\">' }</style>\r\n\
                    <div id=\"Top\" css=\"real\"></div>\r\n<div id=\"Twice\" css=\"1\"></div><div id=\"Twice\"></div>\r\n\
                    <div css='old' id='Single'>a > b<br><div>x</div></div>\r\n\
                    <div id=\"Nest\"><div><widget></></div><p>t</p></div>\r\n<div id=\"Whole\"/>\r\n</html>\r\n";
        let made = |changes: &str| {
            let mut notes = Vec::new();
            let made = patch(page, changes, &mut notes);
            (made, notes)
        };
        for (changes, from, to) in [
            (r#"<set at="Top" css="new" more="a&amp;b"/>"#, r#"Top" css="real""#, r#"Top" css="new""#),
            (r#"<insert into="Twice"><i/></insert>"#, r#"css="1"></div>"#, r#"css="1"><i/></div>"#),
            (r##"<set at="#Single" css='say "x"'/>"##, "css='old'", "css='say \"x\"'"),
            (r#"<insert at="Single"> <i/> t </insert>"#, "<div>x</div>", "<div>x</div><i/> t"),
            (r##"<insert find="#Nest"><i/></insert>"##, "<p>t</p>", "<p>t</p><i/>"),
            (r#"<insert-after into="Nest"><i/></insert-after>"#, "<p>t</p></div>", "<p>t</p></div><i/>"),
            (r#"<insert-before at="Nest"><i/></insert-before>"#, r#"<div id="Nest">"#, r#"<i/><div id="Nest">"#),
            (r#"<INSERT INTO="x" into="Whole"><i/></INSERT>"#, r#"<div id="Whole"/>"#, r#"<div id="Whole"><i/></div>"#),
            (r#"<insert-after at="Whole"><i/></insert-after>"#, r#""Whole"/>"#, r#""Whole"/><i/>"#),
        ] {
            let more = "\"Top\" more=\"a&amp;b\" css=\"new\"";
            let expected = page.replacen(from, to, 1).replacen("\"Top\" css=\"new\"", more, 1);
            for changes in [format!("<xml-patch>\n<!-- {changes} -->{changes}</xml-patch>"), changes.to_owned()] {
                assert_eq!(made(&changes), (expected.clone(), vec![]), "{changes}");
            }
        }
        let (both, _) = made(r#"<insert into="Nest"><b id="New"/></insert><insert-after at="New"><i/></insert-after>"#);
        assert!(both.contains(r#"<p>t</p><b id="New"/><i/></div>"#), "one can go by what one before it added");
    }

    #[test]
    fn what_doesnt_fit_a_page_is_told_and_the_rest_made() {
        let page = "<div id=\"A\"><div id=\"Open\"></body>";
        for (changes, note) in [
            ("<insert into=\"B\"/>", "<insert> finds no element with the id B"),
            ("<insert into=\"Open\"/>", "<insert> needs the end of Open, which isn't closed"),
            ("<delete at=\"A\"/>", "<delete> isn't a change that can be made to a page"),
            ("<set find=\"div\" css=\"x\"/>", "<set> doesn't say where: at=\"...\", with the id of an element"),
            ("<insert into=\"A\">", "<insert> isn't closed"),
        ] {
            let mut notes = Vec::new();
            assert_eq!(
                patch(page, &format!("<xml-patch><set at=\"A\" b=\"\"/>{changes}"), &mut notes),
                page.replacen("\"A\"", "\"A\" b=\"\"", 1)
            );
            assert_eq!(notes, [format!("1 of its 2 changes don't fit the game's page (the first: {note})")]);
        }
        let mut notes = Vec::new();
        assert_eq!(patch(page, "", &mut notes), page);
        assert_eq!(notes, ["it has no changes for a page"]);
        for odd in ["<", "<a", "<a b", "<a b=", "<a b=\"", "<!--", "<a é", "</", "<a id=\"A\"é/>"] {
            patch(odd, "<insert into=\"A\"><i/></insert>", &mut Vec::new());
            patch(page, odd, &mut Vec::new());
        }
    }
}
