//! The game's XML, read as the game reads it: several elements can stand at its top, and a closing tag closes the open
//! element whatever it says (`</>`, or another name). Comments and declarations are dropped; attribute values stay as
//! written (`&amp;` and all).

use std::fmt::Write as _;

/// An element's number in its [`Doc`].
pub type Id = usize;

/// An element.
#[derive(Debug, Clone, Default)]
struct Element {
    name: String,
    attributes: Vec<(String, String)>,
    text: String,
    children: Vec<Id>,
    parent: Option<Id>,
}

/// A document. Elements taken out of it keep their number and are in no list any more.
#[derive(Debug, Clone)]
pub struct Doc {
    elements: Vec<Element>,
    /// What its comments say, lower case, when only that tells what is taken out on purpose ([`Doc::lacks_by_comment`]).
    comments: Option<String>,
}

impl Default for Doc {
    fn default() -> Self {
        Self { elements: vec![Element::default()], comments: None }
    }
}

/// The document itself: its children are the elements at the top.
pub const TOP: Id = 0;

/// What says how many elements a list has.
pub const COUNT: &str = "Count";

/// How deep elements may be in one another: they are copied and written by going into each, and a mod's file made of
/// thousands would end the program.
const DEEPEST: usize = 500;

impl Doc {
    /// Reads `bytes`; what is wrong with them when they aren't XML.
    pub fn parse(bytes: &[u8]) -> Result<Self, String> {
        let text = std::str::from_utf8(bytes).map_err(|_| "it isn't UTF-8 text")?;
        let mut rest = text.trim_start_matches('\u{feff}');
        let mut doc = Self::default();
        let (mut open, mut depth) = (TOP, 0_usize);
        while let Some(at) = rest.find('<') {
            doc.add_text(open, &rest[..at]);
            rest = &rest[at + 1..];
            let skip = |from: &'static str, to: &str| {
                rest.strip_prefix(from).map(|r| r.split_once(to).ok_or_else(|| format!("a <{from} without its {to}")))
            };
            if let Some(cdata) = skip("![CDATA[", "]]>") {
                let (text, after) = cdata?;
                doc.add_text(open, &format!("<![CDATA[{text}]]>"));
                rest = after;
            } else if let Some(dropped) =
                skip("!--", "-->").or_else(|| skip("?", "?>")).or_else(|| skip("!", ">")).or_else(|| skip("/", ">"))
            {
                if rest.starts_with('/') {
                    open = doc.elements[open].parent.ok_or("a closing tag with nothing open")?;
                    depth = depth.saturating_sub(1);
                }
                rest = dropped?.1;
            } else {
                let (element, closed, after) = tag(rest)?;
                let id = doc.add(Element { parent: Some(open), ..element });
                doc.elements[open].children.push(id);
                if !closed {
                    (open, depth) = (id, depth + 1);
                    if depth > DEEPEST {
                        return Err(format!("its elements are more than {DEEPEST} deep in one another"));
                    }
                }
                rest = after;
            }
        }
        doc.add_text(open, rest);
        match open {
            TOP => Ok(doc),
            _ => Err(format!("<{}> isn't closed", doc.name(open))),
        }
    }

    /// Takes this document, read from `bytes`, for a copy of a file the game adds to with its updates: what it lacks may only be
    /// newer than it, and is taken out on purpose where a comment still has it.
    pub fn lacks_by_comment(&mut self, bytes: &[u8]) {
        let text = String::from_utf8_lossy(bytes);
        let comments = text.split("<!--").skip(1).filter_map(|rest| rest.split_once("-->"));
        self.comments = Some(comments.map(|(comment, _)| comment.to_lowercase() + "\n").collect());
    }

    /// Whether an element called `name` (lower case) that isn't in it is taken out on purpose.
    pub fn takes_out(&self, name: &str) -> bool {
        self.comments.as_ref().is_none_or(|said| ['"', '\''].iter().any(|q| said.contains(&format!("{q}{name}{q}"))))
    }

    fn add(&mut self, element: Element) -> Id {
        self.elements.push(element);
        self.elements.len() - 1
    }

    /// Puts a new element at the end of `parent`'s.
    pub fn push(&mut self, parent: Id, name: &str, attributes: Vec<(String, String)>, text: String) -> Id {
        let id =
            self.add(Element { name: name.to_owned(), attributes, text, children: Vec::new(), parent: Some(parent) });
        self.elements[parent].children.push(id);
        id
    }

    fn add_text(&mut self, to: Id, text: &str) {
        self.elements[to].text.push_str(text.trim());
    }

    /// The document as text: an element per line, indented with tabs.
    pub fn write(&self) -> String {
        let mut out = String::new();
        for &child in self.children(TOP) {
            self.write_element(child, 0, &mut out);
        }
        out
    }

    fn write_element(&self, id: Id, depth: usize, out: &mut String) {
        let element = &self.elements[id];
        let indent = "\t".repeat(depth);
        let _ = write!(out, "{indent}<{}", element.name); // (writing to a String can't fail)
        for (name, value) in &element.attributes {
            let quote = if value.contains('"') { '\'' } else { '"' };
            let _ = write!(out, " {name}={quote}{value}{quote}");
        }
        if element.children.is_empty() && element.text.is_empty() {
            out.push_str("/>\n");
            return;
        }
        let _ = write!(out, ">{}", element.text);
        if !element.children.is_empty() {
            out.push('\n');
            for &child in &element.children {
                self.write_element(child, depth + 1, out);
            }
            out.push_str(&indent);
        }
        let _ = writeln!(out, "</{}>", element.name);
    }

    /// Its tag.
    pub fn name(&self, id: Id) -> &str {
        &self.elements[id].name
    }

    /// The text in it.
    pub fn text(&self, id: Id) -> &str {
        &self.elements[id].text
    }

    /// Changes the text in it.
    pub fn set_text(&mut self, id: Id, text: &str) {
        text.clone_into(&mut self.elements[id].text);
    }

    /// The elements directly in it.
    pub fn children(&self, id: Id) -> &[Id] {
        &self.elements[id].children
    }

    /// Puts the elements directly in it in another order (the same ones).
    pub fn reorder(&mut self, id: Id, children: Vec<Id>) {
        debug_assert_eq!(children.len(), self.elements[id].children.len());
        self.elements[id].children = children;
    }

    /// The element it is directly in.
    pub fn parent(&self, id: Id) -> Option<Id> {
        self.elements[id].parent
    }

    /// Its attributes, as written.
    pub fn attributes(&self, id: Id) -> &[(String, String)] {
        &self.elements[id].attributes
    }

    /// Its attribute `name`.
    pub fn attribute(&self, id: Id, name: &str) -> Option<&str> {
        self.attributes(id).iter().find(|(n, _)| n == name).map(|(_, v)| v.as_str())
    }

    /// Sets its attribute `name`.
    pub fn set(&mut self, id: Id, name: &str, value: &str) {
        let attributes = &mut self.elements[id].attributes;
        match attributes.iter_mut().find(|(n, _)| n == name) {
            Some((_, v)) => value.clone_into(v),
            None => attributes.push((name.to_owned(), value.to_owned())),
        }
    }

    /// Takes its attribute `name` away.
    pub fn unset(&mut self, id: Id, name: &str) {
        self.elements[id].attributes.retain(|(n, _)| n != name);
    }

    /// Takes it out of the document.
    pub fn remove(&mut self, id: Id) {
        if let Some(parent) = self.elements[id].parent.take() {
            self.elements[parent].children.retain(|&c| c != id);
        }
    }

    /// Puts a copy of `from`'s element `id` into `parent`, as its child number `at` (at the end when there are fewer).
    pub fn insert(&mut self, parent: Id, at: usize, from: &Self, id: Id) -> Id {
        let source = &from.elements[id];
        let copy = self.add(Element { children: Vec::new(), parent: Some(parent), ..source.clone() });
        for (i, &child) in source.children.iter().enumerate() {
            self.insert(copy, i, from, child);
        }
        let children = &mut self.elements[parent].children;
        children.insert(at.min(children.len()), copy);
        copy
    }

    /// [`insert`](Self::insert) at the end.
    pub fn append(&mut self, parent: Id, from: &Self, id: Id) -> Id {
        self.insert(parent, usize::MAX, from, id)
    }

    /// Whether its `Count` says how many elements are in it: it is called a list, or both are the same. (Render passes and
    /// trees have a `Count` of other things. Of the game's lists of sockets a third say a wrong number.)
    pub fn is_counted(&self, id: Id) -> bool {
        let count = self.attribute(id, COUNT).and_then(|count| count.parse::<usize>().ok());
        count.is_some_and(|count| self.name(id).ends_with("List") || count > 0 && count == self.children(id).len())
    }

    /// Puts the real number into each list that has another length, or says another, than in `before`, which this document was
    /// made from, and into those that aren't from it (a list just as `before` has one stays as it is).
    pub fn recount(&mut self, before: &Self) {
        for id in before.all(TOP).filter(|&id| before.is_counted(id)) {
            let len = self.children(id).len();
            let is_other = self.attribute(id, COUNT).is_some_and(|count| Some(count) != before.attribute(id, COUNT));
            if self.attribute(id, COUNT).is_some() && (is_other || len != before.children(id).len()) {
                self.set(id, COUNT, &len.to_string());
            }
        }
        let is_new = |&id: &Id| id >= before.elements.len() && self.is_counted(id);
        let is_from_before = |id: Id| before.all(TOP).any(|old| before.same(old, self, id));
        let new: Vec<Id> = self.all(TOP).filter(is_new).filter(|&id| !is_from_before(id)).collect();
        for id in new {
            self.set(id, COUNT, &self.children(id).len().to_string());
        }
    }

    /// Where it stands among its parent's children.
    pub fn place(&self, id: Id) -> Option<(Id, usize)> {
        let parent = self.parent(id)?;
        Some((parent, self.children(parent).iter().position(|&c| c == id)?))
    }

    /// It and every element in it, in the document's order.
    pub fn all(&self, id: Id) -> impl Iterator<Item = Id> + '_ {
        let mut next = vec![id];
        std::iter::from_fn(move || {
            let id = next.pop()?;
            next.extend(self.children(id).iter().rev());
            Some(id)
        })
    }

    /// Whether it says the same as `other`'s element `id` (attributes in any order).
    pub fn same(&self, own: Id, other: &Self, id: Id) -> bool {
        let (a, b) = (&self.elements[own], &other.elements[id]);
        a.name == b.name
            && a.text == b.text
            && a.attributes.len() == b.attributes.len()
            && a.children.len() == b.children.len()
            && a.attributes.iter().all(|(n, v)| other.attribute(id, n) == Some(v))
            && a.children.iter().zip(&b.children).all(|(&a, &b)| self.same(a, other, b))
    }

    /// The elements an `XPath` names, in the document's order. None: it uses more of `XPath` than is known here (steps
    /// `/` and `//` to a tag or `*`; conditions `[2]`, `[last()]`, `[@a]`, `[@a='v']`, `[@a!='v']`,
    /// `[contains(@a,'v')]`, `[starts-with(@a,'v')]`, `[tag]`, and several with `and`).
    pub fn select(&self, path: &str) -> Option<Vec<Id>> {
        let mut rest = path.trim();
        let mut found = vec![TOP];
        while !rest.is_empty() {
            if let Some(deep) = rest.strip_prefix("//") {
                rest = deep;
                found = found.iter().flat_map(|&id| self.all(id)).collect();
            } else {
                rest = rest.strip_prefix('/').unwrap_or(rest);
            }
            let end = outside_quotes(rest, |c| c == '/').unwrap_or(rest.len());
            let (step, after) = rest.split_at(end);
            rest = after;
            let (name, mut conditions) = step.split_at(step.find('[').unwrap_or(step.len()));
            let name = name.trim();
            if name.is_empty()
                || name.starts_with('.')
                || !(name == "*" || name.chars().all(|c| c.is_alphanumeric() || "_-.:".contains(c)))
            {
                return None;
            }
            let of = |id: &Id| {
                let named = self.children(*id).iter().copied().filter(|&c| name == "*" || self.name(c) == name);
                named.collect::<Vec<_>>()
            };
            let mut groups: Vec<Vec<Id>> = found.iter().map(of).collect();
            while let Some(inside) = conditions.trim_start().strip_prefix('[') {
                let end = outside_quotes(inside, |c| c == ']')?;
                for group in &mut groups {
                    *group = self.that_fit(group, &inside[..end])?;
                }
                conditions = &inside[end + 1..];
            }
            if !conditions.trim().is_empty() {
                return None;
            }
            found = groups.concat();
            found.sort_unstable(); // (an element named twice: once)
            found.dedup();
        }
        let order: Vec<Id> = self.all(TOP).filter(|id| found.binary_search(id).is_ok()).collect();
        (path.trim() != "").then_some(order)
    }

    /// Those of `group` (children of one element) a condition of an `XPath` step lets through.
    fn that_fit(&self, group: &[Id], condition: &str) -> Option<Vec<Id>> {
        let mut fit = group.to_vec();
        let mut rest = condition.trim();
        while !rest.is_empty() {
            let (one, after) = match find_outside_quotes(rest, " and ") {
                Some(at) => (&rest[..at], &rest[at + 5..]),
                None => (rest, ""),
            };
            rest = after;
            let one = one.trim();
            let call =
                |name: &str| one.strip_prefix(name)?.trim().strip_prefix('(')?.strip_suffix(')')?.split_once(',');
            let attribute = |name: &str| name.trim().strip_prefix('@').map(|n| n.trim().to_owned());
            let value = |text: &str| {
                let text = text.trim();
                let quote = text.chars().next().filter(|q| ['\'', '"'].contains(q))?;
                text[1..].strip_suffix(quote).filter(|t| !t.contains(quote)).map(str::to_owned)
            };
            if let Ok(number) = one.parse::<usize>() {
                fit = fit.get(number.checked_sub(1)?).copied().into_iter().collect();
            } else if one == "last()" {
                fit = fit.last().copied().into_iter().collect();
            } else if let Some((name, part)) = call("contains") {
                let (name, part) = (attribute(name)?, value(part)?);
                fit.retain(|&id| self.attribute(id, &name).is_some_and(|v| v.contains(&part)));
            } else if let Some((name, start)) = call("starts-with") {
                let (name, start) = (attribute(name)?, value(start)?);
                fit.retain(|&id| self.attribute(id, &name).is_some_and(|v| v.starts_with(&start)));
            } else if let Some((name, wanted)) = one.split_once("!=") {
                let (name, wanted) = (attribute(name)?, value(wanted)?);
                fit.retain(|&id| self.attribute(id, &name).is_some_and(|v| v != wanted));
            } else if let Some((name, wanted)) = one.split_once('=') {
                let (name, wanted) = (attribute(name)?, value(wanted)?);
                fit.retain(|&id| self.attribute(id, &name) == Some(&wanted));
            } else if one.contains(['(', ')', '|', '<', '>', ' ', '/']) {
                return None;
            } else if let Some(name) = attribute(one) {
                fit.retain(|&id| self.attribute(id, &name).is_some());
            } else {
                fit.retain(|&id| self.children(id).iter().any(|&c| self.name(c) == one));
            }
        }
        Some(fit)
    }
}

/// An attribute value as it reads: XML's five names for signs put back.
pub fn plain(value: &str) -> String {
    [("&quot;", "\""), ("&apos;", "'"), ("&lt;", "<"), ("&gt;", ">"), ("&amp;", "&")]
        .iter()
        .fold(value.to_owned(), |text, (name, sign)| text.replace(name, sign))
}

/// An element's tag from after its `<`: the element, whether the tag closes it too, and what follows.
fn tag(text: &str) -> Result<(Element, bool, &str), String> {
    let is_name = |c: char| c.is_alphanumeric() || "_-.:".contains(c);
    let name_of = |text: &str| text.find(|c| !is_name(c)).unwrap_or(text.len());
    let (name, mut rest) = text.split_at(name_of(text));
    if name.is_empty() {
        return Err("a < that opens no tag".into());
    }
    let mut element = Element { name: name.to_owned(), ..Element::default() };
    loop {
        rest = rest.trim_start();
        if let Some(after) = rest.strip_prefix('>') {
            return Ok((element, false, after));
        }
        if let Some(after) = rest.strip_prefix("/>") {
            return Ok((element, true, after));
        }
        let wrong = || format!("a tag <{name}> that isn't written as XML");
        let (attribute, after) = rest.split_at(name_of(rest));
        let after = after.trim_start().strip_prefix('=').ok_or_else(wrong)?.trim_start();
        let quote = after.chars().next().filter(|q| ['\'', '"'].contains(q)).ok_or_else(wrong)?;
        let (value, after) = after[1..].split_once(quote).ok_or_else(wrong)?;
        if attribute.is_empty() {
            return Err(wrong());
        }
        element.attributes.push((attribute.to_owned(), value.to_owned()));
        rest = after;
    }
}

/// Where the first sign `is` picks stands in `text`, outside quotes and `[...]`s opened in it.
fn outside_quotes(text: &str, is: impl Fn(char) -> bool) -> Option<usize> {
    let (mut quote, mut depth) = (None, 0);
    for (at, c) in text.char_indices() {
        match quote {
            Some(q) if q == c => quote = None,
            None if depth == 0 && is(c) => return Some(at),
            None if c == '\'' || c == '"' => quote = Some(c),
            None if c == '[' => depth += 1,
            None if c == ']' => depth -= 1,
            _ => {}
        }
    }
    None
}

/// Where `part` (it starts with a space) stands in `text` outside quotes.
fn find_outside_quotes(text: &str, part: &str) -> Option<usize> {
    text.match_indices(part).map(|(at, _)| at).find(|&at| {
        let before = &text[..at];
        let open = |q: char| before.matches(q).count() % 2 == 1;
        !open('\'') && !open('"')
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reads_the_games_xml_and_writes_it_tidily() {
        let text = "\u{feff}<?xml version=\"1.0\"?>\r\n<!-- a <b> -->\n<A x='1'  y=\"a &amp; 'b'\"><B>text</>\n<C/>\
                    </Other>\n<D z='say \"hi\"'></D>";
        let doc = Doc::parse(text.as_bytes()).unwrap();
        let written = "<A x=\"1\" y=\"a &amp; 'b'\">\n\t<B>text</B>\n\t<C/>\n</A>\n<D z='say \"hi\"'/>\n";
        assert_eq!(doc.write(), written);
        assert_eq!(Doc::parse(written.as_bytes()).unwrap().write(), written);
        for (wrong, why) in
            [("<a>", "isn't closed"), ("<a></a></a>", "nothing open"), ("<a b>", "<a>"), ("a < b", "opens no tag")]
        {
            let error = Doc::parse(wrong.as_bytes()).unwrap_err();
            assert!(error.contains(why), "{error}");
        }
        assert!(Doc::parse(b"\xFF\xFE").is_err());
    }

    #[test]
    fn refuses_elements_nested_without_end() {
        let nested = |deep: usize| Doc::parse(format!("{}{}", "<a>".repeat(deep), "</>".repeat(deep)).as_bytes());
        assert!(nested(DEEPEST).is_ok());
        assert!(nested(DEEPEST + 1).is_err_and(|e| e.contains("deep")));
        let beside = "<a><b></b></a>".repeat(DEEPEST);
        assert!(Doc::parse(beside.as_bytes()).is_ok(), "many, but not in one another");
    }

    #[test]
    fn selects_by_xpath() {
        let text = "<r><g n='1'><i k='a/b' s='x'/><i k='b'/></g><g n='2'><i k='c' s='xy'/><j/></g></r>";
        let doc = Doc::parse(text.as_bytes()).unwrap();
        let found = |path: &str| {
            let ids = doc.select(path)?;
            Some(ids.iter().map(|&id| doc.attribute(id, "k").unwrap_or(doc.name(id))).collect::<Vec<_>>().join(" "))
        };
        for (path, names) in [
            ("//i", "a/b b c"),
            ("/r/g/i[1]", "a/b c"),
            ("//g[@n='2']/i", "c"),
            ("//i[@k='a/b']", "a/b"),
            ("//i[@s and @k=\"c\"]", "c"),
            ("//i[starts-with(@s, 'x')][last()]", "a/b c"),
            ("//i[contains(@s,'y')]", "c"),
            ("//g[j]/*", "c j"),
            ("//i[@s!='x']", "c"),
            ("//nothing", ""),
        ] {
            assert_eq!(found(path).as_deref(), Some(names), "{path}");
        }
        for path in ["//i[@k='a' or @k='b']", "//i/@k", "//i[not(@s)]", "", "//i/.."] {
            assert_eq!(found(path), None, "{path}");
        }
    }

    #[test]
    fn a_list_says_how_many_it_has() {
        let doc = |text: &str| Doc::parse(text.as_bytes()).unwrap();
        // (a list with a wrong number, one of another name with the right one, and a number of other things)
        let game =
            doc("<T><SList Count='7'><s/><s/></SList><Bones Count='1'><b/></Bones><Pass Count='4'><p/></Pass></T>");
        let mut made = game.clone();
        made.recount(&game);
        assert!(made.same(TOP, &game, TOP), "nothing changed");
        let lists = made.children(made.children(TOP)[0]).to_vec();
        for &list in &lists {
            made.push(list, "new", Vec::new(), String::new());
        }
        made.recount(&game);
        let counts: Vec<_> = lists.iter().map(|&list| made.attribute(list, COUNT).unwrap()).collect();
        assert_eq!(counts, ["3", "2", "4"]);
    }
}
