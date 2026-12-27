//! The data engine behind page blocks.
use kur_core::query::{run, CondValue, DataQuery};
use kur_core::records::{save, Ctx};
use kur_core::{Manifest, Store};
use serde_json::{json, Value};
use std::rc::Rc;

const APP: &str = r#"
[app]
name = "Q"
[[entity]]
name = "client"
display = "name"
  [[entity.field]]
  name = "name"
  type = "text"
[[entity]]
name = "deal"
  [[entity.field]]
  name = "title"
  type = "text"
  [[entity.field]]
  name = "stage"
  type = "enum"
  options = ["Lead", "Won", "Lost"]
  [[entity.field]]
  name = "amount"
  type = "money"
  [[entity.field]]
  name = "client"
  type = "ref"
  to = "client"
  [[entity.field]]
  name = "closed"
  type = "date"
"#;

fn q(from: &str, w: &[(&str, &str, Value)]) -> DataQuery {
    DataQuery { from: from.into(), conds: w.iter().map(|(f, op, v)| CondValue { f: f.to_string(), op: op.to_string(), v: v.clone() }).collect(), ..Default::default() }
}

#[test]
fn filters_groups_and_aggregates() {
    let dir = tempfile::tempdir().unwrap();
    let store = Store::open(dir.path()).unwrap();
    let m = Manifest::from_toml(APP).unwrap();
    store.apply(&m).unwrap();
    let m = Rc::new(m);
    store
        .with_tx(|c| {
            let ctx = Ctx::new(c.clone(), m.clone());
            let o = |v: Value| v.as_object().unwrap().clone();
            let a = save(&ctx, "client", None, &o(json!({"name": "Aida"})))?;
            let b = save(&ctx, "client", None, &o(json!({"name": "Bek"})))?;
            save(&ctx, "deal", None, &o(json!({"title": "Big 100% deal", "stage": "Won", "amount": 120.5, "client": a["id"], "closed": "2026-01-15"})))?;
            save(&ctx, "deal", None, &o(json!({"title": "Small", "stage": "Won", "amount": 10, "client": b["id"], "closed": "2026-02-01"})))?;
            save(&ctx, "deal", None, &o(json!({"title": "Maybe", "stage": "Lead", "amount": 50, "client": a["id"]})))?;

            // operators + money coercion
            let r = run(&ctx, &q("deal", &[("amount", ">=", json!("50"))]))?;
            assert_eq!(r.as_array().unwrap().len(), 2);
            // contains across all text fields; LIKE wildcards are escaped
            assert_eq!(run(&ctx, &q("deal", &[("*", "~", json!("100%"))]))?.as_array().unwrap().len(), 1);
            assert_eq!(run(&ctx, &q("deal", &[("*", "~", json!("_"))]))?.as_array().unwrap().len(), 0);
            // empty binding = condition skipped
            assert_eq!(run(&ctx, &q("deal", &[("stage", "=", json!(""))]))?.as_array().unwrap().len(), 3);
            // `empty` literal
            assert_eq!(run(&ctx, &q("deal", &[("closed", "=", json!("empty"))]))?.as_array().unwrap().len(), 1);
            // != keeps NULLs
            assert_eq!(run(&ctx, &q("deal", &[("closed", "!=", json!("2026-01-15"))]))?.as_array().unwrap().len(), 2);
            // ref filter + label attached
            let rows = run(&ctx, &q("deal", &[("client", "=", json!(a["id"]))]))?;
            assert_eq!(rows[0]["client__label"], "Aida");

            // aggregate without group: money comes back in currency units
            let mut s = q("deal", &[("stage", "=", json!("Won"))]);
            s.agg = Some("sum:amount".into());
            assert_eq!(run(&ctx, &s)?, json!(130.5));

            // enum group: all options in order, even empty ones
            let mut g = q("deal", &[]);
            g.group = Some("stage".into());
            let out = run(&ctx, &g)?;
            assert_eq!(out, json!([{"key":"Lead","label":"Lead","value":1},{"key":"Won","label":"Won","value":2},{"key":"Lost","label":"Lost","value":0}]));
            // ref group with labels and sums
            g.group = Some("client".into());
            g.agg = Some("sum:amount".into());
            let out = run(&ctx, &g)?;
            assert!(out.as_array().unwrap().iter().any(|x| x["label"] == "Aida" && x["value"] == json!(170.5)));
            // date buckets
            g.group = Some("closed:month".into());
            g.agg = None;
            let out = run(&ctx, &g)?;
            assert!(out.as_array().unwrap().iter().any(|x| x["key"] == "2026-01" && x["value"] == 1));
            // unknown fields are refused, not guessed
            assert!(run(&ctx, &q("deal", &[("nope", "=", json!(1))])).is_err());
            Ok(())
        })
        .unwrap();
}
