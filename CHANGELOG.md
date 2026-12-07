# Changelog

All notable changes to iNetFast are listed here. The format follows [Keep a Changelog](https://keepachangelog.com/en/1.1.0/) and versions follow [Semantic Versioning](https://semver.org/).
The Indonesian version is [CHANGELOG.id.md](CHANGELOG.id.md). Every release needs a section in both files: the release notes and the in-app "What's new" are built from them.

## [0.1.0] - 2026-12-07

### Added
- Multi-connection downloads (up to 32 connections) with dynamic segment splitting.
- Pause and resume, also after restarting the app or the computer.
- Automatic retries on network errors and timeouts.
- Browser integration for Chrome, Edge, Brave, Vivaldi, Opera, Chromium, Firefox and LibreWolf: downloads start in iNetFast automatically. The "ask before downloading" dialog is optional.
- First-run setup guide that checks the extension in every installed browser.
- Firefox extension published on Firefox Add-ons; Chromium browsers load it with "Load unpacked".
- Clipboard monitor: copying a download link opens the add dialog, with no extension needed.
- Queue, categories, global speed limit, proxy (system, HTTP, SOCKS5) and custom user agent.
- English and Indonesian interface.
- Automatic update check at start-up and every 6 hours, with a list of what changed in each update.
- Light and dark mode, tray icon, start on login, desktop notifications.
