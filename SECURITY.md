# Security

## Reporting a vulnerability

Use GitHub Security Advisories for this repository. Do not open a public issue
with exploit details. Include the affected version, the smallest reproduction
and the impact you can demonstrate.

This is a private, single-maintainer project. Best effort response, usually
within a few days. There is no bug bounty.

## Supported versions

Only the current `master` build is supported. Older local builds are not
patched.

## Secret handling

- TMDB keys live in Windows Credential Manager, service
  `app.marquee.desktop`, user `tmdb`.
- Jellyfin access tokens live in Windows Credential Manager under
  `jellyfin:<serverId>`. Password sign-in and Quick Connect approval use the
  same storage path.
- Quick Connect keeps its secret in Rust pending records. The page receives a
  random single-use handle and the six character code only. The secret is never
  sent over IPC, written to a log, echoed in an error or stored in SQLite.
  Records expire after 180 seconds, are replaced when the same server URL is
  started again, and are dropped on approval, cancel or expiry.
- Extension storage is encrypted with Windows DPAPI in the current-user scope
  where the build supports it. Keys and timestamps remain plaintext.
- No token belongs in SQLite, the repository, a URL, a log line, a diagnostics
  bundle or a screenshot.
- The WebView never receives a TMDB or Jellyfin token.
- The updater signing private key and password live outside the repository in
  `%APPDATA%\marquee-signing`, with inherited ACLs removed and only the current
  Windows user granted full control. The public key is in
  `src-tauri/tauri.conf.json`. Never copy the private key into the repository, a
  build log or an issue.

## Threat model

The main risks are:

1. A malicious or compromised extension.
2. A malicious local process reading the app database or proxy.
3. A wrong-host or redirect SSRF through the Jellyfin proxy.
4. A token leak through logs, error text or a URL.
5. A supply-chain problem in a Rust or npm dependency.

Mitigations:

- The extension host has no filesystem, process, environment, raw socket or
  ambient network access. It uses a frozen bridge with a host allowlist,
  deadlines, memory limits and per-call isolation.
- The Jellyfin proxy binds to 127.0.0.1, uses a random path token and forwards
  only to the stored server origin. It rejects foreign hosts, path escapes,
  methods other than GET and HEAD and cross-origin redirects.
- `offer_open` validates HTTPS, userinfo, port, private hosts and an allowlist
  before the system browser is called.
- Tokens are redacted in logs and errors. Diagnostics are local and do not
  include row contents, URLs, cookies or tokens. The Quick Connect initiate,
  poll and cancel endpoints are bounded by the address rules, a 2 second page
  poll interval and the pending record expiry. A server that rejects initiate
  answers with one fixed typed message, never a raw body.
- Dependency versions are pinned in `Cargo.lock` and `pnpm-lock.yaml`. Run the
  audit commands before a public release.
- Updates are signed. The updater checks the Minisign signature against the
  public key in `tauri.conf.json` and the signed version against the manifest
  before it installs anything.

## Data at rest

The SQLite database is not encrypted as a whole. Library, progress, history,
settings and cached metadata rely on the Windows account and disk encryption.
Turn on BitLocker or Device Encryption. Extension storage is the exception and
uses DPAPI.

## Extension policy

An extension can provide a legal catalog, metadata, availability or a legal
stream. It cannot provide paid-service playback, DRM circumvention, torrents,
arbitrary IPTV or credential theft. A stream extension must declare a playable
legal kind in its manifest. The app ships no public extension registry.

## Out of scope

- A compromised Windows account or physical access to an unlocked machine.
- A modified build you compiled yourself.
- A third-party service changing its terms or availability data.
- Content you choose to open outside Marquee.
