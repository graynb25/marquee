# Releasing Marquee

Status: the updater reads a signed public feed from the `graynb25/marquee-releases`
repository. The source repository stays private; the release assets and
`latest.json` are published publicly, which is what lets installs update without
a token.

## What a release contains

| Artifact | Path |
|---|---|
| Version source | `VERSION` |
| NSIS installer | `src-tauri/target/release/bundle/nsis/Marquee_<version>_x64-setup.exe` |
| Updater signature | `src-tauri/target/release/bundle/nsis/Marquee_<version>_x64-setup.exe.sig` |
| Portable zip | `src-tauri/target/release/bundle/portable/Marquee_<version>_x64-portable.zip` |
| Updater manifest | `src-tauri/target/release/bundle/nsis/latest.json` |

The installer and the portable zip are the same build. The NSIS installer is
also the updater package. The `.sig` file is a Minisign signature over the
installer.

## Signing keys

The updater key pair was generated with the Tauri signer. It lives outside the
repository:

- Custody folder: `%APPDATA%\marquee-signing`.
- Private key: `marquee-updater.key`.
- Password: `password.txt`.
- Public key: `marquee-updater.key.pub`.

The folder has inherited permissions removed and only the current Windows user
holds full control. Reapply the ACL after moving or restoring the folder:

```powershell
$dir = Join-Path $env:APPDATA "marquee-signing"
icacls $dir /inheritance:r /grant:r "${env:USERDOMAIN}\${env:USERNAME}:(OI)(CI)F"
```

The public key is embedded in `src-tauri/tauri.conf.json` under
`plugins.updater.pubkey`. It is safe to share. The private key and password are
not.

- Never commit the private key or password. Never paste them in an issue, a log
  or a chat.
- Keep an offline backup of the key and the password in separate places.
- Do not put the key in CI. Releases are built on the maintainer machine.
- Losing the key means installed builds cannot verify future updates.
- Do not rotate the key silently. An update signed by a new key is rejected by
  every installed build. A rotation needs a transition release signed by the old
  key, with the new public key shipped in a later build.

The updater verifies the signature against the pinned public key and then
compares the signed version in the Minisign trusted comment with the version
announced in `latest.json`. `requireSignedVersion` is on, so a missing or
mismatched signed version is rejected. Rebuild and re-sign every release. Never
reuse a `.sig` from another build and never hand-edit the manifest version.

## Version and changelog

`VERSION` is the only version source. On the release commit:

```powershell
pnpm version:bump
```

This counts the commits, sets `0.<commit-count>.0` and syncs `package.json` and
`src-tauri/Cargo.toml`. `CHANGELOG.md` must cover every commit through that
release. Move the Unreleased section into the new version section in the same
commit.

## Build a signed release

Run the normal checks first:

```powershell
pnpm check
pnpm build
cargo fmt --manifest-path src-tauri/Cargo.toml --check
cargo clippy --manifest-path src-tauri/Cargo.toml --all-targets -- -D warnings
cargo test --manifest-path src-tauri/Cargo.toml
```

Then load the key from the custody folder for this build session only:

```powershell
$keys = Join-Path $env:APPDATA "marquee-signing"
$env:TAURI_SIGNING_PRIVATE_KEY = (Get-Content (Join-Path $keys "marquee-updater.key") -Raw).Trim()
$env:TAURI_SIGNING_PRIVATE_KEY_PASSWORD = (Get-Content (Join-Path $keys "password.txt") -Raw).Trim()
pnpm tauri build
Remove-Item Env:TAURI_SIGNING_PRIVATE_KEY
Remove-Item Env:TAURI_SIGNING_PRIVATE_KEY_PASSWORD
```

`createUpdaterArtifacts` writes the installer and its `.sig`. A build without
the two environment variables fails at the bundling step. That is intended.

## Portable zip

After the signed build:

```powershell
pnpm package:portable
```

The zip lands at
`src-tauri/target/release/bundle/portable/Marquee_<version>_x64-portable.zip`.
It contains `Marquee.exe`, `LICENSE`, `README.md`, `CHANGELOG.md` and
`PORTABLE.txt`. It needs the Microsoft Edge WebView2 Runtime, which Windows 10
and Windows 11 normally provide.

The portable build is installer free, not data free. Settings, the SQLite
library and the image cache stay in the normal per-user app data folder, so
replacing the folder with a newer portable build keeps them. A true
portable-data mode is a separate change.

## Manifest

Generate `latest.json` from the signature of the build you are about to publish:

```powershell
pnpm release:manifest -- --notes "Release notes for this version."
```

The script reads `VERSION`, refuses a `.sig` whose trusted comment carries a
different version, and writes `src-tauri/target/release/bundle/nsis/latest.json`
as UTF-8 without a BOM. The updater rejects a manifest with a BOM, so do not
rewrite it with a tool that adds one.

The manifest shape:

```json
{
  "version": "<version>",
  "notes": "Release notes for this version.",
  "pub_date": "<ISO-8601 timestamp>",
  "platforms": {
    "windows-x86_64": {
      "signature": "<contents of the .sig file>",
      "url": "https://github.com/graynb25/marquee-releases/releases/download/v<version>/Marquee_<version>_x64-setup.exe"
    }
  }
}
```

The `url` must match the uploaded asset name exactly. Override it with `--url`
only when the asset lives at another address.

## Verify before publishing

Treat the installer, its signature and the manifest as one unit:

```powershell
$version = (Get-Content VERSION -Raw).Trim()
$nsis = "src-tauri/target/release/bundle/nsis"
$installer = Join-Path $nsis "Marquee_${version}_x64-setup.exe"
$signature = "$installer.sig"
$manifestPath = Join-Path $nsis "latest.json"

if (-not (Test-Path $installer)) { throw "Missing installer for $version" }
if (-not (Test-Path $signature)) { throw "Missing signature for $version" }

$manifestBytes = [IO.File]::ReadAllBytes($manifestPath)
if ($manifestBytes.Length -ge 3 -and $manifestBytes[0] -eq 0xEF -and $manifestBytes[1] -eq 0xBB -and $manifestBytes[2] -eq 0xBF) {
  throw "latest.json has a UTF-8 BOM; the updater rejects it"
}

$manifest = Get-Content $manifestPath -Raw | ConvertFrom-Json
if ($manifest.version -ne $version) {
  throw "latest.json says $($manifest.version), build is $version"
}
$platform = $manifest.platforms.'windows-x86_64'
if ($platform.signature.Trim() -ne (Get-Content $signature -Raw).Trim()) {
  throw "latest.json signature is not the signature of this build"
}
if ($platform.url -notlike "*Marquee_${version}_x64-setup.exe") {
  throw "latest.json url does not point at this installer"
}

$signatureText = [Text.Encoding]::UTF8.GetString(
  [Convert]::FromBase64String((Get-Content $signature -Raw).Trim())
)
$signedVersion = [regex]::Match(
  $signatureText,
  '(?m)^trusted comment:.*version:(\S+)'
).Groups[1].Value
if ($signedVersion -ne $version) {
  throw "signature carries version '$signedVersion', build is $version"
}
```

Generate hashes after the portable zip exists:

```powershell
$portable = "src-tauri/target/release/bundle/portable/Marquee_${version}_x64-portable.zip"
Get-FileHash $installer, $signature, $manifestPath, $portable -Algorithm SHA256 |
  ForEach-Object { "{0}  {1}" -f $_.Hash.ToLower(), (Split-Path $_.Path -Leaf) } |
  Set-Content (Join-Path $nsis "SHA256SUMS.txt") -Encoding ascii
```

## Publish

1. Create a GitHub release tagged `v<version>` in `graynb25/marquee-releases`,
   from the release commit, and mark it latest.
2. Upload the NSIS installer, `Marquee_<version>_x64-setup.exe.sig`,
   `Marquee_<version>_x64-portable.zip`, `latest.json` and
   `SHA256SUMS.txt`.
3. Mark it latest only after every asset is present. The updater reads
   `releases/latest/download/latest.json`, so a release that is not latest is
   invisible to it.
4. Download every asset back from the release and compare it with
   `SHA256SUMS.txt`. Confirm that
   `https://github.com/graynb25/marquee-releases/releases/latest/download/latest.json`
   returns the same manifest.

A release whose feed and assets disagree is broken. Fix it with a new version.
Never replace assets in place.

## Public feed, private source

The endpoint in `src-tauri/tauri.conf.json` is:

`https://github.com/graynb25/marquee-releases/releases/latest/download/latest.json`

Release assets on a private repository are served only to authenticated clients,
and the updater sends no token, so the feed lives on the public
`graynb25/marquee-releases` repository while the source stays private. Keep the
two straight:

- `graynb25/marquee`: source, tags and history. Private.
- `graynb25/marquee-releases`: signed installer, portable zip, `latest.json`,
  `SHA256SUMS.txt` and release notes. Public, and the only place the updater
  reads from.

Every release must publish the manifest and the assets from the same signed
build to the same release in `marquee-releases`. Do not point the endpoint at a
URL that needs authentication and do not add a token to the updater request.

## After an update

On Windows, install launches the NSIS installer and exits the app. The installer
starts the new version when it finishes. Verify on a clean Windows VM:

1. Install the previous signed build.
2. Open Settings, check for updates, download, install and wait for the app to
   reopen. It must report the new version.
3. Point a test build at a local manifest that announces a higher version with
   the previous signature. The update must be refused.
4. Reinstall the older installer over the newer one. The library must survive.

The installer is not Authenticode signed. Windows SmartScreen may warn on a
downloaded installer. The updater signature is separate and still checked.
