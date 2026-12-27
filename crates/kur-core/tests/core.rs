use kur_core::records::{self, Ctx, Query, Record};
use kur_core::{script, Manifest, Store};
use serde_json::json;
use std::rc::Rc;

const APP: &str = r#"
[app]
name = "Test"

[[entity]]
name = "client"
display = "name"
  [[entity.field]]
  name = "name"
  type = "text"
  required = true
  [[entity.field]]
  name = "status"
  type = "enum"
  options = ["new", "paid"]
  default = "new"
  [[entity.field]]
  name = "fee"
  type = "money"

[[entity]]
name = "payment"
  [[entity.field]]
  name = "client"
  type = "ref"
  to = "client"
  required = true
  [[entity.field]]
  name = "amount"
  type = "money"

[[view]]
name = "clients"
kind = "kanban"
entity = "client"
group_by = "status"

[[hook]]
entity = "client"
on = "before_save"
code = 'record.name.trim(); if record.name == "" { throw "name is empty" }'

[[action]]
name = "mark_paid"
entity = "client"
writes = ["client", "payment"]
code = '''
insert("payment", #{ client: record.id, amount: record.fee });
record.status = "paid";
notify("paid " + record.name);
'''

[[action]]
name = "sneaky"
entity = "client"
code = 'insert("payment", #{ client: record.id, amount: 1.0 })'

[[action]]
name = "forever"
entity = "client"
code = 'loop { }'
"#;

fn setup() -> (tempfile::TempDir, Store, Manifest) {
    let dir = tempfile::tempdir().unwrap();
    let store = Store::open(dir.path()).unwrap();
    let m = Manifest::from_toml(APP).unwrap();
    store.apply(&m).unwrap();
    (dir, store, m)
}

fn rec(v: serde_json::Value) -> Record {
    v.as_object().unwrap().clone()
}

#[test]
fn validates_bad_manifests() {
    let mut m = Manifest::from_toml(APP).unwrap();
    m.entities[1].fields[0].ref_to = Some("ghost".into());
    m.views[0].group_by = Some("name".into());
    m.actions[0].code = "let x = ;".into();
    let issues = kur_core::validate::validate(&m);
    assert_eq!(issues.len(), 3, "{issues:#?}");
}

#[test]
fn crud_money_enum_defaults_hooks() {
    let (_d, store, m) = setup();
    let m = Rc::new(m);
    store
        .with_tx(|c| {
            let ctx = Ctx::new(c.clone(), m.clone());
            let r = records::save(&ctx, "client", None, &rec(json!({"name": "  Aida  ", "fee": "1 250.50"})))?;
            assert_eq!(r["name"], "Aida"); // trimmed by hook
            assert_eq!(r["status"], "new"); // default
            assert_eq!(r["fee"], 1250.5); // money round-trips exactly
            assert!(records::save(&ctx, "client", None, &rec(json!({"name": "x", "status": "weird"}))).is_err());
            assert!(records::save(&ctx, "client", None, &rec(json!({"name": "   "}))).is_err()); // hook throws
            Ok(())
        })
        .unwrap();
}

#[test]
fn actions_respect_permissions_and_roll_back() {
    let (_d, store, m) = setup();
    let m = Rc::new(m);
    let id = store
        .with_tx(|c| Ok(records::save(&Ctx::new(c.clone(), m.clone()), "client", None, &rec(json!({"name": "Bek", "fee": 100})))?["id"].as_i64().unwrap()))
        .unwrap();

    let out = store.with_tx(|c| script::run_action(&Ctx::new(c.clone(), m.clone()), m.action("mark_paid").unwrap(), Some(id))).unwrap();
    assert_eq!(out.messages, vec!["paid Bek"]);
    assert_eq!(out.record.unwrap()["status"], "paid");

    let err = store.with_tx(|c| script::run_action(&Ctx::new(c.clone(), m.clone()), m.action("sneaky").unwrap(), Some(id))).unwrap_err();
    assert!(err.to_string().contains("permission denied"), "{err}");

    let err = store.with_tx(|c| script::run_action(&Ctx::new(c.clone(), m.clone()), m.action("forever").unwrap(), Some(id))).unwrap_err();
    assert!(err.to_string().contains("too long"), "{err}");

    let payments = store.with_tx(|c| records::list(&Ctx::new(c.clone(), m.clone()), "payment", &Query::default())).unwrap();
    assert_eq!(payments.len(), 1);
    assert_eq!(payments[0]["client__label"], "Bek");

    // can't delete a client that payments point to
    assert!(store.with_tx(|c| records::delete(&Ctx::new(c.clone(), m.clone()), "client", id)).is_err());
}

#[test]
fn migrations_never_lose_data_and_rollback_works() {
    let (_d, store, m) = setup();
    let rc = Rc::new(m.clone());
    store.with_tx(|c| records::save(&Ctx::new(c.clone(), rc.clone()), "client", None, &rec(json!({"name": "Nur", "fee": 5})))).unwrap();

    // rename `name` -> `full_name`, remove `fee`, add `phone`
    let mut m2 = m.clone();
    let e = &mut m2.entities[0];
    e.fields[0].name = "full_name".into();
    e.fields[0].renamed_from = Some("name".into());
    e.display = Some("full_name".into());
    e.fields.retain(|f| f.name != "fee");
    e.fields.push(kur_core::manifest::Field {
        name: "phone".into(), label: String::new(), kind: kur_core::manifest::FieldType::Phone,
        required: false, options: vec![], ref_to: None, default: None, renamed_from: None,
    });
    m2.hooks[0].code = "record".into();
    m2.actions.clear();
    let plan = store.plan(&m2).unwrap();
    assert_eq!(plan.steps.len(), 2, "{plan:#?}"); // rename + add
    assert!(plan.notes.iter().any(|n| n.contains("fee")));
    let (_, snap) = store.apply(&m2).unwrap();

    let rc2 = Rc::new(m2);
    let rows = store.with_tx(|c| records::list(&Ctx::new(c.clone(), rc2.clone()), "client", &Query::default())).unwrap();
    assert_eq!(rows[0]["full_name"], "Nur");

    store.rollback(&snap.unwrap().id).unwrap();
    assert_eq!(store.applied_manifest().unwrap().unwrap(), m);
    let rows = store.with_tx(|c| records::list(&Ctx::new(c.clone(), rc.clone()), "client", &Query::default())).unwrap();
    assert_eq!(rows[0]["name"], "Nur");
    assert_eq!(rows[0]["fee"], 5.0);
}
