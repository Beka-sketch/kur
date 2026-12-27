# Roadmap

## v0.1 (now)
- [x] TOML app manifest: entities, views, actions, hooks, theme
- [x] Validation, additive SQLite migrations, snapshots, rollback
- [x] Sandboxed Rhai logic with per-entity permissions, transactional runs
- [x] Agent: BYO key (OpenAI-compatible + Anthropic), template search, plan → build → validate → retry
- [x] Agent helper: change app with diff + approval; ask questions about data
- [x] Components: table, kanban (drag & drop), calendar, dashboard, generated forms, record drawer
- [x] CLI + local server + Tauri desktop shell
- [x] 4 starter templates

## v0.2 (this branch)
- [x] No premade screens: pages are AI-designed markup over ~35 building blocks (layout, content, data, input, links, motion)
- [x] Block catalog in code; the AI's reference is generated from it; every block, binding and link validated
- [x] Query engine for blocks: operators, search, grouping (enum/ref/date buckets), aggregates
- [x] Patches: changes and shared *parts* merge by name; the agent fixes errors with patches
- [x] Parts registry (`part.toml`) + `kur add`; v0.1 views auto-convert (`kur upgrade`)
- [x] AI helper as a Ctrl+K command bar; theme knobs: radius, density, font, helper button
- [x] Configurable output budget / reasoning effort for reasoning models

## v0.3
- [ ] Visual editing: click a block, tell the helper what to change about it
- [ ] Community template registry (git repo index + `kur templates add <url>`), signed templates
- [ ] File/image fields
- [ ] CSV import/export
- [ ] UI translations (ru, ky, ...)
- [ ] Multi-user on LAN (simple PIN login)
- [ ] Prebuilt binaries via GitHub Releases

## v0.4
- [ ] Android build of the desktop shell
- [ ] Scheduled scripts (reminders, daily summaries)
- [ ] Integrations as permissioned host functions (Telegram, WhatsApp, email)
- [ ] Schema merge helper when combining templates with overlapping entities

## Later
- [ ] WASM plugins for heavier logic
- [ ] Optional encrypted sync/backup
