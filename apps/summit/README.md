# Summit · a learning centre in Kur

This development example uses fictional enrolments, classes and payment records. It runs on one computer. Keep real student data out of it. There are no staff accounts, access controls between local users, or payment processing. The balance action records a payment already received. It does not charge anyone.

## Try it in Kur

From the repository root, with Rust installed, use a fresh folder.

```sh
mkdir ../summit-demo
cp apps/summit/app.toml ../summit-demo/app.toml
cargo run --locked -p kur-cli -- serve --dir ../summit-demo
```

Open the printed local URL. Choose **Load sample data** once. The sample action requires an empty project. It creates 41 fictional students and five classes scheduled for the day you load it.

1. In **Tuition**, open Ava K. and confirm **Record full payment**. Check **Payments** for $120. The total due should fall from $920 to $800.
2. In **Classes**, finish the first class. Return to **Overview**. You should see four classes left and $320 due for English.
3. Resize the window. If a chart label or class button gets cut off, [tell us your window width and what you saw](https://github.com/Beka-sketch/kur/issues/new?template=first-run.md).

## Build the standalone Linux preview

Install Rust, a C compiler, pkg-config and the GTK 3 and WebKitGTK 4.1 development libraries. From the repository root run

```sh
cargo build --locked --release --manifest-path apps/summit/Cargo.toml
apps/summit/target/release/summit
```

The native executable embeds the definition and Kur runtime. It requires compatible system libraries including GTK 3 and WebKitGTK 4.1. It opens a loopback server on a random port while the window is open. The builder and provider routes are absent. App data lives in `~/.local/share/summit-preview/.kur`. Quit before backing up the whole folder. Never share that folder.

## About the demo

The video uses captured app states with animated pointer movement, condensed waits and two window widths shown side by side. Changes were recorded in one session. Separate windows may need a refresh. The starting register already had a sample loader and actions for payments and classes. Codex supplied a layout through a temporary demo bridge. The campus illustration is an original embedded WebP. After applying the proposal, we fixed the count queries and adjusted the chart grid. The compiled preview uses a fresh sample database. No AI connection is needed to run the completed example.

## License

Summit is licensed under the [GNU General Public License, version 3 only](../../LICENSE).
