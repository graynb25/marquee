# Architecture

Status: current build, 0.76.0. This document describes the implemented system,
not the full research plan. Read `docs/PLAN.md` for the wider roadmap and
`docs/DECISIONS.md` for the choices behind it.

## Product shape

Marquee is a local-first Windows desktop app for finding, tracking and watching
films, series and anime across the services a user already pays for and the
library they own. It is a tracker and a legal playback client, not a pirate
streaming client.

- Paid services: official search or watch page, opened in the default browser.
- Playable: Jellyfin direct streams and HLS transcodes, Plex direct streams
  and HLS transcodes, the built-in public-domain film, the bundled CC samples used
  for player checks, and streams resolved by a user-installed `pstream`
  package (Stremio addon, P-Stream or Aether source).
- Not supported: DRM, paid-service embeds, torrents, IPTV, Kodi/APK addons and
  a public extension registry. No source list is bundled and no source host is
  hardcoded: an Aether or P-Stream source arrives as a pasted pack, is shown on
  the permission sheet with its hosts, and installs disabled.

## Stack

| Layer | Choice |
|---|---|
| Shell | Tauri 2 |
| Backend | Rust, Tokio, reqwest with rustls, rusqlite, axum |
| Database | SQLite in WAL mode, checked-in migrations |
| Secrets | Windows Credential Manager and DPAPI |
| Extensions | QuickJS through rquickjs |
| Frontend | Svelte 5 with runes, TypeScript, Vite |
| Styling | Tailwind CSS 4 with the Ember token set |
| Player | HTML5 video for MP4 and WebM, hls.js for Jellyfin and Plex HLS transcodes and for proxied P-Stream and Aether streams |
| Images | Rust disk cache, WebP, Tauri asset protocol |
| Metadata | TMDB |
| Media server | Jellyfin and Plex, library browsing, direct playback and HLS transcodes |

## System map

```text
Svelte 5 UI (WebView2)
  |  typed invoke and listen through src/lib/api.ts
  v
Rust core (Tauri)
  |-- SQLite WAL: catalogue, library, progress, history, cache
  |-- TMDB client: metadata, discover, search, offers
  |-- Image cache: TMDB artwork on disk, WebP, 512 MB cap, asset protocol
  |-- Jellyfin client: auth, Quick Connect, views, items, playback info,
  |                 direct plans, HLS transcode start and stop, progress
  |-- Plex client: token auth, sections, movies, shows, seasons, episodes,
  |                 direct playback plans, HLS transcode plans and stop,
  |                 timeline and scrobble
  |-- Loopback proxy (axum): authenticated server images, Jellyfin streams
  |                 and HLS playlists and segments, Plex media parts and
  |                 Plex HLS transcode playlists and segments
  |-- QuickJS host (rquickjs): built-in, community and future provider packages
  |-- Windows Credential Manager: TMDB key, Jellyfin and Plex tokens
  |-- DPAPI: extension storage values
  |-- tauri-plugin-opener: validated official handoff
  v
HTML5 player (WebView) or system browser
```

## Ownership rules

- Rust owns network, database, secrets, media-server access, the proxy, playback
  plans and the extension host.
- Svelte owns layout, animation, optimistic UI and keyboard interaction.
- The WebView never receives a TMDB key or a Jellyfin or Plex token.
- The WebView cannot supply a playback URL. A playback plan is resolved from a
  title id or a stored Jellyfin or Plex item id.
- Any change to a shipped migration is a schema reset, not an edit.

## Frontend

```text
src/
  App.svelte              shell, routes and global overlays
  app.css                 Ember tokens, bundled fonts and primitives
  lib/
    api.ts                typed command wrappers and demo fallback
    ipc.ts                Tauri invoke helper and browser app info
    router.svelte.ts      small hash router
    components/           shell, pages, cards, player, palette, extension UI
    data/                 demo catalogue and TMDB image URL helpers
    state/                rune stores for app, home, browse, calendar,
                          continue, Jellyfin and offers
    player/               playback progress and built-in source helpers
```

The browser preview uses `src/lib/data/demo.ts` and never contacts TMDB,
Jellyfin or Plex. The desktop app uses the Rust commands and falls back to the
demo catalogue when no TMDB key is stored.

## Rust modules

```text
src-tauri/src/
  commands/     app, catalog, library, calendar, media, player, offer, extensions
  db/           migrations, settings, catalog, library, media, extensions, cache
  tmdb/         client, models, normalize, service
  jellyfin/     client, service, url, mock
  plex/         client, service, url
  image_cache.rs  TMDB artwork fetch, resize, WebP, prune and stats
  ext/          host, manifest, package, net, result, service, builtin,
                aether (pack import), fork (registry import), cloudstream,
                pstream (plan input and validation), pstream_proxy
  availability/ provider link registry and URL validation
  browse.rs     discover filters and page rules
  calendar.rs   air-date window and grouping rules
  player.rs     built-in playback plans and variants
  proxy.rs      loopback media-server proxy
  security/     keyring wrapper
  storage_crypto.rs  DPAPI for extension storage
  error.rs      typed envelope and diagnostics ids
```

## Data model

Schema version 6 adds:

- `app_meta`, `settings`
- `titles`, `external_ids`, `seasons`, `episodes`
- `library`, `playback_state`, `history`
- `providers`, `offers`
- `media_servers`, `media_items`, `media_playback`
- `extensions`, `extension_storage`, `extension_logs`
- `api_cache`

Ids are TEXT on every boundary. A title is canonicalized by external id, not by
title alone. A playback plan is per title or per Jellyfin or Plex item. History is
append-only and soft-deleted. `media_servers` holds either a `jellyfin` or a
`plex` row, one row per server and account. `media_items` stores Jellyfin views
and items and Plex sections, movies, shows, seasons and episodes; a Plex
`library_type` marks a section as `movie` or `show`. The database is one file
under the Windows app data folder for `app.marquee.desktop`.

## Core flows

### Catalogue

1. The UI calls `bootstrap` and `catalog_home`.
2. Rust serves a fresh cache entry or calls TMDB through the typed client.
3. The response is normalized into the title shape used by the UI.
4. A missing key returns the demo state, not invented live data.

Browse uses `catalog_browse` with region, service, genre, year and sort filters.
Search uses local cached titles plus `catalog_search`. Detail uses
`title_detail` and lazy `season_detail`.

### Images

1. `Artwork`, the hero title logo and provider marks call the frontend image
   helper. It only sends `https://image.tmdb.org/t/p/` URLs to Rust.
2. Rust rejects any other scheme or host, userinfo, a non-default port, a query
   or fragment, and a path outside `/t/p/`.
3. A cache hit touches the file. A miss fetches with a 15 second timeout, a
   10 MB source cap, a strict image content type and no redirects.
4. Undecodable or oversized images are rejected. JPEG, PNG and WebP decode,
   resize to the requested width when one is given, keep alpha and encode as
   lossless WebP. Writes go to a temporary file and rename, so a failure leaves
   no partial file.
5. Files live in `app_data_dir()/image-cache` under the SHA-256 of the source URL
   plus a width suffix. The Tauri asset protocol scope is only
   `$APPDATA/image-cache/**`; the WebView converts the Rust-returned path with
   `convertFileSrc` and never supplies a path.
6. The cache is capped at 512 MB. Startup and writes prune entries unused for
   30 days, then the oldest files until the total fits. `image_cache_stats`
   returns the count, bytes, limit and oldest time without URLs.
7. The browser preview keeps direct TMDB URLs. Jellyfin and Plex images stay on
   the loopback proxy and are not written to the disk cache yet.

### Tracking

My List, status, progress, watched marks and history are SQLite writes. The UI
is optimistic and rolls back on a typed error. Completion is 90 percent for a
film and 80 percent for an episode. Continue Watching joins the newest playback
row per title and excludes completed titles by default.

### Official handoff

`offer_open` builds or validates a provider search, TMDB watch page or JustWatch
fallback. It accepts HTTPS only, rejects userinfo, non-default ports and private
hosts, checks an allowlist and then calls the system browser. The WebView opener
command is denied. A paid service never receives an in-app Play button.

### Public-domain player

The built-in source resolves a verified Internet Archive MP4. The full-window
player saves position every 10 seconds, on pause and at the end. The local
completion rule marks the film watched at 90 percent.

### Jellyfin

1. The user adds a server in Settings and grants LAN access. Password sign-in is
   the default. The Quick Connect toggle offers a second path for passwordless,
   LDAP and SSO-only accounts.
2. `jellyfin_quick_connect_start` applies the same URL rules and
   `System/Info/Public` check as password sign-in, then initiates Quick Connect.
   Rust keeps the secret in a pending record keyed by a random hex handle with a
   180 second expiry, one record per server URL. The page receives the handle
   and the six character code only. It polls every 2 seconds; a terminal answer
   stops the interval. Jellyfin's `QuickConnect/Connect` response is a
   `QuickConnectResult` with `Authenticated`, not a token. Waiting and approved
   both answer 200, an unknown or expired secret answers 404, and a disabled
   server answers 401.
3. An approved poll posts the secret to `Users/AuthenticateWithQuickConnect`
   and stores the `AccessToken` from the returned `AuthenticationResult` with
   the same keyring and server row writes as `AuthenticateByName`. Password sign-in and Quick Connect share
   one completion function, so the duplicate rule and rollback cannot drift.
   Cancel and expiry drop the record before a token can be written.
4. `media_playback_plan` loads direct-play media sources and returns variants.
   A source outside the direct-play matrix starts an HLS transcode instead.
   Rust POSTs `/Items/{itemId}/PlaybackInfo` with the chosen `MediaSourceId`,
   `StartTimeTicks` from the resume position and a Marquee device profile. Its
   direct-play entries mirror the MP4/H.264/AAC or Opus and WebM/VP9/AAC or
   Opus matrix, and its one transcode entry is HLS in TS with H.264 and AAC.
   Rust takes the server's `TranscodingUrl` and `PlaySessionId`, strips Jellyfin's
   `ApiKey` and every other token query name, keeps the server's settings, adds
   the ids, codecs and resume ticks the proxy checks, then registers the path
   with the loopback proxy. The token is only in the `X-Emby-Token` header. The
   plan has three `Hls` variants: 1080p at 8 Mbps, 720p at 4 Mbps and 480p at
   1.5 Mbps. Each upserts `MaxHeight` and `VideoBitrate` on the server URL and
   carries its own PlaySessionId, derived from the base id with a stable suffix.
   The default is the highest variant at or below the source height, or 1080p
   when the height is unknown. The proxy holds all three sessions for the one
   item, so a quality switch can load before the old session stops.
5. The loopback proxy binds to 127.0.0.1 with a random path token and forwards
   only to the stored server. It strips inbound auth, adds `X-Emby-Token`,
   supports Range and rejects cross-origin redirects. A Jellyfin transcode
   session is scoped to one server, item and its quality session ids. Master and
   child playlists are buffered and rewritten to proxy URLs, query token names
   are stripped, segments keep Range and 206, and another session, a foreign
   host or a path escape is refused.
6. The player receives a proxy URL, not a Jellyfin token URL. It attaches
   hls.js to HLS plans, honours resume with a post-metadata seek, and reports
   `playing`, `progress` and `stopped` to Jellyfin with the transcode session's
   `PlaySessionId` and `PlayMethod: Transcode` while it is active. The quality
   menu lists 1080p, 720p and 480p and the badge shows the selected height. A
   switch probes the next playlist first, seeks on loadedmetadata, restores
   play state and only then stops the session it left.
7. A transcode that fails to start, returns no playlist or yields no segment
   within 30 seconds falls back to `JELLYFIN_TRANSCODE_REQUIRED` with a
   token-free Jellyfin web link and the honest Open in Jellyfin panel.
   `media_transcode_stop` calls `DELETE /Videos/ActiveEncodings` with the
   device and play session ids, treats 404 as stopped and clears only that
   session from the proxy scope.

### Plex

1. The user adds a Plex server in Settings with a pasted Plex token, or uses
   **Sign in with Plex**. Sign-in creates a short code, opens `plex.tv/link`,
   polls the PIN and reads the owned server resources from `plex.tv`. The
   account token stays in Rust for that command. The chosen server access token
   is validated, stored in Windows Credential Manager under `plex:<serverId>`
   and never written to SQLite. The page never receives an account or server
   token.
2. Rust normalizes the origin, calls the server root or `/identity` for the
   name, version and machine identifier, then `/library/sections` for the movie
   and show libraries. The machine identifier is the stored user id.
3. Browse starts with sections. A section reads
   `/library/sections/{key}/all`; a show reads
   `/library/metadata/{key}/allLeaves` for every episode. Responses are JSON
   when Plex returns it and XML otherwise, parsed into one neutral node shape.
   Plex JSON names item arrays `Metadata`, while XML uses `Video` or
   `Directory`; the client accepts all three. Every `ratingKey` stays TEXT.
   Search calls `/hubs/search?query=<q>&limit=100`, flattens the movie, show,
   season and episode hubs, drops duplicate rating keys and pages the flat
   result locally. Search returns at most 100 titles.
4. Pages and section lists are cached in memory for 30 seconds and persisted to
   `media_items` with `library_type` on a section row. Section counts are stored
   on `media_servers`.
5. Poster, backdrop and episode still URLs point at
   `/library/metadata/{key}/thumb` or `/art`. The loopback proxy injects
   `X-Plex-Token` upstream and accepts only that image path shape for a Plex
   session. The WebView never sees the token and never supplies an image URL.
6. `media_playback_plan` reads `/library/metadata/{key}` and chooses the first
   direct-play Media/Part where the container is MP4, M4V or WebM, the video is
   H.264 or VP9 and the audio is AAC or Opus. The plan is one `Source` variant
   over the loopback proxy, with duration, title, year, proxied poster, server
   id, rating key and a resume position. `viewOffset` is merged with the local
   `media_playback` row: the newer position wins and a completed row starts at
   zero. The token is never in the plan or URL. Text subtitle streams
   (`streamType=3`) from the selected part become `PlaybackSubtitle` entries
   with a stable id, language, label, `burnIn: false` and a proxy URL. Image
   codecs such as PGS, VOBSUB and DVD subtitles become burn-in entries with a
   stable `plex-<streamId>` id, `burnIn: true` and no URL.
7. A burn-in request, or a part outside the direct-play matrix, starts a Plex
   universal HLS transcode. Rust sets the selected subtitle on the Plex part,
   asks the decision endpoint with the same random session, then builds a proxy
   URL for `/video/:/transcode/universal/start.m3u8` with the item metadata path,
   the selected `mediaIndex` and `partIndex`, `protocol=hls`, `directPlay=0`,
   `directStream=1`, `fastSeek=1`, `copyts=1`, the random session, an `offset`
   for resume and, for an image subtitle, `subtitles=burn` and
   `subtitleStreamID=<id>` or, on a normal plan, `subtitles=none`. The plan has `kind: "hls"`, one `Transcoded` variant,
   the same duration, title, year, poster, server id, rating key,
   `playSessionId` and resume position. The subtitle streams from the same part
   travel in the plan. The command preflights the start playlist, registers the
   session with the proxy and returns `PLEX_TRANSCODE_FAILED` with a token-free
   Plex web item link when it cannot start. The player probes the proxied
   playlist, attaches hls.js, keeps the same controls and progress, and stops
   the transcode on end, back, unmount or a failed start.
8. The proxy scopes one active transcode session per Plex server. It forwards
   the start, child playlists, segments and stop with the Plex token, client
   headers and the active `X-Plex-Session-Identifier`. A new session id keeps a
   burn-in decision from leaking into a later normal transcode. Playlist bodies
   are buffered and rewritten: same-origin absolute URLs become proxy URLs,
   relative URLs stay relative, a foreign host or another session fails with
   502, and a token query value is removed. Segments keep Range and 206 headers.
   The proxy also accepts `/library/streams/<id>` text subtitles, injects
   `X-Plex-Token`, converts SRT to WebVTT and returns `text/vtt`. The player
   fetches the proxied VTT, wraps it in a blob URL and attaches it as a track,
   so the WebView never rejects a cross-origin track. Image tracks are never
   attached as `<track>`; selecting one re-plans the item as a burn-in
   transcode at the current position.
9. Progress saves locally first, then reports `playing`, `progress` and
   `stopped` to `/:/timeline` with `ratingKey`, state, time and duration in
   milliseconds, the token header and `X-Plex-Client-Identifier`. A completed
   stop also calls `/:/scrobble` with the library identifier. Resume survives a
   restart from `media_playback`. Paid services are never reported.
10. Plex PIN/JWT sign-in and search remain deferred.

### Extensions

The built-in Public Domain package runs in a fresh QuickJS context per call.
The host has an 8 second deadline, 15 seconds for stream resolution, a 64 MB
memory cap and a frozen bridge. It exposes `net.fetch` with a host allowlist,
`html.select`, crypto, namespaced storage and logs. The package cannot access
the filesystem, a process, the environment or ambient network.

The package format is `.mqx`: a zip with `manifest.json`, `index.js`, an optional
icon and README. The app reads one selected file in memory, validates the
manifest, archive caps and legal kind, and returns an inspect summary with a
one-time token. The permission sheet shows the hosts, capabilities and legal
kind, and install needs explicit consent. Pending bytes expire after five
minutes, and a built-in id can never be replaced. Community code is stored in
SQLite and loaded from there by the host. A same-id update keeps storage and
enabled state and shows a diff. No public registry exists.

### Stremio, P-Stream and Aether sources

A source is a `pstream` package: `apiVersion 1.1`, capability `pstream`, legal
kind `third-party-explicit`, and the source's own hosts as `mediaOrigins`.
Nothing is bundled. The user pastes a pack URL or picks a pack `.json`, or
imports a Stremio registry, a `providers` fork or a Cloudstream `plugins.json`.
Each valid entry becomes one disabled community package; paid and DRM hosts are
dropped with a warning.

Two operations play it:

1. `pstream.resolve({ tmdbId, type, season?, episode?, imdbId? })` returns
   `{ streams, embeds }`. A stream with a playable URL plays at once.
2. `pstream.embed({ url, ... })` turns one embed link into streams. This is the
   step a link-only source needs, and it is optional: a package without it is
   reported by `embedResolver: false` and its links stay a browser handoff.

`extension_plan` carries `embedIndex`, so the page sends an index and Rust
reads the URL from its own resolve output. `extension_run` refuses
`pstream.embed`. Streams with headers or `needsProxy` go through a loopback
proxy that injects the headers upstream; captions become proxied WebVTT. HLS
playlists are rewritten to proxy URLs. Torrents, magnets, non-HTTPS URLs,
private hosts and paid-service hosts are dropped by row validation.

The source contract, field by field, is `docs/EXTENSION-API.md` section 10.2.
The committed examples are `extensions/legal-aether-pack.json` (direct stream)
and `extensions/embed-aether-pack.json` (link then stream).

## Security boundaries

- Credentials: Windows Credential Manager for TMDB, Jellyfin and Plex. DPAPI for
  extension storage. No plaintext fallback.
- Proxy: loopback only, per-server, random path token, exact origin, GET and
  HEAD, Range, no cross-origin redirects, no token logging. The upstream header
  is `X-Emby-Token` for Jellyfin and `X-Plex-Token` for Plex. A Jellyfin
  transcode session accepts only its item's master playlist, child playlists
  and segments for its one registered session. A Plex session
  accepts only `/library/metadata/<key>/thumb` or `/art` images and
  `/library/parts/<id>/[timestamp/]<file>.mp4`, `.m4v` or `.webm` media parts.
  A Plex transcode session adds only the start playlist, child playlists,
  segments and stop for its one registered session. Playlist rewriting rejects a
  foreign host, another session or a path escape, and a token query is refused
  on every proxy request.
- URL handoff: HTTPS, no userinfo, no private host, no non-default port, strict
  allowlist, system browser only.
- Media server origins: public hosts need HTTPS, credentials and query strings
  are rejected, and a private or LAN host needs an explicit per-address grant.
  `*.plex.direct` names are treated as private because they usually resolve to a
  LAN address. No token appears in a URL, the database or a log line.
- Extensions: capability checks, host allowlist, result validation, deadlines,
  memory cap and no ambient OS access.
- CSP: no remote scripts. TMDB images, cached asset images and the media-server
  proxy are the only media and image origins needed by the current build.
  `connect-src` allows the loopback proxy for hls.js, `media-src` allows `blob:`
  for its MediaSource, and `worker-src` allows `'self'` and `blob:`. Nothing
  else is widened.
- Logs: tokens and cookies are redacted. Diagnostics are local.

## Versioning and build

`VERSION` is the single source. Editing it and running `pnpm version:sync`
writes `package.json` and `src-tauri/Cargo.toml`. Tauri reads the package
version. Vite injects `__APP_VERSION__` into the interface. `build.rs` refuses a
build when `VERSION` and `Cargo.toml` disagree.

The private build uses `0.<commit-count>.0`. `pnpm version:bump` counts the
current commits, sets the version to the next commit count and syncs the files.
`CHANGELOG.md` records every commit through that release.

The release stack mirrors the verified Kaminari pattern. The Tauri updater is
pinned to a Minisign public key, requires the signed version in the manifest and
reads the GitHub feed at `releases/latest/download/latest.json`. The feed and the
release assets live in the public `graynb25/marquee-releases` repository while
the source stays private, so unauthenticated installs can update.
`pnpm package:portable` writes the installer-free zip from the release exe.
`pnpm release:manifest` writes `latest.json` from the installer signature. The
runbook and key custody are in `docs/RELEASING.md`.

## Tests

- Rust unit and integration tests cover migrations, settings, TMDB parsing and
  caching, provider normalization, library rules, continue queries, calendar
  windows, URL allowlists, the Jellyfin client and mock server, Jellyfin
  direct-play selection, Quick Connect poll shapes, PlaybackInfo transcode URL,
  start and stop, transcode reports, proxy
  auth and Range forwarding, Jellyfin HLS session scoping, playlist rewriting,
  segment forwarding and token query rejection, playback plans, quality
  selection, the Plex client and
  section mapping, Plex PIN sign-in parsing and connection selection, JSON and
  XML Plex parsing including `Metadata` item arrays,
  Plex image, media part and text subtitle paths, Plex direct-play selection,
  text and image subtitle mapping, SRT to WebVTT conversion, burn-in plan
  parameters, Plex part subtitle selection, the burn-in decision, Plex search
  hub flattening and deduplication, Plex HLS transcode plans, playlist
  rewriting, session-scoped transcode proxy paths, Range forwarding, transcode
  stop, resume merge, timeline and scrobble payloads, the image cache and the
  QuickJS host.
- `pnpm check` runs svelte-check and TypeScript.
- `pnpm build` runs the production Vite build.
- Browser preview checks cover Home, Browse, Calendar, Detail, My List, History,
  Settings, Jellyfin, Plex, Extensions and the player at 1440 by 900.

## Current limits

- Jellyfin direct play and HLS transcode, and Plex direct play or HLS
  transcode, with Plex text subtitle tracks and Plex image subtitle burn-in on
  both. Jellyfin HLS transcoding was refused by a real 10.11.11 server because
  the start was hand-built; it now uses the server's PlaybackInfo
  `TranscodingUrl`. The fix and the full proxy path pass offline tests, but a
  real server retest is still needed. Jellyfin now restarts its transcode when
  the quality changes instead of using hls.js levels. libmpv is next.
- Plex HLS resume uses the server offset and a post-load seek. If Plex ignores
  both, the transcode starts at zero; local progress and direct-play resume are
  unchanged.
- Plex HLS returns one variant for the current universal transcode query, so
  there is no hls.js level picker. A bitrate picker would need a new transcode
  profile and a session restart.
- Plex sign-in uses the PIN short-code flow. A real in-app completion still
  needs one linked code when convenient. Plex search is wired and capped at 100
  results.
- No Trakt or AniList sync yet.
- The TMDB image cache is implemented. Jellyfin and Plex images still come from
  the live proxy and are not stored on disk. No blurhash or dominant-color paint
  yet.
- No signed extension registry, rollback generation or revocation. Local
  sideload install and removal are implemented; there is no public registry.
- Stremio, P-Stream and Aether sources play through `pstream.resolve` and the
  optional `pstream.embed`, with the loopback proxy carrying headers and
  captions. A source that only returns links and defines no `pstream.embed`
  cannot play in-app and stays a browser handoff. Nothing is bundled and no
  host is hardcoded.
- No stats or backup/restore yet. Signed auto update is wired, but the private
  repository serves no public feed, so a check reports no public release.
- Light theme is not in this build.
