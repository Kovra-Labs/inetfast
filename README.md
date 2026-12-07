<p align="center"><img src="src-tauri/icons/128x128.png" alt="iNetFast logo" width="96"></p>

<h1 align="center">iNetFast</h1>
<p align="center">A fast, free and open source download manager for Linux and Windows, written in Rust.</p>

## Features

- **Multi-connection downloads** (up to 32 connections) with dynamic segment splitting: when a connection finishes it takes over half of the slowest remaining part.
- **Pause / resume**, including after an app restart or a crash. Progress is saved every 2 seconds.
- **Automatic retries** on network errors and timeouts, with configurable retries and delay. Only the network itself slows a download down.
- **Browser integration** for Chrome, Edge, Brave, Chromium, Vivaldi, Opera, Firefox and LibreWolf through Native Messaging. It takes over downloads so they start in iNetFast automatically (an optional "add download" dialog can be turned on), adds a "Download with iNetFast" context menu, and forwards cookies, referrer and user agent so downloads that need a login keep working.
- **Queue**: set how many downloads run at once.
- **Categories**: Video, Music, Documents, Compressed, Programs, Images and Other, with optional sub-folders.
- **Global speed limit**, proxy support (system, none, HTTP or SOCKS5), and custom user agent and timeouts.
- **Light and dark mode** that follows the system or is toggled from the toolbar.
- **Clipboard monitor**: copy a download link and the add dialog opens, with no extension needed.
- **Tray icon**, start on login, start minimized and desktop notifications.
- **Signed in-app updates** from GitHub Releases, checked at start-up and every 6 hours, with the list of changes shown before installing and a "What's new" note after an update ([CHANGELOG.md](CHANGELOG.md)).
- **English and Indonesian** interface (Settings → General → Language; English by default).

## Install

Download the latest release from the [Releases page](../../releases):

| OS | File |
|---|---|
| Windows | `iNetFast_x.y.z_x64-setup.exe` (recommended) or `.msi` |
| Linux | `.AppImage` (supports auto-update), `.deb` or `.rpm` |

### Browser extension

The first time iNetFast starts, it shows a setup guide that lists your browsers and whether the extension is connected in each. **Check the extension in every browser you use.** The full step-by-step guide for each browser is in [docs/install-extension.md](docs/install-extension.md).

- **Firefox / LibreWolf:** install **iNetFast Integration** from [Firefox Add-ons](https://addons.mozilla.org/firefox/addon/inetfast-integration/).
- **Chrome / Edge / Brave / Vivaldi / Opera / Chromium:** turn on *Developer mode* on the browser's extensions page, click *Load unpacked*, and pick the extension folder that the app keeps up to date (the setup guide shows the path). The ID is fixed through the `key` in `manifest.json`, so it always matches the native host allow-list.
- **No extension:** the clipboard monitor opens the add dialog when you copy a download link.

Privacy: see [PRIVACY.md](PRIVACY.md).

## Development

Builds for distribution are made **only on GitHub Actions**. Locally you only run dev mode.

```bash
# 1. System packages (Debian/Ubuntu/Kali)
./scripts/install-linux-deps.sh
# 2. Rust (if missing)
curl --proto '=https' --tlsv1.2 -sSf https://sh.rustup.rs | sh
# 3. Run
./scripts/dev.sh            # cargo tauri dev (or cargo run -p inetfast)
cargo test -p inetfast-core # engine tests
```

The UI is plain HTML, CSS and JS in `ui/`, so there is no Node or bundler step.

Dev builds only run; they install nothing on your system. They keep settings and history in separate folders (`com.inetfast.desktop.dev`), do not register with browsers or start on login, and do not add a desktop entry. To test the extension against a dev build, click **Settings → Browser → Register with browsers** once, and **Unregister** when you are done.

### Project layout

```
crates/inetfast-core/   download engine (no GUI): segments, resume, queue, limiter
src-tauri/              desktop app: commands, tray, updater, browser bridge, native host
ui/                     interface (HTML/CSS/JS)
extension/              browser extension (MV3, Chromium + Firefox)
.github/workflows/      CI and release builds
```

### How browser integration works

```
extension ──native messaging──▶ inetfast (host mode, same binary)
                                   │  127.0.0.1:<random port> + secret token
                                   ▼
                            running iNetFast app  (started automatically if closed)
```

## Releasing

1. Generate the updater signing key once with `cargo tauri signer generate -w ~/.tauri/inetfast.key`, then put the public key into `src-tauri/tauri.conf.json` → `plugins.updater.pubkey`.
2. Add these repository secrets: `TAURI_SIGNING_PRIVATE_KEY` (the content of the key file) and `TAURI_SIGNING_PRIVATE_KEY_PASSWORD`. For the Firefox add-on also add `AMO_API_KEY` and `AMO_API_SECRET` (see [docs/publishing-firefox.md](docs/publishing-firefox.md)).
3. Bump the version in `src-tauri/Cargo.toml` and add a section for it to **both** `CHANGELOG.md` and `CHANGELOG.id.md` (a test fails otherwise), then push a tag such as `v0.1.0`. The workflow builds Windows and Linux installers, creates a draft release whose notes (also shown in the app's update dialog) come from the changelogs, with `latest.json` for the updater, attaches the Chrome and Firefox extension zips, and submits the Firefox add-on to addons.mozilla.org.
4. The extension has its own version. Bump `extension/manifest.json` only when `extension/` changes; an unchanged version is skipped on AMO.

## License

[MIT](LICENSE)
