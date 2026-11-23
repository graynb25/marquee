# Marquee Extension API

Status: implemented for built-in and sideloaded packages on `master`. `.mqx` v1
is a QuickJS provider package. The app runs one runtime and a fresh context per
call, stores the manifest and code in SQLite, and exposes only the catalog,
metadata, availability and stream capabilities. Sideload install reads one
local file, shows a permission sheet and stores only after explicit consent.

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
  "availability.list"(args) {},
  "stream.resolve"(args) {},
  "pstream.resolve"(args) {},
  "pstream.embed"(args) {}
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
| `pstream.embed` | `pstream` | `{ "url": string, "tmdbId": number, "type": "movie" \| "series", "season"?: number, "episode"?: number, "imdbId"?: string }` | `{ "streams": PstreamStream[] }` |

`pstream.resolve` is opt-in. It needs `apiVersion 1.1` and the `pstream`
capability. It uses the 15 second resolve deadline, 64 MB memory and 1 MB
stack. Trust is computed by Rust. Sideload is `community`. No URL or code
comes from the WebView. A source page opens only through `extension_open`
after Rust validation.

`pstream.embed` is the optional second stage. It takes the link that
`pstream.resolve` returned and turns it into playable files, which is how a
source that only finds an embed page plays instead of handing off to the
browser. It uses the same capability, deadline and row validation as
`pstream.resolve`. It is not in `ops_for_capability`, so a health check never
demands it. The page cannot call it: `extension_run` refuses the operation and
`extension_plan` supplies the URL from the resolve output itself, by index.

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

`pstream.embed` follows the same rules for its returned streams. Its `url`
argument is checked separately: it must be a public HTTPS URL of at most 2048
characters. An embed link only has to be public HTTPS. It does not have to sit
inside `mediaOrigins`, because the link is a page the package scrapes, not a
file the player loads. The file it returns does have to sit inside
`mediaOrigins`.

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
`pstream.resolve` takes only TMDB and IMDb ids, never a URL. `pstream.embed`
is one op further: it is parsed, but `extension_run` refuses it, because its
link must come from the package's own resolve output. Only `extension_plan`
reaches it, and only by index.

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


## 10. Pstream playback slice

`extension_plan` takes `extensionId`, `tmdbId`, `type`, `season`, `episode`,
`streamIndex` and, when a source only finds links, `embedIndex`. It reloads
`pstream.resolve`, picks the index, checks a public HTTPS MP4 or HLS URL inside
`mediaOrigins`, and returns a `PlaybackPlan`. With `embedIndex` it reloads the
package's `pstream.embed` for that link instead, then picks `streamIndex` from
what came back. A stream with headers returns a loopback proxy URL. The proxy
injects the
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

## 10.2 Source contract: what a source must contain

This is the answer to "what does a source need before Marquee can play it".
Nothing is bundled and no host is hardcoded. The user installs a pack, and the
entry has to satisfy every line here or it is dropped with a reason in the
import warnings.

### Pack entry fields

| Field | Required | Rule |
|---|---|---|
| `id` | yes | 3 to 128 characters, lowercase reverse-DNS, starts with a letter |
| `name` | yes | 1 to 80 characters |
| `version` | yes | `major.minor.patch` |
| `description` | no | up to 500 characters, with a default |
| `hosts` or `mediaOrigins` | yes | 1 to 16 public HTTPS host rules. Paid-service and DRM hosts are rejected |
| `kinds` | no | `mp4`, `hls` or both. Defaults to both |
| `code` | yes | inline JavaScript defining `globalThis.marquee` |
| `codeSha256` | no | 64 hex characters, recorded on inspect |
| `manifestUrl` | no | public HTTPS. This slice still needs inline `code` to run |
| `meta` | no | `{ fourK, dualAudio, subtitles, ads }`, shown as marks on the row |

### The code a source must define

Required:

```js
globalThis.marquee = {
  "pstream.resolve"(args) {
    /* { tmdbId, type, season?, episode?, imdbId?, title?, year? } */
  }
};
```

`pstream.resolve` returns `{ streams, embeds }`.

When Marquee resolves a locally known title, Rust adds `title` and `year` from
SQLite before code runs. The WebView does not provide either field, and any
page-provided copy is discarded. A source may use them to search its own host.

**A source that only finds embed links also has to define `pstream.embed`.**
This is the piece most P-Stream family sources are missing. A sourcerer
normally returns a link to an embed page rather than a file, so without the
second stage Marquee has nothing to play and can only offer the browser
handoff:

```js
globalThis.marquee = {
  "pstream.resolve"(args) {
    return { streams: [], embeds: ["https://host.example/embed/1"] };
  },
  "pstream.embed"(args) {
    // args.url is the link Rust picked from the resolve output
    return {
      streams: [{ url: "https://host.example/file.mp4", kind: "mp4" }],
      embeds: []
    };
  }
};
```

### The two paths that play

1. `pstream.resolve` returns `streams` with a playable URL. It plays at once.
2. `pstream.resolve` returns `embeds`, and `pstream.embed` turns one of them
   into `streams`. It plays after one more package call.

Anything else stops at **Open link**. `extension_list` reports `embedResolver`
per package, so the picker can say that before you press Play rather than
after it fails.

A link is only ever handed to `pstream.embed` by index. The page sends
`embedIndex`; Rust reloads the resolve result and reads the URL itself.
`extension_run` refuses `pstream.embed` outright.

### Source to embed package routing

An upstream sourcerer and its embed resolver may be installed as separate
packages. A source can pair each link with an installed package id through an
optional `embedResolvers` array:

```js
return {
  streams: [],
  embeds: ["https://source.example/embed/abc"],
  embedResolvers: ["app.marquee.fork-example-embed"]
};
```

The arrays are paired by index. A resolver id must be a valid package id. Rust
reads it from the source result, reloads the source link by `embedIndex`, and
calls that stored package. The page cannot name either a URL or an embed
package. If `embedResolvers` is absent, Marquee keeps the original same-package
`pstream.embed` behavior.


### Committed examples

- `extensions/legal-aether-pack.json`: path 1, three verified public-domain
  and Creative Commons files.
- `extensions/embed-aether-pack.json`: path 2, resolve returns a link and
  embed returns the file. Both stages, legal hosts only.

## 10.3 Translating a real Aether or movie-web source

Aether is a movie-web fork, and so are P-Stream, Cinecat and Basement. Their
sources are TypeScript objects built with `makeSourcerer` and `makeEmbed`,
compiled into the site. There is **no public JSON source list to paste**. The
FMHY "add extra sources" link is a browser extension, and what it does is flip
the runner target from `browser` to `browser-extension`, which relaxes the
`cors-allowed` requirement so more built-in sources run. It ships no sources
of its own.

So a real source reaches Marquee by being rewritten into the contract above.
These are the exact differences, verified against
`@movie-web/providers@2.4.13`, the `p-stream/providers` fork and the Stremio
addon protocol:

| Movie-web shape | Marquee shape | What to do |
|---|---|---|
| `SourcererOutput = { embeds: [{ embedId, url }], stream?: Stream[] }` | `{ streams, embeds: string[] }` | `embeds[].url` becomes an `embeds` string. `embedId` is dropped: Marquee resolves a link, it does not route by embed id |
| `Stream.type` is `"hls"` or `"file"` | `kind` is `hls` or `mp4` | `"hls"` maps to `hls`. `"file"` maps to `mp4` |
| HLS carries `playlist` | `url` | Copy `playlist` to `url` |
| File carries `qualities: { unknown, 360, 480, 720, 1080, 4k }` each `{ type, url }` | one `url` | Pick the best quality entry and copy its `url`. One Marquee row per quality if you want a picker |
| `headers` and `preferredHeaders` | `headers` | Merge both. Only `accept`, `accept-language`, `referer`, `origin`, `user-agent` survive; anything else is stripped |
| `captions: [{ type, id, url, language, hasCorsRestrictions }]` | `captions: [{ url, lang, label }]` | `language` becomes `lang`. `type: "srt"` is fine: the proxy converts SRT to WebVTT |
| `flags: ["cors-allowed", "ip-locked", "cf-blocked", "proxy-blocked"]` | `needsProxy` | See the gap below |
| **no `hosts` field exists** | `hosts`, 1 to 16, required | **This is the main thing you have to add.** See below |

### The two real gaps

**1. Sources declare no hosts.** Nothing in `SourcererOptions`, `EmbedOptions`,
`Stream` or `all.ts` names a hostname. The upstream app derives them at play
time from the resolved URL. Marquee needs them up front, because
`mediaOrigins` is both the stream allowlist and the `net.fetch` allowlist and
the permission sheet shows them before install.

You therefore have to supply the hosts yourself when you write the pack, and
they must cover every host the source can return a stream from, or row
validation drops the row with `url is not in the manifest media origins`. The
fork importer refuses to invent them: an entry with no hosts is marked
`Needs review: missing hosts. No hosts were invented.`

For a bundle it does not guess, it reads. A provider keeps its origin in a
module level binding and the block only mentions the identifier:

```js
const baseUrl$c = "https://api.whvx.net";
const novaScraper = makeEmbed({
  id: "nova",
  async scrape(ctx) {
    const page = await ctx.fetcher(`${baseUrl$c}/search?query=${ctx.url}`);
    // ...
  }
});
```

So the importer reads every `name = "https://..."` assignment in the bundle
once, then gives a block the origins of the identifiers it references. Hosts
are granted in confidence order and the first tier that yields anything wins:
hosts the entry declared, literal URL fields in the block, bindings the block
references, then any https origin written inside the block. Nothing outside
those tiers is granted, and every result still reaches the permission sheet.

Against the published `@movie-web/providers@2.4.13` that takes installable
entries from 0 of 22 to 10 of 22. The remaining 12 either derive their URL from
a value handed to them at runtime, so they have no host of their own, or are
marked `disabled` upstream.

**2. `needsProxy` only reflects headers today.** Upstream decides with
`requiresProxy(stream)` = the stream lacks `cors-allowed`, **or** it has
headers. Marquee sets `needsProxy` from headers alone, which is enough for a
server-side fetch but not for a stream the WebView loads cross-origin without
CORS. Until that is widened, a source whose streams carry `flags: []` or
`ip-locked` should set a harmless header such as `referer` so the row routes
through the loopback proxy, or its host must send CORS headers itself.

### What Marquee does not do

The fork importer reads `makeSourcerer` and `makeEmbed` blocks as **text**, pulls
out `id`, `name`, `rank` and the hosts it can derive, and, when hosts exist,
writes generic bridge code that fetches an origin page and scans it for `.mp4`
and `.m3u8` links. It does not execute the upstream scraper and does not
translate `playlist`, `qualities` or `flags`. That generated row is marked
`Generated bridge code. Review hosts before enabling.` and is a starting point,
not a working port.

Getting the hosts right does not change that. A real source searches by title,
follows pages and extracts tokens; a homepage scan cannot do that, and the
generated code does not use `tmdbId` for anything beyond a validity check. It
also does not define `pstream.embed`, so it cannot take the second stage.

A source that has to actually scrape has to be hand-written into
`pstream.resolve` and `pstream.embed` using the table above. That is the
honest cost of there being no shared source format.

### Stremio addons are simpler

A Stremio addon serves `GET /stream/{type}/{videoId}.json` returning
`{ streams: [...] }`. Each stream has exactly one of `url`, `ytId`, `infoHash`,
`nzbUrl`, `rarUrls`, `zipUrls` or `externalUrl`, plus optional `name`,
`description`, `subtitles: [{ id, url, lang, label }]` and `behaviorHints`.

Only `url` plays: map it straight to a `PstreamStream`. `infoHash` is a
torrent and is dropped. `externalUrl` becomes an `embeds` entry and goes
through `pstream.embed` or the browser handoff.

## 10.4 Template and offline check

`extensions/template-source-pack.json` is a complete worked example of the
contract above. It is a real pack: import it from the Extensions page and it
plays. Every host is a verified public-domain or Creative Commons origin, so
nothing about it depends on a site that can vanish.

It demonstrates, in one entry:

- **Both stages.** `pstream.resolve` returns an embed link for a film and for
  an episode, and `pstream.embed` turns each link into playable files. A
  source that only returns links and defines no `pstream.embed` cannot play.
- **Season and episode.** The resolver reads `args.season` and `args.episode`
  and picks the page for that episode from a lookup table.
- **Headers through the loopback proxy.** The film stream carries a `referer`,
  so it routes through the proxy and the page never sends a header itself. The
  second Sintel stream has no headers and loads directly, which is why the
  player shows two quality options.
- **Captions.** Both Sintel streams carry a caption URL inside the declared
  hosts. The caption file is MDN's `friday.vtt`, a stand-in that exercises the
  caption path end to end; it does not match the video, and the pack says so
  in its description.

To port it to your own source, keep the two function signatures and the return
shapes, and replace the bodies: stage 1 searches your site with the ids you
were handed, stage 2 extracts the file from the page that search returned.

### Checking a pack without opening the app

```bash
cargo run --manifest-path src-tauri/Cargo.toml --example pack_check -- extensions/template-source-pack.json
```

`pack_check` runs the pack through the same parser, sandbox and row validation
the app uses and names the exact rule a result breaks. It exits non-zero on any
failure, so it can sit in a script. Nothing in the harness fetches the network;
only the package's own code does, and only inside the sandbox.

A pack that holds:

```
pack .......... 1 usable entry, 0 dropped

== app.marquee.source-template 1.0.0 (mp4,hls) ==
manifest ...... ok  api 1.1  capability pstream  legal third-party-explicit  4 host rule(s)
resolve film  ok  0 stream(s), 1 link(s)
  embed[0]     ok  1 stream(s), 0 link(s)
                 - mp4 archive.org/download/night-of-the-living-dead-...  loopback proxy  0 caption(s)
resolve episode ok  0 stream(s), 1 link(s)
  embed[0]     ok  2 stream(s), 0 link(s)
                 - mp4 media.w3.org/2010/05/sintel/trailer.mp4  loopback proxy  1 caption(s)
                 - mp4 archive.org/download/Sintel/sintel-2048-surround_512kb.mp4  direct  1 caption(s)

coverage ...... ok  3 playable file(s) across the pack

PASS  every contract rule held.
```

A pack that does not, and each line names the rule that failed:

```
  embed[0]     FAIL: 3 row(s) dropped by row validation
                 - dropped pstream row 2: url is not in the manifest media origins
                 - dropped pstream row 3: url must be public https
                 - dropped pstream row 4: kind must be mp4 or hls

coverage ...... FAIL: the pack resolved no playable file. A source that returns
only links needs pstream.embed, and a source that returns nothing never searched.

FAIL  3 problem(s) named above.
```

The checks it runs, in order:

| Check | Fails when |
|---|---|
| pack | an entry is missing `id`, `name`, `version`, `hosts` or `code`, or the code has no `pstream.resolve` |
| manifest | `apiVersion` is not `1.1`, `pstream` is undeclared, or a host is private or paid |
| resolve | the package throws, times out, or returns a malformed object |
| rows | a URL is not public HTTPS, sits outside `mediaOrigins`, names a kind the manifest does not declare, or a caption URL is outside `mediaOrigins` |
| embed | resolve returned a link but the package defines no `pstream.embed` |
| coverage | the whole pack produced no playable file |

## 10.5 A real third-party source pack

`extensions/youplex-source.js`, `extensions/build-youplex-pack.ps1` and the
built `extensions/youplex-pack.json` are a working source pack against live
third-party servers. The files are local and untracked. A pack that scrapes
third-party sites is user installed config, never bundled, and the committed
examples stay on legal hosts only.

What it calls. `api.youplex.site` is the scraper API the public StreamWatch
client ships with (github.com/steveyout/streamwatch, a P-Stream v5 family
fork). One signed request per provider returns files and subtitles keyed by a
TMDB id:

- `GET /scrape?type=movie|tv&id={tmdbId}&season=&episode=&provider={id}&_ts=&_sig=&_enc=1`
- `_ts` is unix seconds and `_sig` is `HMAC-SHA256(secret, "{type}:{id}:{ts}")`
  truncated to 32 hex characters. The secret is a constant in the public
  client source.
- The API rejects a request without a browser `User-Agent` with 403. No
  cookie, token header or referer is needed, so the bridge `net.fetch` with a
  `user-agent` header is enough.
- The body is XOR encrypted. The keystream is chained
  `sha256("{secret}:{iv}:{n}")`, the tag is the first 32 hex characters of
  `hmac(secret, "{iv}.{data}")`, and the payload is base64. The pack decrypts
  with bridge `crypto.sha256` and `crypto.hmac` plus its own base64 and UTF-8
  byte helpers, because bridge `base64.decode` returns UTF-8 text and rejects
  arbitrary binary.
- Each `sources[]` row carries a `rawUrl` on the upstream file host and a
  `url` on the API's own proxy. The pack returns the proxy row. That keeps
  `mediaOrigins` at the API host plus subtitle hosts, because the proxy
  injects the upstream referer itself.

Verified live on 2026-11-23:

- `/providers` returned 19 sources: movi47, netmirror, oneshows (Nova),
  arrowtv (Apex), zoechip, rivestream (Nebula), vidcore (Quasar), bingeBANG,
  taroflix (Starkio), cinemaos (Screenscape), aether, vidlink, cno (Titan),
  cinejoy (Aurora), cinecat (Shadow), zetmoon (Eclipse), pressplayz
  (Midnight), kaizoku (Vortex) and chillflix (Frost).
- `pack_check` on the built pack passed: 9 host rules, 11 playable rows for a
  film and 11 for an episode, 0 dropped, every contract rule held. Rows came
  from netmirror (four MP4 qualities plus captions), aether (MP4 and HLS plus
  captions), cno, vidcore and oneshows. cinecat errored at the API that day.
- The proxy answered a range request with `206`, `video/mp4`,
  `Accept-Ranges: bytes` and `access-control-allow-origin: *`, so rows play
  direct with no headers.

Honest limits. The API is unauthenticated and unofficial. It can rate limit,
change its signature or disappear. The pack declares the file and subtitle
hosts the five enabled providers returned; a provider with other hosts drops
by row validation with a log line until its hosts are added. No DRM bypass
and no torrents.

Registry import status, checked the same day:

- `p-stream/providers`, the up to date P-Stream source list, is blocked on
  GitHub with HTTP 451, and its tarball is blocked on codeload. jsDelivr keeps
  no mirror. `@p-stream/providers` does not exist on npm; the P-Stream app
  installs it from the blocked repo tarball.
- The npm bundle `@movie-web/providers` (known good 2.4.13) stays the working
  registry path for the fork importer.
- The archived `movie-web-archive/providers` keeps its registry at
  `src/providers/all.ts` on `dev`, but that file exports scraper identifiers,
  not inline objects. The text parser reads inline objects only, so that repo
  parses to zero entries and is not importable. No accessible repo with an
  inline `all.ts` was found.

## 11. Next slice

Sideload install is complete for this build. Slice 1 of the pstream runner is
complete: manifest `1.1` with `pstream` and `third-party-explicit`, the
`pstream.resolve` contract, Rust validation, `extension_open` handoff and
offline tests. The embed second stage is complete: `pstream.embed` resolves a
link by index, `extension_plan` carries `embedIndex`, `extension_list` reports
`embedResolver`, and both committed packs are parsed by tests. The next
extension work is a rollback generation for a failed update, a developer
`local` trust path behind an explicit setting, and a signed curated registry
with revocation in P1. No open registry, Plex extension or tracking
capability is in scope.
