//! Data queries for page blocks: filters with operators, search, sort,
//! grouping (enum, ref, bool, date buckets) and aggregates. Everything is
//! checked against the manifest and runs as parameterized SQL.

use crate::manifest::*;
use crate::records::{read_rows, Ctx, Record};
use crate::{Error, Result};
use rusqlite::types::Value as Sql;
use serde::Deserialize;
use serde_json::{json, Value as Json};

#[derive(Debug, Clone, Deserialize, Default)]
pub struct DataQuery {
    pub from: String,
    /// Conditions with values already resolved by the renderer.
    #[serde(default, rename = "where")]
    pub conds: Vec<CondValue>,
    #[serde(default)]
    pub sort: Option<String>,
    #[serde(default)]
    pub limit: Option<u32>,
    /// "field" or "date_field:month"
    #[serde(default)]
    pub group: Option<String>,
    /// "count" | "sum:field" | "avg:field" | "min:field" | "max:field"
    #[serde(default)]
    pub agg: Option<String>,
}

#[derive(Debug, Clone, Deserialize)]
pub struct CondValue {
    pub f: String,
    pub op: String,
    #[serde(default)]
    pub v: Json,
}

fn is_textish(k: FieldType) -> bool {
    matches!(k, FieldType::Text | FieldType::Longtext | FieldType::Email | FieldType::Phone | FieldType::Enum | FieldType::Url)
}

/// `today`, `today+7`, `today-30`
fn relative_day(s: &str) -> Option<String> {
    let rest = s.strip_prefix("today")?;
    let n: i64 = if rest.is_empty() { 0 } else { rest.replace(' ', "").parse().ok()? };
    Some((chrono::Local::now().date_naive() + chrono::Duration::days(n)).format("%Y-%m-%d").to_string())
}

fn value_for(f: Option<&Field>, v: &Json) -> Result<Sql> {
    let s = match v {
        Json::String(s) => s.trim().to_string(),
        Json::Bool(b) => return Ok(Sql::Integer(*b as i64)),
        Json::Number(n) => {
            let x = n.as_f64().unwrap_or(0.0);
            return Ok(match f.map(|f| f.kind) {
                Some(FieldType::Money) => Sql::Integer((x * 100.0).round() as i64),
                _ if n.is_i64() => Sql::Integer(n.as_i64().unwrap()),
                _ => Sql::Real(x),
            });
        }
        _ => v.to_string(),
    };
    if let Some(d) = relative_day(&s) {
        return Ok(Sql::Text(d));
    }
    if s == "now" {
        return Ok(Sql::Text(crate::now()));
    }
    let kind = f.map(|f| f.kind);
    let num = || s.replace([' ', ','], "").parse::<f64>().map_err(|_| Error::Record(format!("`{s}` is not a number")));
    Ok(match kind {
        Some(FieldType::Money) => Sql::Integer((num()? * 100.0).round() as i64),
        Some(FieldType::Number) => Sql::Real(num()?),
        Some(FieldType::Integer | FieldType::Ref) => Sql::Integer(num()?.round() as i64),
        Some(FieldType::Bool) => Sql::Integer(matches!(s.as_str(), "true" | "1" | "yes" | "on") as i64),
        _ if f.is_none() && s.parse::<i64>().is_ok() => Sql::Integer(s.parse().unwrap()),
        _ => Sql::Text(s),
    })
}

struct Built {
    where_sql: String,
    params: Vec<Sql>,
}

fn build_where(e: &Entity, conds: &[CondValue]) -> Result<Built> {
    let mut wh = vec![];
    let mut params: Vec<Sql> = vec![];
    for c in conds {
        // an unresolved/empty binding drops the condition (e.g. empty search box)
        if c.v.is_null() || c.v.as_str().is_some_and(|s| s.trim().is_empty()) {
            continue;
        }
        if c.f == "*" {
            let s = c.v.as_str().map(str::to_string).unwrap_or_else(|| c.v.to_string());
            let cols: Vec<String> = e
                .fields
                .iter()
                .filter(|f| is_textish(f.kind))
                .map(|f| format!("\"{}\" LIKE ?{} ESCAPE '\\'", f.name, params.len() + 1))
                .collect();
            if !cols.is_empty() {
                wh.push(format!("({})", cols.join(" OR ")));
                params.push(Sql::Text(format!("%{}%", like_escape(s.trim()))));
            }
            continue;
        }
        let field = e.field(&c.f);
        if field.is_none() && !RESERVED_FIELDS.contains(&c.f.as_str()) {
            return Err(Error::Record(format!("`{}` is not a field of `{}`", c.f, e.name)));
        }
        let col = format!("\"{}\"", c.f);
        if c.v.as_str() == Some("empty") {
            match c.op.as_str() {
                "=" => wh.push(format!("({col} IS NULL OR {col} = '')")),
                "!=" => wh.push(format!("({col} IS NOT NULL AND {col} != '')")),
                _ => return Err(Error::Record("`empty` only works with = and !=".into())),
            }
            continue;
        }
        let op = match c.op.as_str() {
            "=" | "!=" | ">" | ">=" | "<" | "<=" => c.op.as_str(),
            "~" => {
                let s = c.v.as_str().map(str::to_string).unwrap_or_else(|| c.v.to_string());
                wh.push(format!("CAST({col} AS TEXT) LIKE ?{} ESCAPE '\\'", params.len() + 1));
                params.push(Sql::Text(format!("%{}%", like_escape(s.trim()))));
                continue;
            }
            o => return Err(Error::Record(format!("unknown operator `{o}`"))),
        };
        let v = value_for(field, &c.v)?;
        if op == "!=" {
            wh.push(format!("({col} IS NULL OR {col} != ?{})", params.len() + 1));
        } else {
            // dates in datetime fields compare by day when given a plain date
            let lhs = match (field.map(|f| f.kind), &v) {
                (Some(FieldType::Datetime), Sql::Text(t)) if t.len() == 10 => format!("substr({col},1,10)"),
                _ => col,
            };
            wh.push(format!("{lhs} {op} ?{}", params.len() + 1));
        }
        params.push(v);
    }
    Ok(Built { where_sql: if wh.is_empty() { String::new() } else { format!(" WHERE {}", wh.join(" AND ")) }, params })
}

fn like_escape(s: &str) -> String {
    s.replace('\\', "\\\\").replace('%', "\\%").replace('_', "\\_")
}

fn order_by(e: &Entity, sort: Option<&str>) -> String {
    let sort = sort.unwrap_or("-id");
    let parts: Vec<String> = sort
        .split(',')
        .filter_map(|s| {
            let s = s.trim();
            let (c, dir) = match s.strip_prefix('-') {
                Some(c) => (c, "DESC"),
                None => (s, "ASC"),
            };
            (e.field(c).is_some() || RESERVED_FIELDS.contains(&c)).then(|| format!("\"{c}\" {dir}"))
        })
        .collect();
    // Ties (e.g. same date) fall back to insertion order, in the same direction.
    let dir = if sort.trim_start().starts_with('-') { "DESC" } else { "ASC" };
    if parts.is_empty() {
        String::new()
    } else {
        format!(" ORDER BY {}, id {dir}", parts.join(", "))
    }
}

/// (sql expression, result is money)
fn agg_expr(e: &Entity, agg: Option<&str>) -> Result<(String, bool)> {
    let agg = agg.unwrap_or("count");
    if agg == "count" {
        return Ok(("COUNT(*)".into(), false));
    }
    let (kind, f) = agg.split_once(':').ok_or_else(|| Error::Record(format!("bad agg `{agg}`")))?;
    let fd = e.field(f.trim()).ok_or_else(|| Error::Record(format!("agg field `{f}` doesn't exist")))?;
    if !matches!(fd.kind, FieldType::Number | FieldType::Integer | FieldType::Money) {
        return Err(Error::Record(format!("agg field `{f}` isn't numeric")));
    }
    let func = match kind {
        "sum" => "TOTAL",
        "avg" => "AVG",
        "min" => "MIN",
        "max" => "MAX",
        _ => return Err(Error::Record(format!("bad agg `{agg}`"))),
    };
    Ok((format!("{func}(\"{}\")", fd.name), fd.kind == FieldType::Money))
}

fn num(v: Sql, money: bool) -> Json {
    let x = match v {
        Sql::Integer(i) => i as f64,
        Sql::Real(r) => r,
        _ => 0.0,
    };
    let x = if money { x / 100.0 } else { x };
    if x.fract() == 0.0 && x.abs() < 1e15 {
        json!(x as i64)
    } else {
        json!((x * 100.0).round() / 100.0)
    }
}

/// Run a query. Returns rows, a single number (agg without group),
/// or `[{key, label, value}]` (group).
pub fn run(ctx: &Ctx, q: &DataQuery) -> Result<Json> {
    let e = ctx.manifest.entity(&q.from).ok_or_else(|| Error::NotFound(format!("entity `{}`", q.from)))?;
    let b = build_where(e, &q.conds)?;
    let t = e.table_name();

    if let Some(g) = q.group.as_deref().filter(|g| !g.is_empty()) {
        let (gf, bucket) = g.split_once(':').unwrap_or((g, ""));
        let fd = e.field(gf);
        if fd.is_none() && gf != "created_at" {
            return Err(Error::Record(format!("group field `{gf}` doesn't exist")));
        }
        let col = format!("\"{gf}\"");
        let key = match bucket {
            "" => col.clone(),
            "day" => format!("substr({col},1,10)"),
            "month" => format!("substr({col},1,7)"),
            "year" => format!("substr({col},1,4)"),
            "week" => format!("strftime('%Y-W%W', substr({col},1,10))"),
            _ => return Err(Error::Record(format!("bad date bucket `{bucket}`"))),
        };
        let (agg, money) = agg_expr(e, q.agg.as_deref())?;
        let sql = format!("SELECT {key} AS k, {agg} FROM \"{t}\"{} GROUP BY k ORDER BY k", b.where_sql);
        let mut st = ctx.conn.prepare(&sql)?;
        let rows: Vec<(Sql, Sql)> = st
            .query_map(rusqlite::params_from_iter(b.params.iter()), |r| Ok((r.get(0)?, r.get(1)?)))?
            .collect::<std::result::Result<_, _>>()?;
        let key_json = |k: &Sql| crate::records::to_json(fd, k.clone());
        let mut out: Vec<Json> = vec![];
        match fd.map(|f| f.kind) {
            Some(FieldType::Enum) => {
                // every option, in declared order, even when empty
                let f = fd.unwrap();
                for o in &f.options {
                    let v = rows.iter().find(|(k, _)| matches!(k, Sql::Text(t) if t == o)).map(|(_, v)| num(v.clone(), money));
                    out.push(json!({ "key": o, "label": o, "value": v.unwrap_or(json!(0)) }));
                }
            }
            Some(FieldType::Ref) => {
                let target = fd.and_then(|f| f.ref_to.as_deref()).and_then(|n| ctx.manifest.entity(n));
                for (k, v) in &rows {
                    let label = match (k, target.and_then(|t| t.display_field().map(|d| (t, d)))) {
                        (Sql::Integer(id), Some((t, d))) => ctx
                            .conn
                            .query_row(&format!("SELECT CAST(\"{d}\" AS TEXT) FROM \"{}\" WHERE id=?1", t.table_name()), [id], |r| {
                                r.get::<_, Option<String>>(0)
                            })
                            .ok()
                            .flatten()
                            .unwrap_or_else(|| format!("#{id}")),
                        (Sql::Null, _) => "—".into(),
                        (k, _) => key_json(k).to_string(),
                    };
                    out.push(json!({ "key": key_json(k), "label": label, "value": num(v.clone(), money) }));
                }
            }
            _ => {
                for (k, v) in &rows {
                    let kj = if bucket.is_empty() { key_json(k) } else { crate::records::to_json(None, k.clone()) };
                    let label = match &kj {
                        Json::Null => "—".to_string(),
                        Json::String(s) => s.clone(),
                        Json::Bool(b) => if *b { "Yes" } else { "No" }.to_string(),
                        x => x.to_string(),
                    };
                    out.push(json!({ "key": kj, "label": label, "value": num(v.clone(), money) }));
                }
            }
        }
        return Ok(Json::Array(out));
    }

    if q.agg.is_some() {
        let (agg, money) = agg_expr(e, q.agg.as_deref())?;
        let v: Sql = ctx
            .conn
            .query_row(&format!("SELECT {agg} FROM \"{t}\"{}", b.where_sql), rusqlite::params_from_iter(b.params.iter()), |r| r.get(0))?;
        return Ok(num(v, money));
    }

    let sql = format!(
        "SELECT {} FROM \"{t}\"{}{} LIMIT {}",
        crate::records::select_cols(e),
        b.where_sql,
        order_by(e, q.sort.as_deref()),
        q.limit.unwrap_or(500).min(5000)
    );
    let rows: Vec<Record> = read_rows(ctx, e, &sql, &b.params)?;
    Ok(json!(rows))
}
