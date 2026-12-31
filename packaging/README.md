# Packaging

`.github/workflows/release.yml` builds the installers on GitHub's Linux, macOS and Windows runners with
`packaging/package.sh`, and writes `SHA256SUMS` over them:

| Platform | Files |
|---|---|
| Linux x86-64 | `Lumen3D-<v>-linux-x86_64.deb`, `Lumen3D-<v>-linux-x86_64.tar.gz` |
| macOS (Apple silicon) | `Lumen3D-<v>-macos-arm64.dmg` (drag Lumen3D.app to Applications) |
| Windows x86-64 | `Lumen3D-<v>-windows-x86_64-setup.exe`, `Lumen3D-<v>-windows-x86_64.zip` |

Running the workflow by hand only builds the files (workflow artifacts). Pushing a tag `v<version>` also makes a
**draft** release; a maintainer checks it and publishes it.

Check a download with `shasum -a 256 -c SHA256SUMS --ignore-missing` (macOS, Linux) or
`Get-FileHash <file> -Algorithm SHA256` (Windows).

## Not code-signed yet

The installers are unsigned for now (a project decision, PRD-3 §8), so the first open warns: on macOS, Control-click
the app and choose Open; on Windows, choose More info, then Run anyway. Signing needs an Apple Developer ID
certificate (with notarization) and a Windows code-signing certificate. To switch it on, a maintainer adds them as
repository secrets (never commit them) and the signing steps go into `release.yml` before `Package`; the PRD's
"installers pass signature checks" criterion stays open until then.
