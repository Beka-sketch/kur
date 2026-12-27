//! Generic record CRUD driven entirely by the manifest. Values are type-checked
//! and coerced per field type; money is stored as integer minor units.

use crate::manifest::*;
use crate::{Error, Result};
use rusqlite::types::Value as Sql;
use rusqlite::Connection;
use serde::{Deserialize, Serialize};
use serde_json::{Map, Value as Json};
use std::rc::Rc;

pub type Record = Map<String, Json>;

/// Everything a write needs: one connection (one transaction), the manifest,
/// and the hook recursion depth.
#[derive(Clone)]
pub struct Ctx {
    pub conn: Rc<Connection>,
    pub manifest: Rc<Manifest>,
    pub depth: usize,
}

pub const MAX_HOOK_DEPTH: usize = 4;

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct Query {
    /// field -> exact value
    #[serde(default)]
    pub filter: Record,
    /// free text search across text-like fields
    #[serde(default)]
    pub search: Option<String>,
    /// "field" or "-field"
    #[serde(default)]
    pub sort: Option<String>,
    #[serde(default)]
    pub limit: Option<u32>,
}

impl Ctx {
    pub fn new(conn: Rc<Connection>, manifest: Rc<Manifest>) -> Self {
        Self { conn, manifest, depth: 0 }
    }

    fn entity(&self, name: &str) -> Result<&Entity> {
        self.manifest.entity(name).ok_or_else(|| Error::NotFound(format!("entity `{name}`")))
    }
}

fn bad(field: &Field, msg: impl Into<String>) -> Error {
    Error::Record(format!("{}: {}", if field.label.is_empty() { &field.name } else { &field.label }, msg.into()))
}

/// JSON -> SQL value for a field, with validation.
pub fn coerce(ctx: &Ctx, f: &Field, v: &Json) -> Result<Sql> {
    if v.is_null() || v.as_str() == Some("") {
        return Ok(Sql::Null);
    }
    let s = || v.as_str().map(str::to_string).unwrap_or_else(|| v.to_string());
    Ok(match f.kind {
        FieldType::Text | FieldType::Longtext | FieldType::Url => Sql::Text(s()),
        FieldType::Email => {
            let t = s();
            if !t.contains('@') || !t.contains('.') {
                return Err(bad(f, "not a valid email"));
            }
            Sql::Text(t)
        }
        FieldType::Phone => {
            let t = s();
            if t.chars().filter(|c| c.is_ascii_digit()).count() < 5 {
                return Err(bad(f, "not a valid phone number"));
            }
            Sql::Text(t)
        }
        FieldType::Number => Sql::Real(num(f, v)?),
        FieldType::Integer => Sql::Integer(num(f, v)?.round() as i64),
        FieldType::Money => Sql::Integer((num(f, v)? * 100.0).round() as i64),
        FieldType::Bool => Sql::Integer(match v {
            Json::Bool(b) => *b as i64,
            Json::Number(n) => (n.as_f64().unwrap_or(0.0) != 0.0) as i64,
            Json::String(t) => matches!(t.as_str(), "true" | "1" | "yes" | "on") as i64,
            _ => return Err(bad(f, "expected true/false")),
        }),
        FieldType::Date => {
            let t = s();
            chrono::NaiveDate::parse_from_str(&t[..t.len().min(10)], "%Y-%m-%d")
                .map_err(|_| bad(f, "expected a date like 2026-12-31"))?;
            Sql::Text(t[..10].to_string())
        }
        FieldType::Datetime => {
            let t = s();
            let ok = chrono::NaiveDateTime::parse_from_str(&t, "%Y-%m-%dT%H:%M").is_ok()
                || chrono::NaiveDateTime::parse_from_str(&t, "%Y-%m-%dT%H:%M:%S").is_ok()
                || chrono::NaiveDateTime::parse_from_str(&t, "%Y-%m-%d %H:%M:%S").is_ok();
            if !ok {
                return Err(bad(f, "expected a date-time like 2026-12-31T14:30"));
            }
            Sql::Text(t)
        }
        FieldType::Enum => {
            let t = s();
            if !f.options.contains(&t) {
                return Err(bad(f, format!("must be one of: {}", f.options.join(", "))));
            }
            Sql::Text(t)
        }
        FieldType::Ref => {
            let id = num(f, v)? as i64;
            let target = f.ref_to.as_deref().unwrap_or_default();
            let exists: bool = ctx
                .conn
                .query_row(&format!("SELECT 1 FROM \"{}\" WHERE id=?1", table_name(target)), [id], |_| Ok(true))
                .unwrap_or(false);
            if !exists {
                return Err(bad(f, format!("{target} #{id} does not exist")));
            }
            Sql::Integer(id)
        }
    })
}

fn num(f: &Field, v: &Json) -> Result<f64> {
    match v {
        Json::Number(n) => n.as_f64().ok_or_else(|| bad(f, "not a number")),
        Json::String(s) => s.trim().replace([' ', ','], "").parse().map_err(|_| bad(f, "not a number")),
        _ => Err(bad(f, "not a number")),
    }
}

/// SQL -> JSON for a field.
pub fn to_json(f: Option<&Field>, v: Sql) -> Json {
    match (f.map(|f| f.kind), v) {
        (_, Sql::Null) => Json::Null,
        (Some(FieldType::Money), Sql::Integer(c)) => serde_json::json!(c as f64 / 100.0),
        (Some(FieldType::Bool), Sql::Integer(i)) => Json::Bool(i != 0),
        (_, Sql::Integer(i)) => Json::from(i),
        (_, Sql::Real(r)) => serde_json::json!(r),
        (_, Sql::Text(t)) => Json::String(t),
        (_, Sql::Blob(_)) => Json::Null,
    }
}

pub(crate) fn read_rows(ctx: &Ctx, e: &Entity, sql: &str, params: &[Sql]) -> Result<Vec<Record>> {
    let mut st = ctx.conn.prepare(sql)?;
    let names: Vec<String> = st.column_names().iter().map(|s| s.to_string()).collect();
    let rows = st.query_map(rusqlite::params_from_iter(params.iter()), |r| {
        let mut m = Record::new();
        for (i, n) in names.iter().enumerate() {
            let v: Sql = r.get(i)?;
            m.insert(n.clone(), to_json(e.field(n), v));
        }
        Ok(m)
    })?;
    let mut out: Vec<Record> = rows.collect::<std::result::Result<_, _>>()?;
    // Attach labels for references: field "client" -> "client__label"
    for f in e.fields.iter().filter(|f| f.kind == FieldType::Ref) {
        let Some(target) = f.ref_to.as_deref().and_then(|t| ctx.manifest.entity(t)) else { continue };
        let Some(disp) = target.display_field() else { continue };
        for row in out.iter_mut() {
            if let Some(id) = row.get(&f.name).and_then(Json::as_i64) {
                let label: Option<String> = ctx
                    .conn
                    .query_row(
                        &format!("SELECT CAST(\"{disp}\" AS TEXT) FROM \"{}\" WHERE id=?1", target.table_name()),
                        [id],
                        |r| r.get(0),
                    )
                    .ok()
                    .flatten();
                row.insert(format!("{}__label", f.name), label.map(Json::String).unwrap_or(Json::Null));
            }
        }
    }
    Ok(out)
}

pub(crate) fn select_cols(e: &Entity) -> String {
    let mut cols = vec!["id".to_string(), "created_at".into(), "updated_at".into()];
    cols.extend(e.fields.iter().map(|f| format!("\"{}\"", f.name)));
    cols.join(", ")
}

pub fn list(ctx: &Ctx, entity: &str, q: &Query) -> Result<Vec<Record>> {
    let e = ctx.entity(entity)?;
    let mut sql = format!("SELECT {} FROM \"{}\"", select_cols(e), e.table_name());
    let mut wh = vec![];
    let mut params = vec![];
    for (k, v) in &q.filter {
        let f = e.field(k).ok_or_else(|| Error::Record(format!("unknown filter field `{k}`")))?;
        if v.is_null() {
            wh.push(format!("\"{k}\" IS NULL"));
        } else {
            wh.push(format!("\"{k}\" = ?{}", params.len() + 1));
            params.push(coerce_filter(f, v));
        }
    }
    if let Some(s) = q.search.as_deref().filter(|s| !s.trim().is_empty()) {
        let text: Vec<_> = e
            .fields
            .iter()
            .filter(|f| matches!(f.kind, FieldType::Text | FieldType::Longtext | FieldType::Email | FieldType::Phone | FieldType::Enum))
            .map(|f| format!("\"{}\" LIKE ?{}", f.name, params.len() + 1))
            .collect();
        if !text.is_empty() {
            wh.push(format!("({})", text.join(" OR ")));
            params.push(Sql::Text(format!("%{}%", s.trim())));
        }
    }
    if !wh.is_empty() {
        sql.push_str(&format!(" WHERE {}", wh.join(" AND ")));
    }
    let sort = q.sort.clone().unwrap_or_else(|| "-id".into());
    let (col, dir) = match sort.strip_prefix('-') {
        Some(c) => (c.to_string(), "DESC"),
        None => (sort.clone(), "ASC"),
    };
    if e.field(&col).is_some() || RESERVED_FIELDS.contains(&col.as_str()) {
        sql.push_str(&format!(" ORDER BY \"{col}\" {dir}"));
    }
    sql.push_str(&format!(" LIMIT {}", q.limit.unwrap_or(500).min(5000)));
    read_rows(ctx, e, &sql, &params)
}

/// Filters are lenient: they never fail validation, they just match nothing.
fn coerce_filter(f: &Field, v: &Json) -> Sql {
    match (f.kind, v) {
        (FieldType::Money, Json::Number(n)) => Sql::Integer((n.as_f64().unwrap_or(0.0) * 100.0).round() as i64),
        (FieldType::Bool, Json::Bool(b)) => Sql::Integer(*b as i64),
        (_, Json::Number(n)) if n.is_i64() => Sql::Integer(n.as_i64().unwrap()),
        (_, Json::Number(n)) => Sql::Real(n.as_f64().unwrap_or(0.0)),
        (_, Json::Bool(b)) => Sql::Integer(*b as i64),
        (_, Json::String(s)) => Sql::Text(s.clone()),
        _ => Sql::Text(v.to_string()),
    }
}

pub fn get(ctx: &Ctx, entity: &str, id: i64) -> Result<Option<Record>> {
    let e = ctx.entity(entity)?;
    let sql = format!("SELECT {} FROM \"{}\" WHERE id = ?1", select_cols(e), e.table_name());
    Ok(read_rows(ctx, e, &sql, &[Sql::Integer(id)])?.into_iter().next())
}

/// Insert (id = None) or update. Runs before_save/after_save hooks.
/// Returns the saved record.
pub fn save(ctx: &Ctx, entity: &str, id: Option<i64>, data: &Record) -> Result<Record> {
    if ctx.depth > MAX_HOOK_DEPTH {
        return Err(Error::Script("hooks triggered each other too many times (loop?)".into()));
    }
    let e = ctx.entity(entity)?.clone();

    // Start from existing record (update) or defaults (insert).
    let mut rec: Record = match id {
        Some(id) => get(ctx, entity, id)?.ok_or_else(|| Error::NotFound(format!("{entity} #{id}")))?,
        None => {
            let mut r = Record::new();
            for f in &e.fields {
                if let Some(d) = &f.default {
                    r.insert(f.name.clone(), toml_to_json(d));
                }
            }
            r
        }
    };
    for (k, v) in data {
        if e.field(k).is_some() {
            rec.insert(k.clone(), v.clone());
        }
    }

    for h in ctx.manifest.hooks.iter().filter(|h| h.entity == entity && h.on == HookEvent::BeforeSave) {
        rec = crate::script::run_hook(ctx, h, rec)?;
    }

    // Validate + coerce all fields.
    let mut values: Vec<(String, Sql)> = vec![];
    for f in &e.fields {
        let v = rec.get(&f.name).cloned().unwrap_or(Json::Null);
        let sv = coerce(ctx, f, &v)?;
        if f.required && sv == Sql::Null {
            return Err(bad(f, "is required"));
        }
        values.push((f.name.clone(), sv));
    }

    let now = crate::now();
    let new_id = match id {
        Some(id) => {
            let sets: Vec<String> = values.iter().enumerate().map(|(i, (n, _))| format!("\"{n}\" = ?{}", i + 1)).collect();
            let sql = format!(
                "UPDATE \"{}\" SET {}, updated_at = ?{} WHERE id = ?{}",
                e.table_name(),
                sets.join(", "),
                values.len() + 1,
                values.len() + 2
            );
            let mut p: Vec<Sql> = values.into_iter().map(|(_, v)| v).collect();
            p.push(Sql::Text(now));
            p.push(Sql::Integer(id));
            ctx.conn.execute(&sql, rusqlite::params_from_iter(p.iter()))?;
            id
        }
        None => {
            let cols: Vec<String> = values.iter().map(|(n, _)| format!("\"{n}\"")).collect();
            let ph: Vec<String> = (1..=values.len() + 2).map(|i| format!("?{i}")).collect();
            let sql = format!(
                "INSERT INTO \"{}\" ({}, created_at, updated_at) VALUES ({})",
                e.table_name(),
                cols.join(", "),
                ph.join(", ")
            );
            let mut p: Vec<Sql> = values.into_iter().map(|(_, v)| v).collect();
            p.push(Sql::Text(now.clone()));
            p.push(Sql::Text(now));
            ctx.conn.execute(&sql, rusqlite::params_from_iter(p.iter()))?;
            ctx.conn.last_insert_rowid()
        }
    };

    let saved = get(ctx, entity, new_id)?.expect("just saved");
    for h in ctx.manifest.hooks.iter().filter(|h| h.entity == entity && h.on == HookEvent::AfterSave) {
        crate::script::run_hook(ctx, h, saved.clone())?;
    }
    Ok(saved)
}

pub fn delete(ctx: &Ctx, entity: &str, id: i64) -> Result<()> {
    let e = ctx.entity(entity)?;
    // Refuse to delete records that are still referenced.
    for other in &ctx.manifest.entities {
        for f in other.fields.iter().filter(|f| f.kind == FieldType::Ref && f.ref_to.as_deref() == Some(entity)) {
            let n: i64 = ctx.conn.query_row(
                &format!("SELECT COUNT(*) FROM \"{}\" WHERE \"{}\" = ?1", other.table_name(), f.name),
                [id],
                |r| r.get(0),
            )?;
            if n > 0 {
                return Err(Error::Record(format!("can't delete: {n} {} record(s) still point to it", other.name)));
            }
        }
    }
    ctx.conn.execute(&format!("DELETE FROM \"{}\" WHERE id = ?1", e.table_name()), [id])?;
    Ok(())
}

pub fn aggregate(ctx: &Ctx, stat: &Stat) -> Result<f64> {
    let e = ctx.entity(&stat.entity)?;
    let filter: Record = stat.filter.iter().map(|(k, v)| (k.clone(), toml_to_json(v))).collect();
    let rows = list(ctx, &e.name, &Query { filter, limit: Some(5000), ..Default::default() })?;
    let vals: Vec<f64> = stat
        .field
        .as_deref()
        .map(|f| rows.iter().filter_map(|r| r.get(f).and_then(Json::as_f64)).collect())
        .unwrap_or_default();
    Ok(match stat.agg.as_str() {
        "sum" => vals.iter().sum(),
        "avg" if !vals.is_empty() => vals.iter().sum::<f64>() / vals.len() as f64,
        "avg" => 0.0,
        _ => rows.len() as f64,
    })
}

pub fn toml_to_json(v: &toml::Value) -> Json {
    serde_json::to_value(v).unwrap_or(Json::Null)
}
