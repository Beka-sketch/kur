//! Sandboxed Rhai runtime for AI-written (or human-written) logic.
//!
//! What a script CAN do: compute, and call the host functions below, but only
//! on entities it declared in `reads` / `writes`.
//! What it CAN'T do: touch files, the network, the OS, `eval`, or run forever
//! (operation, depth and size limits). Every run happens inside the caller's
//! transaction, so a failing script changes nothing.
//!
//! Host API (available in every script):
//!   get(entity, id)            -> map or ()
//!   find(entity, #{field: v})  -> array of maps (exact match filter)
//!   all(entity)                -> array of maps
//!   count(entity, #{...})      -> int
//!   insert(entity, #{...})     -> saved map          (needs writes)
//!   update(entity, id, #{...}) -> saved map          (needs writes)
//!   notify(text)               -> show a message to the user
//!   today() -> "YYYY-MM-DD"    now() -> "YYYY-MM-DDTHH:MM:SS"
//!   add_days(date, n) -> date  days_between(a, b) -> int
//!   throw "message"            -> abort and roll back with that message

use crate::manifest::*;
use crate::records::{self, Ctx, Query, Record};
use crate::{Error, Result};
use rhai::{Dynamic, Engine, EvalAltResult, Map, Scope};
use serde_json::Value as Json;
use std::cell::RefCell;
use std::collections::HashSet;
use std::rc::Rc;

#[derive(Debug, Clone, Default, serde::Serialize)]
pub struct RunOutput {
    pub messages: Vec<String>,
    pub result: Json,
    pub record: Option<Record>,
}

#[derive(Clone)]
struct Perms {
    reads: HashSet<String>,
    writes: HashSet<String>,
}

impl Perms {
    fn new(own: &str, reads: &[String], writes: &[String]) -> Self {
        let mut r: HashSet<String> = reads.iter().cloned().collect();
        let w: HashSet<String> = writes.iter().cloned().collect();
        r.insert(own.to_string());
        r.extend(w.iter().cloned()); // you can read what you write
        Self { reads: r, writes: w }
    }
    fn read_all(m: &Manifest) -> Self {
        Self { reads: m.entities.iter().map(|e| e.name.clone()).collect(), writes: HashSet::new() }
    }
    fn can_read(&self, e: &str) -> std::result::Result<(), Box<EvalAltResult>> {
        if self.reads.contains(e) { Ok(()) } else { Err(format!("permission denied: script may not read `{e}` (add it to `reads`)").into()) }
    }
    fn can_write(&self, e: &str) -> std::result::Result<(), Box<EvalAltResult>> {
        if self.writes.contains(e) { Ok(()) } else { Err(format!("permission denied: script may not write `{e}` (add it to `writes`)").into()) }
    }
}

/// Base engine with all limits applied. No host functions.
pub fn sandbox_engine() -> Engine {
    let mut e = Engine::new();
    e.set_max_operations(500_000);
    e.set_max_call_levels(32);
    e.set_max_expr_depths(64, 32);
    e.set_max_string_size(200_000);
    e.set_max_array_size(20_000);
    e.set_max_map_size(5_000);
    e.disable_symbol("eval");
    e.on_print(|_| {});
    e.on_debug(|_, _, _| {});
    e
}

pub fn check_syntax(code: &str) -> std::result::Result<(), String> {
    sandbox_engine().compile(code).map(|_| ()).map_err(|e| e.to_string())
}

fn to_dyn(v: &Json) -> Dynamic {
    rhai::serde::to_dynamic(v).unwrap_or(Dynamic::UNIT)
}

fn from_dyn(d: &Dynamic) -> Json {
    rhai::serde::from_dynamic::<Json>(d).unwrap_or(Json::Null)
}

fn map_to_record(m: &Map) -> Record {
    m.iter().map(|(k, v)| (k.to_string(), from_dyn(v))).collect()
}

fn rec_to_dyn(r: &Record) -> Dynamic {
    to_dyn(&Json::Object(r.clone()))
}

fn host_err(e: Error) -> Box<EvalAltResult> {
    e.to_string().into()
}

fn build_engine(ctx: &Ctx, perms: Perms, messages: Rc<RefCell<Vec<String>>>) -> Engine {
    let mut eng = sandbox_engine();
    let child = Ctx { conn: ctx.conn.clone(), manifest: ctx.manifest.clone(), depth: ctx.depth + 1 };

    {
        let (c, p) = (child.clone(), perms.clone());
        eng.register_fn("get", move |entity: &str, id: i64| -> std::result::Result<Dynamic, Box<EvalAltResult>> {
            p.can_read(entity)?;
            Ok(records::get(&c, entity, id).map_err(host_err)?.map(|r| rec_to_dyn(&r)).unwrap_or(Dynamic::UNIT))
        });
    }
    {
        let (c, p) = (child.clone(), perms.clone());
        eng.register_fn("find", move |entity: &str, filter: Map| -> std::result::Result<rhai::Array, Box<EvalAltResult>> {
            p.can_read(entity)?;
            let q = Query { filter: map_to_record(&filter), limit: Some(5000), ..Default::default() };
            Ok(records::list(&c, entity, &q).map_err(host_err)?.iter().map(rec_to_dyn).collect())
        });
    }
    {
        let (c, p) = (child.clone(), perms.clone());
        eng.register_fn("all", move |entity: &str| -> std::result::Result<rhai::Array, Box<EvalAltResult>> {
            p.can_read(entity)?;
            let q = Query { limit: Some(5000), ..Default::default() };
            Ok(records::list(&c, entity, &q).map_err(host_err)?.iter().map(rec_to_dyn).collect())
        });
    }
    {
        let (c, p) = (child.clone(), perms.clone());
        eng.register_fn("count", move |entity: &str, filter: Map| -> std::result::Result<i64, Box<EvalAltResult>> {
            p.can_read(entity)?;
            let q = Query { filter: map_to_record(&filter), limit: Some(5000), ..Default::default() };
            Ok(records::list(&c, entity, &q).map_err(host_err)?.len() as i64)
        });
    }
    {
        let (c, p) = (child.clone(), perms.clone());
        eng.register_fn("insert", move |entity: &str, data: Map| -> std::result::Result<Dynamic, Box<EvalAltResult>> {
            p.can_write(entity)?;
            let r = records::save(&c, entity, None, &map_to_record(&data)).map_err(host_err)?;
            Ok(rec_to_dyn(&r))
        });
    }
    {
        let (c, p) = (child.clone(), perms.clone());
        eng.register_fn("update", move |entity: &str, id: i64, data: Map| -> std::result::Result<Dynamic, Box<EvalAltResult>> {
            p.can_write(entity)?;
            let r = records::save(&c, entity, Some(id), &map_to_record(&data)).map_err(host_err)?;
            Ok(rec_to_dyn(&r))
        });
    }
    {
        let m = messages.clone();
        eng.register_fn("notify", move |s: &str| m.borrow_mut().push(s.to_string()));
    }
    eng.register_fn("today", || chrono::Local::now().format("%Y-%m-%d").to_string());
    eng.register_fn("now", crate::now);
    eng.register_fn("add_days", |d: &str, n: i64| -> std::result::Result<String, Box<EvalAltResult>> {
        let date = parse_date(d)?;
        Ok((date + chrono::Duration::days(n)).format("%Y-%m-%d").to_string())
    });
    eng.register_fn("days_between", |a: &str, b: &str| -> std::result::Result<i64, Box<EvalAltResult>> {
        Ok((parse_date(b)? - parse_date(a)?).num_days())
    });
    eng
}

fn parse_date(s: &str) -> std::result::Result<chrono::NaiveDate, Box<EvalAltResult>> {
    chrono::NaiveDate::parse_from_str(&s[..s.len().min(10)], "%Y-%m-%d").map_err(|_| format!("not a date: {s}").into())
}

fn run(ctx: &Ctx, perms: Perms, code: &str, record: Option<Record>) -> Result<(RunOutput, Option<Record>)> {
    let messages = Rc::new(RefCell::new(vec![]));
    let eng = build_engine(ctx, perms, messages.clone());
    let mut scope = Scope::new();
    if let Some(r) = &record {
        scope.push("record", rec_to_dyn(r));
    }
    let result = eng
        .eval_with_scope::<Dynamic>(&mut scope, code)
        .map_err(|e| Error::Script(clean_err(&e)))?;
    let after = scope
        .get_value::<Map>("record")
        .map(|m| map_to_record(&m));
    let out = RunOutput { messages: messages.borrow().clone(), result: from_dyn(&result), record: None };
    Ok((out, after))
}

fn clean_err(e: &EvalAltResult) -> String {
    match e {
        EvalAltResult::ErrorRuntime(v, _) => v.to_string(),
        EvalAltResult::ErrorInFunctionCall(_, _, inner, _) => clean_err(inner),
        EvalAltResult::ErrorTooManyOperations(_) => "script took too long (operation limit reached)".into(),
        other => other.to_string(),
    }
}

/// Run a hook. Returns the (possibly modified) record.
pub fn run_hook(ctx: &Ctx, h: &Hook, rec: Record) -> Result<Record> {
    let perms = Perms::new(&h.entity, &h.reads, &h.writes);
    let (_, after) = run(ctx, perms, &h.code, Some(rec.clone()))?;
    Ok(after.unwrap_or(rec))
}

/// Run a user-triggered action, optionally on one record.
/// If the script changes `record` and the action may write its entity, the change is saved.
pub fn run_action(ctx: &Ctx, a: &Action, id: Option<i64>) -> Result<RunOutput> {
    let perms = Perms::new(&a.entity, &a.reads, &a.writes);
    let rec = match id {
        Some(id) => Some(records::get(ctx, &a.entity, id)?.ok_or_else(|| Error::NotFound(format!("{} #{id}", a.entity)))?),
        None => None,
    };
    let (mut out, after) = run(ctx, perms.clone(), &a.code, rec.clone())?;
    if let (Some(id), Some(before), Some(after)) = (id, rec, after) {
        if before != after {
            if !perms.writes.contains(&a.entity) {
                return Err(Error::Permission(format!(
                    "action `{}` changed the record but `{}` is not in its `writes`",
                    a.name, a.entity
                )));
            }
            let child = Ctx { depth: ctx.depth + 1, ..ctx.clone() };
            out.record = Some(records::save(&child, &a.entity, Some(id), &after)?);
        }
    }
    Ok(out)
}

/// Run a read-only query script (used by the AI helper to answer questions).
pub fn run_readonly(ctx: &Ctx, code: &str) -> Result<RunOutput> {
    let (out, _) = run(ctx, Perms::read_all(&ctx.manifest), code, None)?;
    Ok(out)
}
