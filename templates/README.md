# Shared configs

Shareable app configs, like dotfiles. The agent searches these when someone describes their
needs, then combines and adapts them, and designs the pages for that business.

- A folder with **`app.toml`** is a whole app: data, pages, logic, theme.
- A folder with **`part.toml`** is a *part*: a patch that adds one capability to any app
  (merged by name; see "Patches" in [docs/SPEC.md](../docs/SPEC.md)). `kur add <id>` merges one.

| id | kind | For | Look |
|---|---|---|---|
| `visa-agency` | app | Visa applicants, documents, stages, payments, passport-validity rule | sidebar CRM, "today" home, record pages |
| `appointments` | app | Salons, clinics, tutors: customers, services, bookings, visit counter | phone-first, bottom tab bar, rounded |
| `inventory` | app | Products, stock, sales; blocks overselling, flags low stock | top pills, quick-sale form, charts |
| `tasks` | app | Small team task board | one screen, mono, sharp |
| `follow-ups` | part | Reminders with due dates, snooze, done | |
| `expenses` | part | Spending by category and month | |

Add yours: see [CONTRIBUTING.md](../CONTRIBUTING.md#1-templates-no-rust).
Configs are also searched in `~/.kur/templates/` and in folders listed in `KUR_TEMPLATES`.
