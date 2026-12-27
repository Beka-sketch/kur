//! Patches: partial manifests layered on top of an app, like dotfiles.
//!
//! A patch is TOML in the same shape as `app.toml`, with only what changes:
//! - `[app]` / `[app.theme]` keys override.
//! - `[[entity]]`, `[[page]]`, `[[action]]`, `[[view]]` merge by `name`: keys given replace,
//!   keys left out are kept; unknown names are added. Entity `[[entity.field]]`s
//!   merge by name the same way.
//! - `[[hook]]` with a `name` replaces the hook with that name; otherwise it's added.
//! - `[[remove]]` takes items away: `{ page = "x" }`, `{ action = "x" }`, `{ hook = "x" }`,
//!   `{ entity = "x" }`, `{ field = "entity.field" }`, `{ view = "x" }`.
//!   (Removed data stays in the database, hidden.)
//!
//! The AI changes apps by writing patches, and community "parts" are patches too,
//! so combining configs is the same operation as editing one.

use crate::Manifest;
use toml::{Table, Value};

const NAMED: &[&str] = &["entity", "page", "action", "view"];

fn deep_merge(base: &mut Table, patch: Table) {
    for (k, v) in patch {
        match (base.get_mut(&k), v) {
            (Some(Value::Table(b)), Value::Table(p)) => deep_merge(b, p),
            (_, v) => {
                base.insert(k, v);
            }
        }
    }
}

fn name_of(v: &Value) -> Option<&str> {
    v.get("name").and_then(Value::as_str)
}

/// Merge a list of named tables into another, key by key.
fn merge_named(base: &mut Vec<Value>, patch: Vec<Value>, kind: &str) -> Result<(), String> {
    for item in patch {
        let Value::Table(mut p) = item else { return Err(format!("[[{kind}]] must be a table")) };
        let Some(name) = p.get("name").and_then(Value::as_str).map(str::to_string) else {
            return Err(format!("every [[{kind}]] in a patch needs a `name`"));
        };
        match base.iter_mut().find(|b| name_of(b) == Some(&name)) {
            Some(Value::Table(b)) => {
                if kind == "entity" {
                    if let Some(Value::Array(pf)) = p.remove("field") {
                        let bf = b.entry("field").or_insert_with(|| Value::Array(vec![]));
                        if let Value::Array(bf) = bf {
                            merge_named(bf, pf, "entity.field")?;
                        }
                    }
                }
                for (k, v) in p {
                    b.insert(k, v);
                }
            }
            _ => base.push(Value::Table(p)),
        }
    }
    Ok(())
}

fn arr<'a>(t: &'a mut Table, k: &str) -> &'a mut Vec<Value> {
    let v = t.entry(k).or_insert_with(|| Value::Array(vec![]));
    if !v.is_array() {
        *v = Value::Array(vec![]);
    }
    v.as_array_mut().unwrap()
}

/// Apply a patch (TOML text) to a manifest. Returns the merged manifest.
pub fn apply(base: &Manifest, patch_src: &str) -> Result<Manifest, String> {
    let patch: Table = toml::from_str(patch_src).map_err(|e| format!("patch doesn't parse: {e}"))?;
    apply_table(base, patch)
}

pub fn apply_table(base: &Manifest, mut patch: Table) -> Result<Manifest, String> {
    let mut t: Table = Table::try_from(base).map_err(|e| e.to_string())?;
    let removes = patch.remove("remove");

    for (k, v) in patch {
        match (k.as_str(), v) {
            ("app", Value::Table(p)) => {
                let app = t.entry("app").or_insert_with(|| Value::Table(Table::new()));
                if let Value::Table(a) = app {
                    deep_merge(a, p);
                }
            }
            (k, Value::Array(items)) if NAMED.contains(&k) => merge_named(arr(&mut t, k), items, k)?,
            ("hook", Value::Array(items)) => {
                let hooks = arr(&mut t, "hook");
                for h in items {
                    match name_of(&h).map(str::to_string) {
                        Some(n) => match hooks.iter_mut().find(|x| name_of(x) == Some(&n)) {
                            Some(slot) => *slot = h,
                            None => hooks.push(h),
                        },
                        None => hooks.push(h),
                    }
                }
            }
            (k, _) => return Err(format!("a patch can't contain `{k}` (allowed: app, entity, page, action, hook, view, remove)")),
        }
    }

    if let Some(Value::Array(rs)) = removes {
        for r in rs {
            let Value::Table(r) = r else { return Err("[[remove]] must be a table".into()) };
            for (kind, v) in r {
                let name = v.as_str().ok_or("[[remove]] values are names (strings)")?.to_string();
                match kind.as_str() {
                    "field" => {
                        let (e, f) = name.split_once('.').ok_or("remove field = \"entity.field\"")?;
                        let ents = arr(&mut t, "entity");
                        let ent = ents.iter_mut().find(|x| name_of(x) == Some(e)).ok_or(format!("remove: no entity `{e}`"))?;
                        if let Some(Value::Array(fs)) = ent.get_mut("field") {
                            let before = fs.len();
                            fs.retain(|x| name_of(x) != Some(f));
                            if fs.len() == before {
                                return Err(format!("remove: no field `{name}`"));
                            }
                        }
                    }
                    "page" | "action" | "entity" | "view" | "hook" => {
                        let items = arr(&mut t, &kind);
                        let before = items.len();
                        items.retain(|x| name_of(x) != Some(&name));
                        if items.len() == before {
                            return Err(format!("remove: no {kind} `{name}`"));
                        }
                    }
                    k => return Err(format!("remove: unknown kind `{k}`")),
                }
            }
        }
    }

    // drop empty arrays so the result serializes like a hand-written file
    t.retain(|_, v| !matches!(v, Value::Array(a) if a.is_empty()));
    Value::Table(t).try_into::<Manifest>().map_err(|e| format!("after merging, the app doesn't fit the spec: {e}"))
}

/// Merge a shared part. Its new pages join the app's layout when the app has exactly one,
/// so they appear inside the app's own navigation frame.
pub fn apply_part(base: &Manifest, part_src: &str) -> Result<Manifest, String> {
    let mut m = apply(base, part_src)?;
    let layouts: Vec<String> = base.pages.iter().filter_map(|p| p.layout.clone()).collect::<std::collections::BTreeSet<_>>().into_iter().collect();
    if let [only] = layouts.as_slice() {
        for p in m.pages.iter_mut() {
            if base.page(&p.name).is_none() && p.layout.is_none() && p.name != *only {
                p.layout = Some(only.clone());
            }
        }
    }
    Ok(m)
}

/// Start from nothing: a patch that is a whole app.
pub fn from_scratch(patch_src: &str) -> Result<Manifest, String> {
    let patch: Table = toml::from_str(patch_src).map_err(|e| format!("doesn't parse: {e}"))?;
    Value::Table(patch).try_into::<Manifest>().map_err(|e| format!("doesn't fit the spec: {e}"))
}

#[cfg(test)]
mod tests {
    use super::*;

    const BASE: &str = r##"
[app]
name = "Shop"
[app.theme]
accent = "#111111"

[[entity]]
name = "product"
  [[entity.field]]
  name = "title"
  type = "text"
  [[entity.field]]
  name = "price"
  type = "money"

[[page]]
name = "home"
ui = "<text>hi</text>"

[[page]]
name = "old"
ui = "<text>old</text>"

[[hook]]
name = "trim"
entity = "product"
on = "before_save"
code = "1"
"##;

    #[test]
    fn merges_by_name_and_removes() {
        let base = Manifest::from_toml(BASE).unwrap();
        let out = apply(
            &base,
            r##"
[app.theme]
accent = "#ff0000"

[[entity]]
name = "product"
label = "Products"
  [[entity.field]]
  name = "price"
  required = true
  [[entity.field]]
  name = "stock"
  type = "integer"

[[page]]
name = "home"
title = "Home"

[[hook]]
name = "trim"
entity = "product"
on = "after_save"
code = "2"

[[remove]]
page = "old"
"##,
        )
        .unwrap();
        assert_eq!(out.app.name, "Shop");
        assert_eq!(out.app.theme.accent, "#ff0000");
        let p = out.entity("product").unwrap();
        assert_eq!(p.label, "Products");
        assert_eq!(p.fields.len(), 3);
        assert!(p.field("price").unwrap().required);
        assert_eq!(p.field("price").unwrap().kind, crate::manifest::FieldType::Money);
        assert_eq!(out.page("home").unwrap().ui, "<text>hi</text>");
        assert_eq!(out.page("home").unwrap().title, "Home");
        assert!(out.page("old").is_none());
        assert_eq!(out.hooks.len(), 1);
        assert_eq!(out.hooks[0].code, "2");
        assert!(apply(&base, "[[remove]]\npage = \"nope\"").is_err());
    }
}
