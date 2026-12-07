# Publishing the Firefox add-on (maintainers)

Every release tag (`v*`) runs `.github/workflows/release.yml`. Its **Submit to addons.mozilla.org** job signs `dist/firefox` with `web-ext sign --channel listed` and submits it for review. The first submission creates the listing from `.github/amo-metadata.json`.

## One-time setup

1. Sign in to <https://addons.mozilla.org/developers/> with a Firefox account and accept the developer agreement.
2. Open **Tools → Manage API Keys**: <https://addons.mozilla.org/developers/addon/api/key/>. Generate new credentials.
3. In GitHub, open the repository's **Settings → Secrets and variables → Actions** and add:
   - `AMO_API_KEY`: the *JWT issuer* value
   - `AMO_API_SECRET`: the *JWT secret* value

Without these secrets the job only logs a warning and the rest of the release continues.

## Every extension update

1. Change files in `extension/`.
2. Raise `"version"` in `extension/manifest.json` (AMO refuses a version number it has seen before).
3. Push a release tag as usual. If the extension version did not change, the job reports "already on AMO" and does nothing.

## After the first submission

- Review usually takes from a few hours to a few days. Status: <https://addons.mozilla.org/developers/addons>.
- In the add-on's **Edit Product Page**, add screenshots, and paste the policy from [`PRIVACY.md`](../PRIVACY.md) under **Privacy Policy**.
- If AMO gives the add-on a different slug than `inetfast-integration`, update `FIREFOX_ADDON_URL` in `src-tauri/src/paths.rs` and the link in `docs/install-extension.md`.
