# Parking lot

Updated 2026-11-21. UI integration, offer handoff, discovery and calendar, the
built-in public-domain player, Jellyfin connection, library browsing, direct-play
playback, authenticated images and progress, Plex connection, library browsing,
direct-play playback, Plex HLS transcoding, Plex text subtitles and Plex search
verified against a real Plex Media Server 1.43.5, Plex short-code sign-in,
timeline and scrobble, playback quality selection, the TMDB disk image cache,
and the QuickJS extension foundation with `.mqx` sideload are on `master`.
Jellyfin HLS transcoding is implemented with offline tests but has not been
played against a real server. A local
Plex test server (`Marquee Test Server`) and the dev app are running for
verification; the test clips live in `D:\Data\Dev\PlexTest\Movies`.

## Last verified state

- UI foundation: Home, detail, My List, History, Search, Settings, Help, Ctrl K
  palette, first-run, loading, empty and error states.
- Rust data layer: SQLite WAL, migrations, keyring, settings, catalog cache,
  offers, library, progress and history.
- TMDB read path: typed models, ETag cache, stale fallback, 429 retry hint and
  provider normalization.
- Runtime bootstrap in the UI with demo mode, key presence, key kind, region,
  settings and sources.
- Home, Search, Detail, My List, History and Settings call `src/lib/api.ts`.
- Settings Save, Test and Clear use `tmdbSetKey`, `tmdbTestKey` and
  `tmdbClearKey`. Region, sources and onboarding persist with `settingsUpdate`.
- My List, progress, episode marks and history use the library, progress and
  history commands with optimistic rollback and announcements.
- Browse Movies, Shows and Anime use `catalog_browse` with service, genre,
  year, sort and region filters, a reset, Load more paging, skeletons, empty,
  error, offline, stale and demo states. Anime is TMDB anime, not AniList.
- `continue_list` returns one card per title with progress, next episode, total
  episodes and last source. Home Continue and Up next share it and do not show
  the same title twice.
- Calendar is under Library at `/calendar`. It uses TMDB next and last air
  dates for library series, a seven day local window, day chips with count
  dots, a next-up card, local-date countdowns, and a Beyond this week group.
- Region changes re-fetch Home, Browse and Calendar. The sidebar service filter
  applies to Browse on the server and to Home and Calendar in the view.
- Paid offers hand off to a browser. `offer_open` validates the URL and opens
  it through `tauri-plugin-opener`; the WebView cannot call the opener command
  directly. Nine curated providers have a link registry. Disney+ has no verified
  search URL and uses the stored TMDB/JustWatch watch page, or the title's TMDB
  watch page when no stored link exists.
- Detail groups offers into Included, Free, Rent and Buy. Tiles are buttons with
  provider marks and external-link icons. Hero, detail, Continue and Up next
  labels say "Continue on Max · 94 min left", "Search on Netflix", "Open
  JustWatch" or "Where to watch"; no paid service pretends to play in-app.
- Demo catalogue remains the fallback in the browser preview, without a key and
  from the Settings switch. Demo offers open JustWatch and carry a Demo tag.
- Jellyfin connection lives in Settings: server URL, username, password,
  Connect, Test and Remove. The server card shows name, version, user, base
  address and last seen. A private LAN address needs an explicit grant before
  Connect. The access token is stored only in Windows Credential Manager under
  `jellyfin:<serverId>` and is never shown.
- Sidebar Sources shows Jellyfin CONNECTED or SETUP NEEDED from the real server
  summaries. It opens `/jellyfin`, a library page with server status, library
  chips, a PosterCard grid, loading, empty and error states, and a Preview data
  notice in the browser preview.
- Home has a From Jellyfin rail with poster cards, played progress and an empty
  state. Browse has a Jellyfin service filter with the same library grid. Both
  reuse PosterCard and the Ember tokens.
- `/jellyfin/:serverId/:itemId` shows the Jellyfin poster, backdrop, overview,
  facts and the series episode list. Play and Resume are enabled for a movie and
  for the next series episode, and every episode row has a Play control.
- `media_playback_plan` returns every direct-play source as a labelled
  `PlaybackVariant` when the container is MP4, M4V or WebM, the video is H.264
  or VP9 and the audio is AAC or Opus. Labels use height and bitrate, for example
  `1080p`, `720p 4 Mbps` or `4K 20 Mbps`. It builds a loopback proxy stream URL
  per variant, a proxied poster, proxied WebVTT subtitles, the play session id,
  item id, server id and resume position. `defaultVariantId` follows the saved
  quality: auto picks the best direct stream up to 1080p, 4K the largest, and
  1080p, 720p or 480p the best stream at or below that height, then the smallest
  above it. A transcode source is never a variant. The top-level `url` remains
  the selected default for older clients. No variant carries the Jellyfin token
  or `api_key`.
- A file outside the direct-play matrix starts a Jellyfin HLS transcode through
  the loopback proxy and plays with hls.js. The player shows "This file needs
  transcoding" and an Open in Jellyfin button only when the start fails or no
  segment appears. The web link never carries a token.
- The loopback proxy binds `127.0.0.1` on a random port with a random path
  token, forwards GET and HEAD to the stored origin only, injects
  `X-Emby-Token`, preserves Range and 206, caps concurrency and body size,
  rejects foreign hosts, path escapes and cross-origin redirects, and stops on
  server removal and app exit.
- `media_progress_set` saves position, duration and played state to
  `media_playback`, then reports playing, progress and stopped to
  `Sessions/Playing`, `Sessions/Playing/Progress` and
  `Sessions/Playing/Stopped`. The player reports on start, every 10 seconds, on
  pause, on stop, on end and when hidden. Resume survives a restart.
- Jellyfin poster, backdrop and episode still URLs returned by
  `media_server_browse` are proxy URLs. A failed image keeps the designed
  artwork fallback.
- Settings has a Plex panel with server URL, Plex token, Connect, Test and
  Remove. A connected card shows the name, version, last seen and movie and show
  library counts. The token field is a password input and is cleared after
  Connect. A private LAN address needs the explicit grant. Plex PIN sign-in is
  deferred and the panel explains where to find a token.
- `media_server_add` with `kind: "plex"` validates the token, calls the server
  root or `/identity` and `/library/sections`, stores the token under
  `plex:<serverId>` and writes only connection metadata and section counts. The
  Plex machine identifier is the stored user id.
- Plex sections, movies, shows, seasons and episodes share `media_servers` and
  `media_items`. JSON is preferred and XML is parsed with `roxmltree`; every
  rating key stays TEXT. A show returns its episodes through
  `/library/metadata/{key}/allLeaves`, so the detail page can group seasons.
- Plex posters, backdrops and episode stills use `/library/metadata/{key}/thumb`
  and `/art` through the loopback proxy. The proxy sends `X-Plex-Token` upstream
  and accepts only that image path shape for a Plex session. No Plex token
  appears in an image URL or a log line.
- Sidebar Sources shows Plex CONNECTED or SETUP NEEDED from the real server
  summaries and opens `/plex`. The Plex page has Movies and Shows tabs, a
  PosterCard grid, section counts and loading, empty, error and setup states.
  `/plex/:serverId/:itemId` shows poster, backdrop, overview, season tabs and
  episodes. Play and Resume are enabled for a movie and the next series episode,
  and every episode row has a Play control.
- `media_playback_plan` for Plex chooses the first direct-play Media/Part where
  the container is MP4, M4V or WebM, the video is H.264 or VP9 and the audio is
  AAC or Opus. The plan is one `Source` variant with a loopback proxy URL,
  duration, title, year, proxied poster, server id, rating key and resume
  position. Rating keys and part ids stay TEXT and the token never enters the
  plan or URL.
- Plex resume takes the newer of the local `media_playback` row and the Plex
  `viewOffset` by `lastViewedAt`. A completed local row, or a Plex item with
  `viewCount > 0`, starts at zero. The same value drives the player bar and time
  chip and survives a restart.
- A part outside the direct-play matrix starts a Plex universal HLS transcode.
  The plan has `kind: "hls"`, one `Transcoded` variant over the loopback proxy,
  a random 32 hex session, `path`, `mediaIndex=0`, `partIndex=0`,
  `protocol=hls`, `directPlay=0`, `directStream=1`, `fastSeek=1`, `copyts=1`
  and an `offset` for resume. The token is only in the upstream header. A start
  that fails or returns no playlist returns `PLEX_TRANSCODE_FAILED` with a
  token-free Plex web item link, and the player keeps the Open in Plex panel.
- `media_transcode_stop` calls the Plex stop path with the token header, treats
  404 as stopped and clears the proxy session. The player stops on end, back,
  unmount and a failed HLS start.
- Plex progress saves locally first, then reports `playing`, `progress` and
  `stopped` to `/:/timeline` with `ratingKey`, state, time and duration in
  milliseconds, the token header and `X-Plex-Client-Identifier`. A completed stop
  calls `/:/scrobble` with the library identifier.
- The loopback proxy accepts the Plex image shape,
  `/library/parts/<id>/[timestamp/]<file>.mp4`, `.m4v` or `.webm` media parts,
  and one registered HLS transcode session: start playlist, child playlists,
  segments and stop. Playlists are buffered and rewritten through the proxy; a
  foreign host, another session or a path escape is rejected. Segments preserve
  Range and 206 headers. A token query value is removed.
- The browser preview keeps a sample Plex server with Movies and Shows, season
  and episode data, plus Setup needed and Empty library states from the Settings
  panel. A Plex Play opens a labelled `Plex preview sample` with one Source
  variant. Interstellar opens a labelled `Plex transcode preview sample` that
  plays the generated HLS test pattern in `public/preview/hls/`, not a real Plex
  transcode. Every Plex screen carries a Preview data notice that says no Plex
  server was contacted.
- Schema version 6 rebuilds `media_servers` to allow `plex`, adds section counts
  and adds `media_items.library_type`; an existing Jellyfin server, cached item
  and playback row survive the migration.
- TMDB posters, backdrops, stills and provider marks use `image_cache_resolve`.
  Only `https://image.tmdb.org/t/p/` is accepted, with no userinfo, port, query
  or fragment. A miss fetches with a 15 second timeout and a 10 MB cap, decodes
  JPEG, PNG or WebP, resizes to an optional width and writes lossless WebP with
  alpha through a temp file and rename. A hit touches the file.
- Cache files live in `app_data_dir()/image-cache` under the SHA-256 of the
  source URL plus a width suffix. The Tauri asset scope covers only
  `$APPDATA/image-cache/**`; the page receives a Rust path and converts it with
  `convertFileSrc`. The WebView never supplies a path.
- The image cache is capped at 512 MB. Startup and each write prune entries
  unused for 30 days, then the oldest files until the total fits.
  `image_cache_stats` returns count, bytes, limit and oldest time with no URLs.
  Settings About shows files, MB used of 512 MB, a usage meter and the oldest
  entry. The browser preview says the cache is desktop-only and keeps direct
  TMDB URLs.
- Jellyfin and Plex images still use the live proxy and are not written to the
  disk cache.
- The Jellyfin client covers `System/Info/Public`,
  `Users/AuthenticateByName`, `Users/Me`, views, item detail, children,
  search and image URLs. `X-Emby-Token` is the only token carrier; no request
  or image URL contains a token. Typed errors are
  `MEDIA_SERVER_UNREACHABLE`, `MEDIA_SERVER_AUTH`, `MEDIA_SERVER_INVALID` and
  `MEDIA_SERVER_DENIED`.
- `media_servers` and `media_items` are checked-in migrations. Library pages
  are cached in memory for 30 seconds and written to `media_items` with a sync
  time. Removing a server deletes its keyring token and cascades its items.
- `player_source` returns a typed `PlaybackPlan` from a compiled-in allowlist.
  It rejects unknown ids, non-https URLs, userinfo, private hosts, non-default
  ports, paid services and hosts outside the media allowlist. The CSP adds
  `media-src` for archive.org and the two sample hosts.
- `/watch/:id` is a full-window HTML5 player outside the sidebar shell. It has
  play and pause, 10 second seek, scrub, tabular time, volume and mute,
  quality, fullscreen, picture in picture, subtitles when present, a 3 second
  idle bar, resume, explicit buffering and error states, and the Space, K, J, L,
  arrow, Shift arrow, M, Q, F and Escape map.
- Settings has a Playback panel for default quality: Auto, 4K, 1080p, 720p and
  480p. Auto picks the best direct stream up to 1080p. The value persists
  through `settings_update`, bootstrap restores it, and the player starts on
  `defaultVariantId`. The quality button lists every direct variant with the
  current one checked. A single-variant source shows one Original option and a
  one-quality note. Switching keeps the position and play state, updates the
  time bar and duration, and shows a short confirmation. A variant load error
  uses the existing media error panel and Retry. Q cycles variants and Escape
  closes the quality menu before the subtitle menu, fullscreen or the player.
- Night of the Living Dead (1968) is the first playable title, streamed from
  the Internet Archive with its Public Domain Mark 1.0 note and item page.
  Detail shows Play or Resume and Home has a Public domain rail. The film is a
  built-in local title, so its progress stays in local storage and never writes
  a synthetic row into live tables.
- The CC-BY sample plays in the browser preview at
  `/#/watch/builtin%3Asintel-trailer`; the archive film loads at
  `/#/watch/builtin%3Anight-of-the-living-dead-1968`.
- A real QuickJS extension host runs one runtime and a fresh context per call
  on `spawn_blocking`, with an 8 second deadline, 15 seconds for stream resolve,
  64 MB memory, a 1 MB stack, a four-call global semaphore and one call per
  extension. The bridge is frozen and exposes only allowlisted HTTPS
  `net.fetch`, Rust-side `html.select`/`attr`, SHA-256/HMAC/random, base64,
  DPAPI-backed storage and local logs. `eval`, `Function`, `require`, `process`,
  `env`, `fs`, `WebSocket` and `XMLHttpRequest` are unavailable.
- `app.marquee.public-domain` is seeded as `builtin`, enabled by default, and
  stored as manifest JSON plus code BLOB and SHA-256. It returns Night of the
  Living Dead (1968, Internet Archive), the Sintel trailer (CC BY 3.0, W3C) and
  Flower (CC0, MDN), with string ids, license labels, source pages and verified
  HTTPS MP4 URLs. It makes no network request.
- `.mqx` v1 manifest and zip validation covers capability subset, legal kind,
  media origins, 4 MB archive, 8 MB unpacked, 64 entries, 64 KB manifest, 2 MB
  code, traversal, absolute paths, symlinks, duplicate and encrypted entries.
- `extension_inspect` reads one `.mqx` file through `tauri-plugin-dialog` with
  only `dialog:allow-open` granted, validates it in memory and returns a summary
  plus a one-time token. The pending bytes and manifest expire after five
  minutes. No package code runs during inspect and no path returns to the page.
- `extension_install` needs the token and explicit consent. It re-parses the
  pending bytes, rejects a built-in id, stores trust `community` with source
  `sideload`, and enables the package only after consent. A same-id update keeps
  storage, logs and the enabled flag and shows added capabilities and hosts in a
  diff. `extension_remove` and `extension_toggle` manage community rows; the
  built-in row cannot be removed or replaced. Typed errors are
  `EXT_PENDING_EXPIRED`, `EXT_ALREADY_BUILTIN`, `EXT_PACKAGE_INVALID` and
  `EXT_CONSENT_REQUIRED`.
- `extensions/community-sample.mqx` is committed. It is an unsigned community
  package with id `app.marquee.community-sample`, catalog, metadata and stream
  capabilities, and the Sintel trailer and Flower clips under
  `creative-commons`. It is parsed by a Rust test and can be installed from the
  Extensions page.
- Extension commands are `extension_list`, `extension_inspect`,
  `extension_install`, `extension_remove`, `extension_toggle`,
  `extension_health`, `extension_run` and `extension_logs`. The run command
  accepts only a package id, a known op and JSON args; no URL, code, path or
  manifest crosses from the WebView. Capability checks, media-origin checks and
  result validation run in Rust. Bad catalog rows are dropped with a log line.
- The Extensions page is under Sources at `/extensions`. Built-in and community
  rows show trust, source, version, id, capabilities, legal kind, enabled state
  and the last health result. Community rows carry an Unsigned badge, an enabled
  switch, Health check, Test catalog, Logs and Remove. The built-in row has no
  Remove.
- Install .mqx opens the native picker and an accessible permission sheet with
  name, id, version, Unsigned trust, capabilities, legal kind, network hosts,
  media origins, storage, code size, code hash, icon presence, update diff and
  the QuickJS sandbox limits. Escape and Cancel close it; focus is trapped and
  restored. Install is an explicit action.
- The browser preview shows the built-in package, a labelled community sample
  row and the permission sheet with Preview data. Install .mqx is disabled with
  a desktop-only note, and no install is claimed in the browser.
- Verified: `cargo fmt --check`, `cargo clippy --all-targets -- -D warnings`,
  `cargo test` (242 passed, 1 ignored live smoke), `pnpm check`,
  `pnpm build`, and a 1440 by 900 browser preview over Home, Browse, Calendar,
  Detail, the player, Settings, Jellyfin, Plex and Extensions with 0 console
  errors. Captures: `plex-play-1440x900.png`, `plex-resume-1440x900.png`,
  `plex-shows-1440x900.png`, `plex-player-1440x900.png`,
  `plex-transcode-1440x900.png`, `plex-hls-player-1440x900.png`,
  `plex-hls-player-1100x720.png` and `plex-transcode-failed-1440x900.png`.
- Browser preview checked the Plex Play and Resume states, the episode Play
  controls, the labelled `Plex preview sample` player branch with one Source
  option and the resume chip. The earlier incompatible-file panel opened the
  token-free Plex web item URL; the current preview opens the labelled HLS
  sample. No console errors.
- Browser preview checked the labelled `Plex transcode preview sample`: HLS
  playback of the generated test pattern at 1440 by 900 and 1100 by 720, the
  HLS badge, one Transcoded quality option, `Resumed from 0:06`, readyState 4,
  no media error and 0 console errors. Aborting the playlist shows the
  `PLEX_TRANSCODE_FAILED` panel with Open in Plex. Captures
  `plex-hls-player-1440x900.png`, `plex-hls-player-1100x720.png` and
  `plex-transcode-failed-1440x900.png`.
- Proxy and playback tests cover Jellyfin and Plex direct-play selection,
  HEVC/VP8/AC3/MKV rejection, direct play preferred over transcode, the HLS
  transcode plan and its query, no token in the URL, the failed-start web link,
  Plex HLS start and child playlist rewriting, token query removal, segment
  Range, stop and session clearing, another session and path escape rejection,
  token header injection, Plex media part paths, wrong path token, foreign Host,
  non-media paths, Range forwarding with 206 headers, percent-encoded filenames,
  image Content-Type, cross-origin redirect rejection, the playing, progress and
  stopped payloads, Plex timeline and scrobble queries, and resume merge. Every
  request log is checked for a token in the URL.
- Browser preview checked the Jellyfin setup panel, the private-network grant
  gating Connect, a preview Connect, the connected library, Shows, the empty
  library, the item detail with Play enabled, the Home From Jellyfin rail and
  the Browse Jellyfin filter. The setup and empty states and the connected
  library each capture a 1440 by 900 screenshot under `docs/screenshots/`.
- Player checks: play and pause, Space and K, J and L, arrows, Shift arrows, M,
  F, Escape, scrub, resume after reload, unknown-plan error, blocked-media
  error, and the archive film frame at 2:05.
- Quality checks: Jellyfin sample variants 1080p 8 Mbps, 720p 4 Mbps and
  480p 2 Mbps, the saved default checked, switching to 720p at the same position
  and play state, the confirmation chip, correct duration and time bar, Q
  cycling, Escape closing the menu before the player, one Original option with
  "This source has one quality." for the built-in sample, and variant load
  failure plus Retry. Capture: `player-quality-1440x900.png`.
- Browser preview checked Browse service, genre, year, sort and region filters,
  the reset control, the filtered shelf, the zero-result empty state, the
  Calendar next-up card, seven day chips, selected day list and Beyond this
  week group, and Home Continue and Up next with no duplicated title.
- Browser preview checked the availability groups, the external-link buttons,
  the disabled Jellyfin tile and its note, the demo JustWatch links, the
  `Continue on Max · 94 min left` label, and the provider search URLs opened by
  the hero, detail, Continue and Up next actions.
- No TMDB key was available in `TMDB_API_KEY`, so live Home, live search and a
  real network TMDB 401 response were not exercised. A mocked Tauri bridge
  confirmed the desktop no-key first run, the demo fallback, the TMDB_401 notice
  on Home, and the TMDB_401 message in Settings Test.

## Run it

```bash
pnpm install
pnpm dev            # browser preview, demo catalogue
pnpm tauri dev      # desktop shell
```

The browser preview uses the demo catalogue. The desktop shell uses live TMDB
data when a key is stored in Windows Credential Manager and the demo catalogue
otherwise.

## Start here tomorrow

1. Plex is verified against a real server for connect, browse, search, direct
   play, HLS start, child playlist, segments, offset resume, timeline, scrobble,
   stop on back, stop on end, text subtitles on both paths and image subtitle
   burn-in on both paths. Plex short-code sign-in is implemented; verify one real
   linked completion. Verify an XML-only server next. A real failed start now
   shows the fallback. Plex HLS returns one variant, so an hls.js level picker
   has nothing to select.
2. Verify Jellyfin connect, browse, Play, Resume, progress and proxied images
   against a real Jellyfin server. Jellyfin HLS transcoding is now implemented
   after that verification: an out-of-matrix file starts through the proxy and
   plays with hls.js, with the honest panel kept as the failure fallback. The
   next live pass should connect to `jellyfin.bros.ninja`, play a real MKV or
   HEVC episode in app and confirm the start query, proxied playlist, progress
   and stop. The first live attempt
   against `jellyfin.bros.ninja` found the account has no local password, and
   Jellyfin rejects `AuthenticateByName` whenever a password is sent for a
   passwordless account, while Marquee's form requires one. Quick Connect
   sign-in is now implemented behind the toggle in the Jellyfin panel for
   SSO and passwordless accounts; verify it against that real server next. API key sign-in stays a later option.
3. Verify the desktop `.mqx` flow against a packaged build: file picker,
   permission sheet, install, update with an added host, toggle, health, logs and
   remove, then confirm the community sample catalog appears in the host. Import
   `extensions/youplex-pack.json` the same way, read the permission sheet, enable
   it and play a film and an episode from the live API. The pack is verified with
   `pack_check` only so far; the desktop import and playback are not.
4. Verify the image cache on a packaged Windows build: asset scope, CSP,
   offline hit after a restart, 30 day expiry, the 512 MB prune and the
   Settings stat. Then decide whether to wrap Jellyfin and Plex proxy images.
5. Add Jellyfin and Plex next-up and Continue from their metadata, then Trakt
   and AniList sync. Keep paid services on the handoff path.

## Known gaps

- Live TMDB verification of Browse, Continue and Calendar. The offline tests
  cover filters, provider ids, page bounds, dedupe, completion and date windows.
- Calendar has air dates only, because TMDB does not supply a broadcast time.
  No clock time is shown and no date is invented.
- Calendar covers TMDB-matched library series and anime, capped at 40 titles
  per request. Jellyfin and Plex calendar feeds are not wired.
- Watched counts cover loaded seasons and known local marks, not every unloaded
  season.
- Blurhash and dominant-colour paint are not implemented. Cached images appear
  after the first fetch; the designed fallback covers the wait.
- Jellyfin images and Plex images use the loopback proxy and are fetched again
  on each view. Only TMDB artwork is written to the disk cache.
- No hls.js level selection or libmpv. Jellyfin HLS transcoding is implemented
  and covered offline: an out-of-matrix file starts through the loopback proxy
  and plays with hls.js, with Open in Jellyfin kept for a failed start. It has
  not been played against a real Jellyfin server yet. Plex HLS transcodes play
  one `Transcoded` option; Plex returns one variant for the current query, so
  there is no level picker. Plex text subtitle tracks work on direct play and HLS;
  Plex image subtitles such as PGS and VOBSUB burn in on both. Plex short-code
  sign-in is implemented; one real completion is
  still unconfirmed. The current player is HTML5 MP4 and WebM plus hls.js for
  Plex HLS in the WebView.
- Plex HLS resume relies on the server `offset` and a post-load seek. If Plex
  ignores both, the transcode starts at zero; the local progress row and
  direct-play resume are not changed.
- Plex HLS is verified against a real Plex Media Server 1.43.5: start playlist,
  child playlist, 16 TS segments, hls.js playback, timeline, stop and scrobble.
  Offset resume with a nonzero server position, a real failed start and an
  XML-only server are still unverified. The plan, proxy, playlist rewrite,
  segment forwarding, stop and failed-start paths are also covered offline with
  a mock HLS server.
- Plex text subtitles are verified against the real server on direct play and
  HLS: the English SRT track appears, renders above the control bar, and can be
  disabled. The proxy converts SRT to WebVTT and sends the token only in the
  header. Plex image subtitle burn-in is verified on a direct-play MP4 and an
  HLS MKV: the menu marks the image track Burn-in, the subtitle is visible in
  the video, Off returns to normal playback at the same position, and a text
  track still renders.
- Plex search is verified against the real server: "Marquee" returned both test
  movies, Clear restored the library, and a no-match query showed the empty
  state. HLS resume with a saved 20 second position carried `offset=20` and
  started at 20.25 seconds.
- Plex search is capped at 100 titles and does not page beyond that. Plex
  next-up and Continue are not wired.
- Plex short-code sign-in has offline auth tests and a real code display, but
  the linked completion was interrupted by an app restart. Verify one real link
  before treating it as fully proven.
- A Plex transcode that returns a playlist but no segment now falls back after
  30 seconds. An XML-only Plex server is still unverified.
- No extension rollback generation, signed registry, revocation or developer
  `local` trust. Local `.mqx` install, same-id update, enable, disable and remove
  are implemented. The desktop install flow has not been exercised through a
  packaged Tauri build in this environment; the backend, Rust tests and browser
  preview are verified.
- No live extension network call. The bridge allowlist, redirect policy and
  denial paths are tested offline; the built-in sample never fetches. There is
  no public registry, Plex extension or tracking capability.
- No accessible GitHub fork registry holds an inline source list.
  `p-stream/providers` is blocked with HTTP 451 on GitHub and its tarball is
  blocked on codeload, with no jsDelivr mirror and no `@p-stream/providers` on
  npm. The npm `@movie-web/providers` bundle (known good 2.4.13) is the working
  registry import. `movie-web-archive/providers` exports scraper identifiers
  rather than inline objects, so the text parser reads zero entries from it.
- The youplex source pack (`extensions/youplex-pack.json`, untracked, built by
  `extensions/build-youplex-pack.ps1`) is verified with `pack_check` only: 11
  playable rows for a film and an episode across netmirror, aether, cno,
  vidcore and oneshows through `api.youplex.site`. The desktop import,
  permission sheet, enable and playback are not exercised yet, and the API can
  rate limit, change its signature or disappear. See `docs/EXTENSION-API.md`
  10.5.
- Jellyfin and Plex next-up and Continue do not read `media_playback` yet.
  Jellyfin series detail loads one page of up to 100 episodes; Plex series
  detail loads every episode up to 25 pages of 100.
- No built-in subtitle tracks, audio track menu, autoplay next, skip intro or
  chapter thumbnails. Built-in sources expose one Original variant, so their
  quality menu is informational; Jellyfin direct sources offer the real choices.
- The built-in archive film is not in the live SQLite library. Its progress is
  local storage on this install. Jellyfin resume uses `media_playback` and the
  server, and its live progress path is wired but has not been exercised against
  a real server in this environment.
- No exact provider title deep links. The handoff uses verified provider search
  pages or the TMDB/JustWatch watch page; no affiliate parameters and no
  embedded remote pages.
- No Trakt, AniList, sync, stats, backup or updater.
- Anime browse labels TMDB TV results as `TMDB anime` with genre 16 and origin
  country JP. There is no AniList identity, score or numbering map yet.
- Light and system themes are disabled.

## References

- `docs/RESEARCH.md`: data sources, legal boundary, extension landscape.
- `docs/PLAN.md`: architecture, schema, IPC, extension API, milestones.
- `docs/IPC-V1.md`: implemented command and type contract.
- `docs/IMPLEMENTATION-STATUS.md`: detailed work and stubs.
- `docs/design/`: Ember direction, Claude review and v2 mockups.
- `docs/screenshots/`: current UI captures.

Releases through 0.83.0 are pushed. TMDB keys and Jellyfin and Plex tokens belong
in Windows Credential Manager and must never be committed.
