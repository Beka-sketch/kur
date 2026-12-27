<p align="center"><img src="docs/img/logo.png" width="72"></p>

<h1 align="center">Kur</h1>
<p align="center"><b>Describe the app you need. AI builds it from community configs. It runs on your machine.</b></p>

*Kur* (Kyrgyz: "build!") is an open-source app runtime written in Rust. It ships building
blocks (layout, text, lists, tables, boards, calendars, charts, forms, buttons, links,
animations) but **no premade apps, screens or layouts**. You bring your own AI key and
describe what you need. The agent searches shared configs (think Linux dotfiles), combines and
adapts them, writes custom logic where nothing fits, **designs every page for your business**,
and shows you a diff before anything changes.

![pipeline](docs/img/pipeline.png)

## Why

- **One file per app.** An app is a single `app.toml`: data, pages, logic, theme. Easy to read, diff, share and fork.
- **The AI designs the interface.** Pages are markup composed from Kur's blocks, so a salon gets a phone-first "today" screen and a warehouse gets dense tables, not the same CRM shell. Every block, binding and link is validated; the AI fixes its own mistakes before you see anything.
- **Configs layer like dotfiles.** Changes and shared *parts* are patches merged by name: `kur add expenses` adds a capability to any app.
- **The AI can't break your data.** It only writes config and sandboxed scripts. Every change is validated, shown as a diff, needs your approval, and is snapshotted first. Undo is one click.
- **Local-first.** SQLite on your machine. Works offline; only the AI helper needs the internet (or a local model).
- **Bring your own key.** OpenAI, Anthropic, OpenRouter, DeepSeek, Groq, Ollama: anything OpenAI-compatible.
- **Anything data-shaped.** CRMs, booking, inventory, task boards, trackers, internal tools.

## Quick start

```bash
git clone https://github.com/Beka-sketch/kur && cd kur
cargo build --release
./target/release/kur serve --dir ~/Kur/my-app      # open http://localhost:4317
```

The first screen lets you pick a template or describe your app. From the terminal:

```bash
export KUR_API_KEY=sk-...                # or ANTHROPIC_API_KEY, or KUR_BASE_URL=http://localhost:11434/v1 for Ollama
export KUR_MODEL=gpt-4o-mini             # any model your provider has

kur new --dir ~/Kur/salon "Beauty salon, 3 masters, online bookings, regular clients get every 6th visit free"
kur change --dir ~/Kur/salon "add a field for the client's birthday and a screen for today's bookings"
kur ask --dir ~/Kur/salon "who hasn't visited in 2 months?"
kur serve --dir ~/Kur/salon --lan        # also usable from your phone on the same Wi-Fi
```

No key? Start from a template: `kur init --template visa-agency --dir ~/Kur/visa`.

Reasoning models (DeepSeek V4, o-series, ...) think before answering. Give them room in
`.kur/config.toml`: `max_tokens = 64000` and optionally `reasoning_effort = "low"` for speed.

Apps from Kur v0.1 (fixed `[[view]]` screens) keep working: they are shown as composed pages.
`kur upgrade` rewrites `app.toml` that way, and the helper can then redesign them.

## How it works

```
your needs ──► agent ──► searches shared configs: apps + parts (local, ~/.kur/templates, community)
                  │
                  ├─► LLM plans, combines, adapts, writes Rhai logic, designs pages from blocks
                  ├─► parse + validate data, logic, markup, bindings, links
                  ├─► on problems: the exact errors go back, the LLM answers with a fixing patch (up to 4×)
                  ▼
             proposal ──► readable diff + migration plan ──► you approve
                                                                │
                              snapshot ◄────────────────────────┘
                                 │
                              additive migration (SQLite) ──► UI re-renders
```

| Piece | What it is |
|---|---|
| `crates/kur-core` | Manifest types, page markup parser + block catalog + validator, patches, query engine, safe migrations, records, Rhai sandbox, snapshots |
| `crates/kur-agent` | BYO-key LLM providers, config registry (apps + parts) + search, build/change/ask loop |
| `crates/kur-server` | Local JSON API + embedded renderer |
| `crates/kur-cli` | The `kur` command |
| `ui/` | The renderer and the blocks: plain JS + CSS, no build step |
| `apps/desktop` | Tauri 2 shell (native window; Android/iOS later) |
| `templates/` | Community configs |

### Safety rules

- Migrations are **additive only**. Removing a field hides it; the data stays. Renames need an explicit `renamed_from`.
- Scripts run in a **sandbox**: no files, no network, operation/time limits, and only the entities they declare in `reads`/`writes`.
- Every script runs inside a **transaction**. If it fails or `throw`s, nothing changes.
- A **snapshot** is taken before every app change. Restoring one snapshots the current state first.
- `kur publish` copies only the config, never your data.

## A tiny app

```toml
[app]
name = "Team Tasks"

[[entity]]
name = "task"
  [[entity.field]]
  name = "title"
  type = "text"
  required = true
  [[entity.field]]
  name = "status"
  type = "enum"
  options = ["To do", "Doing", "Done"]
  default = "To do"

[[page]]
name = "board"
ui = '''
<stack pad="lg" gap="md">
  <row><heading>Tasks</heading><spacer/><button variant="primary" icon="plus" new="task">Task</button></row>
  <board from="task" group="status" as="t">
    <card hover="lift" inspect="task:{t.id}"><text weight="medium">{t.title}</text></card>
  </board>
</stack>
'''

[[action]]
name = "done"
entity = "task"
writes = ["task"]
code = 'record.status = "Done";'
```

Full format: [docs/SPEC.md](docs/SPEC.md).

## Contributing

Three ways in, from easiest:

1. **Templates.** Share an app config: no Rust needed. See [templates/README.md](templates/README.md).
2. **Blocks.** Add a building block: its spec in `crates/kur-core/src/ui.rs` (the AI's reference is generated from it) and its renderer in `ui/app.js`.
3. **Core.** Rust: runtime, agent, migrations.

See [CONTRIBUTING.md](CONTRIBUTING.md) and [ROADMAP.md](ROADMAP.md).

## License

MIT
