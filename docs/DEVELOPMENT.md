# How a Kur app fits together

Follow one task from definition to screen in the [Team Tasks template](../templates/tasks/app.toml). The `task` entity declares a title and a status. The `board` page groups tasks by status. The `done` action declares write access to tasks and sets the status to `Done`. That value must match one of the enum options.

## Where to make a change

| Job | Start here | What to check |
| --- | --- | --- |
| Change a label or layout | [Templates](../templates/) and [format reference](SPEC.md) | Existing records still render and filters work |
| Add a UI block | [Block definitions](../crates/kur-core/src/ui.rs) and [browser renderer](../ui/app.js) | Invalid attributes are rejected and valid markup renders |
| Change a query or data type | [Core](../crates/kur-core/src/) | Existing data, snapshots and upgrades |
| Improve generated apps | [Agent](../crates/kur-agent/src/) | The proposed patch leaves unrelated fields and pages alone |
| Change a command | [CLI](../crates/kur-cli/src/main.rs) | Help text, project directory and confirmation behavior |
| Change the local HTTP API | [Server](../crates/kur-server/src/lib.rs) | Both browser and desktop clients |

## Test a template change

Run these commands from the checkout. Choose a new folder for each experiment.

```sh
cargo run --locked -p kur-cli -- validate templates/tasks/app.toml
cargo run --locked -p kur-cli -- init --template tasks --dir ../kur-test-board
cargo run --locked -p kur-cli -- serve --dir ../kur-test-board
```

Bundled templates are compiled into Kur. Rebuild after editing one. A project or user template with the same ID can take precedence. Check `cargo run --locked -p kur-cli -- templates` if the result looks unfamiliar. An existing project has its own copy of the manifest.

Create a card, change its status, refresh, and check that it appears once in the expected column. Test an empty board too. Stop the server, then run the workspace tests.

```sh
cargo test --locked --workspace
```

The optional [Tauri desktop app](../apps/desktop/README.md) is separate from the workspace. Include the platform and the template you used in your [contribution](../CONTRIBUTING.md).
