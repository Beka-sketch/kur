# Kur

**Build a small app you can keep on your own computer.** Start with a task board, a booking calendar or a stock tracker. Edit one TOML file to change how it works, or ask the optional AI helper to propose a change.

Kur is a Rust runtime with a browser interface. The app definition lives in `app.toml`. Records live separately in SQLite. You can share your design without copying your database.

[Installation guide](docs/INSTALL.md) · [CLI tutorial](docs/FIRST-APP.md) · [Browse templates](templates/README.md) · [Configuration reference](docs/SPEC.md) · [Contribute](CONTRIBUTING.md)

## Summit · a learning centre in Kur

[![Summit displays enrolment trends, outstanding tuition by course and the mix of students in each course](https://raw.githubusercontent.com/Beka-sketch/kur/9fda095ddc001133884152ce38975c8a36e35551/docs/img/summit.jpg)](https://raw.githubusercontent.com/Beka-sketch/kur/bec7c8dbce6bfe6b983c11d1969137dea7656869/Kur-Summit.mp4)

**[Watch the 48-second demo (MP4)](https://raw.githubusercontent.com/Beka-sketch/kur/bec7c8dbce6bfe6b983c11d1969137dea7656869/Kur-Summit.mp4)** · [Try the development example](https://github.com/Beka-sketch/kur/tree/codex/kur-campus-demo/apps/summit)

See a register become a dashboard with an illustrated background. Record a fictional payment, check the updated graph and finish a class in a narrow window. The video uses a temporary Codex bridge and shortened waits. The standalone Linux preview runs without AI.

Summit uses features under development. For the current desktop release, [watch the original 72-second walkthrough](https://github.com/Beka-sketch/kur/releases/download/v0.2.0/Kur-Walkthrough.mp4) or [open the sample shot board](docs/shoot-board.toml).

## Download Kur Desktop

**[Windows installer](https://github.com/Beka-sketch/kur/releases/latest/download/Kur-Windows-x64-Setup.exe)** · **[Mac disk image](https://github.com/Beka-sketch/kur/releases/latest/download/Kur-macOS-Universal.dmg)** · **[Linux DEB](https://github.com/Beka-sketch/kur/releases/latest/download/Kur-Linux-amd64.deb)** · **[RPM](https://github.com/Beka-sketch/kur/releases/latest/download/Kur-Linux-x86_64.rpm)** · **[AppImage](https://github.com/Beka-sketch/kur/releases/latest/download/Kur-Linux-x86_64.AppImage)**

Open Kur, choose **Team Tasks**, then **+ Task**. Add a card and reopen the app to see it saved. Templates work without a terminal, Rust or an AI key. Windows and Linux builds target x86-64. The Mac download includes Apple silicon and Intel. [Read the installation and signing notes](docs/INSTALL.md#before-opening).

![Team Tasks with trial lesson preparation in progress and a classroom booking completed](docs/img/tasks.png)

## Build from source instead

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

Choose a template on first launch. When using Cargo, replace `tasks` in the init command and use a fresh directory for each app.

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

Everyone’s welcome. Kur needs more people to try it and help shape what comes next. A useful first test takes just one card. Add it in **Team Tasks**, close Kur, then reopen it. Did the card come back where you expected?

[Describe where you got stuck](https://github.com/Beka-sketch/kur/issues/new?template=first-run.md), or share a template your team would actually use. Please leave out keys, databases and personal records.

- [Architecture and testing](docs/DEVELOPMENT.md) · [Template and Rust contributions](CONTRIBUTING.md)
- [Format and UI building blocks](docs/SPEC.md)
- [Desktop shell](apps/desktop/README.md) · [Roadmap](ROADMAP.md)

## License

Copyright © 2026 Kur contributors.

Kur is licensed under the [GNU General Public License, version 3 only](LICENSE) (SPDX `GPL-3.0-only`). Kur comes without warranty.
