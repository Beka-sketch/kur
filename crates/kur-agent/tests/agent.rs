use kur_agent::{Agent, Provider, Registry};
use std::path::PathBuf;

fn registry() -> Registry {
    let dir = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../templates");
    let r = Registry::load(&[("bundled".into(), dir)]);
    assert!(r.errors.is_empty(), "{:?}", r.errors);
    r
}

#[test]
fn bundled_templates_are_valid_and_searchable() {
    let r = registry();
    assert!(r.templates.len() >= 6);
    assert!(r.get("expenses").unwrap().is_part());
    assert!(!r.get("tasks").unwrap().is_part());
    let hits = r.search("I run a small visa agency, clients pay in parts", 2);
    assert_eq!(hits[0].1.id, "visa-agency");
    let hits = r.search("hair salon bookings", 2);
    assert_eq!(hits[0].1.id, "appointments");
    // the spec the model reads has the generated block catalog in it
    let spec = kur_agent::spec();
    assert!(spec.contains("| `board`") && !spec.contains("{{CATALOG}}"));
}

#[tokio::test]
async fn bad_markup_is_fixed_with_a_patch() {
    let good = std::fs::read_to_string(PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../templates/tasks/app.toml")).unwrap();
    // first answer: the whole app, but one page binds a field that doesn't exist
    let broken = good.replace("{t.title}</text>\n      <row", "{t.headline}</text>\n      <row");
    assert_ne!(broken, good);
    let first = format!("<plan>Use the tasks config.</plan>\n```toml\n{broken}\n```");
    // the fix is a patch: only the page that was wrong
    let fixed_page = &good[good.find("[[page]]\nname = \"board\"").unwrap()..good.find("[[page]]\nname = \"person\"").unwrap()];
    let fix = format!("<plan>Fix the binding.</plan>\n```toml\n{fixed_page}\n```");
    let agent = Agent::new(Provider::mock(vec![&first, &fix]), registry());
    let p = agent.build("todo list for my team").await.unwrap();
    assert_eq!(p.attempts, 2);
    assert_eq!(p.manifest.app.name, "Team Tasks");
    assert!(p.manifest.page("person").is_some(), "patch must keep the other pages");
    assert!(p.templates.contains(&"tasks".to_string()));
    assert!(p.diff.summary.iter().any(|l| l.contains("entity `task`")));
    assert!(p.diff.summary.iter().any(|l| l.contains("page `board`")));
}

#[tokio::test]
async fn change_is_a_patch_and_keeps_the_rest() {
    let m = registry().get("tasks").unwrap().manifest.clone();
    let reply = r#"<plan>Add a priority and show it.</plan>
```toml
[[entity]]
name = "task"
  [[entity.field]]
  name = "priority"
  type = "enum"
  options = ["Low", "High"]

[[page]]
name = "person"
ui = "<record from=\"member\" id=\"{params.id}\" as=\"m\"><heading>{m.name}</heading></record>"
```"#;
    let agent = Agent::new(Provider::mock(vec![reply]), registry());
    let p = agent.change(&m, "add task priority").await.unwrap();
    let task = p.manifest.entity("task").unwrap();
    assert!(task.field("priority").is_some() && task.field("title").is_some());
    assert_eq!(p.manifest.page("person").unwrap().params, vec!["id".to_string()], "omitted keys are kept");
    assert!(p.manifest.page("board").is_some());
    assert!(p.diff.summary.iter().any(|l| l.contains("task.priority")));
    assert!(p.toml.contains("name = \"board\""), "proposal carries the complete app.toml");
}

#[tokio::test]
async fn ask_runs_readonly_script() {
    let dir = tempfile::tempdir().unwrap();
    let store = kur_core::Store::open(dir.path()).unwrap();
    let m = registry().get("tasks").unwrap().manifest.clone();
    store.apply(&m).unwrap();
    let agent = Agent::new(
        Provider::mock(vec!["```rhai\ncount(\"task\", #{})\n```", "You have 0 tasks."]),
        registry(),
    );
    let a = agent.ask(&store, &m, "how many tasks?").await.unwrap();
    assert_eq!(a.data, serde_json::json!(0));
    assert_eq!(a.text, "You have 0 tasks.");

    // a script that tries to write is refused, agent retries, then gives up
    let agent = Agent::new(
        Provider::mock(vec![
            "```rhai\ninsert(\"task\", #{title: \"x\"})\n```",
            "```rhai\ninsert(\"task\", #{title: \"x\"})\n```",
            "```rhai\ninsert(\"task\", #{title: \"x\"})\n```",
        ]),
        registry(),
    );
    assert!(agent.ask(&store, &m, "add a task").await.is_err());
}

/// Every bundled template's logic actually runs.
#[test]
fn template_logic_runs() {
    use kur_core::records::{save, Ctx};
    use kur_core::script::run_action;
    use serde_json::json;
    use std::rc::Rc;
    let r = registry();
    let obj = |v: serde_json::Value| v.as_object().unwrap().clone();
    let open = |id: &str| {
        let dir = tempfile::tempdir().unwrap();
        let store = kur_core::Store::open(dir.path()).unwrap();
        let m = r.get(id).unwrap().manifest.clone();
        store.apply(&m).unwrap();
        (dir, store, Rc::new(m))
    };

    // inventory: sale decrements stock, sets total, flags low stock, refuses overselling
    let (_d, s, m) = open("inventory");
    s.with_tx(|c| {
        let ctx = Ctx::new(c.clone(), m.clone());
        let p = save(&ctx, "product", None, &obj(json!({"name": "Cola", "price": 1.5, "stock": 6})))?;
        assert_eq!(p["low"], false);
        let sale = save(&ctx, "sale", None, &obj(json!({"product": p["id"], "qty": 2})))?;
        assert_eq!(sale["total"], 3.0);
        let p = kur_core::records::get(&ctx, "product", p["id"].as_i64().unwrap())?.unwrap();
        assert_eq!(p["stock"], 4);
        assert_eq!(p["low"], true);
        assert!(save(&ctx, "sale", None, &obj(json!({"product": p["id"], "qty": 99}))).is_err());
        let out = run_action(&ctx, m.action("restock").unwrap(), p["id"].as_i64())?;
        assert_eq!(out.record.unwrap()["low"], false);
        Ok(())
    })
    .unwrap();

    // visa: payment + stage advance + passport rule
    let (_d, s, m) = open("visa-agency");
    s.with_tx(|c| {
        let ctx = Ctx::new(c.clone(), m.clone());
        let cl = save(&ctx, "client", None, &obj(json!({"full_name": "Aida", "phone": "+996 555 123 456", "passport_expiry": "2027-01-01"})))?;
        let app = save(&ctx, "application", None, &obj(json!({"title": "Aida China", "client": cl["id"], "visa_type": "Tourist", "price": 120})))?;
        let id = app["id"].as_i64();
        let out = run_action(&ctx, m.action("take_payment").unwrap(), id)?;
        assert_eq!(out.record.unwrap()["paid"], 120.0);
        run_action(&ctx, m.action("advance").unwrap(), id)?; // Lead -> Collecting
        let err = run_action(&ctx, m.action("advance").unwrap(), id).unwrap_err(); // -> Submitted blocked by passport rule
        assert!(err.to_string().contains("6 months"), "{err}");
        Ok(())
    })
    .unwrap();

    // appointments: price copied from service, visits counted
    let (_d, s, m) = open("appointments");
    s.with_tx(|c| {
        let ctx = Ctx::new(c.clone(), m.clone());
        let cu = save(&ctx, "customer", None, &obj(json!({"name": "Bek"})))?;
        let sv = save(&ctx, "service", None, &obj(json!({"name": "Haircut", "price": 8})))?;
        let b = save(&ctx, "booking", None, &obj(json!({"customer": cu["id"], "service": sv["id"], "when": "2026-12-20T10:00"})))?;
        assert_eq!(b["price"], 8.0);
        let out = run_action(&ctx, m.action("complete").unwrap(), b["id"].as_i64())?;
        assert_eq!(out.messages, vec!["Bek: visit #1"]);
        Ok(())
    })
    .unwrap();
}
