# Kur

**Build a small app you can keep on your own computer.** Start with a task board, a booking calendar or a stock tracker. Edit one TOML file to change how it works, or ask the optional AI helper to propose a change.

Kur is a Rust runtime with a browser interface. The app definition lives in `app.toml`. Records live separately in SQLite. You can share your design without copying your database.

[First app guide](docs/FIRST-APP.md) · [Browse templates](templates/README.md) · [Configuration reference](docs/SPEC.md) · [Contribute](CONTRIBUTING.md)

![Team Tasks with trial lesson preparation in progress and a classroom booking completed](docs/img/tasks.png)

## Try a board without an AI key

Install [Rust with Cargo](https://rustup.rs/) and Git. The first build downloads dependencies and needs a native compiler. Run these commands from a terminal where you want to keep the source and a separate demo folder.

```sh
git clone https://github.com/Beka-sketch/kur.git
cd kur
cargo run --locked -p kur-cli -- init --template tasks --dir ../kur-demo
cargo run --locked -p kur-cli -- serve --dir ../kur-demo
```

Open [localhost:4317](http://localhost:4317). Choose **+ Task**, enter **Prepare a trial lesson**, pick **Doing**, and save. Refresh the page. Your card should still be there. The screenshot shows an example board with several cards added by hand.

Stop with **Ctrl+C**. Run just the last command to return to the same board. [Change the board title and see what gets saved](docs/FIRST-APP.md#make-it-yours).

## Pick a starting point

Replace `tasks` in the first command that uses Cargo and choose a fresh directory for each app.

| If you need to… | Start with | Try first |
| --- | --- | --- |
| Plan a week of work | [tasks](templates/tasks/app.toml) | Assign a task to a person |
| Schedule tutoring sessions | [appointments](templates/appointments/app.toml) | Create a customer and service, then book a visit |
| Track shop stock | [inventory](templates/inventory/app.toml) | Try a sale larger than your stock |
| Follow applications through stages | [visa-agency](templates/visa-agency/app.toml) | Move a fictional applicant through the pipeline |

![Example of an application pipeline built from the visa agency template](docs/img/pipeline.png)

## When the template is close

Try a manual edit first. The [walkthrough](docs/FIRST-APP.md) covers validation, previewing changes, snapshots and recovery. The [template library](templates/README.md) also includes reusable expenses and follow-up parts.

For larger changes, the optional assistant can propose pages, fields and actions. For example, ask it to add a priority field and show urgent tasks first. Review the proposed changes before applying them. A hosted provider may receive project context and charge for requests. Start with fictional records.

## Help improve Kur

[Describe where you got stuck](https://github.com/Beka-sketch/kur/issues/new?template=first-run.md), or share a template your team would actually use. Please leave out keys, databases and personal records.

- [Architecture and testing](docs/DEVELOPMENT.md) · [Template and Rust contributions](CONTRIBUTING.md)
- [Format and UI building blocks](docs/SPEC.md)
- [Desktop shell](apps/desktop/README.md) · [Roadmap](ROADMAP.md) · [MIT license](LICENSE)
