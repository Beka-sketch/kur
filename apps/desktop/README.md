# Kur desktop

Native window around the Kur runtime (Tauri 2). Same UI and data as `kur serve`.

```bash
cargo install tauri-cli --version "^2"
cd apps/desktop/src-tauri
cargo tauri dev                 # run
cargo tauri dev -- ~/Kur/salon  # open a specific project folder
cargo tauri build               # installer for your OS
```

Linux needs WebKitGTK: `sudo dnf install webkit2gtk4.1-devel` (Fedora) or
`sudo apt install libwebkit2gtk-4.1-dev` (Debian/Ubuntu). Windows and macOS need nothing extra.

Icons: run `cargo tauri icon path/to/logo.png` before `cargo tauri build`.

Mobile (Android/iOS) uses the same shell via `cargo tauri android init` / `cargo tauri ios init`.
The runtime only interprets TOML + Rhai, so no code is compiled on the device.
