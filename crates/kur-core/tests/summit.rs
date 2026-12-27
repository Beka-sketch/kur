use kur_core::{records::{self, Ctx, Query}, script, Manifest, Store};
use std::rc::Rc;

#[test]
fn summit_records_one_payment_and_refuses_duplicates() {
    let root = tempfile::tempdir().unwrap();
    let store = Store::open(root.path()).unwrap();
    let m = Rc::new(Manifest::from_toml(include_str!("../../../apps/summit/app.toml")).unwrap());
    store.apply(&m).unwrap();
    let run = |name: &str, id| {
        store.with_tx(|conn| {
            let ctx = Ctx::new(conn.clone(), m.clone());
            script::run_action(&ctx, m.action(name).unwrap(), id)
        })
    };
    run("sample", None).unwrap();
    assert!(run("sample", None).is_err());
    run("settle", Some(1)).unwrap();
    assert!(run("settle", Some(1)).is_err());
    run("finish", Some(1)).unwrap();
    store.with_tx(|conn| {
        let ctx = Ctx::new(conn.clone(), m.clone());
        let students = records::list(&ctx, "student", &Query::default())?;
        assert_eq!(students.len(), 41);
        assert_eq!(students.iter().map(|s| s["balance"].as_f64().unwrap()).sum::<f64>(), 800.0);
        let payments = records::list(&ctx, "payment", &Query::default())?;
        assert_eq!(payments.len(), 1);
        assert_eq!(payments[0]["amount"].as_f64(), Some(120.0));
        assert_eq!(records::get(&ctx, "lesson", 1)?.unwrap()["status"], "Done");
        Ok(())
    }).unwrap();
}
