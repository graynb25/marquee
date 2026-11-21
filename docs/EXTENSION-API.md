# Marquee Extension API

Status: implemented for built-in packages on `master`. `.mqx` v1 is a QuickJS
provider package. The app runs one runtime and a fresh context per call, stores
the manifest and code in SQLite, and exposes only the catalog, metadata,
availability and stream capabilities. Sideload install is the next slice; its
manifest and zip validation primitives are implemented and tested.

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
`verified`, `community` and `local`. This slice seeds the compiled-in Public
Domain package as `builtin`. Any other stored value is refused with
`EXT_UNTRUSTED` until the install and permission-sheet slice lands. The built-in
row is enabled on first install; a code or manifest update preserves the
existing enabled flag.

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
- `apiVersion` must be `1.0`. `kind` must be `provider`. `entry` must be
  `index.js`.
- `capabilities` is a non-empty, duplicate-free subset of `catalog`,
  `metadata`, `availability` and `stream`. Unknown capabilities such as
  `tracking` are rejected.
- `metadata.description` is 1 to 500 characters. `metadata.icon` is a safe
  relative file name. `metadata.homepage` is a public HTTPS URL.
- `availability.regions` is an optional list of ISO 3166-1 alpha-2 codes,
  at most 40.
- `stream.kinds` is a non-empty subset of `mp4` and `hls`.
- `legal.kind` must be one of `public-domain`, `creative-commons`,
  `user-library`, `official-free` or `local-files`. Values such as
  `paid-service`, `drm` and `unknown` are rejected. Unknown manifest fields are
  rejected.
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
  "stream.resolve"(args) {}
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

Result validation happens in Rust after the runtime returns. The host trims
strings, enforces length caps, rejects ids that are not strings, rejects
non-HTTPS links and drops bad catalog or availability rows with a warning in
the extension log. A malformed whole result is `EXT_INVALID`; one bad row never
crashes the app.

## 4. Bridge

The bridge is frozen and removed from the global scope before package code
runs. It is the only way out of QuickJS.

| Global | API | Notes |
|---|---|---|
| `net` | `fetch(url, { method, headers, body })` | Public HTTPS, declared origins, `GET`/`POST`, headers `accept`, `accept-language`, `content-type`, 5 MB response cap, redirect recheck |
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
  The built-in package is `builtin`; any other stored trust is refused until
  the install and permission-sheet slice.
- Health is recorded on the row: last checked time, result and message. A
  runtime failure is recorded as an unhealthy result so the page can show it.
  Unknown, disabled and untrusted packages return typed command errors.

## 7. Commands

| Command | Arguments | Returns |
|---|---|---|
| `extension_list` | none | `ExtensionInfo[]` |
| `extension_health` | `{ extensionId }` | `ExtensionHealth` |
| `extension_run` | `{ extensionId, op, args? }` | `ExtensionRunResult` |
| `extension_logs` | `{ extensionId, limit? }` | `ExtensionLogEntry[]` |

`extension_run` rejects any op outside the table in section 3, ignores unknown
JSON fields, and cannot accept a URL, code string, path or manifest from the
WebView. It loads the stored package by id, verifies the code hash, checks the
enabled and trust state, then checks the capability.

## 8. Errors

| Code | Meaning |
|---|---|
| `EXT_TIMEOUT` | The extension exceeded 8 seconds, or 15 for a stream resolve |
| `EXT_OOM` | The QuickJS memory cap was hit |
| `EXT_DENIED` | A capability, host, storage quota or media rule was denied |
| `EXT_INVALID` | The package, manifest or result is not valid `.mqx` v1 |
| `EXT_DISABLED` | The extension row is disabled |
| `EXT_UNTRUSTED` | The package has no trusted install path in this slice |

No raw stack, response body or token crosses IPC. `NOT_FOUND` and `VALIDATION`
remain the normal command errors for an unknown package or malformed request.

## 9. Legal policy

A package must declare a legal basis. The host accepts only catalog, metadata,
availability and stream operations. A stream must have a license label and a
public HTTPS media URL inside the declared media origins. The manifest validator
rejects paid-service and DRM hosts even if they appear in `mediaOrigins`.

Rejected by design:

- Paid-service playback, embeds or scraping.
- DRM, Widevine, PlayReady or FairPlay.
- Torrents, IPTV, `edl://` and arbitrary local paths.
- Token access, credential sharing and tracking writes.
- A public registry or remote code URL. This slice is built-in only.

The built-in sample returns Night of the Living Dead from the Internet Archive,
the Sintel trailer from W3C media examples under CC BY 3.0, and Flower from MDN
Web Docs under CC0 1.0. It makes no network request.

## 10. Next slice

The next slice adds a file picker, `.mqx` install and update, a permission sheet,
trust computation for sideloaded packages, and a disable/remove flow. The
manifest parser, zip safety checks, capability enforcement, storage encryption
and result validation are already the primitives that slice will call. No
registry, Plex or Tracker extension is in scope.
