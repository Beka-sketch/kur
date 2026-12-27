//! Human-readable diff between two manifests: what the user approves.

use crate::manifest::*;
use serde::Serialize;

#[derive(Debug, Clone, Default, Serialize)]
pub struct ManifestDiff {
    /// Short bullet lines, e.g. "+ view `bookings` (calendar)"
    pub summary: Vec<String>,
    /// Unified text diff of the TOML.
    pub text: String,
}

impl ManifestDiff {
    pub fn is_empty(&self) -> bool {
        self.summary.is_empty()
    }
}

pub fn diff(old: Option<&Manifest>, new: &Manifest) -> ManifestDiff {
    let empty = Manifest {
        app: new.app.clone(),
        entities: vec![],
        pages: vec![],
        views: vec![],
        actions: vec![],
        hooks: vec![],
    };
    let old = old.unwrap_or(&empty);
    let mut s = vec![];

    if old.app != new.app {
        s.push("~ app settings (name, theme or description)".to_string());
    }
    for e in &new.entities {
        match old.entity(&e.name) {
            None => s.push(format!("+ entity `{}` with {} fields", e.name, e.fields.len())),
            Some(o) => {
                for f in &e.fields {
                    match o.field(&f.name) {
                        None => match &f.renamed_from {
                            Some(r) if o.field(r).is_some() => s.push(format!("~ rename `{}.{r}` -> `{}`", e.name, f.name)),
                            _ => s.push(format!("+ field `{}.{}` ({:?})", e.name, f.name, f.kind).to_lowercase()),
                        },
                        Some(of) if of != f => s.push(format!("~ field `{}.{}` changed", e.name, f.name)),
                        _ => {}
                    }
                }
                for f in &o.fields {
                    let renamed = e.fields.iter().any(|nf| nf.renamed_from.as_deref() == Some(&f.name));
                    if e.field(&f.name).is_none() && !renamed {
                        s.push(format!("- field `{}.{}` hidden (data kept)", e.name, f.name));
                    }
                }
            }
        }
    }
    for e in &old.entities {
        if new.entity(&e.name).is_none() {
            s.push(format!("- entity `{}` hidden (data kept)", e.name));
        }
    }
    for p in &new.pages {
        match old.page(&p.name) {
            None => s.push(format!("+ page `{}`", p.name)),
            Some(o) if o != p => s.push(format!("~ page `{}` redesigned", p.name)),
            _ => {}
        }
    }
    for p in &old.pages {
        if new.page(&p.name).is_none() {
            s.push(format!("- page `{}` removed", p.name));
        }
    }
    for v in &new.views {
        match old.view(&v.name) {
            None => s.push(format!("+ screen `{}` ({:?})", v.name, v.kind).to_lowercase()),
            Some(o) if o != v => s.push(format!("~ screen `{}` changed", v.name)),
            _ => {}
        }
    }
    for v in &old.views {
        if new.view(&v.name).is_none() {
            s.push(format!("- screen `{}` removed", v.name));
        }
    }
    for a in &new.actions {
        match old.action(&a.name) {
            None => s.push(format!("+ action `{}` on {} (writes: {})", a.name, a.entity, list(&a.writes))),
            Some(o) if o != a => s.push(format!("~ action `{}` changed (writes: {})", a.name, list(&a.writes))),
            _ => {}
        }
    }
    for a in &old.actions {
        if new.action(&a.name).is_none() {
            s.push(format!("- action `{}` removed", a.name));
        }
    }
    if old.hooks != new.hooks {
        s.push(format!("~ automatic rules (hooks): {} -> {}", old.hooks.len(), new.hooks.len()));
    }

    let (a, b) = (if old.entities.is_empty() && old.views.is_empty() && old.pages.is_empty() { String::new() } else { old.to_toml() }, new.to_toml());
    let text = similar::TextDiff::from_lines(&a, &b)
        .unified_diff()
        .context_radius(2)
        .header("current", "proposed")
        .to_string();
    ManifestDiff { summary: s, text }
}

fn list(v: &[String]) -> String {
    if v.is_empty() { "nothing".into() } else { v.join(", ") }
}
