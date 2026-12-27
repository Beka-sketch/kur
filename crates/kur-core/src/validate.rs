//! Static validation of a manifest. Everything the AI produces must pass this
//! before it can touch the database.

use crate::manifest::*;
use std::collections::HashSet;

#[derive(Debug, Clone, PartialEq, serde::Serialize)]
pub struct Issue {
    pub path: String,
    pub message: String,
}

impl std::fmt::Display for Issue {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "{}: {}", self.path, self.message)
    }
}

fn is_ident(s: &str) -> bool {
    let mut chars = s.chars();
    matches!(chars.next(), Some(c) if c.is_ascii_lowercase())
        && chars.all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == '_')
        && s.len() <= 48
}

pub fn validate(m: &Manifest) -> Vec<Issue> {
    let mut out = Vec::new();
    let mut err = |path: String, message: String| out.push(Issue { path, message });

    if m.app.name.trim().is_empty() {
        err("app.name".into(), "must not be empty".into());
    }

    // Entities and fields
    let mut entity_names = HashSet::new();
    for (i, e) in m.entities.iter().enumerate() {
        let p = format!("entity[{i}]({})", e.name);
        if !is_ident(&e.name) {
            err(p.clone(), "name must be snake_case (a-z, 0-9, _), starting with a letter".into());
        }
        if !entity_names.insert(e.name.as_str()) {
            err(p.clone(), "duplicate entity name".into());
        }
        if e.fields.is_empty() {
            err(p.clone(), "entity needs at least one field".into());
        }
        let mut field_names = HashSet::new();
        for f in &e.fields {
            let fp = format!("{p}.field({})", f.name);
            if !is_ident(&f.name) {
                err(fp.clone(), "name must be snake_case".into());
            }
            if RESERVED_FIELDS.contains(&f.name.as_str()) {
                err(fp.clone(), "name is reserved (id, created_at, updated_at are automatic)".into());
            }
            if !field_names.insert(f.name.as_str()) {
                err(fp.clone(), "duplicate field name".into());
            }
            match f.kind {
                FieldType::Enum if f.options.is_empty() => {
                    err(fp.clone(), "enum field needs `options`".into())
                }
                FieldType::Ref => match &f.ref_to {
                    None => err(fp.clone(), "ref field needs `to = \"<entity>\"`".into()),
                    Some(t) if m.entity(t).is_none() => {
                        err(fp.clone(), format!("ref target `{t}` is not a declared entity"))
                    }
                    _ => {}
                },
                _ => {}
            }
            if let Some(old) = &f.renamed_from {
                if !is_ident(old) {
                    err(fp.clone(), "renamed_from must be snake_case".into());
                }
            }
        }
        if let Some(d) = &e.display {
            if e.field(d).is_none() {
                err(p.clone(), format!("display field `{d}` does not exist"));
            }
        }
    }

    // Views
    let mut view_names = HashSet::new();
    for (i, v) in m.views.iter().enumerate() {
        let p = format!("view[{i}]({})", v.name);
        if !is_ident(&v.name) {
            err(p.clone(), "name must be snake_case".into());
        }
        if !view_names.insert(v.name.as_str()) {
            err(p.clone(), "duplicate view name".into());
        }
        if v.kind == ViewKind::Dashboard {
            for (j, s) in v.stats.iter().enumerate() {
                let sp = format!("{p}.stat[{j}]");
                match m.entity(&s.entity) {
                    None => err(sp, format!("entity `{}` not declared", s.entity)),
                    Some(ent) => {
                        if !["count", "sum", "avg"].contains(&s.agg.as_str()) {
                            err(sp.clone(), "agg must be count, sum or avg".into());
                        }
                        if s.agg != "count" {
                            match s.field.as_deref().and_then(|f| ent.field(f)) {
                                Some(f) if matches!(f.kind, FieldType::Number | FieldType::Integer | FieldType::Money) => {}
                                _ => err(sp.clone(), "sum/avg need a numeric `field`".into()),
                            }
                        }
                        check_filter(ent, &s.filter, &sp, &mut err);
                    }
                }
            }
            continue;
        }
        let Some(ename) = &v.entity else {
            err(p, "view needs `entity`".into());
            continue;
        };
        let Some(ent) = m.entity(ename) else {
            err(p, format!("entity `{ename}` not declared"));
            continue;
        };
        for c in &v.columns {
            if ent.field(c).is_none() && !RESERVED_FIELDS.contains(&c.as_str()) {
                err(p.clone(), format!("column `{c}` is not a field of `{ename}`"));
            }
        }
        if let Some(s) = &v.sort {
            let f = s.trim_start_matches('-');
            if ent.field(f).is_none() && !RESERVED_FIELDS.contains(&f) {
                err(p.clone(), format!("sort field `{f}` does not exist"));
            }
        }
        check_filter(ent, &v.filter, &p, &mut err);
        match v.kind {
            ViewKind::Kanban => match v.group_by.as_deref().and_then(|g| ent.field(g)) {
                Some(f) if f.kind == FieldType::Enum => {}
                _ => err(p.clone(), "kanban needs `group_by` pointing to an enum field".into()),
            },
            ViewKind::Calendar => match v.date_field.as_deref().and_then(|g| ent.field(g)) {
                Some(f) if matches!(f.kind, FieldType::Date | FieldType::Datetime) => {}
                _ => err(p.clone(), "calendar needs `date_field` pointing to a date field".into()),
            },
            _ => {}
        }
    }

    // Pages: names, layouts, and every block/binding/link in their markup.
    let mut page_names = HashSet::new();
    for (i, pg) in m.pages.iter().enumerate() {
        let p = format!("page[{i}]({})", pg.name);
        if !is_ident(&pg.name) {
            err(p.clone(), "name must be snake_case".into());
        }
        if !page_names.insert(pg.name.as_str()) {
            err(p.clone(), "duplicate page name".into());
        }
        for prm in &pg.params {
            if !is_ident(prm) {
                err(p.clone(), format!("param `{prm}` must be snake_case"));
            }
        }
        if let Some(l) = &pg.layout {
            match m.page(l) {
                None => err(p.clone(), format!("layout page `{l}` doesn't exist")),
                Some(lp) if lp.layout.is_some() => err(p.clone(), format!("layout `{l}` can't itself have a layout")),
                Some(_) if l == &pg.name => err(p.clone(), "a page can't be its own layout".into()),
                _ => {}
            }
        }
        if pg.ui.trim().is_empty() {
            err(p.clone(), "ui is empty".into());
        }
        for e in crate::ui::check_page(m, pg) {
            err(p.clone(), e);
        }
    }
    if let Some(h) = &m.app.home {
        match m.page(h) {
            None if m.views.is_empty() => err("app.home".into(), format!("page `{h}` doesn't exist")),
            Some(p) if m.pages.iter().any(|x| x.layout.as_deref() == Some(&p.name)) => {
                err("app.home".into(), format!("`{h}` is a layout; point home at a normal page"))
            }
            _ => {}
        }
    }
    if !m.pages.is_empty() && !m.views.is_empty() {
        err("view".into(), "use either [[page]] or the old [[view]] screens, not both (remove the views)".into());
    }
    for (k, v, ok) in [
        ("mode", &m.app.theme.mode, &["auto", "dark", "light"][..]),
        ("motion", &m.app.theme.motion, &["none", "subtle", "lively"]),
        ("radius", &m.app.theme.radius, &["sharp", "soft", "round"]),
        ("density", &m.app.theme.density, &["compact", "comfy", "airy"]),
        ("font", &m.app.theme.font, &["system", "rounded", "serif", "mono"]),
        ("helper", &m.app.theme.helper, &["corner", "hidden"]),
    ] {
        if !ok.contains(&v.as_str()) {
            err(format!("app.theme.{k}"), format!("must be one of: {}", ok.join(", ")));
        }
    }

    // Actions
    let mut action_names = HashSet::new();
    for (i, a) in m.actions.iter().enumerate() {
        let p = format!("action[{i}]({})", a.name);
        if !is_ident(&a.name) {
            err(p.clone(), "name must be snake_case".into());
        }
        if !action_names.insert(a.name.as_str()) {
            err(p.clone(), "duplicate action name".into());
        }
        check_script(m, &a.entity, &a.reads, &a.writes, &a.code, &p, &mut err);
    }

    let mut hook_names = HashSet::new();
    for (i, h) in m.hooks.iter().enumerate() {
        let p = format!("hook[{i}]({}.{:?})", h.entity, h.on);
        if let Some(n) = &h.name {
            if !hook_names.insert(n.as_str()) {
                err(p.clone(), format!("duplicate hook name `{n}`"));
            }
        }
        check_script(m, &h.entity, &h.reads, &h.writes, &h.code, &p, &mut err);
    }

    out
}

fn check_filter(ent: &Entity, filter: &toml::Table, p: &str, err: &mut impl FnMut(String, String)) {
    for k in filter.keys() {
        if ent.field(k).is_none() {
            err(p.to_string(), format!("filter field `{k}` is not a field of `{}`", ent.name));
        }
    }
}

fn check_script(
    m: &Manifest,
    entity: &str,
    reads: &[String],
    writes: &[String],
    code: &str,
    p: &str,
    err: &mut impl FnMut(String, String),
) {
    if m.entity(entity).is_none() {
        err(p.to_string(), format!("entity `{entity}` not declared"));
    }
    for e in reads.iter().chain(writes) {
        if m.entity(e).is_none() {
            err(p.to_string(), format!("permission references unknown entity `{e}`"));
        }
    }
    if let Err(e) = crate::script::check_syntax(code) {
        err(p.to_string(), format!("script error: {e}"));
    }
}
