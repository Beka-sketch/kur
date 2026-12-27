# Contributing to Kur

Start with the [first app walkthrough](docs/FIRST-APP.md) or the [code map and test commands](docs/DEVELOPMENT.md). In the examples below, substitute `cargo run --locked -p kur-cli --` for `kur` when running from source.

## 1. Templates (no Rust)

A template is a folder with an `app.toml`:

```
templates/
  tour-agency/
    app.toml        # required
    README.md       # optional: who it's for, what it does
    screenshot.png  # optional
```

1. Build your app with `kur init` / `kur new` / `kur change`, or write `app.toml` by hand ([docs/SPEC.md](docs/SPEC.md)).
2. `kur publish tour-agency` copies it to `~/.kur/templates/tour-agency/` (config only, never data).
3. Check it: `kur validate ~/.kur/templates/tour-agency/app.toml`.
4. Copy the folder into `templates/` and open a pull request.

A **part** is smaller: a `part.toml` patch that adds one capability to any app (an entity,
its logic, a page). See `templates/expenses/part.toml`. Keep its names specific
(`follow_up`, not `item`) so it merges cleanly, and test it with `kur add <id>` on a few apps.

Good templates:
- Fill `description` and `tags` well; the agent finds templates by these words.
- Use `money` for amounts and `enum` for statuses.
- Design the pages for the job, not the tables: a home that answers "what needs me now?",
  detail pages for important records, navigation that suits the app. Other people's AIs copy from yours.
- Keep scripts short and declare only the `reads`/`writes` they need.
- English identifiers (`name`), any language for `label`s.
- No real customer data in defaults or examples.

## 2. Components (JS/CSS)

The UI lives in `ui/` with no build step. Run with live UI reload:

```bash
KUR_UI_DIR=./ui cargo run -p kur-cli -- serve --dir /tmp/demo
```

Adding a new view kind (e.g. `gallery`, `map`, `timeline`):
1. Add it to `ViewKind` in `crates/kur-core/src/manifest.rs` and its checks in `validate.rs`.
2. Render it in `ui/app.js` (`render()` switch).
3. Document it in `docs/SPEC.md` so the AI can use it.

## 3. Core (Rust)

```bash
cargo test --workspace
cargo clippy --workspace
```

- `kur-core` must never lose data. Any change to migrations needs a test in `crates/kur-core/tests/`.
- Anything the AI can produce must go through `validate::validate` before touching the database.
- Script host functions must check permissions (`Perms`).

## Good first issues

- New field types: `file`/`image` (store under `.kur/files/`), `rating`, `color`
- New views: `gallery`, `timeline`, `map`
- CSV import/export per entity
- Translations for UI strings (Russian, Kyrgyz, ...)
- Templates: tour agency, tutoring center, car repair, gym memberships, restaurant orders

## Pull requests

- One topic per PR. Run `cargo test` first.
- Templates: include a short README and, ideally, a screenshot.
- Be kind in reviews.
