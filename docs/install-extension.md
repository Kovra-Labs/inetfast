# Installing the iNetFast browser extension

iNetFast takes over a download only in a browser that has the **iNetFast Integration** extension installed and switched on. **Check every browser you use.** A browser without the extension keeps downloading files by itself.

The app shows this guide the first time it starts. You can open it again from **Settings → Browser → Browser setup guide**. The guide also shows whether each browser has connected yet.

> Install the iNetFast app first. It registers itself with your browsers every time it starts (**Settings → Browser → Register with browsers** does it on demand).

## Firefox and LibreWolf (Firefox Add-ons)

Requires Firefox 140 or later.

1. Open the add-on page: <https://addons.mozilla.org/firefox/addon/inetfast-integration/> (or use **Open Firefox Add-ons** in the setup guide).
2. Click **Add to Firefox**.
3. Click **Add** in the permission prompt.
4. Download any file (for example a `.zip`) to test it. It should appear in iNetFast and not in the Firefox downloads panel.

## Chrome, Edge, Brave, Vivaldi, Opera and Chromium (Load unpacked)

The extension is not in the Chrome Web Store yet, so it is loaded from a folder that ships with the app.

**Extension folder**

| Install type | Folder |
|---|---|
| Linux (.deb, .rpm, AppImage) | `~/.local/share/com.inetfast.desktop/extension` |
| Windows | `%APPDATA%\com.inetfast.desktop\extension` |

The app refreshes this folder every time it starts. Leave it where it is: the browser loads the extension from it at every start. The setup guide has **Open folder** and **Copy path** buttons.

**Steps** (the same in every Chromium-based browser; only the address differs):

1. Type the extensions address into the address bar and press Enter:

   | Browser | Address |
   |---|---|
   | Google Chrome, Chromium | `chrome://extensions` |
   | Microsoft Edge | `edge://extensions` |
   | Brave | `brave://extensions` |
   | Vivaldi | `vivaldi://extensions` |
   | Opera | `opera://extensions` |

2. Turn on **Developer mode**. In Chrome, Brave, Vivaldi and Chromium the switch is at the top right; in Edge it is in the left sidebar; in Opera it is at the top of the page.
3. Click **Load unpacked**.
4. Select the extension folder from the table above and confirm.
5. Make sure **iNetFast Integration** is switched on. Optionally pin it to the toolbar via the puzzle-piece icon.
6. Download any file to test it.

**After an app update:** open the extensions page and click the reload icon on the iNetFast Integration card, or restart the browser.

**Notes**
- Chrome may show a "Disable developer mode extensions" warning at start-up. Click the close button (×), not *Disable*.
- The extension ID is always `aogljnobbcjoleemlkppgebbpnkhhimj`. The app only accepts messages from that ID (add more IDs in **Settings → Browser** if needed).

## Without an extension: clipboard monitor

Copy a download link (right-click → *Copy link*) and iNetFast opens the add dialog with it. It reacts only to links whose file type is in **Settings → Browser → File types to capture**. Turn it on or off in **Settings → Browser** or in the setup guide.

## Troubleshooting

| Problem | Fix |
|---|---|
| Downloads still go to the browser | Check the extension is installed and on, then check the file type is in **File types to capture**. The extension popup shows whether it can reach the app. |
| Popup says the app is not available | Open iNetFast → **Settings → Browser → Register with browsers**, then restart the browser. |
| Snap or Flatpak browser | Sandboxed browsers may block native messaging. Use the .deb/.rpm build of the browser or the clipboard monitor. |
