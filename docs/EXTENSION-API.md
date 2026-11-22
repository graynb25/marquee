# Marquee Extension API

Status: implemented for built-in and sideloaded packages on `master`. `.mqx` v1
is a QuickJS provider package. The app runs one runtime and a fresh context per
call, stores the manifest and code in SQLite, and exposes only the catalog,
metadata, availability and stream capabilities. Sideload install reads one
local file, shows a permission sheet and stores only after explicit consent.

The legal boundary is part of the API, not a policy note. There is no paid
service stream, DRM, torrent, embed proxy, filesystem, child process,
environment access or ambient network.

## 1. Package

A `.mqx` file is a zip with flat root entries:

| File | Required | Limit |
|---|---|---|
| `manifest.json` | yes | 64 KB |
| `index.js` | yes | 2 MB |
| `README.md` | no | counted in the 8 MB unpacked cap |
| `icon.svg`, `icon.png` or another icon file | no | counted in the 8 MB unpacked cap |

The whole archive is capped at 4 MB. An archive may hold at most 64 entries and
at most 8 MB after decompression. `manifest.json` and `index.js` must be UTF-8.
Nested paths, absolute paths, backslashes, `..`, drive letters, symlinks,
encrypted entries and duplicate names (case-insensitive) are rejected. The
archive is read in memory and never extracted to disk. Runtime code is loaded
from the SQLite `code` BLOB, not from the package path or any user-writable
file.

Marquee computes trust. A package cannot claim it. The values are `builtin`,
`verified`, `community` and `local`. This build seeds the compiled-in Public
Domain package as `builtin`. A `.mqx` file chosen from disk is always
`community`, the unsigned sideload path; it never becomes `verified` or
`local`. The built-in row is enabled on first install; a code or manifest update
preserves the existing enabled flag.

## 1.1 Inspect, consent and install

`extension_inspect` accepts one local path from the page after the native file
picker returns it. Rust reads at most 4 MB, parses the archive in memory,
validates `manifest.json`, the legal kind, the media origins and the 2 MB code
cap, and returns a summary plus a one-time token. Inspection never runs package
code. The token keys an in-memory pending record with the reviewed bytes and
manifest; the record expires after five minutes and is removed on first use.

`extension_install` accepts only that token and an explicit consent flag. A
missing or expired token returns `EXT_PENDING_EXPIRED`; consent false returns
`EXT_CONSENT_REQUIRED`; an invalid package returns `EXT_PACKAGE_INVALID`. The
install path re-parses the pending bytes and compares the id and SHA-256 before
it writes SQLite, so a file swapped on disk after inspection cannot change what
the user reviewed. No path, token or raw body appears in an error.

An install with a built-in id returns `EXT_ALREADY_BUILTIN`. A new community id
is inserted enabled. A same-id community update replaces the code and manifest,
keeps extension storage, logs and the enabled flag, and is shown with a diff:
added and removed capabilities, added and removed hosts and media origins,
network, storage quota, legal kind and code hash. Added access is called out
and is never enabled silently. A package with a different id is a separate
install; it never replaces or edits the row for another id. Removal deletes the
row, code, manifest, storage and logs; the built-in row cannot be removed or
replaced.

## 2. Manifest v1

```json
{
  "id": "app.marquee.public-domain",
  "name": "Public Domain",
  "version": "1.0.0",
  "apiVersion": "1.0",
  "kind": "provider",
  "entry": "index.js",
  "capabilities": ["catalog", "metadata", "availability", "stream"],
  "metadata": {
    "description": "A small legal sample with three verified items.",
    "icon": "icon.svg",
    "homepage": "https://archive.org/details/night-of-the-living-dead-1968_202508"
  },
  "availability": {
    "regions": ["US", "GB", "CA"]
  },
  "stream": {
    "kinds": ["mp4"]
  },
  "legal": {
    "kind": "public-domain",
    "attribution": "Internet Archive, W3C media examples, MDN Web Docs."
  },
  "permissions": {
    "network": false,
    "mediaOrigins": [
      "https://archive.org",
      "https://*.archive.org",
      "https://media.w3.org",
      "https://interactive-examples.mdn.mozilla.net"
    ],
    "storageKb": 256
  }
}
```

Validation rules:

- `id` is 3 to 128 characters, lowercase reverse-DNS, starting with a letter.
  Dots, dashes and underscores are allowed.
- `name` is 1 to 80 characters. `version` is `major.minor.patch`.
- `apiVersion` must be `1.0` or `1.1`. `kind` must be `provider`. `entry` must be
  `index.js`. `pstream` needs `1.1`.
- `capabilities` is a non-empty, duplicate-free subset of `catalog`,
  `metadata`, `availability`, `stream` and `pstream`. Unknown capabilities such as
  `tracking` are rejected. `pstream` is opt-in and needs `apiVersion 1.1`.
- `metadata.description` is 1 to 500 characters. `metadata.icon` is a safe
  relative file name. `metadata.homepage` is a public HTTPS URL.
- `availability.regions` is an optional list of ISO 3166-1 alpha-2 codes,
  at most 40.
- `stream.kinds` is a non-empty subset of `mp4` and `hls`. It also gates
  `pstream` kinds in slice 1.
- `legal.kind` must be one of `public-domain`, `creative-commons`,
  `user-library`, `official-free`, `local-files` or `third-party-explicit`.
  Values such as `paid-service`, `drm` and `unknown` are rejected. Unknown manifest fields are
  rejected. `third-party-explicit` shows a warning in the permission sheet.
- `permissions.storageKb` is 1 to 1024. One extension cannot use more than
  1 MB of storage.
- `permissions.mediaOrigins` is 1 to 16 HTTPS host rules. The rule is an exact
  host, an explicit `*.` subdomain rule, an optional port and an optional path
  prefix. Wildcards such as `*` alone or `https://example.com/*/x` are rejected,
  as are localhost, private addresses, credentials, non-default ports,
  paid-service hosts and DRM hosts.

`mediaOrigins` is both the stream allowlist and the `net.fetch` allowlist in
v1. There is no separate blanket network grant. `permissions.network` must be
true before `net.fetch` can make any request. A package can declare media
origins and still keep network false, as the built-in sample does.

Redirects are hosts too. `net.fetch` follows at most three redirects and
rechecks every hop against the same rules. A redirect to an undeclared host
fails closed.

## 3. Operations

An extension assigns one global:

```js
globalThis.marquee = {
  "catalog.list"() {},
  "catalog.search"(args) {},
  "metadata.get"(args) {},
  "availability.list"() {},
  "stream.resolve"(args) {},
  "pstream.resolve"(args) {}
};
```

Methods may be synchronous or return a Promise. The host drains the QuickJS
microtask queue and waits with the call deadline. A declared capability is
required for each operation:

| Operation | Capability | Arguments | Result |
|---|---|---|---|
| `health.check` | none | none | host-generated health object |
| `catalog.list` | `catalog` | `{}` | `{ "items": CatalogItem[] }` |
| `catalog.search` | `catalog` | `{ "query": string }` | `{ "items": CatalogItem[] }` |
| `metadata.get` | `metadata` | `{ "id": string }` | one `CatalogItem` |
| `availability.list` | `availability` | `{}` | `{ "items": AvailabilityItem[] }` |
| `stream.resolve` | `stream` | `{ "id": string }` | one `StreamItem` |
| `pstream.resolve` | `pstream` | `{ "tmdbId": number, "type": "movie" \| "series", "season"?: number, "episode"?: number, "imdbId"?: string }` | `{ "streams": PstreamStream[], "embeds"?: string[] }` |

`pstream.resolve` is opt-in. It needs `apiVersion 1.1` and the `pstream`
capability. It uses the 15 second resolve deadline, 64 MB memory and 1 MB
stack. Trust is computed by Rust. Sideload is `community`. No URL or code
comes from the WebView. A source page opens only through `extension_open`
after Rust validation.

`CatalogItem`:

```json
{
  "id": "public-domain:night-of-the-living-dead-1968",
  "title": "Night of the Living Dead",
  "year": 1968,
  "kind": "movie",
  "overview": "A short description.",
  "runtimeSec": 5717,
  "artworkUrl": "https://archive.org/services/img/example",
  "licenseLabel": "Public domain - Public Domain Mark 1.0",
  "licenseUrl": "https://creativecommons.org/publicdomain/mark/1.0/",
  "sourcePage": "https://archive.org/details/example"
}
```

`kind` is `movie`, `series` or `clip`. Ids and all external ids are JSON
strings, never numbers. A missing author id is not converted to a float.
`licenseLabel`, `licenseUrl` and `sourcePage` are required. URLs returned in a
catalog row must be public HTTPS with no credentials and no private host.

`AvailabilityItem`:

```json
{
  "id": "public-domain:night-of-the-living-dead-1968",
  "regions": ["US", "GB", "CA"],
  "monetization": "free",
  "provider": "Internet Archive"
}
```

`monetization` is `free` or `library`. `rent`, `buy`, `flatrate` and `ads` are
not part of this host; paid availability belongs to the first-party TMDB path.

`StreamItem`:

```json
{
  "id": "public-domain:night-of-the-living-dead-1968",
  "url": "https://archive.org/download/example/film.mp4",
  "kind": "mp4",
  "licenseLabel": "Public domain - Public Domain Mark 1.0",
  "licenseUrl": "https://creativecommons.org/publicdomain/mark/1.0/",
  "sourcePage": "https://archive.org/details/example",
  "sourceName": "Internet Archive"
}
```

The stream URL must be public HTTPS, must not start with `-`, must match the
declared `stream.kinds` and must be allowed by `mediaOrigins`. The license label
is required. A missing or invalid row returns `EXT_INVALID`; a host outside the
manifest is `EXT_DENIED`.

`PstreamStream`:

```json
{
  "streams": [
    {
      "url": "https://example.com/video.mp4",
      "kind": "mp4",
      "headers": { "referer": "https://example.com/" },
      "captions": [
        { "url": "https://example.com/captions.vtt", "lang": "en", "label": "English" }
      ]
    }
  ],
  "embeds": ["https://example.com/embed/1"]
}
```

Rules for `pstream.resolve` in slice 1:

- Each playable URL must be public HTTPS with no userinfo, no non-default
  port and no private host. It must sit inside `mediaOrigins`.
- Each kind must be `mp4` or `hls` and must be declared in `stream.kinds`.
- Headers are optional. Allowed keys are `accept`, `accept-language`,
  `referer`, `origin` and `user-agent` only. At most 16 entries and 8 KB total.
  Values strip CR, LF and NUL. Disallowed keys are stripped. No DRM headers,
  no Widevine and no license proxying exist.
- Captions are optional. Each caption URL must be public HTTPS inside
  `mediaOrigins`. Captions map to WebVTT through the loopback proxy like Plex
  text tracks. The WebView never fetches them direct with custom headers.
- Streams with headers need the loopback proxy. The WebView never fetches
  with custom headers direct. IP locked or CORS restricted streams go through
  the proxy or they do not play.
- No torrents in slice 1. Magnet and non-HTTPS URLs are dropped. No bundled
  source list is shipped. The user installs one `.mqx` file.
- Bad rows are dropped with a log line. A malformed whole result returns
  `EXT_INVALID`. One bad row never crashes the app.

Result validation happens in Rust after the runtime returns. The host trims
strings, enforces length caps, rejects ids that are not strings, rejects
non-HTTPS links and drops bad catalog, availability or pstream rows with a warning in
the extension log. A malformed whole result is `EXT_INVALID`; one bad row never
crashes the app.

## 4. Bridge

The bridge is frozen and removed from the global scope before package code
runs. It is the only way out of QuickJS.

| Global | API | Notes |
|---|---|---|
| `net` | `fetch(url, { method, headers, body })` | Public HTTPS, declared origins, `GET`/`POST`, headers `accept`, `accept-language`, `content-type`, `referer`, `origin`, `user-agent`, 5 MB response cap, redirect recheck |
| `html` | `select(html, selector)`, `attr(html, selector, name)` | Rust `scraper`; 4 MB input, 500 nodes, 64 KB text, 256 KB HTML, 64 attrs, 1 MB total, deadline checked |
| `crypto` | `sha256(text)`, `hmac(key, data)`, `random(count)` | SHA-256 and HMAC-SHA256 hex, up to 4096 random bytes |
| `base64` | `encode(text)`, `decode(text)` | UTF-8 strings only |
| `storage` | `get(key)`, `set(key, value)`, `remove(key)` | Namespaced by extension, encrypted at rest, quota from `storageKb` |
| `log` | `info(message)`, `warn(message)`, `error(message)` | Local ring, 500 rows per extension, control characters and token-like values redacted |

These globals are `undefined` and stay unavailable: `eval`, `Function`,
`require`, `process`, `env`, `fs`, `WebSocket` and `XMLHttpRequest`. No network
API is ambient; only `net.fetch` exists and only after a manifest and capability
check. No filesystem, child process or OS access exists.

The host does not return JavaScript stacks to the UI. A runtime error becomes a
typed code and a short, safe message. The extension log keeps local diagnostics.

## 5. Limits

| Limit | Value |
|---|---|
| Call deadline | 8 seconds |
| `stream.resolve` deadline | 15 seconds |
| `pstream.resolve` deadline | 15 seconds |
| QuickJS memory | 64 MB |
| QuickJS stack | 1 MB |
| Host concurrency | 4 calls total, 1 call per extension id |
| Runtime | One new runtime and context per call |
| Execution | `spawn_blocking`, never on the UI thread |

The interrupt handler stops a loop at the deadline. A memory failure maps to
`EXT_OOM`. The app stays responsive while a package is slow or broken.

## 6. Storage, logs and trust

- `extensions` stores manifest JSON, code BLOB, SHA-256, trust, enabled flag,
  storage quota and timestamps. Removing an extension cascades its storage and
  logs.
- `extension_storage` stores a DPAPI-protected value as
  `dpapi:v1:<base64>` in a BLOB plus its plaintext byte count for quota
  accounting. Values are decrypted only in Rust for the extension that owns
  them. A corrupt or unsupported ciphertext is an error, never legacy plaintext.
- `extension_logs` stores up to 500 rows per extension. Messages are capped and
  token-like values are redacted before they reach SQLite. The UI shows the
  newest 50 by default.
- Trust is computed by Rust from the install path. The manifest cannot set it.
  The built-in package is `builtin`; a `.mqx` file chosen from disk is
  `community`. `verified` and `local` have no install path in this build and a
  stored row with either value is refused with `EXT_UNTRUSTED`.
- Health is recorded on the row: last checked time, result and message. A
  runtime failure is recorded as an unhealthy result so the page can show it.
  Unknown, disabled and untrusted packages return typed command errors.

## 7. Commands

| Command | Arguments | Returns |
|---|---|---|
| `extension_list` | none | `ExtensionInfo[]` |
| `extension_inspect` | `{ path }` | `ExtensionInspect` |
| `extension_install` | `{ token, consent }` | `ExtensionInfo` |
| `extension_remove` | `{ extensionId }` | `void` |
| `extension_toggle` | `{ extensionId, enabled }` | `ExtensionInfo` |
| `extension_health` | `{ extensionId }` | `ExtensionHealth` |
| `extension_run` | `{ extensionId, op, args? }` | `ExtensionRunResult` |
| `extension_open` | `{ extensionId, externalUrl }` | `ExtensionOpenResult` |
| `extension_logs` | `{ extensionId, limit? }` | `ExtensionLogEntry[]` |
| `extension_plan` | `{ input: PstreamPlanInput }` | `PlaybackPlan` |
| `extension_progress` | `{ input: PstreamProgressInput }` | `ProgressSummary` |
| `aether_pack_import` | `{ source }` | `AetherImportResult` |

`ExtensionInfo` adds `source`, either `builtin` or `sideload`, alongside trust,
enabled, version, capabilities, legal kind, the last health result and an
optional `aether` block with `fourK`, `dualAudio`, `subtitles` and `ads` marks.

`ExtensionInfo` adds `source`, either `builtin` or `sideload`, alongside trust,
enabled, version, capabilities, legal kind and the last health result.
`extension_inspect` returns the inspection token, id, name, version, API
version, description, capabilities, legal kind, network flag, network hosts,
media origins, storage quota, code and archive sizes, code SHA-256, icon
presence, trust `community`, `existingId`, `existingTrust` and an update diff
when the id is already installed. The page receives no file path back.
The inspect sheet shows hosts and a warning for `third-party-explicit`.

`extension_run` rejects any op outside the table in section 3, ignores unknown
JSON fields, and cannot accept a URL, code string, path or manifest from the
WebView. It loads the stored package by id, verifies the code hash, checks the
enabled and trust state, then checks the capability. Built-in and community
code go through the same host, bridge, deadlines, DPAPI storage and logs.
`pstream.resolve` takes only TMDB and IMDb ids, never a URL.

`extension_open` opens one source page in the browser. It validates the stored
package and the public HTTPS handoff URL in Rust, then uses
`tauri-plugin-opener`. The WebView never opens a link direct.

## 8. Errors

| Code | Meaning |
|---|---|
| `EXT_TIMEOUT` | The extension exceeded 8 seconds, or 15 for a stream or pstream resolve |
| `EXT_OOM` | The QuickJS memory cap was hit |
| `EXT_DENIED` | A capability, host, storage quota or media rule was denied |
| `EXT_INVALID` | The package, manifest or result is not valid `.mqx` v1 |
| `EXT_DISABLED` | The extension row is disabled |
| `EXT_UNTRUSTED` | The package has an unsupported trust level |
| `EXT_PENDING_EXPIRED` | The inspection token is missing, used or older than five minutes |
| `EXT_ALREADY_BUILTIN` | The id belongs to a built-in package and cannot be replaced or removed |
| `EXT_PACKAGE_INVALID` | The file is not a readable, valid `.mqx` package inside the caps |
| `EXT_CONSENT_REQUIRED` | Install was called without explicit consent |

No raw stack, response body, token or file path crosses IPC. `NOT_FOUND` and
`VALIDATION` remain the normal command errors for an unknown package or
malformed request.

## 9. Legal policy

A package must declare a legal basis. The host accepts only catalog, metadata,
availability, stream and pstream operations. A stream must have a license label and a
public HTTPS media URL inside the declared media origins. A pstream row must
meet the same origin rule plus the header and caption rules in section 3.
The manifest validator rejects paid-service and DRM hosts even if they appear in `mediaOrigins`.
No Widevine or license proxying exists. No torrents exist in slice 1.

Sideloading does not relax that boundary. The inspect step validates the same
manifest, the file picker accepts one `.mqx`, and install needs explicit
consent. The permission sheet states that the package is unsigned, names the
hosts and legal kind, warns on `third-party-explicit`, and explains that QuickJS has no filesystem, process,
environment or ambient network.

Rejected by design:

- Paid-service playback, embeds or scraping.
- DRM, Widevine, PlayReady or FairPlay.
- Torrents, IPTV, `edl://` and arbitrary local paths.
- Token access, credential sharing and tracking writes.
- A public registry or remote code URL. This build has local sideload only.
- A bundled source list. The user installs one `.mqx` file. No scraper URL is
  shipped in code or docs.

The built-in sample returns Night of the Living Dead from the Internet Archive,
the Sintel trailer from W3C media examples under CC BY 3.0, and Flower from MDN
Web Docs under CC0 1.0. It makes no network request. The committed
`extensions/community-sample.mqx` is an unsigned community example with the
Sintel trailer and Flower under `app.marquee.community-sample`; it is labelled
Unsigned and goes through the same inspect, consent and host path.

## 10. Pstream playback slice

`extension_plan` takes `extensionId`, `tmdbId`, `type`, `season`, `episode`
and `streamIndex`. It reloads `pstream.resolve`, picks the index, checks a
public HTTPS MP4 or HLS URL inside `mediaOrigins`, and returns a `PlaybackPlan`.
A stream with headers returns a loopback proxy URL. The proxy injects the
stored headers upstream and the page sends none. Captions return proxied WebVTT
URLs through the same proxy with SRT to WebVTT conversion. HLS playlists are
rewritten to proxy segment URLs with the same headers. Resume reads
`playback_state`. `extension_progress` writes `playback_state` with origin
`player` and history with `source_id` set to the extension id. Films complete
at 90 percent and episodes at 80 percent. The newest write wins. No torrents.
No DRM bypass. No bundled sources. No hardcoded hosts.

## 10.1 Aether packs

Aether is a P-Stream family fork. Marquee treats it as user installed config,
never as bundled code. No Aether host is hardcoded in code, docs or tests.
Fixtures use `example.com` only.

A pack is a small JSON source list. The user pastes a public HTTPS pack URL or
chooses a local `.json` file. Rust fetches the URL with a 10 second timeout, a
5 MB cap and three redirect rechecks. A file path is read with the same 5 MB
cap. Private hosts, userinfo and non default ports are rejected.

Each entry needs `id`, `name`, `version` and a manifest URL or inline code or
code hash. Each entry needs 1 to 16 `hosts` or `mediaOrigins` rules. Paid and
DRM hosts are rejected. Bad entries are dropped with a log line. A pack with no
usable entries returns `EXT_INVALID`. A malformed pack returns `EXT_INVALID`.

Each valid entry maps to one `.mqx` pstream package manifest with
`apiVersion 1.1`, capability `pstream`, legal kind `third-party-explicit` and
the entry hosts as `mediaOrigins`. The entry code must contain
`pstream.resolve`. Entries without inline code are dropped in this slice.
Imported rows use trust `community` and stay disabled until the user enables
one. No new trust level exists.

Playback reuses `extension_plan`, `extension_progress` and the pstream proxy.
Title flow uses TMDB id with season and episode. The picker groups Stremio,
P-Stream and Aether rows by source label. Aether rows show 4K, dual audio,
subs and ad marks from pack `meta` when present. Handoff uses `extension_open`
through the Rust opener. The WebView never opens a desktop link with
`window.open`.

Example pack entry:

```json
{
  "id": "app.marquee.aether-example",
  "name": "Example Scraper",
  "version": "1.0.0",
  "hosts": ["https://media.example.com"],
  "code": "globalThis.marquee = { \"pstream.resolve\"() { return { streams: [] }; } };",
  "meta": { "fourK": true, "dualAudio": false, "subtitles": true, "ads": false }
}
```

## 11. Next slice

Sideload install is complete for this build. Slice 1 of the pstream runner is
complete: manifest `1.1` with `pstream` and `third-party-explicit`, the
`pstream.resolve` contract, Rust validation, `extension_open` handoff and
offline tests. The next extension work is a loopback proxy path for headered
streams, a rollback generation for a failed update, a developer `local` trust path behind
an explicit setting, and a signed curated registry with revocation in P1. No
open registry, Plex extension or tracking capability is in scope.
