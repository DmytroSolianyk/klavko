# Updates and installers

Installed copies update themselves from GitHub Releases. Nothing happens unless the user clicks
*Check for Updates…* or turns on *Check for updates automatically* (off by default, see PRIVACY.md).

## macOS: Sparkle

- `Sparkle.framework` (SwiftPM, pinned in `macos/Package.swift`) is copied into
  `Klavko.app/Contents/Frameworks` by `make app` and signed with the app.
- `Info.plist`: `SUFeedURL` points at `releases/latest/download/appcast.xml`, `SUPublicEDKey` is the
  public half of the update key, `SUEnableAutomaticChecks` is false (no prompt, off by default).
- The Release workflow signs `Klavko-X.Y.Z-macos.zip` with the EdDSA key (`sign_update`) and
  publishes `appcast.xml` (from `scripts/appcast.sh`) with the release. Sparkle compares
  `CFBundleVersion`, which `scripts/bump-version.sh` increments.
- Every release is signed with the same self-signed certificate, "Klavko Release". macOS then keeps
  the Accessibility and Input Monitoring permissions across updates, and Sparkle accepts the new app
  (same signing identity and a valid EdDSA signature). Ad-hoc signing would lose both.
- Releases are no longer marked as pre-releases: `releases/latest` must point at the newest one.

## Windows: Velopack

- The `velopack` crate (cargo feature `updater`, on by default) handles the installer hooks first
  thing in `main` and does check → download → apply → restart.
- `scripts/package-velopack.sh` runs `vpk pack` once per architecture, each as its own channel
  (`win-x64`, `win-arm64`), and names the installers `Klavko-win-<arch>-Setup.exe`. CI builds and
  installs it on every PR; the Release workflow uploads everything to the release.
- Setup installs per user into `%LOCALAPPDATA%\Klavko` (no admin rights) with a Start menu shortcut;
  uninstalling removes the *Start with Windows* value too.
- A copy run from the zip is not installed: there *Check for Updates…* asks the GitHub API and only
  opens the download page.
- `make lint-windows` on a Mac builds without `updater` (its TLS library needs Windows C headers);
  CI on Windows runs clippy with it.

## Keys and secrets (maintainer)

| Secret | What | The only other copy |
|---|---|---|
| `SPARKLE_ED_KEY` | EdDSA private key for update signatures | login keychain, `generate_keys --account klavko` |
| `MACOS_CERT_P12`, `MACOS_CERT_PASSWORD` | the "Klavko Release" certificate | login keychain, *My Certificates* |

`scripts/setup-release-signing.sh` creates the certificate and sets all three secrets once.
Back up both keychain items: with the update key lost, installed Macs can no longer be updated
(users would have to download the DMG again); with the certificate lost, the next update would ask
for the permissions again.
