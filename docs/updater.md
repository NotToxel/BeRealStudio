# Signed Studio updates

Studio checks GitHub for stable releases at startup, with a 24-hour cooldown after a successful check. Manual checks in About or Settings bypass that cooldown. Disabling startup checks also disables background downloads. Installing an update always requires approval.

## Signing credentials

Use one permanent Tauri key pair across all release platforms. Existing installations trust the public key embedded in their build. Keep an encrypted backup of the private key and password. Replacing the public key without a migration plan can prevent existing installations from updating.

For a **new signing identity only**, run this from the project directory in PowerShell and choose a strong password when prompted.

```powershell
bun run tauri signer generate -w "$HOME/.tauri/bereal-studio.key"
```

Under **Settings → Secrets and variables → Actions**, configure these repository entries.

| Entry | Type | Contents |
| --- | --- | --- |
| `TAURI_SIGNING_PRIVATE_KEY` | Secret | Full contents of the private .key file |
| `TAURI_SIGNING_PRIVATE_KEY_PASSWORD` | Secret | Password for that key |
| `TAURI_UPDATER_PUBLIC_KEY` | Variable | Full contents of the .key.pub file |

Do not commit the private key or password. Tauri update signatures are separate from Windows code signing and Apple notarization.

## Verify before releasing

1. Run `node scripts/preflight.js` and `node scripts/verify_updates.mjs`. Set `BROWSER_PATH` to a headless Chromium executable if needed.
2. In GitHub Actions, open **Release Cross-Platform Desktop App**. Select a trusted revision containing this workflow and leave **Verify signing credentials without creating or publishing a release** checked. The job signs a temporary file and verifies it against the public key. It skips the release jobs.
3. Confirm the Windows, macOS Universal and Linux CI builds pass before merging the release branch. Publish only from a stable version tag matching the manifests.

## Release pipeline

Keep one release note per tag in [releases/](releases/), named `vX.Y.Z.md`. The release workflow uses that file as the GitHub release description and falls back to a generic description if it is missing or empty.

A stable version tag runs the signing check before draft creation. The release build injects the public key via a temporary Tauri configuration. The ordinary development configuration intentionally leaves it empty. Each runner verifies its signed bundle before upload. The publish job requires all installers and signatures, maps both Mac architectures to the same universal archive and uploads `latest.json` before publishing.

The first signed release must be installed manually. Test a subsequent upgrade from an older signed installation on Windows NSIS, macOS .app and Linux AppImage. Verify that a running export blocks immediate restart and that closing a queued restart cancels it. Standalone binaries and Debian packages use the GitHub download link.

If signing fails, check the repository entries for missing values, file paths in place of key contents, or a mismatched public key. Never regenerate an established signing key to troubleshoot a password error.
