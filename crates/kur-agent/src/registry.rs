//! Config registry: folders of shareable configs ("dotfiles").
//! Layout: <dir>/<id>/app.toml for a whole app, or <dir>/<id>/part.toml for a part
//! (a patch that adds one capability to any app), + optional README.md, screenshot.png.
//! Sources are searched in order: project-local, user (~/.kur/templates), bundled.

use anyhow::Result;
use kur_core::Manifest;
use std::collections::HashSet;
use std::path::{Path, PathBuf};

#[derive(Debug, Clone)]
pub struct Template {
    pub id: String,
    pub path: PathBuf,
    pub manifest: Manifest,
    pub source: String,
    pub raw: String,
    /// A part (patch) rather than a whole app.
    pub part: bool,
}

/// Configs compiled into the binary, so `kur` works anywhere. (id, toml, is_part)
pub const BUNDLED: &[(&str, &str, bool)] = &[
    ("visa-agency", include_str!("../../../templates/visa-agency/app.toml"), false),
    ("appointments", include_str!("../../../templates/appointments/app.toml"), false),
    ("inventory", include_str!("../../../templates/inventory/app.toml"), false),
    ("tasks", include_str!("../../../templates/tasks/app.toml"), false),
    ("follow-ups", include_str!("../../../templates/follow-ups/part.toml"), true),
    ("expenses", include_str!("../../../templates/expenses/part.toml"), true),
];

impl Template {
    pub fn is_part(&self) -> bool {
        self.part
    }

    pub fn toml(&self) -> String {
        self.raw.clone()
    }

    fn words(&self) -> HashSet<String> {
        let m = &self.manifest;
        let mut s = format!("{} {} {} {}", self.id, m.app.name, m.app.description, m.app.tags.join(" "));
        for e in &m.entities {
            s.push_str(&format!(" {} {}", e.name, e.label));
            for f in &e.fields {
                s.push_str(&format!(" {}", f.name));
            }
        }
        for a in &m.actions {
            s.push_str(&format!(" {} {}", a.name, a.label));
        }
        tokenize(&s)
    }
}

pub fn tokenize(s: &str) -> HashSet<String> {
    s.to_lowercase()
        .split(|c: char| !c.is_alphanumeric())
        .filter(|w| w.len() > 2)
        .map(|w| w.trim_end_matches('s').to_string())
        .collect()
}

#[derive(Debug, Default)]
pub struct Registry {
    pub templates: Vec<Template>,
    pub errors: Vec<String>,
}

impl Registry {
    pub fn load(dirs: &[(String, PathBuf)]) -> Self {
        let mut r = Registry::default();
        let mut seen = HashSet::new();
        for (source, dir) in dirs {
            let Ok(entries) = std::fs::read_dir(dir) else { continue };
            let mut entries: Vec<_> = entries.flatten().collect();
            entries.sort_by_key(|e| e.file_name());
            for e in entries {
                let (path, part) = match (e.path().join("app.toml"), e.path().join("part.toml")) {
                    (a, _) if a.exists() => (a, false),
                    (_, p) if p.exists() => (p, true),
                    _ => continue,
                };
                let id = e.file_name().to_string_lossy().to_string();
                if !seen.insert(id.clone()) {
                    continue; // earlier source wins
                }
                match std::fs::read_to_string(&path) {
                    Ok(raw) => r.add(id, path, source.clone(), raw, part),
                    Err(err) => r.errors.push(format!("{id}: {err}")),
                }
            }
        }
        r
    }

    fn add(&mut self, id: String, path: PathBuf, source: String, raw: String, part: bool) {
        let parsed = if part {
            // A part is checked by merging it into an empty app.
            let empty = Manifest::from_toml(&format!("[app]\nname = \"{id}\"")).expect("empty app");
            kur_core::patch::apply(&empty, &raw)
        } else {
            Manifest::from_toml(&raw).map_err(|e| e.to_string())
        };
        match parsed {
            Ok(manifest) => {
                let issues = kur_core::validate::validate(&manifest);
                if issues.is_empty() {
                    self.templates.push(Template { id, path, manifest, source, raw, part });
                } else {
                    let first = issues.first().map(|i| i.to_string()).unwrap_or_default();
                    self.errors.push(format!("{id}: {} validation issue(s), skipped (first: {first})", issues.len()));
                }
            }
            Err(err) => self.errors.push(format!("{id}: {err}")),
        }
    }

    /// Add the templates compiled into the binary (skips ids already loaded from disk).
    pub fn with_bundled(mut self) -> Self {
        for (id, raw, part) in BUNDLED {
            if self.get(id).is_none() {
                self.add(id.to_string(), PathBuf::from(format!("<bundled>/{id}")), "bundled".into(), raw.to_string(), *part);
            }
        }
        self
    }

    /// Project, user and env template dirs, plus the bundled set.
    pub fn standard(project: Option<&Path>) -> Self {
        Self::load(&Self::default_dirs(project, None)).with_bundled()
    }

    /// Standard search path. `bundled` is usually `<repo>/templates`.
    pub fn default_dirs(project: Option<&Path>, bundled: Option<&Path>) -> Vec<(String, PathBuf)> {
        let mut v = vec![];
        if let Some(p) = project {
            v.push(("project".into(), p.join(".kur").join("templates")));
        }
        if let Some(home) = std::env::var_os("HOME").or_else(|| std::env::var_os("USERPROFILE")) {
            v.push(("user".into(), PathBuf::from(home).join(".kur").join("templates")));
        }
        if let Ok(extra) = std::env::var("KUR_TEMPLATES") {
            for d in std::env::split_paths(&extra) {
                v.push(("env".into(), d));
            }
        }
        if let Some(b) = bundled {
            v.push(("bundled".into(), b.to_path_buf()));
        }
        v
    }

    pub fn get(&self, id: &str) -> Option<&Template> {
        self.templates.iter().find(|t| t.id == id)
    }

    /// Rank templates by word overlap with the user's needs.
    pub fn search(&self, query: &str, k: usize) -> Vec<(f32, &Template)> {
        let q = tokenize(query);
        let mut scored: Vec<(f32, &Template)> = self
            .templates
            .iter()
            .map(|t| {
                let w = t.words();
                let hits = q.iter().filter(|x| w.contains(*x)).count() as f32;
                let tag_hits = t.manifest.app.tags.iter().filter(|tag| q.contains(&tag.to_lowercase())).count() as f32;
                (hits + tag_hits * 2.0, t)
            })
            .filter(|(s, _)| *s > 0.0)
            .collect();
        scored.sort_by(|a, b| b.0.partial_cmp(&a.0).unwrap());
        scored.truncate(k);
        scored
    }

    /// Install a template folder into the user registry (e.g. after cloning a shared repo).
    pub fn install(from: &Path, user_dir: &Path) -> Result<PathBuf> {
        let name = from.file_name().ok_or_else(|| anyhow::anyhow!("bad path"))?;
        let dest = user_dir.join(name);
        std::fs::create_dir_all(&dest)?;
        for e in std::fs::read_dir(from)? {
            let e = e?;
            if e.file_type()?.is_file() {
                std::fs::copy(e.path(), dest.join(e.file_name()))?;
            }
        }
        Ok(dest)
    }
}
