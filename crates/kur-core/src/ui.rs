//! Page markup: how the AI designs an app's interface.
//!
//! Kur ships building blocks (layout, text, data, inputs, charts, motion, links),
//! not layouts. A page's `ui` is HTML-like markup that composes them:
//!
//! ```text
//! <stack gap="lg">
//!   <heading>Clients</heading>
//!   <each from="client" where="status = active" as="c">
//!     <card go="client?id={c.id}" hover="lift"><text>{c.full_name}</text></card>
//!   </each>
//! </stack>
//! ```
//!
//! This module parses that markup (a small, forgiving parser: no XML strictness),
//! checks every block, attribute, data binding and link against the manifest,
//! and compiles it to a JSON tree the renderer draws.

use crate::manifest::*;
use serde::Serialize;
use serde_json::{json, Map, Value as Json};
use std::collections::BTreeMap;

// ---------------------------------------------------------------- tree

#[derive(Debug, Clone, PartialEq)]
pub enum Node {
    El(El),
    Text(String),
}

#[derive(Debug, Clone, PartialEq)]
pub struct El {
    pub tag: String,
    pub attrs: BTreeMap<String, String>,
    pub children: Vec<Node>,
    pub line: usize,
}

impl El {
    pub fn attr(&self, k: &str) -> Option<&str> {
        self.attrs.get(k).map(String::as_str)
    }
}

// ---------------------------------------------------------------- catalog

/// Attributes every block accepts: spacing, look, motion.
pub const STYLE_ATTRS: &[&str] = &[
    "gap", "pad", "align", "justify", "wrap", "width", "grow", "surface", "tone", "radius", "sticky", "hide", "center",
    "enter", "hover", "delay", "id",
];
/// Interaction ("linking") attributes every block accepts.
pub const ACT_ATTRS: &[&str] = &[
    "go", "open", "back", "close", "run", "record", "confirm", "set", "new", "preset", "edit", "delete", "inspect",
];

pub struct Spec {
    pub tag: &'static str,
    pub attrs: &'static [&'static str],
    pub required: &'static [&'static str],
    /// Has no children (may be written without a closing tag).
    pub leaf: bool,
    pub about: &'static str,
}

macro_rules! spec {
    ($tag:literal, [$($a:literal),*], [$($r:literal),*], $leaf:literal, $about:literal) => {
        Spec { tag: $tag, attrs: &[$($a),*], required: &[$($r),*], leaf: $leaf, about: $about }
    };
}

pub const CATALOG: &[Spec] = &[
    // layout
    spec!("stack", ["background"], [], false, "vertical flow"),
    spec!("row", ["background"], [], false, "horizontal flow; wraps on small screens"),
    spec!("grid", ["cols", "min"], [], false, "responsive grid; cols=2..6 or min=sm|md|lg card width"),
    spec!("split", ["side", "size"], [], false, "two panes: first child is the side pane (side=left|right, size=sm|md|lg); stacks on phones"),
    spec!("card", ["background"], [], false, "surface with padding"),
    spec!("section", ["title", "subtitle"], [], false, "titled group"),
    spec!("tabs", ["bind"], [], false, "tab strip; children are <tab>"),
    spec!("tab", ["label", "icon"], ["label"], false, "one tab's content"),
    spec!("spacer", [], [], true, "pushes siblings apart"),
    spec!("divider", ["label"], [], true, "line"),
    spec!("slot", [], [], true, "in a layout page: where the inner page goes"),
    // navigation
    spec!("nav", ["variant"], [], false, "group of <link>; variant=sidebar|tabs|pills|bar|list"),
    spec!("link", ["icon", "label"], [], false, "navigation item; active when its target page is open"),
    // content
    spec!("heading", ["level", "size"], [], false, "title text; level=1..4"),
    spec!("text", ["size", "weight", "muted", "mono", "clamp", "italic"], [], false, "text; size=xs|sm|md|lg|xl|2xl|3xl"),
    spec!("badge", [], [], false, "small pill; tone colors it"),
    spec!("icon", ["name", "size"], ["name"], true, "icon by name"),
    spec!("image", ["src", "fit", "ratio", "alt"], ["src"], true, "picture from a URL"),
    spec!("avatar", ["name", "src", "size"], [], true, "round initials or photo"),
    spec!("stat", ["label", "value", "from", "where", "agg", "format", "icon", "hint"], ["label"], true, "big number with label; value=... or from+agg"),
    spec!("chart", ["kind", "from", "where", "group", "agg", "height", "label"], ["from", "group"], true, "kind=bar|line|donut over grouped data"),
    spec!("progress", ["value", "max", "label"], ["value"], true, "progress bar"),
    spec!("empty", ["icon", "text"], [], false, "friendly empty state"),
    spec!("fields", ["of", "only", "skip"], ["of"], true, "label/value list of a record in scope"),
    // data
    spec!("each", ["from", "where", "sort", "limit", "as", "group", "agg", "empty"], ["from"], false, "repeat children for each record (or each group)"),
    spec!("table", ["from", "where", "sort", "limit", "as", "columns", "empty"], ["from"], true, "sortable table; link attrs apply per row"),
    spec!("board", ["from", "where", "sort", "group", "as", "empty"], ["from", "group"], false, "kanban by an enum field; children = card template; drag to move"),
    spec!("calendar", ["from", "where", "date", "as", "title"], ["from", "date"], false, "month calendar; children = event template (optional)"),
    spec!("record", ["from", "id", "as", "empty"], ["from", "id"], false, "load one record into scope"),
    spec!("if", ["test"], ["test"], false, "render children only when test holds"),
    // input
    spec!("form", ["entity", "id", "then", "submit", "preset"], ["entity"], false, "create/edit form; children <field> (default: all fields)"),
    spec!("field", ["name", "label", "placeholder"], ["name"], true, "one input inside <form>"),
    spec!("input", ["bind", "type", "placeholder", "label"], ["bind"], true, "free input bound to state"),
    spec!("search", ["bind", "placeholder"], ["bind"], true, "search box bound to state"),
    spec!("select", ["bind", "options", "label", "placeholder"], ["bind", "options"], true, "dropdown bound to state; options=\"a,b\" or entity.field"),
    spec!("button", ["label", "variant", "icon", "size"], [], false, "button; variant=primary|soft|ghost|danger"),
];

pub fn spec(tag: &str) -> Option<&'static Spec> {
    CATALOG.iter().find(|s| s.tag == tag)
}

pub const FILTERS: &[&str] = &["money", "number", "percent", "date", "datetime", "time", "ago", "upper", "lower", "default"];
pub const ICONS: &[&str] = &[
    "home", "users", "user", "calendar", "box", "chart", "file", "card", "star", "list", "truck", "plus", "search", "check",
    "clock", "bell", "settings", "phone", "mail", "map", "tag", "cart", "cash", "heart", "bolt", "book", "briefcase",
    "flag", "image", "chat", "arrow", "back", "edit", "trash", "filter", "globe", "lock", "sparkle",
];

// ---------------------------------------------------------------- parser

const ENTITIES: &[(&str, &str)] = &[("&lt;", "<"), ("&gt;", ">"), ("&quot;", "\""), ("&#39;", "'"), ("&apos;", "'"), ("&nbsp;", "\u{a0}"), ("&amp;", "&")];

fn decode(s: &str) -> String {
    if !s.contains('&') {
        return s.to_string();
    }
    let mut out = s.to_string();
    for (e, c) in ENTITIES {
        out = out.replace(e, c);
    }
    out
}

/// Parse page markup. Forgiving: unquoted and boolean attributes are fine,
/// `<` and `&` may appear in attribute values and text, leaf blocks need no
/// closing tag. Errors carry line numbers.
pub fn parse(src: &str) -> Result<Vec<Node>, String> {
    let b = src.as_bytes();
    let mut i = 0;
    let mut line = 1;
    // stack of open elements
    let mut stack: Vec<El> = vec![El { tag: "#root".into(), attrs: BTreeMap::new(), children: vec![], line: 0 }];
    let mut text = String::new();

    fn flush_text(text: &mut String, stack: &mut [El]) {
        let t = text.split_whitespace().collect::<Vec<_>>().join(" ");
        if !t.is_empty() {
            let leading = text.starts_with(char::is_whitespace);
            let trailing = text.ends_with(char::is_whitespace);
            let t = format!("{}{}{}", if leading { " " } else { "" }, t, if trailing { " " } else { "" });
            stack.last_mut().unwrap().children.push(Node::Text(decode(&t)));
        }
        text.clear();
    }

    while i < b.len() {
        let c = b[i];
        if c == b'<' {
            let next = b.get(i + 1).copied().unwrap_or(b' ');
            if src[i..].starts_with("<!--") {
                let end = src[i..].find("-->").ok_or(format!("line {line}: comment never closed"))?;
                line += src[i..i + end].matches('\n').count();
                i += end + 3;
                continue;
            }
            if next == b'/' {
                flush_text(&mut text, &mut stack);
                let end = src[i..].find('>').ok_or(format!("line {line}: `</` without `>`"))? + i;
                let name = src[i + 2..end].trim().to_string();
                // Close implicitly-open leaf blocks first.
                while stack.len() > 1 && stack.last().unwrap().tag != name && spec(&stack.last().unwrap().tag).is_some_and(|s| s.leaf) {
                    let el = stack.pop().unwrap();
                    stack.last_mut().unwrap().children.push(Node::El(el));
                }
                let top = stack.last().unwrap();
                if top.tag != name {
                    return Err(if top.tag == "#root" {
                        format!("line {line}: `</{name}>` closes nothing")
                    } else {
                        format!("line {line}: expected `</{}>` (opened on line {}) but found `</{name}>`", top.tag, top.line)
                    });
                }
                let el = stack.pop().unwrap();
                stack.last_mut().unwrap().children.push(Node::El(el));
                i = end + 1;
                continue;
            }
            if next.is_ascii_alphabetic() {
                flush_text(&mut text, &mut stack);
                // A leaf block written without closing tag ends when the next tag starts.
                if stack.len() > 1 && spec(&stack.last().unwrap().tag).is_some_and(|s| s.leaf) {
                    let el = stack.pop().unwrap();
                    stack.last_mut().unwrap().children.push(Node::El(el));
                }
                let start_line = line;
                i += 1;
                let ns = i;
                while i < b.len() && (b[i].is_ascii_alphanumeric() || b[i] == b'-' || b[i] == b'_') {
                    i += 1;
                }
                let tag = src[ns..i].to_lowercase();
                let mut attrs = BTreeMap::new();
                let mut self_close = false;
                loop {
                    while i < b.len() && b[i].is_ascii_whitespace() {
                        if b[i] == b'\n' {
                            line += 1;
                        }
                        i += 1;
                    }
                    if i >= b.len() {
                        return Err(format!("line {start_line}: tag `<{tag}` never closed with `>`"));
                    }
                    if b[i] == b'>' {
                        i += 1;
                        break;
                    }
                    if b[i] == b'/' && b.get(i + 1) == Some(&b'>') {
                        self_close = true;
                        i += 2;
                        break;
                    }
                    let as_ = i;
                    while i < b.len() && !b[i].is_ascii_whitespace() && !matches!(b[i], b'=' | b'>') && !(b[i] == b'/' && b.get(i + 1) == Some(&b'>')) {
                        i += 1;
                    }
                    let name = src[as_..i].to_lowercase();
                    if name.is_empty() {
                        return Err(format!("line {line}: unexpected `{}` in `<{tag}>`", b[i] as char));
                    }
                    while i < b.len() && b[i] == b' ' {
                        i += 1;
                    }
                    let value = if b.get(i) == Some(&b'=') {
                        i += 1;
                        while i < b.len() && b[i] == b' ' {
                            i += 1;
                        }
                        match b.get(i) {
                            Some(&q) if q == b'"' || q == b'\'' => {
                                let end = src[i + 1..].find(q as char).ok_or(format!("line {line}: attribute `{name}` quote never closed"))? + i + 1;
                                let v = &src[i + 1..end];
                                line += v.matches('\n').count();
                                i = end + 1;
                                decode(v)
                            }
                            _ => {
                                let vs = i;
                                while i < b.len() && !b[i].is_ascii_whitespace() && b[i] != b'>' && !(b[i] == b'/' && b.get(i + 1) == Some(&b'>')) {
                                    i += 1;
                                }
                                decode(&src[vs..i])
                            }
                        }
                    } else {
                        "true".to_string()
                    };
                    if attrs.insert(name.clone(), value).is_some() {
                        return Err(format!("line {line}: `<{tag}>` has `{name}` twice"));
                    }
                }
                let el = El { tag, attrs, children: vec![], line: start_line };
                if self_close {
                    stack.last_mut().unwrap().children.push(Node::El(el));
                } else {
                    stack.push(el);
                }
                continue;
            }
        }
        if c == b'\n' {
            line += 1;
        }
        // push the whole UTF-8 char
        let ch = src[i..].chars().next().unwrap();
        text.push(ch);
        i += ch.len_utf8();
    }
    flush_text(&mut text, &mut stack);
    while stack.len() > 1 {
        let el = stack.pop().unwrap();
        if !spec(&el.tag).is_some_and(|s| s.leaf) {
            return Err(format!("line {}: `<{}>` is never closed", el.line, el.tag));
        }
        stack.last_mut().unwrap().children.push(Node::El(el));
    }
    Ok(stack.pop().unwrap().children)
}

// ---------------------------------------------------------------- where / bindings

#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct Cond {
    #[serde(rename = "f")]
    pub field: String,
    pub op: String,
    /// Raw value; may contain `{...}` bindings resolved at render time.
    #[serde(rename = "v")]
    pub value: String,
}

pub const OPS: &[&str] = &["!=", ">=", "<=", "=", ">", "<", "~"];

fn split_top(s: &str, sep: char) -> Vec<String> {
    let mut out = vec![];
    let (mut cur, mut depth, mut quote) = (String::new(), 0i32, None::<char>);
    for ch in s.chars() {
        match (quote, ch) {
            (Some(q), c) if c == q => {
                quote = None;
                cur.push(ch)
            }
            (Some(_), _) => cur.push(ch),
            (None, '\'' | '"') => {
                quote = Some(ch);
                cur.push(ch)
            }
            (None, '{') => {
                depth += 1;
                cur.push(ch)
            }
            (None, '}') => {
                depth -= 1;
                cur.push(ch)
            }
            (None, c) if c == sep && depth == 0 => out.push(std::mem::take(&mut cur)),
            _ => cur.push(ch),
        }
    }
    out.push(cur);
    out.into_iter().map(|x| x.trim().to_string()).filter(|x| !x.is_empty()).collect()
}

fn unquote(s: &str) -> String {
    let s = s.trim();
    if s.len() >= 2 && ((s.starts_with('\'') && s.ends_with('\'')) || (s.starts_with('"') && s.ends_with('"'))) {
        s[1..s.len() - 1].to_string()
    } else {
        s.to_string()
    }
}

/// `status = paid, amount >= 100, * ~ {state.q}` -> conditions.
/// Values: literals, `{bindings}`, `today`, `today+7`, `today-30`, `now`, `empty`, `true`/`false`.
pub fn parse_where(s: &str) -> Result<Vec<Cond>, String> {
    split_top(s, ',')
        .into_iter()
        .map(|part| {
            // earliest operator wins; at the same spot the longer one
            let mut best: Option<(usize, &str)> = None;
            for op in OPS {
                if let Some(p) = part.find(op) {
                    if best.is_none_or(|(bp, bop)| p < bp || (p == bp && op.len() > bop.len())) {
                        best = Some((p, op));
                    }
                }
            }
            let (p, op) = best.ok_or(format!("condition `{part}` has no operator (use = != > >= < <= ~)"))?;
            let field = part[..p].trim().to_string();
            let value = unquote(&part[p + op.len()..]);
            if field.is_empty() {
                return Err(format!("condition `{part}` has no field"));
            }
            Ok(Cond { field, op: op.to_string(), value })
        })
        .collect()
}

/// All `{...}` bindings in a string.
pub fn bindings(s: &str) -> Vec<String> {
    let mut out = vec![];
    let mut rest = s;
    while let Some(a) = rest.find('{') {
        match rest[a..].find('}') {
            Some(b) => {
                out.push(rest[a + 1..a + b].trim().to_string());
                rest = &rest[a + b + 1..];
            }
            None => break,
        }
    }
    out
}

// ---------------------------------------------------------------- validation

#[derive(Clone, Debug)]
enum Bound {
    Record(String),
    Group,
}

struct Checker<'a> {
    m: &'a Manifest,
    page: &'a Page,
    is_layout: bool,
    errs: Vec<String>,
    scope: Vec<(String, Bound)>,
}

fn entity_fields_list(e: &Entity) -> String {
    let mut v: Vec<&str> = vec!["id", "created_at"];
    v.extend(e.fields.iter().map(|f| f.name.as_str()));
    v.join(", ")
}

impl<'a> Checker<'a> {
    fn err(&mut self, el: &El, msg: impl AsRef<str>) {
        self.errs.push(format!("line {} <{}>: {}", el.line, el.tag, msg.as_ref()));
    }

    fn entity(&mut self, el: &El, name: &str) -> Option<&'a Entity> {
        let e = self.m.entity(name);
        if e.is_none() {
            let known: Vec<&str> = self.m.entities.iter().map(|e| e.name.as_str()).collect();
            self.err(el, format!("entity `{name}` doesn't exist (entities: {})", known.join(", ")));
        }
        e
    }

    fn field(&mut self, el: &El, e: &'a Entity, name: &str, what: &str) -> Option<Option<&'a Field>> {
        if RESERVED_FIELDS.contains(&name) {
            return Some(None);
        }
        match e.field(name) {
            Some(f) => Some(Some(f)),
            None => {
                self.err(el, format!("{what} `{name}` is not a field of `{}` (fields: {})", e.name, entity_fields_list(e)));
                None
            }
        }
    }

    fn path(&mut self, el: &El, path: &str) {
        let path = path.trim();
        if path.is_empty() {
            return self.err(el, "empty binding `{}`");
        }
        if let Ok(n) = path.parse::<f64>() {
            let _ = n;
            return;
        }
        let mut parts = path.split('.');
        let root = parts.next().unwrap_or_default();
        let rest: Vec<&str> = parts.collect();
        match root {
            "state" | "app" => {}
            "today" | "now" => {
                if !rest.is_empty() {
                    self.err(el, format!("`{root}` has no fields"));
                }
            }
            "params" => {
                if let Some(p) = rest.first() {
                    if !self.is_layout && !self.page.params.iter().any(|x| x == p) {
                        self.err(el, format!("`params.{p}` isn't declared: add \"{p}\" to this page's `params`"));
                    }
                } else {
                    self.err(el, "use `params.<name>`");
                }
            }
            _ => {
                let Some((_, b)) = self.scope.iter().rev().find(|(n, _)| n == root).cloned() else {
                    let names: Vec<String> = self.scope.iter().map(|(n, _)| n.clone()).collect();
                    return self.err(
                        el,
                        format!(
                            "`{root}` is not in scope here. In scope: {}params, state, app, today, now",
                            names.iter().map(|n| format!("{n}, ")).collect::<String>()
                        ),
                    );
                };
                match b {
                    Bound::Group => {
                        if rest.len() != 1 || !["key", "label", "value", "count"].contains(&rest[0]) {
                            self.err(el, format!("a group has `{root}.key`, `{root}.label`, `{root}.value`"));
                        }
                    }
                    Bound::Record(ent) => {
                        let e = self.m.entity(&ent).unwrap();
                        match rest.as_slice() {
                            [] => self.err(el, format!("use a field: `{root}.<field>`")),
                            [f] => {
                                let base = f.strip_suffix("__label").unwrap_or(f);
                                if !(RESERVED_FIELDS.contains(f) || e.field(base).is_some()) {
                                    self.err(el, format!("`{f}` is not a field of `{ent}` (fields: {})", entity_fields_list(e)));
                                } else if f.ends_with("__label") && e.field(base).map(|x| x.kind) != Some(FieldType::Ref) {
                                    self.err(el, format!("`{f}`: only ref fields have a __label"));
                                }
                            }
                            _ => self.err(
                                el,
                                format!("`{path}`: only one level deep. For a ref field use `{root}.<field>__label`, or load it with <record>"),
                            ),
                        }
                    }
                }
            }
        }
    }

    /// Check every `{...}` in a string.
    fn text(&mut self, el: &El, s: &str) {
        for b in bindings(s) {
            let mut it = b.split('|');
            let p = it.next().unwrap_or_default().to_string();
            self.path(el, &p);
            for f in it {
                let name = f.split(':').next().unwrap_or_default().trim();
                if !FILTERS.contains(&name) {
                    self.err(el, format!("unknown filter `|{name}` (filters: {})", FILTERS.join(", ")));
                }
            }
        }
    }

    fn target(&mut self, el: &El, attr: &str, v: &str) {
        let (page, query) = v.split_once('?').unwrap_or((v, ""));
        let Some(p) = self.m.page(page.trim()) else {
            let names: Vec<&str> = self.m.pages.iter().map(|p| p.name.as_str()).collect();
            return self.err(el, format!("{attr}=\"{v}\": no page `{page}` (pages: {})", names.join(", ")));
        };
        for kv in query.split('&').filter(|s| !s.is_empty()) {
            let (k, val) = kv.split_once('=').unwrap_or((kv, ""));
            if !p.params.iter().any(|x| x == k) {
                self.err(el, format!("{attr}: page `{}` has no param `{k}` (declare it in its `params`)", p.name));
            }
            self.text(el, val);
        }
    }

    fn entity_ref(&mut self, el: &El, attr: &str, v: &str) {
        let Some((e, id)) = v.split_once(':') else {
            return self.err(el, format!("{attr} must look like \"entity:{{x.id}}\""));
        };
        self.entity(el, e.trim());
        self.text(el, id);
    }

    fn where_(&mut self, el: &El, e: &'a Entity) {
        let Some(w) = el.attr("where") else { return };
        match parse_where(w) {
            Err(x) => self.err(el, format!("where: {x}")),
            Ok(conds) => {
                for c in conds {
                    if c.field == "*" {
                        if c.op != "~" {
                            self.err(el, "where: `*` (all text fields) only works with `~`");
                        }
                    } else {
                        self.field(el, e, &c.field, "where field");
                    }
                    self.text(el, &c.value);
                }
            }
        }
    }

    fn agg(&mut self, el: &El, e: &'a Entity) {
        let Some(a) = el.attr("agg") else { return };
        let (kind, field) = a.split_once(':').map(|(k, f)| (k, Some(f))).unwrap_or((a, None));
        match (kind, field) {
            ("count", None) => {}
            ("sum" | "avg" | "min" | "max", Some(f)) => {
                if let Some(Some(fd)) = self.field(el, e, f.trim(), "agg field") {
                    if !matches!(fd.kind, FieldType::Number | FieldType::Integer | FieldType::Money) {
                        self.err(el, format!("agg: `{f}` is not numeric"));
                    }
                }
            }
            _ => self.err(el, "agg must be count, sum:<field>, avg:<field>, min:<field> or max:<field>"),
        }
    }

    fn group(&mut self, el: &El, e: &'a Entity, enum_only: bool) {
        let Some(g) = el.attr("group") else { return };
        let (f, bucket) = g.split_once(':').unwrap_or((g, ""));
        if let Some(Some(fd)) = self.field(el, e, f.trim(), "group field") {
            if enum_only && fd.kind != FieldType::Enum {
                return self.err(el, format!("group `{f}` must be an enum field"));
            }
            if !bucket.is_empty() {
                if !matches!(fd.kind, FieldType::Date | FieldType::Datetime) {
                    self.err(el, format!("`{g}`: only date fields take :day/:week/:month/:year"));
                } else if !["day", "week", "month", "year"].contains(&bucket) {
                    self.err(el, "date grouping is :day, :week, :month or :year");
                }
            }
        } else if f == "created_at" && !["", "day", "week", "month", "year"].contains(&bucket) {
            self.err(el, "date grouping is :day, :week, :month or :year");
        }
    }

    /// `acts`: None = everything; Some(false) = all but link attributes; Some(true) = only link attributes.
    fn check_attrs(&mut self, el: &El, sp: &Spec, acts: Option<bool>) {
        if acts != Some(true) {
            self.check_names(el, sp);
        }
        for (k, v) in &el.attrs {
            let is_act = ACT_ATTRS.contains(&k.as_str());
            if acts.is_some_and(|a| a != is_act) {
                continue;
            }
            self.check_value(el, k, v);
        }
    }

    fn check_names(&mut self, el: &El, sp: &Spec) {
        for k in el.attrs.keys() {
            if !(sp.attrs.contains(&k.as_str()) || STYLE_ATTRS.contains(&k.as_str()) || ACT_ATTRS.contains(&k.as_str())) {
                self.err(el, format!("unknown attribute `{k}` (allowed: {})", sp.attrs.join(", ")));
            }
        }
        for r in sp.required {
            if !el.attrs.contains_key(*r) {
                self.err(el, format!("needs `{r}`"));
            }
        }
    }

    fn check_value(&mut self, el: &El, k: &String, v: &String) {
        {
            match k.as_str() {
                "go" | "open" => self.target(el, k, v),
                "edit" | "delete" | "inspect" => self.entity_ref(el, k, v),
                "new" => {
                    self.entity(el, v);
                }
                "preset" => {
                    let ent = el.attr("new").or(el.attr("entity")).and_then(|n| self.m.entity(n));
                    for kv in split_top(v, ',') {
                        let (f, val) = kv.split_once('=').unwrap_or((&kv, ""));
                        if let Some(e) = ent {
                            self.field(el, e, f.trim(), "preset field");
                        }
                        self.text(el, val);
                    }
                }
                "run" => {
                    if self.m.action(v).is_none() {
                        let names: Vec<&str> = self.m.actions.iter().map(|a| a.name.as_str()).collect();
                        self.err(el, format!("no action `{v}` (actions: {})", names.join(", ")));
                    }
                }
                "set" => {
                    for part in split_top(v, ';') {
                        match part.split_once('=') {
                            Some((k, val)) if k.trim().starts_with("state.") => self.text(el, val),
                            _ => self.err(el, "set looks like \"state.tab=done\" (several: separate with ;)"),
                        }
                    }
                }
                "bind" => {
                    if !v.starts_with("state.") || v.len() < 7 {
                        self.err(el, "bind must be `state.<name>`");
                    }
                }
                "enter" if !["fade", "rise", "slide", "scale", "pop", "none"].contains(&v.as_str()) => {
                    self.err(el, "enter = fade | rise | slide | scale | pop | none")
                }
                "hover" if !["lift", "glow", "tint", "grow", "none"].contains(&v.as_str()) => self.err(el, "hover = lift | glow | tint | grow | none"),
                "variant" if el.tag == "button" && !["primary", "soft", "ghost", "danger", "plain"].contains(&v.as_str()) => {
                    self.err(el, "button variant = primary | soft | ghost | danger | plain")
                }
                "variant" if el.tag == "nav" && !["sidebar", "tabs", "pills", "bar", "list"].contains(&v.as_str()) => {
                    self.err(el, "nav variant = sidebar | tabs | pills | bar | list")
                }
                "kind" if !["bar", "line", "donut"].contains(&v.as_str()) => self.err(el, "chart kind = bar | line | donut"),
                "icon" | "name" if (k == "icon" || el.tag == "icon") && !ICONS.contains(&v.as_str()) => {
                    self.err(el, format!("unknown icon `{v}` (icons: {})", ICONS.join(", ")))
                }
                "tone" if !["accent", "muted", "good", "warn", "bad", "info", "neutral"].contains(&v.as_str()) => {
                    self.err(el, "tone = accent | muted | good | warn | bad | info | neutral")
                }
                "surface" if !["none", "panel", "raised", "sunken", "accent", "soft", "glass"].contains(&v.as_str()) => {
                    self.err(el, "surface = none | panel | raised | sunken | accent | soft | glass")
                }
                "where" | "from" | "group" | "agg" | "sort" | "columns" | "as" | "date" | "of" | "only" | "skip" | "entity" | "id"
                | "test" | "options" | "then" => {} // checked per block
                _ => self.text(el, v),
            }
        }
    }

    fn walk(&mut self, nodes: &[Node], in_form: Option<&'a Entity>) {
        for n in nodes {
            match n {
                Node::Text(t) => {
                    // Text sits inside an element; report against a pseudo element.
                    let pseudo = El { tag: "text".into(), attrs: BTreeMap::new(), children: vec![], line: 0 };
                    let before = self.errs.len();
                    self.text(&pseudo, t);
                    for e in self.errs.iter_mut().skip(before) {
                        *e = e.replacen("line 0 <text>", &format!("text \"{}\"", t.trim().chars().take(40).collect::<String>()), 1);
                    }
                }
                Node::El(el) => self.element(el, in_form),
            }
        }
    }

    fn element(&mut self, el: &El, in_form: Option<&'a Entity>) {
        let Some(sp) = spec(&el.tag) else {
            let names: Vec<&str> = CATALOG.iter().map(|s| s.tag).collect();
            return self.err(el, format!("unknown block. Blocks: {}", names.join(", ")));
        };
        // On tables and calendars, link attributes apply to each row/event.
        let per_item = matches!(el.tag.as_str(), "table" | "calendar");
        self.check_attrs(el, sp, if per_item { Some(false) } else { None });
        if sp.leaf && !el.children.is_empty() && !matches!(el.tag.as_str(), "table") {
            self.err(el, "takes no children; use attributes");
        }
        if el.tag == "slot" && !self.is_layout {
            self.err(el, "<slot/> only belongs in a layout page (one that other pages name in `layout`)");
        }
        if el.tag == "field" && in_form.is_none() {
            self.err(el, "<field> only works inside <form>");
        }

        let mut pushed = 0;
        let mut form_ent = in_form;
        let source = el.attr("from").map(str::to_string);
        if let Some(from) = &source {
            if let Some(e) = self.entity(el, from) {
                self.where_(el, e);
                self.agg(el, e);
                self.group(el, e, el.tag == "board");
                if let Some(s) = el.attr("sort") {
                    for s in s.split(',') {
                        self.field(el, e, s.trim().trim_start_matches('-'), "sort field");
                    }
                }
                if let Some(cols) = el.attr("columns") {
                    for c in cols.split(',') {
                        self.field(el, e, c.trim(), "column");
                    }
                }
                if let Some(d) = el.attr("date") {
                    if let Some(Some(f)) = self.field(el, e, d, "date field") {
                        if !matches!(f.kind, FieldType::Date | FieldType::Datetime) {
                            self.err(el, format!("`{d}` is not a date field"));
                        }
                    }
                }
                if let Some(id) = el.attr("id") {
                    self.text(el, id);
                }
                if let Some(l) = el.attr("limit") {
                    if l.parse::<u32>().is_err() {
                        self.err(el, "limit must be a number");
                    }
                }
                // what the children see
                let alias = el.attr("as").unwrap_or(from).to_string();
                let bound = match el.tag.as_str() {
                    "each" if el.attrs.contains_key("group") => Some(Bound::Group),
                    "each" | "table" | "board" | "calendar" | "record" => Some(Bound::Record(from.clone())),
                    _ => None,
                };
                if let Some(b) = bound {
                    self.scope.push((alias, b));
                    pushed += 1;
                }
                if per_item {
                    self.check_attrs(el, sp, Some(true));
                }
                if el.tag == "each" && el.attrs.contains_key("agg") && !el.attrs.contains_key("group") {
                    self.err(el, "agg on <each> needs group (for a single number use <stat>)");
                }
            }
        }
        match el.tag.as_str() {
            "form" => {
                if let Some(e) = el.attr("entity").and_then(|n| self.entity(el, n)) {
                    form_ent = Some(e);
                    if let Some(id) = el.attr("id") {
                        self.text(el, id);
                    }
                    if let Some(t) = el.attr("then") {
                        match t {
                            "back" | "close" | "stay" | "reset" => {}
                            t if t.starts_with("go:") => self.target(el, "then", &t[3..]),
                            _ => self.err(el, "then = back | close | stay | reset | go:<page>?..."),
                        }
                    }
                    if let Some(p) = el.attr("preset") {
                        for kv in split_top(p, ',') {
                            let (f, v) = kv.split_once('=').unwrap_or((&kv, ""));
                            self.field(el, e, f.trim(), "preset field");
                            self.text(el, v);
                        }
                    }
                    // `form` exposes nothing new; the fields are its children
                }
            }
            "field" => {
                if let (Some(e), Some(n)) = (in_form, el.attr("name")) {
                    self.field(el, e, n, "form field");
                }
            }
            "fields" => {
                if let Some(of) = el.attr("of") {
                    match self.scope.iter().rev().find(|(n, _)| n == of).map(|x| x.1.clone()) {
                        Some(Bound::Record(ent)) => {
                            let e = self.m.entity(&ent).unwrap();
                            for k in ["only", "skip"] {
                                if let Some(list) = el.attr(k) {
                                    for f in list.split(',') {
                                        self.field(el, e, f.trim(), k);
                                    }
                                }
                            }
                        }
                        _ => self.err(el, format!("of=\"{of}\" must name a record in scope (from <each>, <record>, ...)")),
                    }
                }
            }
            "if" => {
                let t = el.attr("test").unwrap_or_default();
                let t = t.trim().trim_start_matches('!');
                let lhs = OPS.iter().filter_map(|op| t.find(op).map(|p| &t[..p])).min_by_key(|s| s.len()).unwrap_or(t);
                let lhs = lhs.trim().trim_start_matches('{').trim_end_matches('}');
                self.path(el, lhs);
            }
            "select" => {
                if let Some(o) = el.attr("options") {
                    if let Some((e, f)) = o.split_once('.') {
                        if !o.contains(',') {
                            if let Some(ent) = self.entity(el, e) {
                                if let Some(Some(fd)) = self.field(el, ent, f, "options field") {
                                    if fd.kind != FieldType::Enum {
                                        self.err(el, "options=\"entity.field\" needs an enum field");
                                    }
                                }
                            }
                        }
                    }
                }
            }
            "stat" => {
                if el.attrs.contains_key("from") == el.attrs.contains_key("value") {
                    self.err(el, "give either value=\"...\" or from=\"entity\" (+ agg, where)");
                }
            }
            "chart" => {
                if el.attr("agg").is_none() {} // default count
            }
            _ => {}
        }
        self.walk(&el.children, form_ent);
        for _ in 0..pushed {
            self.scope.pop();
        }
    }
}

/// Validate one page's markup. Messages are written for the AI to act on.
pub fn check_page(m: &Manifest, page: &Page) -> Vec<String> {
    let nodes = match parse(&page.ui) {
        Ok(n) => n,
        Err(e) => return vec![format!("markup: {e}")],
    };
    let is_layout = m.pages.iter().any(|p| p.layout.as_deref() == Some(&page.name));
    let mut c = Checker { m, page, is_layout, errs: vec![], scope: vec![] };
    c.walk(&nodes, None);
    if is_layout && !page.ui.contains("<slot") {
        c.errs.push("is used as a layout but has no <slot/>".into());
    }
    c.errs
}

// ---------------------------------------------------------------- compile

/// Markup -> JSON tree for the renderer. `where` is pre-parsed into `w`.
pub fn compile(nodes: &[Node]) -> Json {
    Json::Array(
        nodes
            .iter()
            .map(|n| match n {
                Node::Text(t) => Json::String(t.clone()),
                Node::El(el) => {
                    let mut o = Map::new();
                    o.insert("t".into(), json!(el.tag));
                    o.insert("a".into(), json!(el.attrs));
                    if let Some(w) = el.attr("where") {
                        o.insert("w".into(), json!(parse_where(w).unwrap_or_default()));
                    }
                    if !el.children.is_empty() {
                        o.insert("c".into(), compile(&el.children));
                    }
                    Json::Object(o)
                }
            })
            .collect(),
    )
}

/// Every page compiled, keyed by name. Pages that fail to parse compile to an error block.
pub fn compile_pages(m: &Manifest) -> Json {
    let mut out = Map::new();
    for p in &m.pages {
        let tree = match parse(&p.ui) {
            Ok(n) => compile(&n),
            Err(e) => json!([{ "t": "empty", "a": { "icon": "flag", "text": format!("This page has a markup error: {e}") } }]),
        };
        out.insert(p.name.clone(), json!({ "title": p.title, "params": p.params, "layout": p.layout, "tree": tree }));
    }
    Json::Object(out)
}

/// The block reference the AI reads (generated from the catalog so it never drifts).
pub fn catalog_markdown() -> String {
    let mut s = String::from("| block | attributes | what it is |\n|---|---|---|\n");
    for sp in CATALOG {
        let attrs: Vec<String> = sp
            .attrs
            .iter()
            .map(|a| if sp.required.contains(a) { format!("**{a}**") } else { a.to_string() })
            .collect();
        s.push_str(&format!("| `{}`{} | {} | {} |\n", sp.tag, if sp.leaf { " /" } else { "" }, attrs.join(", "), sp.about));
    }
    s
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_forgiving_markup() {
        let n = parse("<stack gap=lg>\n <text muted>Hi & bye, a < b</text>\n <divider>\n <stat label='x' value=\"{c.n|money}\"/>\n</stack>").unwrap();
        let Node::El(st) = &n[0] else { panic!() };
        assert_eq!(st.attr("gap"), Some("lg"));
        assert_eq!(st.children.len(), 3);
        let Node::El(t) = &st.children[0] else { panic!() };
        assert_eq!(t.attr("muted"), Some("true"));
        assert_eq!(t.children[0], Node::Text("Hi & bye, a < b".into()));
        let Node::El(s) = &st.children[2] else { panic!() };
        assert_eq!(s.line, 4);
        assert!(parse("<stack><row></stack>").unwrap_err().contains("expected `</row>`"));
        assert!(parse("<card>").unwrap_err().contains("never closed"));
    }

    #[test]
    fn where_clauses() {
        let w = parse_where("status = 'Paid, late', amount >= 100, * ~ {state.q}, due <= today+7").unwrap();
        assert_eq!(w.len(), 4);
        assert_eq!(w[0], Cond { field: "status".into(), op: "=".into(), value: "Paid, late".into() });
        assert_eq!(w[1].op, ">=");
        assert_eq!(w[2].field, "*");
        assert_eq!(w[3].value, "today+7");
        assert!(parse_where("status paid").is_err());
    }
}
