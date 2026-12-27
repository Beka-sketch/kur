//! Old (v0.1) apps with fixed views convert to valid composed pages.
use kur_core::{upgrade::upgraded, validate::validate, Manifest};

#[test]
fn legacy_views_become_valid_pages() {
    for t in ["visa-agency", "appointments", "inventory", "tasks"] {
        let src = std::fs::read_to_string(format!("{}/tests/fixtures/legacy-{t}.toml", env!("CARGO_MANIFEST_DIR"))).unwrap();
        let m = Manifest::from_toml(&src).unwrap();
        assert!(!m.views.is_empty());
        let u = upgraded(&m);
        assert!(u.views.is_empty() && u.pages.len() == m.views.len() + 1, "{t}");
        let issues = validate(&u);
        assert!(issues.is_empty(), "{t}: {:#?}\n{}", issues, u.pages.iter().map(|p| format!("--- {}\n{}", p.name, p.ui)).collect::<Vec<_>>().join("\n"));
        assert_eq!(u.app.home.as_deref(), Some(m.views[0].name.as_str()));
    }
}
