//! Project storage: SQLite file, additive-only migrations, snapshots, rollback.
//!
//! Safety rules:
//! - Migrations never drop or rewrite data. Removed fields/entities become
//!   "orphaned": the column stays in the database, hidden from the app.
//! - Renames happen only when a field declares `renamed_from`.
//! - Every apply takes a snapshot first; any snapshot can be restored.

use crate::manifest::*;
use crate::validate::{validate, Issue};
use crate::{Error, Result};
use rusqlite::{params, Connection};
use serde::Serialize;
use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::rc::Rc;

pub const MANIFEST_FILE: &str = "app.toml";
pub const STATE_DIR: &str = ".kur";

#[derive(Debug, Clone, Serialize, PartialEq)]
#[serde(tag = "op", rename_all = "snake_case")]
pub enum Step {
    CreateTable { entity: String, columns: Vec<(String, String)> },
    AddColumn { entity: String, column: String, sql_type: String },
    RenameColumn { entity: String, from: String, to: String },
}

impl std::fmt::Display for Step {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Step::CreateTable { entity, columns } => {
                let cols: Vec<_> = columns.iter().map(|(n, _)| n.as_str()).collect();
                write!(f, "+ new entity `{entity}` ({})", cols.join(", "))
            }
            Step::AddColumn { entity, column, sql_type } => {
                write!(f, "+ add field `{entity}.{column}` ({sql_type})")
            }
            Step::RenameColumn { entity, from, to } => {
                write!(f, "~ rename field `{entity}.{from}` -> `{to}` (data kept)")
            }
        }
    }
}

#[derive(Debug, Clone, Default, Serialize)]
pub struct Plan {
    pub steps: Vec<Step>,
    /// Non-destructive notes: orphaned columns, type mismatches.
    pub notes: Vec<String>,
}

impl Plan {
    pub fn is_empty(&self) -> bool {
        self.steps.is_empty()
    }
}

#[derive(Debug, Clone, Serialize)]
pub struct Snapshot {
    pub id: String,
    pub path: PathBuf,
    pub size: u64,
}

pub struct Store {
    pub root: PathBuf,
}

impl Store {
    /// Open (or create) a project directory.
    pub fn open(root: impl AsRef<Path>) -> Result<Self> {
        let root = root.as_ref().to_path_buf();
        std::fs::create_dir_all(root.join(STATE_DIR).join("snapshots"))?;
        let s = Self { root };
        let c = s.connect()?;
        c.execute_batch(
            "CREATE TABLE IF NOT EXISTS _kur_manifests (
                id INTEGER PRIMARY KEY AUTOINCREMENT,
                toml TEXT NOT NULL,
                applied_at TEXT NOT NULL
            );",
        )?;
        Ok(s)
    }

    pub fn db_path(&self) -> PathBuf {
        self.root.join(STATE_DIR).join("data.db")
    }

    pub fn manifest_path(&self) -> PathBuf {
        self.root.join(MANIFEST_FILE)
    }

    pub fn connect(&self) -> Result<Connection> {
        let c = Connection::open(self.db_path())?;
        c.execute_batch("PRAGMA journal_mode=WAL; PRAGMA foreign_keys=ON; PRAGMA busy_timeout=3000;")?;
        Ok(c)
    }

    /// Read app.toml from disk (the working copy).
    pub fn load_manifest(&self) -> Result<Manifest> {
        let src = std::fs::read_to_string(self.manifest_path())?;
        Manifest::from_toml(&src).map_err(|e| Error::Parse(e.to_string()))
    }

    /// The last manifest that was applied to the database.
    pub fn applied_manifest(&self) -> Result<Option<Manifest>> {
        let c = self.connect()?;
        let row: Option<String> = c
            .query_row("SELECT toml FROM _kur_manifests ORDER BY id DESC LIMIT 1", [], |r| r.get(0))
            .ok();
        match row {
            Some(t) => Ok(Some(Manifest::from_toml(&t).map_err(|e| Error::Parse(e.to_string()))?)),
            None => Ok(None),
        }
    }

    fn table_columns(c: &Connection, table: &str) -> Result<Vec<(String, String)>> {
        let mut st = c.prepare(&format!("PRAGMA table_info(\"{table}\")"))?;
        let rows = st.query_map([], |r| Ok((r.get::<_, String>(1)?, r.get::<_, String>(2)?)))?;
        Ok(rows.collect::<std::result::Result<_, _>>()?)
    }

    /// Compute what applying `m` would do. Pure; touches nothing.
    pub fn plan(&self, m: &Manifest) -> Result<Plan> {
        let c = self.connect()?;
        let mut plan = Plan::default();
        let mut existing_tables: HashMap<String, Vec<(String, String)>> = HashMap::new();
        {
            let mut st = c.prepare("SELECT name FROM sqlite_master WHERE type='table' AND name LIKE 'e\\_%' ESCAPE '\\'")?;
            let names: Vec<String> = st.query_map([], |r| r.get(0))?.collect::<std::result::Result<_, _>>()?;
            for n in names {
                let cols = Self::table_columns(&c, &n)?;
                existing_tables.insert(n, cols);
            }
        }

        for e in &m.entities {
            let t = e.table_name();
            match existing_tables.get(&t) {
                None => plan.steps.push(Step::CreateTable {
                    entity: e.name.clone(),
                    columns: e.fields.iter().map(|f| (f.name.clone(), f.kind.sql_type().to_string())).collect(),
                }),
                Some(cols) => {
                    let has = |n: &str| cols.iter().any(|(c, _)| c == n);
                    for f in &e.fields {
                        if let Some((_, ty)) = cols.iter().find(|(c, _)| c == &f.name) {
                            if ty != f.kind.sql_type() {
                                plan.notes.push(format!(
                                    "`{}.{}` is stored as {ty} but now declared {:?}; existing values are kept as-is",
                                    e.name, f.name, f.kind
                                ));
                            }
                            continue;
                        }
                        match &f.renamed_from {
                            Some(old) if has(old) => plan.steps.push(Step::RenameColumn {
                                entity: e.name.clone(),
                                from: old.clone(),
                                to: f.name.clone(),
                            }),
                            _ => plan.steps.push(Step::AddColumn {
                                entity: e.name.clone(),
                                column: f.name.clone(),
                                sql_type: f.kind.sql_type().into(),
                            }),
                        }
                    }
                    let renamed: Vec<&str> = e.fields.iter().filter_map(|f| f.renamed_from.as_deref()).collect();
                    for (cname, _) in cols {
                        if RESERVED_FIELDS.contains(&cname.as_str()) || renamed.contains(&cname.as_str()) {
                            continue;
                        }
                        if e.field(cname).is_none() {
                            plan.notes.push(format!(
                                "`{}.{cname}` is no longer in the app; its data is kept (hidden)",
                                e.name
                            ));
                        }
                    }
                }
            }
        }
        for t in existing_tables.keys() {
            let name = t.trim_start_matches("e_");
            if m.entity(name).is_none() {
                plan.notes.push(format!("entity `{name}` is no longer in the app; its data is kept (hidden)"));
            }
        }
        Ok(plan)
    }

    /// Validate, snapshot, migrate, record. All-or-nothing.
    pub fn apply(&self, m: &Manifest) -> Result<(Plan, Option<Snapshot>)> {
        let issues = validate(m);
        if !issues.is_empty() {
            return Err(Error::Invalid(issues));
        }
        let plan = self.plan(m)?;
        let unchanged = self.applied_manifest()?.as_ref() == Some(m);
        if plan.is_empty() && unchanged {
            return Ok((plan, None));
        }
        let snap = self.snapshot()?;
        let mut c = self.connect()?;
        let tx = c.transaction()?;
        for s in &plan.steps {
            match s {
                Step::CreateTable { entity, columns } => {
                    let mut sql = format!(
                        "CREATE TABLE \"{}\" (id INTEGER PRIMARY KEY AUTOINCREMENT, created_at TEXT NOT NULL, updated_at TEXT NOT NULL",
                        table_name(entity)
                    );
                    for (n, t) in columns {
                        sql.push_str(&format!(", \"{n}\" {t}"));
                    }
                    sql.push(')');
                    tx.execute(&sql, [])?;
                }
                Step::AddColumn { entity, column, sql_type } => {
                    tx.execute(&format!("ALTER TABLE \"{}\" ADD COLUMN \"{column}\" {sql_type}", table_name(entity)), [])?;
                }
                Step::RenameColumn { entity, from, to } => {
                    tx.execute(&format!("ALTER TABLE \"{}\" RENAME COLUMN \"{from}\" TO \"{to}\"", table_name(entity)), [])?;
                }
            }
        }
        tx.execute(
            "INSERT INTO _kur_manifests (toml, applied_at) VALUES (?1, ?2)",
            params![m.to_toml(), crate::now()],
        )?;
        tx.commit()?;
        Ok((plan, Some(snap)))
    }

    /// Copy the whole database (data + manifest history) to a snapshot file.
    pub fn snapshot(&self) -> Result<Snapshot> {
        let id = chrono::Local::now().format("%Y%m%d-%H%M%S-%3f").to_string();
        let path = self.root.join(STATE_DIR).join("snapshots").join(format!("{id}.db"));
        let c = self.connect()?;
        c.execute("VACUUM INTO ?1", params![path.to_string_lossy()])?;
        let size = std::fs::metadata(&path)?.len();
        Ok(Snapshot { id, path, size })
    }

    pub fn snapshots(&self) -> Result<Vec<Snapshot>> {
        let dir = self.root.join(STATE_DIR).join("snapshots");
        let mut out = vec![];
        for entry in std::fs::read_dir(dir)? {
            let entry = entry?;
            let p = entry.path();
            if p.extension().and_then(|e| e.to_str()) == Some("db") {
                out.push(Snapshot {
                    id: p.file_stem().unwrap().to_string_lossy().into(),
                    size: entry.metadata()?.len(),
                    path: p,
                });
            }
        }
        out.sort_by(|a, b| a.id.cmp(&b.id));
        Ok(out)
    }

    /// Restore a snapshot. The current state is snapshotted first, so rollback is itself undoable.
    /// Also rewrites app.toml to the manifest stored in that snapshot.
    pub fn rollback(&self, id: &str) -> Result<Snapshot> {
        let snap = self
            .snapshots()?
            .into_iter()
            .find(|s| s.id == id)
            .ok_or_else(|| Error::NotFound(format!("snapshot {id}")))?;
        let backup = self.snapshot()?;
        let db = self.db_path();
        for suffix in ["-wal", "-shm"] {
            let _ = std::fs::remove_file(db.with_file_name(format!("data.db{suffix}")));
        }
        std::fs::copy(&snap.path, &db)?;
        if let Some(m) = self.applied_manifest()? {
            std::fs::write(self.manifest_path(), m.to_toml())?;
        }
        Ok(backup)
    }

    /// Run `f` inside one transaction. Commits on Ok, rolls back on Err.
    pub fn with_tx<T>(&self, f: impl FnOnce(&Rc<Connection>) -> Result<T>) -> Result<T> {
        let c = Rc::new(self.connect()?);
        c.execute_batch("BEGIN IMMEDIATE")?;
        match f(&c) {
            Ok(v) => {
                c.execute_batch("COMMIT")?;
                Ok(v)
            }
            Err(e) => {
                let _ = c.execute_batch("ROLLBACK");
                Err(e)
            }
        }
    }
}

/// Validate a manifest and turn issues into an error.
pub fn ensure_valid(m: &Manifest) -> std::result::Result<(), Vec<Issue>> {
    let v = validate(m);
    if v.is_empty() { Ok(()) } else { Err(v) }
}
