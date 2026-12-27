# Kur Desktop

**[Download the desktop edition](https://github.com/Beka-sketch/kur/releases/latest)** · [Install and open a template](../../docs/INSTALL.md)

The Tauri shell opens Kur in a native window and serves the embedded interface on a loopback port for the life of the process. The default project folder is `Kur/my-app` under the current user's home directory. Desktop and CLI projects share the same file format.

## For maintainers

Install Rust, Node.js and the [Tauri platform prerequisites](https://v2.tauri.app/start/prerequisites/). From the repository root, run a local build with a disposable project folder.

```sh
cd apps/desktop/src-tauri
cargo run --locked -- /path/to/an/empty/test-folder
```

Select **Team Tasks**, add a card, quit Kur and launch again with the same folder. Confirm the same card is visible. Check the desktop lockfile separately from the workspace lockfile.

## Packaging

The [desktop workflow](../../.github/workflows/desktop.yml) runs builds on native GitHub runners. From **Actions → Desktop packages → Run workflow**, select the source revision. The workflow uploads artifacts for inspection. It has read-only repository access and does not publish a release.

- **Windows** builds a 64-bit NSIS installer.
- **macOS** builds a universal disk image with an ad hoc signature. The runner checks both slices and verifies the disk image.
- **Linux** builds DEB, RPM and AppImage packages for x86-64.

Before publishing, check the package metadata and launch each available installer in a disposable environment. Test the first project, close and reopen, then check the saved card. A green build alone does not verify an interactive install. Keep the filenames used in the root README stable and regenerate the SHA-256 manifest after renaming files.
