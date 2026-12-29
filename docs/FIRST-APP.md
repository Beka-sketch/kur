# Your first Kur app

For the desktop edition, follow the [graphical setup guide](INSTALL.md). For the CLI, follow the [source setup](../README.md#build-from-source-instead) first. Run commands below from the cloned `kur` directory. Keep the same demo path throughout. No AI provider is needed for the board or manual edits.

## Plan a trial lesson

1. Choose **+ Person**, enter **Sam**, and save.
2. Choose **+ Task**, enter **Book a classroom**, select Sam under **Owner**, and save.
3. Add **Prepare a trial lesson** with status **Doing**. Set the status filter to **Doing**. Only the second task should be visible on a fresh board.
4. Reset the filter to **Every status** and refresh. Both tasks should return.

## Make it yours

Stop the server with **Ctrl+C**. In `../kur-demo/app.toml`, change the first `name = "Team Tasks"` under `[app]` to `name = "Tutor Studio"`. Leave the entity names alone. The board heading uses `{app.name}`, so this edit also changes the heading.

```sh
cargo run --locked -p kur-cli -- validate ../kur-demo/app.toml
cargo run --locked -p kur-cli -- plan --dir ../kur-demo
cargo run --locked -p kur-cli -- apply --dir ../kur-demo
cargo run --locked -p kur-cli -- history --dir ../kur-demo
cargo run --locked -p kur-cli -- serve --dir ../kur-demo
```

Read the plan and confirm the change when prompted. A title edit should not require adding a database column. Reopen the board. You should see **Tutor Studio** above your existing cards.

## Count tasks by status

Stop the server. In `../kur-demo/app.toml`, find the page with `name = "board"`. Add this chart inside its `ui` block, just above the opening `<board` tag.

```xml
<chart kind="bar" label="Tasks by status" from="task" group="status"
       agg="count" where="* ~ {state.q}, status = {state.status}"/>
```

Run the commands in [Make it yours](#make-it-yours) again, from `validate` through `serve`. The chart counts `task` records by their `status`. Its `where` filter matches the board's search and status filters.

With both filters clear, the two tasks above give **To do 1**, **Doing 1** and **Done 0**. Drag **Book a classroom** to **Doing**. The move saves the new status and the chart updates to **To do 0**, **Doing 2** and **Done 0**.

## Back up and recover

Stop the server and copy the entire demo directory, including the hidden `.kur` directory, before experimenting with important data.

| Path inside the project | Purpose |
| --- | --- |
| `app.toml` | Editable design, actions and pages. Review for private text before sharing. |
| `.kur/data.db` | SQLite records and applied configuration |
| `.kur/snapshots/` | Local recovery copies. These can contain private data. |
| `.kur/config.toml` | Optional provider settings. Keep private. |

To restore a snapshot, run `cargo run --locked -p kur-cli -- undo --dir ../kur-demo` and check the proposed snapshot before confirming. Restoring a database can revert records added since the snapshot. A snapshot on the same drive cannot protect against drive failure.

## Try an AI edit

Use a disposable copy. If you already have a provider configured, try the command below. Kur reads project settings and environment variables such as `ANTHROPIC_API_KEY` and `OPENAI_API_KEY`. Keep credentials out of app definitions, shell history and issue reports.

```sh
cargo run --locked -p kur-cli -- change "Add a priority field to tasks and show urgent tasks first" --dir ../kur-demo
```

Check the diff for unrelated changes, then decide whether to accept. Test a new task and reopen an old one. If you prefer to stay offline, use the [format reference](SPEC.md) and manual edit steps instead.

## When something goes wrong

- **Port already in use** — append `--port 4318` to the serve command and open [localhost:4318](http://localhost:4318). Keep the default loopback binding for private demos.
- **App already exists** — run `serve` on the existing folder or choose a different path for a fresh app.
- **Empty board** — check the project path, clear the search box and reset the status filter. Templates start without sample records.
- **Validation failed** — fix the reported field or markup in the demo copy. Run `validate` again before applying.

[Report a first-run problem](https://github.com/Beka-sketch/kur/issues/new?template=first-run.md) with the last step that worked.
