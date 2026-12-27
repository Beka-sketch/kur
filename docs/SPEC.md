# Kur app spec (v0.2)

An app is one TOML file, `app.toml`: data (entities), interface (pages), logic
(actions and hooks) and look (theme). Kur has **no premade layouts or screens**.
It ships building blocks: layout, text, data lists, tables, boards, calendars,
charts, forms, buttons, links, motion. Every page is composed from them in `ui`
markup. You design the whole interface, navigation included.

## [app]

```toml
[app]
name = "Visa Agency"            # required
description = "Track visa applicants, documents and payments"
tags = ["visa", "travel", "crm"]
currency = "USD"                # money display
home = "today"                  # first page (default: first non-layout page)
[app.theme]
accent = "#e11d48"              # any CSS color
mode = "auto"                   # auto | dark | light
motion = "subtle"               # none | subtle | lively
radius = "soft"                 # sharp | soft | round
density = "comfy"               # compact | comfy | airy
font = "system"                 # system | rounded | serif | mono
helper = "corner"               # corner | hidden  (AI helper button; Ctrl+K always works)
```

## [[entity]]: data

```toml
[[entity]]
name = "client"                 # snake_case, unique
label = "Clients"
display = "full_name"           # field shown when referenced elsewhere
  [[entity.field]]
  name = "full_name"            # snake_case; id/created_at/updated_at are automatic and reserved
  label = "Full name"
  type = "text"
  required = true
```

| type | stored as | notes |
|---|---|---|
| text, longtext, url | TEXT | |
| email, phone | TEXT | basic format check |
| number | REAL | |
| integer | INTEGER | |
| money | INTEGER minor units | use for all prices/amounts; never float |
| bool | INTEGER 0/1 | |
| date | TEXT `YYYY-MM-DD` | |
| datetime | TEXT `YYYY-MM-DDTHH:MM` | |
| enum | TEXT | needs `options = ["a","b"]` |
| ref | INTEGER id | needs `to = "<entity>"` |

Optional per field: `required`, `default`, `options`, `to`, `renamed_from = "old"`.
Migrations are additive only: removing a field or entity hides it; its data stays.

## [[page]]: interface

```toml
[[page]]
name = "client"                 # snake_case; route #/client?id=3
title = "Client"
params = ["id"]                 # URL parameters, read as {params.id}
layout = "shell"                # optional: render inside page `shell` at its <slot/>
ui = '''
<record from="client" id="{params.id}" as="c">
  <stack gap="lg" enter="rise">
    <row align="center">
      <avatar name="{c.full_name}"/>
      <heading>{c.full_name}</heading>
      <spacer/>
      <button variant="soft" icon="edit" edit="client:{c.id}">Edit</button>
    </row>
    <fields of="c" skip="full_name"/>
    <section title="Applications">
      <each from="application" where="client = {c.id}" sort="-created_at" as="a" empty="No applications yet">
        <card hover="lift" inspect="application:{a.id}">
          <row><text weight="medium">{a.title}</text><spacer/><badge tone="info">{a.stage}</badge></row>
        </card>
      </each>
    </section>
  </stack>
</record>
'''
```

A **layout page** is any page another page names in `layout`; it holds the
shared frame (navigation, header) and marks the content spot with `<slot/>`.
Use none, one, or several layouts. Navigation is just blocks: a sidebar is a
`<split>` with a `<nav variant="sidebar">`, a phone-style app is a `<nav variant="bar">`
at the bottom, a one-page app needs no nav at all.

### Markup rules

HTML-like. Attributes may be unquoted; `<x/>` self-closes; leaf blocks (marked `/`
in the table) need no closing tag. Text goes inside `text`, `heading`, `badge`,
`button`, `link`, `card` and the like.

**Bindings** `{...}` work in text and attribute values:
`{c.full_name}` (a record in scope), `{c.client__label}` (display text of a ref field),
`{params.id}`, `{state.q}`, `{app.name}`, `{today}`, `{now}`.
Only one level deep: use `<record>` to load a related record.
Filters: `{c.fee|money}` `{c.date|date}` `{c.when|datetime}` `{c.when|time}`
`{c.created_at|ago}` `{x|number}` `{x|percent}` `{x|upper}` `{x|lower}` `{x|default:—}`.

**Scope**: `<each>`, `<table>`, `<board>`, `<calendar>`, `<record>` put a record in scope
under `as` (default: the entity name). `<each group="...">` puts a group in scope instead:
`{g.key}`, `{g.label}`, `{g.value}`.

**Data attributes** (on each, table, board, calendar, stat, chart):
- `from="entity"`
- `where="status = Paid, amount >= 100, client = {params.id}, * ~ {state.q}, due <= today+7"`:
  operators `= != > >= < <= ~` (`~` contains; `*` searches all text fields).
  Values: literals, bindings, `today`, `today+7`, `today-30`, `now`, `empty`, `true`/`false`.
  A condition whose binding is empty is skipped, so an empty search box shows everything.
  Quote values that contain commas: `stage = 'Paid, late'`.
- `sort="-created_at"` (comma-separated, `-` = descending), `limit="10"`
- `group="status"` or a date bucket `group="date:month"` (`:day :week :month :year`)
- `agg="count"` | `"sum:amount"` | `"avg:amount"` | `"min:x"` | `"max:x"`

**State**: page-local values. `<search bind="state.q"/>`, `<select bind="state.stage" options="application.stage"/>`,
`<tabs bind="state.tab">`, `set="state.view=list"`. State resets when you navigate.

**Linking** (any block; on `table`/`calendar` they apply to each row/event):

| attribute | does |
|---|---|
| `go="page?id={c.id}"` | navigate |
| `open="page?id={c.id}"` | show a page in a side sheet |
| `inspect="client:{c.id}"` | premade record sheet: fields, actions, edit, delete |
| `new="client"` + `preset="status=New, client={params.id}"` | premade create form |
| `edit="client:{c.id}"` | premade edit form |
| `delete="client:{c.id}"` | delete after confirming |
| `run="action_name"` + `record="{c.id}"` + `confirm` | run an action |
| `set="state.tab=done"` | change state |
| `back` / `close` | go back / close the sheet |

**Style** (any block, all optional): `gap`, `pad` = none|xs|sm|md|lg|xl ·
`align` = start|center|end|stretch · `justify` = start|center|end|between ·
`width` = sm|md|lg|xl|full (max width, centered) · `grow` · `wrap` · `center` ·
`surface` = none|panel|raised|sunken|accent|soft|glass · `tone` = accent|muted|good|warn|bad|info|neutral ·
`radius` = sharp|soft|round · `sticky` · `hide` = mobile|desktop.

**Background images** on `stack`, `row` and `card` use `background="{school.banner}"` or a literal base64 data URL (PNG, JPEG or WebP). Kur centers and crops the image to cover the block. Use padding and a contrasting fallback surface. Keep essential information in text. Remote URLs are ignored. Images embedded in the definition are part of any shared config and may be included in AI requests.

**Motion** (any block): `enter` = fade|rise|slide|scale|pop|none, `hover` = lift|glow|tint|grow|none,
`delay="120"` (ms). Items inside each/board/table stagger automatically.
Theme `motion` scales all of it.

### Blocks

{{CATALOG}}

Icons: {{ICONS}}

## [[action]]: buttons that run logic

Rhai scripts in a sandbox: no files, no network, limited time, only the entities in
`reads`/`writes`. A failing script (or `throw "msg"`) rolls everything back.
Place them in the UI with `run="name"` (pass `record="{x.id}"`); `inspect` sheets list
an entity's actions automatically.

```toml
[[action]]
name = "mark_paid"
label = "Mark paid"
entity = "client"
writes = ["client", "payment"]
confirm = true
code = '''
insert("payment", #{ client: record.id, amount: record.fee, date: today() });
record.status = "paid";         // changes to `record` are saved automatically
notify("Payment recorded for " + record.full_name);
'''
```

## [[hook]]: automatic rules

```toml
[[hook]]
name = "passport_check"         # optional; lets later patches replace it
entity = "client"
on = "before_save"              # before_save: edit `record` or throw; after_save: side effects
code = '''
if record.passport_expiry != () && days_between(today(), record.passport_expiry) < 180 {
    throw "Passport must be valid for 6+ months";
}
'''
```

## Script API

```
get(entity, id)             -> map or ()
find(entity, #{field: v})   -> array of maps (exact match)
all(entity)                 -> array of maps
count(entity, #{field: v})  -> int
insert(entity, #{...})      -> saved map    (entity must be in writes)
update(entity, id, #{...})  -> saved map    (entity must be in writes)
notify(text)                -> message shown to the user
today() -> "YYYY-MM-DD"     now() -> "YYYY-MM-DDTHH:MM:SS"
add_days(date, n) -> date   days_between(a, b) -> int (b - a)
throw "message"             -> abort and roll back
```

Rhai notes: maps are `#{ key: value }`; empty value is `()`; `+` joins strings;
money values are decimals (e.g. `12.5`). Ref fields hold the id; lists also include `<field>__label`.

## Patches

Changes and shared "parts" are **patches**: TOML in the same shape, with only what changes.
Items merge by `name` (keys you give replace, keys you omit stay; entity fields merge by name).
`[app]`/`[app.theme]` keys override. Take things away with:

```toml
[[remove]]
page = "old_page"               # also: action, hook, entity, view, field = "entity.field"
```
