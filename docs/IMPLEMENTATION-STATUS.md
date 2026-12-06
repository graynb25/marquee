# Marquee implementation status

Updated 2026-11-21. Foundation build, Rust data layer, TMDB read path, the UI
integration vertical slice, the offer handoff slice, the discovery and calendar
slice, the built-in public-domain player, the Jellyfin connection and playback
slice, the Plex connection and library browsing slice, the TMDB image cache, and
the QuickJS extension foundation on `master`. Home, Browse, Search, Calendar,
Detail, My List, History, Jellyfin, Plex, Extensions and Settings call the typed
commands in `src/lib/api.ts`. Browse has real filters and paging, Continue has
one card per title and Calendar groups TMDB air dates by local day. A user can
add a Jellyfin server, authenticate, browse its libraries and items, press Play
or Resume, watch a browser-compatible direct-play stream in the existing
full-window player, and see progress on the server. Jellyfin images, streams and
subtitles use an in-process loopback proxy. The access token stays in Windows
Credential Manager and never enters a URL, SQLite, the page store or a log. A
file outside the direct-play matrix starts a Jellyfin HLS transcode through the
same proxy, using the server's own PlaybackInfo `TranscodingUrl`, and plays in
the same player with hls.js. That transcode offers 1080p, 720p and 480p; each
quality has its own proxy URL and PlaySessionId and switches by restarting the
transcode at the current position. Only a failed start or a playlist that never yields
a segment shows the honest panel and Open in Jellyfin button.
Every direct-play source is a labelled quality variant, the player switches
between them without losing position or play state, and Settings stores a
default quality that bootstrap restores. A user can also add a Plex server with
a pasted Plex token, test it, browse movie and show libraries, open a title and
read its seasons and episodes. Plex artwork uses the same loopback proxy with
`X-Plex-Token`. On a Plex movie or episode, Play and Resume resolve the first
browser-compatible direct-play part, stream it through the proxy, save the
position locally and report to the Plex timeline and scrobble. A file outside
that matrix starts a Plex universal HLS transcode through the same proxy and
plays in the same player with hls.js. The transcode stops on end, back, unmount
and a failed start. If the transcode cannot start or return a playlist, the
player shows "This file needs transcoding" with a token-free Open in Plex
button. Plex search reads `/hubs/search` across movie, show, season and episode
hubs and pages the flat result. Plex can also sign in with a short code at
plex.tv/link; the account token stays in Rust and only the server access token is
stored. A real Plex Media
Server 1.43.5 on Windows now verifies the whole path: both generated movie
items browse, direct MP4 and an MKV/MPEG-2/AC3 HLS transcode play, timeline
progress, scrobble and stop work. That test found that Plex JSON names item
arrays `Metadata`; the client now accepts `Video`, `Directory` and `Metadata`.
Plex text subtitle tracks now travel in both plans. The proxy reads
`/library/streams/<id>`, converts SRT to WebVTT and returns a token-free URL.
The player fetches the VTT into a same-origin blob track, so both direct play
and HLS show the track. Plex image subtitle tracks (PGS, VOBSUB and DVD
subtitles) now travel in both plans as burn-in entries with no URL. Selecting
one re-plans the item as an HLS transcode at the current position, sets the
Plex part subtitle selection, gets a burn decision, and starts with
`subtitles=burn` and `subtitleStreamID=<id>`. Selecting Off or a text track
returns to the normal plan at the same position. TMDB posters, backdrops,
stills and provider marks
resolve through a Rust disk cache, are resized and written as WebP, and load
through the Tauri asset protocol on repeat views. Settings shows the cache
count, size, 512 MB limit and oldest entry.

The extension foundation ships a real QuickJS host, a built-in Public Domain
package, an unsigned community sample and a complete `.mqx` sideload flow. One
runtime and fresh context run per call on a blocking worker with an 8 second
deadline, 15 seconds for stream resolve, 64 MB memory and a 1 MB stack. The
frozen bridge exposes only allowlisted `net.fetch`, Rust-side
`html.select`/`attr`, SHA-256/HMAC/random, base64, per-extension DPAPI storage
and local logs. There is no filesystem, process, environment, `require`,
`eval`, `Function`, ambient network or paid-service path. Capability checks and
result validation run in Rust. The sample returns three legal items and their
verified HTTPS MP4 URLs. A local `.mqx` file is inspected in memory, reviewed on
a permission sheet and stored only after explicit consent. Community packages
can be enabled, disabled, run or removed; the built-in row cannot be replaced
or removed.

The demo catalogue remains the fallback in the browser preview and whenever no
TMDB key is stored. Paid offers open a validated browser link; no paid service
is played or embedded in Marquee. The first in-app player streams Night of the
Living Dead (1968) from the Internet Archive under its public-domain mark. HTML5
video handles direct-play MP4 and WebM; hls.js handles Jellyfin and Plex HLS
transcodes. libmpv remains the next advanced-format step.

## Verified

- `pnpm install`
- `pnpm check`: 0 errors, 0 warnings
- `pnpm build`: production bundle succeeds; hls.js is a separate 597 kB chunk
  loaded on demand, and the startup bundle stays at 438 kB
- `cargo fmt --check`
- `cargo clippy --all-targets -- -D warnings`
- `cargo test` in `src-tauri`: 254 passed, 1 ignored live TMDB smoke test
- Plex client and service: token header, client id, root and identity info,
  section listing, movie items, season children, show `allLeaves`, TEXT rating
  keys, JSON and XML parsing, bad token, redirect and server error mapping,
  token-free images, section counts and page caching all pass offline
- Plex playback: MP4 and MKV metadata mapping, first compatible Media/Part
  selection, MP4/H.264/AAC and WebM/VP9/Opus acceptance, HEVC/AC3/MKV and
  unsafe part rejection, direct play preferred over a transcode, the HLS
  transcode plan with a random 32 hex session, `path`, `mediaIndex`,
  `partIndex`, `protocol`, `directPlay`, `directStream`, `fastSeek`, `copyts`
  and `offset` query values, no token in the URL, the typed
  `PLEX_TRANSCODE_FAILED` error with a token-free web link, proxy stream URLs,
  resume merge with local and Plex timestamps, completed rows starting at zero,
  and timeline, scrobble, transcode start and stop headers with the token only
  in the header
- Plex JSON metadata: item arrays use `Metadata`; `section_items`, `metadata`,
  `children`, `allLeaves` and `playback_metadata` accept `Video`, `Directory`
  and `Metadata`, and the fixtures use the real shape
- Real Plex Media Server 1.43.5 on Windows: connect with a server token and LAN
  grant, browse two generated movie items, direct MP4/H.264/AAC playback at
  720p through the proxy, timeline reports and a saved 22 second stop, HLS
  transcode of MKV/MPEG-2/AC3 with `start.m3u8`, the child playlist, 16 TS
  segments, hls.js playback, timeline reports, stop on back, completion at
  45/45, scrobble, and a terminated Plex transcode session
- Plex text subtitles: `streamType=3` text mapping with `plex-<id>` ids, forced
  label, `/library/streams/<id>` path rule, SRT to WebVTT conversion, `text/vtt`
  response and token header with no token in the URL. Against the real Plex
  1.43.5 server, both the direct MP4 and the HLS MKV played with the English
  track shown, 3 cues loaded, Off disabled it, and the WebView had no console
  errors
- Plex image subtitle burn-in: image codec mapping with `burnIn: true`, empty
  URL and no `<track>`, part subtitle selection, the burn-in decision,
  `subtitles=burn` and `subtitleStreamID=<id>`, media and part indexes,
  offset, new session on re-plan, and no token in the query or log. Against the
  real Plex 1.43.5 server, a direct-play MP4 and an HLS MKV each showed the
  image subtitle burned into the video, the menu marked the English track as
  Burn-in, Off returned to normal playback at the same position, an English SRT
  track still rendered 5 cues, progress and stop reported, and the WebView had
  no console errors
- Plex search: `/hubs/search` flattening, duplicate rating key removal, local
  paging and a 100 title cap pass offline. Against the real Plex 1.43.5 server,
  the Plex page search for "Marquee" returned both test movies, Clear returned
  to the Movies library, a no-match query showed the empty state, and the
  WebView had no console errors
- Plex HLS resume: with a saved 20 second position, the transcode start carried
  `offset=20`, the player started at 20.25 seconds and showed "Resumed from
  0:20" with no media errors
- Plex failed start: with the transcode test file hidden, the player showed
  "This file needs transcoding" and Open in Plex with no console errors. After
  restoring the file and rescanning, the item played. A 30 second HLS startup
  timeout now catches a playlist that never produces a playable segment
- Jellyfin HLS transcode: direct play is still preferred, and only a source
  outside the matrix posts PlaybackInfo. A mock Jellyfin server verifies the
  posted Marquee device profile, `MediaSourceId`, `StartTimeTicks` from the
  120 second resume, the token only in `X-Emby-Token`, and the parsed
  `TranscodingUrl` and `PlaySessionId`. Jellyfin's `ApiKey` query is removed
  before the plan reaches the player. The plan's proxy URLs are checked end to
  end: rewritten master and child playlists, a segment with Range and 206,
  another session and a foreign host refused, and every upstream request
  carrying the token in `X-Emby-Token`. A `Transcode` PlayMethod report and a
  stop with both ids still pass. A user policy with no transcoding permission
  answers 200 with no URL and maps to `JELLYFIN_TRANSCODE_REQUIRED` with the
  "could not start a transcode" copy and a token-free web link. The 10.11.11
  live server that found both bugs has not yet replayed the fixed flow, so a
  real server retest is still open
- Jellyfin transcode quality: the plan emits 1080p at 8 Mbps, 720p at 4 Mbps
  and 480p at 1.5 Mbps with per-variant `MaxHeight`, `VideoBitrate` and distinct
  PlaySessionIds. Tests check the labels, heights, bitrates and the default from
  the source height. The proxy accepts the same item path with both quality
  queries, holds all three sessions, stops only the session a switch leaves and
  still refuses a foreign host, another session, a token query and a path
  escape. Every variant URL is token free. The maintainer has not yet changed
  quality on a real Jellyfin episode.
- Jellyfin Quick Connect: the mock uses the real 10.11.11 shapes. Initiate and
  both poll states return `QuickConnectResult` with `Authenticated`; the poll
  carries 200 for waiting and approved, 404 for an unknown or expired secret
  and 401 when disabled. Only an approved poll posts the secret to
  `Users/AuthenticateWithQuickConnect`, whose `AuthenticationResult` supplies
  `AccessToken` and `User.Id`. Tests check a pending poll stays waiting without
  a token exchange, a correct approval stores the token with no incomplete
  error, an empty token result is typed, and no secret or token reaches a URL,
  a log or an IPC value
- Plex PIN sign-in: PIN start, pending poll, auth token parsing, owned resource
  filtering, connection preference, private HTTP grant and token redaction pass
  offline. The Settings panel showed a real 4 character code and waited for the
  link. The waiting command was cancelled by an app restart before a completion
  could be observed, so one real linked completion remains to verify
- Plex URL policy: public HTTPS, LAN grant, credentials and query rejection,
  token shape, and token redaction pass offline
- Proxy: Jellyfin and Plex header injection, Plex image and media part path
  validation, Plex Range and content headers, percent-encoded filenames, wrong
  path token, POST, foreign Host, path escape, non-media path, image Content-Type
  and cross-origin redirect rejection pass
- Plex HLS proxy: the start playlist, a child playlist, an absolute and a
  root-relative URL rewrite, `X-Plex-Token` query removal, segment Range and
  206 forwarding, stop with session clearing, another session, path escape,
  unsupported extension, POST, foreign Host, missing session and an unregistered
  proxy rejection all pass offline
- Migration 6: an old Jellyfin server, cached item and playback row survive the
  `media_servers` rebuild, and a `plex` row inserts cleanly
- Extension host: manifest and zip safety, capability denial, ambient API
  absence, timeout, OOM, host allowlist, DPAPI storage round trip, storage
  quota, log redaction, sample health, catalog, search, metadata, stream and
  dropped bad rows all pass offline
- Extension sideload: inspect summary, invalid file and path hygiene, one-time
  token, expiry, no consent, built-in rejection, update diff with added hosts
  and capabilities, storage preservation, toggle, remove, installed community
  code, and the committed `extensions/community-sample.mqx` all pass offline
- Image cache: a miss fetches once and the next call hits without another fetch,
  cache hits touch the file, other schemes, hosts, ports and userinfo are
  rejected, width handling resizes without upscaling, output is WebP with
  alpha, a failed fetch or bad image leaves no partial file, expired files and
  oldest files over a capped size are pruned, and stats report count, bytes,
  limit and oldest time
- Browser preview at 1440 by 900: Home, Browse, Calendar, Search, Detail,
  My List, History, Jellyfin, Extensions and Settings render from the demo
  catalogue with 0 console errors
- Browser preview at 1440 by 900: Settings shows the desktop-only image cache
  fact, 65 Home artwork images load with no broken icons and 0 console errors;
  capture `docs/screenshots/settings-image-cache-1440x900.png`
- Browser preview: the Extensions page shows the built-in Public Domain
  package, the unsigned community sample, the disabled Install .mqx control
  with a desktop-only note, the permission sheet with Preview data, Escape and
  Cancel closing, focus trapped in the dialog and restored on close, and 0
  console errors; captures `docs/screenshots/extensions-install-1440x900.png`
  and `docs/screenshots/extensions-community-1440x900.png`
- Browser preview: the Jellyfin setup state, connected sample library and empty
  library render at 1440 by 900 with 0 console errors; the LAN grant gates
  Connect, the preview Connect succeeds, and the sidebar shows Connected or
  Setup needed from the same state
- Browser preview: the Jellyfin library grid, shows library, Home From Jellyfin
  rail, Browse Jellyfin source filter and item detail render with 0 console
  errors; the detail Play button is enabled
- Browser preview: the Jellyfin detail Play state, the
  JELLYFIN_TRANSCODE_REQUIRED "This file needs transcoding" panel with Open in
  Jellyfin, and the Jellyfin player branch with a labelled preview sample render
  at 1440 by 900 with 0 console errors and capture
  `jellyfin-play-1440x900.png`, `jellyfin-transcode-1440x900.png` and
  `jellyfin-player-1440x900.png`
- Browser preview: the Plex library, setup and empty states render at 1440 by
  900 with 0 console errors, the sidebar shows Plex CONNECTED or SETUP NEEDED
  from the same media-server state, the Movies and Shows tabs switch, and the
  Plex detail shows poster, backdrop, overview, season tabs and episodes with
  Play and Resume enabled. Captures `plex-library-1440x900.png`,
  `plex-setup-1440x900.png`, `plex-empty-1440x900.png`,
  `plex-detail-1440x900.png`, `plex-play-1440x900.png`,
  `plex-resume-1440x900.png` and `plex-shows-1440x900.png`.
- Browser preview: the Plex player branch shows the labelled `Plex preview
  sample`, the one `Source` quality option with "This source has one quality.",
  the resume chip and the same Ember glass controls at 1440 by 900 with 0
  console errors. The earlier incompatible-file pass captured the
  `PLEX_TRANSCODE_REQUIRED` panel with Open in Plex in
  `plex-transcode-1440x900.png`; the current preview opens the labelled HLS
  sample instead. Captures `plex-player-1440x900.png` and
  `plex-transcode-1440x900.png`.
- Browser preview: the Plex settings panel shows server URL, a password token
  field, the token help copy, the LAN grant and the three preview states. Connect
  is disabled until the URL, token and LAN grant are present; Connect clears the
  token field and reports that no server was contacted. The Plex library and
  detail also render at 1100 by 720 with no horizontal overflow and 0 console
  errors.
- Browser preview: the Interstellar sample plays the labelled
  `Plex transcode preview sample` HLS test pattern at 1440 by 900 and 1100 by
  720. The top bar says HLS, the quality menu has one Transcoded option, the
  resume chip says `Resumed from 0:06`, the video reaches readyState 4 with no
  media error and the run has 0 console errors. Captures
  `plex-hls-player-1440x900.png` and `plex-hls-player-1100x720.png`.
- Browser preview: aborting the preview HLS playlist request shows the
  `PLEX_TRANSCODE_FAILED` "This file needs transcoding" panel with Open in Plex
  and the honest HLS failure copy. Capture
  `plex-transcode-failed-1440x900.png`.
- Proxy tests: token header injection, wrong path token, POST, foreign Host,
  path escape, non-media path, Range forwarding with 206 headers, image
  Content-Type and a cross-origin redirect rejection
- Playback tests: direct-play selection for MP4/H.264/AAC and WebM/VP9/Opus,
  HEVC/VP8/AC3/MKV rejection, the transcode error and web link, proxied stream,
  poster and subtitle URLs, resume selection and the progress body for playing,
  progress and stopped
- Quality tests: auto, 4K, 1080p, 720p and 480p ranking, higher bitrate on a
  height tie, multiple Jellyfin sources becoming labelled variants with no
  transcode variant, the token-free proxy URL on every variant, one built-in
  original variant, camelCase plan and settings serialization, and invalid
  quality rejection
- Browser preview: the Jellyfin sample quality menu lists 1080p 8 Mbps,
  720p 4 Mbps and 480p 2 Mbps with the saved default checked; switching to
  720p keeps the position and playing state, updates the time bar and duration,
  shows "Switched to 720p 4 Mbps", and captures
  `docs/screenshots/player-quality-1440x900.png`
- Browser preview: the Settings Playback panel saves 720p through
  `settingsUpdate`, the next player opens on 720p, Q cycles to 480p, Escape
  closes the menu without leaving the player, and the built-in sample shows one
  Original option with "This source has one quality."
- Browser preview: the CC-BY sample plays and pauses, seeks with the keyboard
  and scrub, resumes at the saved position with the resume chip, mutes, enters
  and exits fullscreen, returns to the title with Escape, and shows explicit
  plan and blocked-media error states with 0 console errors
- Browser preview: Night of the Living Dead loads from the Internet Archive,
  plays, shows the public-domain license, and captures
  `docs/screenshots/player-1440x900.png`
- Browser preview: Browse Movies filters by service, genre, year, sort and
  region, shows a single filtered title, a designed empty state after a
  zero-result filter set, and the demo and reset controls
- Browser preview: Calendar shows the next-up card, seven day chips with count
  dots, the selected day list, poster rows, episode badges, countdowns and the
  Beyond this week group
- Browser preview: Home Continue renders six title cards and Up next renders
  three episode cards with no duplicated title across the two rows
- Browser preview: Home hero says "Continue on Max · 94 min left", the Continue
  watching cards open a provider search or the title detail, and Up next cards
  expose the same handoff labels
- Browser preview: Detail groups availability into Included, Rent and Buy,
  renders each offer as a button with an external-link mark, opens JustWatch
  for demo tiles, disables the Jellyfin local tile with a readable note, and
  shows "Continue on Max · 94 min left" as the primary action
- Browser preview: My List add/remove, Search results and empty state, lazy
  season switching, film and series detail layouts, region change, onboarding
  switch, and a readable browser key validation error
- Browser preview with a mocked Tauri bridge: desktop no-key first run and demo
  fallback, TMDB_401 notice on Home with retry and demo fallback, and the
  TMDB_401 message in Settings Test, with 0 console errors

No TMDB key was present in `TMDB_API_KEY` for this pass, so the live Home load,
live search, and a real network TMDB 401 response were not exercised. The
no-key path, the 401 UI path with a mocked bridge, and the Settings error
surface were checked. A stored key turns the same screens onto the live commands
without a component rewrite.

Reference screenshots live in `docs/screenshots/`:

- `home-1440x900.png`
- `home-handoff-1440x900.png`
- `home-loading-1440x900.png`
- `home-filter-empty-1440x900.png`
- `continue-1440x900.png`
- `browse-filters-1440x900.png`
- `browse-empty-1440x900.png`
- `calendar-1440x900.png`
- `command-palette-1440x900.png`
- `detail-breaking-bad-1440x900.png`
- `detail-dune-1440x900.png`
- `detail-where-to-watch-1440x900.png`
- `settings-1440x900.png`
- `first-run-1440x900.png`
- `player-1440x900.png`
- `player-quality-1440x900.png`
- `jellyfin-library-1440x900.png`
- `jellyfin-shows-1440x900.png`
- `jellyfin-empty-1440x900.png`
- `jellyfin-setup-1440x900.png`
- `jellyfin-detail-1440x900.png`
- `jellyfin-detail-setup-1440x900.png`
- `jellyfin-play-1440x900.png`
- `jellyfin-transcode-1440x900.png`
- `jellyfin-player-1440x900.png`
- `plex-library-1440x900.png`
- `plex-setup-1440x900.png`
- `plex-empty-1440x900.png`
- `plex-detail-1440x900.png`
- `plex-play-1440x900.png`
- `plex-resume-1440x900.png`
- `plex-shows-1440x900.png`
- `plex-player-1440x900.png`
- `plex-transcode-1440x900.png`
- `plex-hls-player-1440x900.png`
- `plex-hls-player-1100x720.png`
- `plex-transcode-failed-1440x900.png`
- `plex-library-1100x720.png`
- `plex-detail-1100x720.png`
- `home-jellyfin-rail-1440x900.png`
- `browse-jellyfin-1440x900.png`
- `settings-jellyfin-1440x900.png`
- `settings-jellyfin-setup-1440x900.png`
- `settings-jellyfin-connected-1440x900.png`
- `extensions-1440x900.png`
- `extensions-install-1440x900.png`
- `extensions-community-1440x900.png`
- `settings-image-cache-1440x900.png`

## Works

### Shell

- Frameless Tauri 2 window, 1440 by 900, minimum 1100 by 720.
- Transparent glass titlebar over the content. Drag region is the window.
  Search pill and caption buttons are separate controls.
- Minimize, maximize and close use `@tauri-apps/api/window` through a lazy
  import so the browser preview does not touch Tauri internals.
- Sidebar with Marquee wordmark, Browse, Library, Sources and Settings / Help.
- Sidebar Sources mirror SUB and LOCAL states from bootstrap and the saved
  settings. Selecting a source filters Home.
- Sidebar Up next uses demo seeds in demo mode and library progress when live.
- Dismissible Up next card. Hidden during first run.
- Custom hash router and route stack. No router dependency.
- Skip link, global focus ring, landmarks, reduced-motion handling.
- Command palette searches the titles loaded on Home and all navigation
  actions. Full TMDB search stays on the Search page.

### Runtime and settings

- App start calls `bootstrap()` once and exposes a runtime state with demo mode,
  key presence, key kind, region, language, settings, sources and app version.
- Settings shows a `Live data` or `Demo catalogue` chip, key presence and key
  kind, and the saved region and sources.
- Region changes call `settingsUpdate({ region })`, persist the value and
  invalidate and reload the catalogue.
- Streaming and local server switches persist through
  `settingsUpdate({ subscribedProviders, localServers })`. Writes are optimistic
  with rollback and an announcement on failure.
- Onboarding completion persists through `settingsUpdate({ onboardingComplete })`.
  Preview first run clears sources, sets onboarding open and opens Home.
- The Playback panel saves default quality through
  `settingsUpdate({ defaultQuality })`. Auto, 4K, 1080p, 720p and 480p are
  validated in Rust, bootstrap returns the saved value and the player starts on
  the matching direct variant.
- TMDB key Save uses `tmdbSetKey`, Test uses `tmdbTestKey`, Clear uses
  `tmdbClearKey`. The raw candidate is cleared from component state after save
  and is never written to SQLite, the page store or logs.
- Key presence, test result and readable errors are shown in the Metadata panel.
  The browser preview reports a clear validation error instead of pretending to
  store a key.
- Demo controls can switch between the live catalogue and the demo catalogue
  without exposing live data as demo data.

### Images

- `image_cache_resolve` accepts only `https://image.tmdb.org/t/p/` sources.
  Other schemes and hosts, userinfo, an explicit port, a query or fragment,
  and a path outside `/t/p/` return `VALIDATION`. Width is optional and bounded
  to 16 through 1920 pixels.
- A miss fetches with a 15 second timeout, no redirects, six concurrent
  requests, a 10 MB source cap, a strict JPEG, PNG or WebP content type and a
  50 megapixel decode cap. A hit touches the file and returns it without a
  network call.
- JPEG, PNG and WebP decode to RGBA, resize down to the requested width when
  one is given, keep alpha and encode as lossless WebP. A wider request never
  upscales. Writes use a temporary file and rename, so a failed fetch, decode
  or write leaves no partial file.
- Files live in `app_data_dir()/image-cache` under the SHA-256 of the source
  URL plus a width suffix. The Tauri asset scope is only
  `$APPDATA/image-cache/**`, and the frontend converts the Rust-returned path
  with `convertFileSrc`. The WebView never supplies a path.
- The cache is capped at 512 MB. Startup and every write prune entries unused
  for 30 days, then the oldest files until the total fits. The file
  modification time is the last-used time.
- `image_cache_stats` returns entry count, bytes used, byte limit and the
  oldest entry time. No URL or cache path is included.
- The frontend helper deduplicates in-flight resolves, remembers resolved URLs
  for the session and falls back to the direct CDN URL on any error. The
  browser preview always uses direct TMDB URLs.
- Settings About shows the cache count, MB used of 512 MB, a small usage meter
  and the oldest entry date. In the browser preview it says the cache is
  desktop-only. Loading and unavailable states are explicit.
- Jellyfin posters, backdrops and stills still use the loopback proxy and are
  not written to the disk cache in this slice.

### Home

- Calls `catalogHome()` and maps sections and titles with `toCatalogueTitle`.
- Keeps the existing hero, Continue watching, Up next, Trending and Top 10
  layout. The demo hero still anchors Dune: Part Two.
- The hero primary action is state-aware. With progress and a matching provider,
  it says "Continue on Max · 94 min left" and opens the provider search in the
  browser. Without progress it says "Search on Max" or "Open JustWatch"; with no
  usable offer it says "Where to watch" and opens the title detail at the
  availability block instead of pretending to play.
- Trending comes from `TMDB trending today`. Top 10 comes from
  `TMDB top rated this week`, truncated to ten cards.
- Continue watching comes from `libraryList` progress when live, sorted by
  activity and deduplicated by title. Demo progress seeds fill it otherwise.
- Continue cards keep the progress chip and bar. The aria labels say what opens:
  a provider search or the title detail. The word "Resume" is reserved for
  future local and media-server playback.
- Up next comes from `titleDetail().nextUp` for series in the library when live.
  Demo seeds fill it otherwise. Each card links to the detail and offers a
  provider handoff button when a verified link exists.
- Stale cache, offline and retry states render as panels or badges. The error
  panel offers a retry and, when live, a switch to the demo catalogue.
- No duplicate Continue card is rendered for the same title.

### Browse

- Calls `catalogBrowse()` for Movies, Shows and Anime instead of filtering the
  titles already loaded on Home.
- Filters cover service, genre, year, sort and region, plus a clear reset. The
  sidebar source filter is the same service filter and re-fetches the page.
- Paging uses a Load more button with page, total pages and an end-of-shelf
  state. Pages are bounded in Rust.
- Loading uses poster skeletons. Empty, error, offline, stale and demo states
  have explicit panels or badges. The demo notice names the sample catalogue.
- Anime uses TMDB TV discover with genre 16 and origin country JP and is
  labelled `TMDB anime`; no AniList data is implied.
- Loaded browse titles are remembered in a small pool for the Ctrl K palette.
  The palette still uses local matching and does not duplicate the Search page.

### Continue list

- `continueList()` returns one entry per title with progress, next episode,
  total episodes, last source and update time.
- Home Continue uses entries with partial progress. Home Up next uses the next
  episode for titles not already shown in Continue, so no title appears twice.
- The existing progress bar and time chip are unchanged. Resume actions still
  open a provider handoff or the title detail, never a fake player.
- Completed titles are excluded by default; an explicitly completed episode
  with a following episode becomes an Up next card.

### Calendar

- Lives under Library in the sidebar at `/calendar`.
- Uses `calendar()` for library series and anime titles. The default window is
  seven local days plus future next episodes beyond the week.
- The page has a next-up card, seven selectable day chips with count dots, the
  selected day list, poster rows, episode badges, local-date countdowns, and a
  Beyond this week group.
- Dates use tabular Inter. TMDB supplies a date without a broadcast time, so
  the page shows the local date and a countdown and says that no clock time is
  invented.
- Region changes re-fetch the calendar. The active service filter hides
  episodes whose title is not on that service, except for local servers, which
  have no calendar feed yet and show all titles with a note.
- Loading, empty, error, offline, stale and demo states are designed.

### Search

- Demo mode keeps the local title, genre, year and action search.
- Live mode calls `catalogSearch()` with a 250 ms debounce. Sequence ids ignore
  stale responses.
- Loading, empty, error, offline, stale and local-only states render with a
  retry action and no blank results panel.
- Search results use the same row layout and route into live title ids.

### Detail

- Calls `titleDetail()` and maps the payload with `toCatalogueDetail`.
- Movies keep the film layout, runtime, progress and availability.
- Series use season tabs and lazy `seasonDetail()` loads per season. Watched
  marks from the server merge into the local watched state.
- Where to watch groups offers into Included, Free, Rent and Buy. Each tile is a
  button with the provider mark, offer type, price or quality only when the
  source supplies one, and an external-link mark. A provider without a usable
  link is disabled with an honest note. Jellyfin points to the item in your
  library; Plex still says playback arrives with its client.
- The primary action is "Continue on [provider] · [time] left" when progress
  exists, otherwise "Search on [provider]", "Open on [provider]" or
  "Open JustWatch". With no usable offer it says "Where to watch" and scrolls to
  the availability block. A separate "Next · S5 E15" shortcut keeps the episode
  jump without implying playback.
- Demo offers use the JustWatch watch page, carry a Demo tag and do not invent
  prices or quality tags. The live note says Marquee never plays paid services.
- Credits, tagline, trailer name, external ids, recommendations and next-up
  metadata map into the current layout.
- Loading, missing title, offline, stale and season errors have explicit states
  with retry. No panel renders blank.

### Player

- A full-window `/watch/:id` route sits outside the sidebar shell. It hides the
  sidebar, title bar, command palette and content scroller, and keeps only the
  custom window controls, a back control and the player.
- Black field with Ember glass controls. The top bar shows the source, year,
  format, film title and license. The bottom bar has play and pause, 10 second
  back and forward, scrub, current and total time in tabular Inter, volume and
  mute, quality, picture in picture, fullscreen and a subtitle menu when tracks
  exist.
- The quality button opens a glass popover listing every direct variant with the
  current one checked. A single-variant source shows its one option and "This
  source has one quality." Selecting a variant keeps the position and play
  state, updates the time bar and duration, and shows a three second
  confirmation. A variant load failure uses the media error panel and Retry.
- A Jellyfin or Plex HLS plan attaches hls.js when the plan kind is `hls`. The
  player probes the start playlist before attaching, keeps the same controls,
  keyboard map, time bar, resume chip and progress reports, and lists one
  `Transcoded` quality option. The Hls instance is destroyed on source change,
  back and unmount. End, back, unmount, a failed probe and a fatal HLS error
  stop the active transcode. A failed probe, a fatal error or a playlist that
  yields no segment in 30 seconds shows the matching source panel: Open in
  Jellyfin for Jellyfin, Open in Plex for Plex. The copy stays source neutral
  and never claims Plex on a Jellyfin failure.
- Keyboard: Space or K toggles play, J and L seek 10 seconds, Left and Right
  seek 10 seconds, Shift plus either arrow seeks 60 seconds, M mutes, Q cycles
  variants when there is more than one, F toggles fullscreen and Escape closes
  the quality menu, then the subtitle menu, then fullscreen, then returns to the
  title.
- Controls hide after three seconds of playback without pointer or focus, and
  return on move, pointer or focus. Buffering, blocked media, unknown plan and
  ended states each have a named panel and a next action.
- Resume starts at the saved position and shows a short "Resumed from" chip.
  Progress writes every 10 seconds while playing, on pause, on end, when the
  window is hidden and when the player closes. Completion is 90 percent for a
  film.
- `player_source` returns a `PlaybackPlan` only for the compiled-in allowlist.
  Validation rejects unknown ids, non-https links, userinfo, private hosts,
  non-default ports, paid services and hosts outside the media allowlist.
  `player_source_open` opens only the verified item page for that title id.
- The Internet Archive film is a built-in local title, not a paid-service row.
  It uses the archive still for the poster and backdrop, the item page and
  license note in the detail and player UI, and local storage for progress
  because it is not in the live database.
- The detail page shows Play or Resume and a public-domain panel instead of
  provider offers. Home has a small Public domain rail with the same Play
  action. Paid-service CTAs still use the browser handoff and external-link
  icons, never a Play icon.
- Browser preview uses the same built-in table in `src/lib/player/sources.ts`.
  The CC-BY sample is available at `/#/watch/builtin%3Asintel-trailer` for fast
  checks, and the archive film at
  `/#/watch/builtin%3Anight-of-the-living-dead-1968` for the desktop target.

### Jellyfin

- Settings has a Jellyfin panel with server URL, username, password, Connect,
  Test and Remove. Password sign-in is the default. A "Sign in with Quick
  Connect" toggle exposes the second mode with a Start control, the six
  character code, the waiting instruction and the server URL. Expired,
  canceled, disabled and error states use the fixed copy and stop polling.
  A connected card shows the server name, version, user, base address, last
  seen and a readable error. The token is never rendered. The browser preview
  labels the Quick Connect block as preview only and calls no command.
- `normalize_server_url` accepts http or https, strips trailing slashes, keeps a
  reverse-proxy path, and rejects userinfo, query strings, fragments, spaces,
  control characters and a hostless value. A private or LAN address returns
  `MEDIA_SERVER_DENIED` until `allowPrivateNetwork` is true. Public addresses
  need https. HTTP is called out as unencrypted for an accepted LAN server.
- `media_server_add` calls `System/Info/Public`, then
  `Users/AuthenticateByName` with the MediaBrowser authorization header. It
  stores the token in Windows Credential Manager under `jellyfin:<serverId>`
  and writes only connection metadata to `media_servers`.
- `jellyfin_quick_connect_start`, `jellyfin_quick_connect_poll` and
  `jellyfin_quick_connect_cancel` implement the second sign-in path. Start
  reuses `normalize_server_url`, the private-network grant and
  `System/Info/Public`, then calls `QuickConnect/Initiate`. Rust keeps the
  secret in one pending record per server URL, keyed by 32 hex characters and
  expiring after 180 seconds. The page gets only the handle and code and polls
  every 2 seconds. Poll calls `QuickConnect/Connect`, which returns a
  `QuickConnectResult` with `Authenticated` and no token: 200 while waiting or
  after approval, 404 for an unknown or expired secret, and 401 when the
  feature is disabled. An approved poll posts the secret to
  `Users/AuthenticateWithQuickConnect` and writes the token from its
  `AuthenticationResult` through the same completion function as password
  sign-in. Cancel calls `QuickConnect/Cancel`
  best effort and drops the record locally. Unknown, reused and canceled
  handles return `NOT_FOUND`; an initiate rejection returns the fixed disabled
  message. No secret or token appears in an IPC value, debug output, log or
  error string. Mock Jellyfin tests cover initiate, waiting, approval and
  keyring write, 180 second expiry, cancel before a late approval, unknown and
  replayed handles, disabled mapping and the private-network rule.
- `media_server_test` calls `System/Info/Public` and `Users/Me`, updates the
  version and last seen only on success, and maps failures to
  `MEDIA_SERVER_UNREACHABLE`, `MEDIA_SERVER_AUTH`, `MEDIA_SERVER_INVALID` or
  `MEDIA_SERVER_DENIED`. No raw response body or token reaches the message.
- `media_server_browse` returns library views with no parent, children for a
  view or series, search results for a query, and the parent plus children for
  the detail route. Pages are cached in memory for 30 seconds and persisted to
  `media_items`.
- Sidebar Sources always shows Jellyfin with CONNECTED or SETUP NEEDED from the
  real server summaries. Selecting it opens `/jellyfin`; a server with no
  stored token opens the designed setup panel.
- Home has a From Jellyfin rail with poster cards, played progress and an empty
  library state. Browse adds a Jellyfin service filter with a library grid and
  the same empty and error states. Both reuse PosterCard and the Ember tokens.
- `/jellyfin/:serverId/:itemId` shows the Jellyfin poster, backdrop, overview,
  facts and the series episode list by season. The header Play button is enabled
  for a movie and for the next series episode, and reads Resume when the item
  has partial progress. Every episode row has its own Play control.
- `media_playback_plan` reads `PlaybackInfo` and accepts every direct-play
  source where the container is MP4, M4V or WebM, the video is H.264 or VP9 and
  the audio is AAC or Opus. Each becomes a labelled `PlaybackVariant` with a
  loopback proxy stream URL. The plan also returns a proxied poster, proxied
  WebVTT subtitle tracks, the play session id, item id, server id and resume
  position. The top-level URL is the selected `defaultVariantId`, and no variant
  carries a Jellyfin token or `api_key`.
- Default variant ranking uses `defaultQuality`: auto caps at 1080p, 4K takes
  the largest source, and 1080p, 720p or 480p take the best source at or below
  that height before falling back to the smallest source above it. Higher
  bitrate breaks a tie. Transcode sources never become variants.
- A source outside that matrix starts a Jellyfin HLS transcode. Rust POSTs
  `/Items/{itemId}/PlaybackInfo` with the chosen `MediaSourceId`,
  `StartTimeTicks` from the resume position and a Marquee device profile. The
  profile's direct-play entries mirror the MP4/H.264/AAC or Opus and
  WebM/VP9/AAC or Opus matrix, and its one transcode entry is HLS in TS with
  H.264 and AAC. Rust reads the server's `TranscodingUrl` and `PlaySessionId`,
  strips `ApiKey` and every other token query name, keeps the server's
  settings, and adds the ids, codecs and resume ticks the proxy checks. The
  token stays in `X-Emby-Token`. The plan carries three HLS variants over
  the loopback proxy: 1080p at 8 Mbps, 720p at 4 Mbps and 480p at 1.5 Mbps. Each
  sets `MaxHeight` and `VideoBitrate` and carries its own PlaySessionId, with
  the base session, duration, proxied poster, text subtitles and resume position
  on the plan. The default is the highest quality at or below the source height,
  or 1080p when unknown. A missing URL, including a user policy that disallows
  transcoding, keeps `JELLYFIN_TRANSCODE_REQUIRED` with the "could not start a
  transcode" message and a token-free Jellyfin web item link. The full-window
  player shows "This file needs transcoding" and an Open in Jellyfin button
  only on that fallback.
- The Q badge on a Jellyfin transcode shows the selected height instead of HLS.
  The quality menu lists 1080p, 720p and 480p. Switching probes the next
  playlist before touching playback, then swaps the variant, seeks on
  loadedmetadata and restores play state with a "Switched to" chip. The old
  transcode is stopped only after the new playlist answers; a refused switch
  keeps the current stream with the failed-switch chip and typed announcement.
  Back, unmount and end stop the active session.
- The player branch uses the same Ember controls, keyboard map, buffering,
  error, resume and ended states as the built-in player. It reports playing,
  progress every 10 seconds, pause and stop to `Sessions/Playing`,
  `Sessions/Playing/Progress` and `Sessions/Playing/Stopped`, and saves the same
  position to `media_playback` before the network call. An active HLS session
  reports `PlayMethod: Transcode` with its `PlaySessionId`; direct play reports
  `DirectPlay`.
- HLS progress uses `media_transcode_stop`, which calls
  `DELETE /Videos/ActiveEncodings` with the device and play session ids, treats
  404 as stopped and clears the proxy scope. The player stops on end, back,
  unmount and a failed HLS start.
- The loopback proxy binds `127.0.0.1` on a random port with a random path
  token, forwards only GET and HEAD to the stored server origin, injects
  `X-Emby-Token`, preserves Range and 206 headers, caps concurrent requests and
  body size, rejects a foreign Host, path escape and cross-origin redirect, and
  stops on server removal and app exit.
- Jellyfin poster, backdrop and episode still URLs returned by
  `media_server_browse` are proxy URLs. A failed image keeps the designed
  artwork fallback.
- The browser preview keeps a sample Jellyfin server and library, plus Setup
  needed and Empty library states from the Settings panel. A Jellyfin Play in
  the preview opens a clearly labelled `Jellyfin preview sample` clip, and the
  Interstellar sample opens a labelled `Jellyfin transcode preview sample` HLS
  test pattern, not a real server transcode. Every Jellyfin screen carries a
  Preview data notice.

### Plex

- Settings has a Plex panel with server URL, Plex token, Connect, Test and
  Remove. A connected card shows the server name, version, last seen and movie
  and show library counts. The token field is a password input and is cleared
  after Connect. A private LAN address needs the explicit grant before Connect.
  The panel explains where to find the token in the Plex web app and says that
  Plex PIN sign-in is deferred.
- `normalize_plex_url` accepts http or https, strips trailing slashes, keeps a
  reverse-proxy path and rejects userinfo, query strings, fragments, spaces and
  control characters. A private or LAN address returns `MEDIA_SERVER_DENIED`
  until `allowPrivateNetwork` is true. Public addresses need https. HTTP is
  called out as unencrypted for an accepted LAN server.
- `media_server_add` with `kind: "plex"` validates the token, calls the server
  root or `/identity` and `/library/sections`, and stores the token in Windows
  Credential Manager under `plex:<serverId>`. It writes only connection
  metadata and the section counts to `media_servers`. The Plex machine
  identifier is the stored `userId`.
- `media_server_test` for Plex calls the root or `/identity` and
  `/library/sections`, updates the version, last seen and section counts only on
  success, and maps failures to `MEDIA_SERVER_UNREACHABLE`,
  `MEDIA_SERVER_AUTH`, `MEDIA_SERVER_INVALID` or `MEDIA_SERVER_DENIED`. No raw
  body or token reaches the message.
- `media_server_browse` returns Plex movie and show sections as `view` items
  with `libraryType`. A movie section returns films; a show section returns
  series. A show returns its episodes from `/library/metadata/{key}/allLeaves`,
  with season and episode numbers, so the detail page can group seasons. A
  season returns its children and a movie returns no children. Pages are cached
  in memory for 30 seconds and persisted to `media_items`.
- Plex pages are read as JSON when the server returns it and as XML otherwise.
  One neutral parser keeps every rating key as TEXT. A malformed or oversized
  response returns a typed error, and redirects are rejected.
- Plex poster, backdrop and episode still URLs use
  `/library/metadata/{ratingKey}/thumb` and `/art`. `media_server_browse`
  returns loopback proxy URLs with no Plex token. The proxy sends
  `X-Plex-Token` upstream and accepts only that image path shape for a Plex
  session. A failed image keeps the designed artwork fallback.
- Sidebar Sources shows Plex CONNECTED or SETUP NEEDED from the real server
  summaries and opens `/plex`. The Plex page has Movies and Shows library tabs,
  a PosterCard grid, server status with section counts, and loading, empty,
  error and setup states.
- `/plex/:serverId/:itemId` shows the Plex poster, backdrop, overview, facts and
  the series episode list by season. Play and Resume are enabled for a movie and
  for the next series episode, and every episode row has a Play control.
- `media_playback_plan` for Plex reads `/library/metadata/{ratingKey}` and picks
  the first direct-play Media/Part where the container is MP4, M4V or WebM, the
  video is H.264 or VP9 and the audio is AAC or Opus. The plan is one `Source`
  variant with a loopback proxy URL, duration, title, year, proxied poster,
  server id, rating key and resume position. Rating keys and part ids stay TEXT,
  and no variant carries the Plex token.
- Plex resume takes the newer of the local `media_playback` row and the Plex
  `viewOffset` using `lastViewedAt`. A completed local row, or a Plex item with
  `viewCount > 0`, starts at zero. The same `resumePositionSec` drives the player
  bar and time chip, and it survives a restart.
- A part outside the direct-play matrix starts a Plex universal HLS transcode.
  The plan URL is `/video/:/transcode/universal/start.m3u8` on the loopback
  proxy with `path=/library/metadata/<ratingKey>`, the selected `mediaIndex` and
  `partIndex`, `protocol=hls`, `directPlay=0`, `directStream=1`,
  `fastSeek=1`, `copyts=1`, a random 32 hex session, `subtitles=none` and an
  `offset` when the item resumes. A burn-in request adds `subtitles=burn` and
  `subtitleStreamID=<id>` instead. Rust first persists the part subtitle selection and
  asks the decision endpoint for the same session; the start then uses that
  decision. The plan has `kind: "hls"`, one `Transcoded` variant, the same
  duration, title, year, proxied poster, server id, rating key, `playSessionId`
  and `resumePositionSec`. The token is only in the upstream header. A start
  that fails, returns no `#EXTM3U` playlist or redirects outside the session
  returns `PLEX_TRANSCODE_FAILED` with the token-free Plex web item link.
- Plex subtitles in the plan carry text and image tracks. A text track has
  `burnIn: false`, a stable `plex-<streamId>` id and a proxy URL
  `/library/streams/<id>`; the player fetches it as WebVTT and attaches a blob
  track. An image track (PGS, VOBSUB or DVD subtitles) has `burnIn: true` and no
  URL. Selecting it on a direct item starts the burn-in HLS transcode at the
  current position; selecting it on an HLS item stops the old session and starts
  a new burn-in session at the current position. Selecting Off or a text track
  while burn-in is active reloads the normal plan at the current position and
  clears the Plex part selection before applying a text track. The menu labels
  image tracks as Burn-in and never attaches them as `<track>` elements.
- `media_transcode_stop` calls
  `/video/:/transcode/universal/stop?session=<sessionId>` with the token
  header, treats 404 as already stopped and clears the proxy scope. The player
  stops on end, back, unmount and a failed HLS start.
- Plex progress saves to `media_playback` first, then reports `playing`,
  `progress` and `stopped` to `/:/timeline` with `ratingKey`, state, time and
  duration in milliseconds, the token header and
  `X-Plex-Client-Identifier`. A completed stop calls `/:/scrobble` with the
  library identifier. The token stays in the header and never enters a URL.
- The loopback proxy accepts the Plex image shape,
  `/library/parts/<id>/[timestamp/]<file>.mp4`, `.m4v` or `.webm` media parts,
  and one registered HLS transcode session. The transcode shapes are the start
  playlist, child playlists and segments under
  `/video/:/transcode/universal/session/<session>/`, and the stop path. Each
  upstream Plex transcode request carries the active
  `X-Plex-Session-Identifier`, so a burn-in decision cannot leak into a later
  normal session. Start
  playlists are buffered, capped and rewritten: same-origin absolute URLs become
  proxy URLs, relative URLs stay relative, a foreign host or another session
  fails with 502, and a token query value is removed. Segments preserve Range,
  206 headers and percent-encoded filenames. Another host, path escape, query
  string, extension or method is rejected.
- The browser preview keeps a sample Plex server with Movies and Shows,
  season and episode data, plus Setup needed and Empty library states from the
  Settings panel. A Plex Play opens a labelled `Plex preview sample` with one
  Source variant. Interstellar opens a labelled `Plex transcode preview sample`
  that plays the generated HLS test pattern in `public/preview/hls/`; it is not a
  real Plex transcode. Every Plex screen carries a Preview data notice that says
  no Plex server was contacted.

### Extensions

- A real QuickJS host in `src-tauri/src/ext/` runs one runtime and a fresh
  context per call on `spawn_blocking`. A global semaphore allows four calls and
  a per-extension lock allows one call per package at a time.
- Limits are an 8 second deadline, 15 seconds for `stream.resolve`, 64 MB of
  memory and a 1 MB stack. A JavaScript loop is interrupted at the deadline and
  a large allocation returns `EXT_OOM`; the app stays responsive.
- The frozen bridge is `net.fetch`, `html.select`, `html.attr`, `crypto.sha256`,
  `crypto.hmac`, `crypto.random`, `base64.encode`, `base64.decode`,
  `storage.get`, `storage.set`, `storage.remove` and `log.info`, `log.warn`,
  `log.error`. `eval`, `Function`, `require`, `process`, `env`, `fs`,
  `WebSocket` and `XMLHttpRequest` are removed or undefined.
- `net.fetch` is HTTPS only, rechecks every redirect against the manifest media
  origins, follows at most three hops, and caps the response at 5 MB. It allows
  only `GET` and `POST` and a small header allowlist. A manifest with network
  false cannot fetch at all.
- `html.select` and `html.attr` run through Rust `scraper`, capped at 4 MB of
  input, 500 nodes, 64 KB of text and 256 KB of HTML per node, 64 attributes,
  1 MB total output and the call deadline. The QuickJS memory cap does not have
  to cover the native parser.
- `.mqx` v1 validation covers id, name, version, API `1.0`, provider kind,
  `index.js` entry, capability subset, metadata, availability regions, stream
  kinds, legal kind, network, media origins and a 1 to 1024 KB storage quota.
  Paid-service and DRM legal kinds and hosts are rejected. Unknown fields are
  rejected.
- Zip safety covers the 4 MB archive, 64 entries, 8 MB unpacked, 64 KB
  manifest, 2 MB code, path traversal, absolute and nested paths, symlinks,
  duplicate names and encrypted entries. The archive is read in memory and
  never written to disk.
- `extension_list`, `extension_inspect`, `extension_install`, `extension_remove`,
  `extension_toggle`, `extension_health`, `extension_run` and `extension_logs`
  are the extension commands. `extension_run` takes an id, a known op and JSON
  args. It cannot take a URL, code, path or manifest from the WebView.
- `extension_inspect` reads one `.mqx` file selected through
  `tauri-plugin-dialog` with only `dialog:allow-open` granted. The file is read
  in memory with the 4 MB cap, the zip and manifest are validated, the code hash
  is computed and a one-time token is returned with the summary. The pending
  bytes and manifest live in memory for five minutes. No code runs during
  inspect, and the path never comes back to the page.
- `extension_install` needs the reviewed token and `consent: true`. It re-parses
  the pending bytes, compares the id and SHA-256, rejects a built-in id, and
  stores trust `community` with source `sideload`. A same-id update keeps
  extension storage, logs and the enabled flag. Its diff lists added and
  removed capabilities, hosts and origins, plus network, storage, legal kind and
  code changes; added access is called out.
- `extension_remove` deletes the community row and cascades storage and logs.
  `extension_toggle` persists the enabled flag. The built-in row cannot be
  removed or replaced. Typed errors are `EXT_PENDING_EXPIRED`,
  `EXT_ALREADY_BUILTIN`, `EXT_PACKAGE_INVALID` and `EXT_CONSENT_REQUIRED`.
- Every result is validated at the Rust boundary. Good catalog and availability
  rows survive, bad rows are dropped with an extension log line, a malformed
  whole result returns `EXT_INVALID`, a host outside the manifest returns
  `EXT_DENIED`, and `stream.resolve` must return a declared kind, a public
  HTTPS URL inside the media origins, a license label and a source page.
- The built-in `app.marquee.public-domain` package is seeded as `builtin`,
  enabled by default, stored as manifest JSON plus a code BLOB and a SHA-256
  hash. Its code is the bundled `extensions/public-domain/index.js`; the app
  never executes from the package folder. Installed community code is loaded
  from its SQLite BLOB and goes through the same host, bridge, deadlines, DPAPI
  storage and logs.
- Manifest, code hash, enabled state, storage quota, last error and last health
  result are stored in `extensions`. `extension_storage` stores DPAPI-protected
  values as `dpapi:v1:<base64>` BLOBs with a plaintext byte count for quota
  accounting. `extension_logs` keeps 500 rows per extension and redacts
  token-like values.
- The Extensions page lives under Sources at `/extensions`. It shows built-in
  and community packages with trust, source, version, id, capabilities, legal
  kind, enabled state and the last health result. Community rows carry an
  Unsigned badge, an enabled switch, Health check, Test catalog when declared,
  Logs and Remove. The built-in row has no Remove action.
- Install .mqx opens the native file picker, then an accessible permission sheet
  with name, id, version, Unsigned trust, capabilities, legal kind, network
  hosts, media origins, storage, code size, code hash, icon presence, the update
  diff and the sandbox limits. Escape and Cancel close it; focus is trapped and
  restored. Install is an explicit action.
- The browser preview shows the built-in sample and the community sample as a
  labelled preview row, opens the same permission sheet with Preview data, and
  keeps Install .mqx disabled with a desktop-only note. No install is claimed in
  the browser.

### Stremio, P-Stream and Aether sources

- A source is a `pstream` package: `apiVersion 1.1`, capability `pstream`,
  legal kind `third-party-explicit`, and the source hosts as `mediaOrigins`.
  Nothing is bundled, no source host is hardcoded, and every imported row is
  disabled until the user enables it.
- `pstream.resolve({ tmdbId, type, season?, episode?, imdbId? })` returns
  `{ streams, embeds }`. It takes TMDB and IMDb ids only, never a URL.
- `pstream.embed({ url, ... })` is the optional second stage. It turns one
  embed link from the resolve output into playable streams, which is what a
  source that only finds an embed page needs before it can play in Marquee.
  It uses the same capability, 15 second deadline and row validation as
  `pstream.resolve`.
- `extension_plan` accepts `embedIndex`. Rust reloads `pstream.resolve`, takes
  that `embeds` row itself, calls `pstream.embed` with it and picks
  `streamIndex` from the streams that came back. The page sends an index and
  never a URL. An out-of-range index returns `VALIDATION`.
- `extension_run` parses `pstream.embed` and refuses it, so the second stage is
  reachable through `extension_plan` alone.
- `extension_list` reports `embedResolver` per package, derived from the stored
  code. A package without it shows links as a browser handoff with a reason
  instead of a Play button that would fail.
- Streams with headers or `needsProxy` return a loopback proxy URL; the page
  sends no headers. Captions become proxied WebVTT. HLS playlists are rewritten
  to proxy segment URLs. Resume reads `playback_state`, and
  `extension_progress` writes `playback_state` and history with `source_id` set
  to the package id.
- Four import paths write the same kind of disabled community package:
  `aether_pack_import` (pasted pack URL or pack `.json`),
  `fork_registry_preview` / `fork_registry_import` (`all.ts` or an npm
  `providers` bundle), and `cloudstream_preview` / `cloudstream_import`
  (`plugins.json`). Paid, DRM, private, torrent and non-HTTPS hosts are dropped
  with a warning; a pack with no usable entries returns `EXT_INVALID`.
- Row validation drops a stream URL outside the package `mediaOrigins`, a kind
  the manifest does not declare, a non-HTTPS URL and any magnet or torrent
  link. An embed link only has to be public HTTPS, because it is a page the
  package scrapes rather than a file the player loads.
- Committed examples: `extensions/legal-aether-pack.json` covers the direct
  stream path and `extensions/embed-aether-pack.json` covers link then stream.
  Both are parsed by Rust tests. Fixtures use `example.com` and verified
  public-domain hosts; no Aether or P-Stream host appears in code, docs or
  tests.

### Tracking

- My List uses `libraryList`, `libraryUpsert` and `libraryRemove` when live.
  Demo mode keeps the in-memory list.
- Film progress and episode marks use `progressSet`. Season marks write each
  episode. Title-level progress writes the title row.
- History uses `historyList` and `historyClear` when live. Demo mode keeps the
  in-memory entries.
- Writes are optimistic. Failures restore the previous state and announce the
  readable error through the existing polite live region.
- Library and history views deduplicate title ids and show loading, error and
  empty states.

### Data layer

- SQLite at `app_data_dir()/marquee.db`: WAL, foreign keys, 5 second busy
  timeout, `synchronous=NORMAL`, `temp_store=MEMORY`.
- Checked-in migrations for `app_meta`, `settings`, `titles`, `external_ids`,
  `seasons`, `episodes`, `library`, `playback_state`, `history`, `providers`,
  `offers`, `sources`, `api_cache`, `media_servers`, `media_items`,
  `media_playback`, `extensions`, `extension_storage` and `extension_logs`, with
  search, library, progress and media indexes.
- Schema version 6 rebuilds `media_servers` to allow `kind` `jellyfin` or `plex`,
  adds Plex movie and show section counts, and adds `media_items.library_type`.
  Cached items and playback rows are copied aside and restored inside the
  migration, so an existing Jellyfin connection keeps its data.
- One serialized connection behind a mutex, always accessed through
  `spawn_blocking`; the choice and its v1 limits are documented in the code.
- Curated provider seed for 9 streaming services plus Jellyfin and Plex.
- OS keyring wrapper for the TMDB key at service `app.marquee.desktop`, user
  `tmdb`. v3 keys use the query parameter; v4 read tokens use Bearer. No
  plaintext fallback, no key in SQLite and redacted `Debug` output.
- Media server tokens use `jellyfin:<serverId>` and `plex:<serverId>`. The token
  is read only for a request and is sent as `X-Emby-Token` or `X-Plex-Token`,
  never in a URL.
- TMDB client with rustls, gzip/brotli, `Marquee/<version>`, 10 second request
  timeout, 5 second connect timeout, a local rate bucket and typed 401/429
  handling with `Retry-After`.
- TMDB trending, discover, search, movie and TV detail, credits, videos,
  external ids, recommendations, images, watch providers and season detail.
- `catalog_browse` with TMDB discover filters for region, watch provider,
  genre, year and sort. Provider slugs resolve to TMDB ids from the registry;
  local sources are rejected as discovery filters. Anime is TV discover with
  genre 16 and origin country JP.
- `continue_list` reads the newest playback row per library title, returns one
  card per title, excludes completed titles by default, and exposes the next
  episode, total episodes and last playback source.
- `calendar` reads library series and anime, fetches TMDB
  `next_episode_to_air` and `last_episode_to_air`, and returns UTC timestamps
  plus YYYY-MM-DD air dates. The pure window and grouping code is unit tested
  around timezone offsets, invalid dates and beyond-week entries.
- `api_cache` TTLs: 1 hour trending, 15 minutes browse, 24 hours detail, 6 hours
  providers, 10 minutes search, 30 minutes calendar, with ETag revalidation and
  stale fallback.
- Provider normalization for `flatrate`, `free`, `ads`, `rent` and `buy`. No
  prices, quality tags or per-service deep links are invented; the TMDB/JustWatch
  watch page is stored as the fallback.
- Provider link registry for Netflix, Prime Video, Disney+, Max, Hulu,
  Paramount+, Apple TV+, Peacock and Crunchyroll. Verified https search URLs are
  used where the pattern is confirmed; Disney+ uses the stored TMDB/JustWatch
  watch page, and a title without a stored link gets its TMDB watch page from
  its TMDB id and region. `offer_open` validates scheme, userinfo, port, private
  hosts and the allowlist, then opens the default browser through
  `tauri-plugin-opener`. The WebView capability denies the opener command
  directly. Typed errors are `OFFER_URL_REJECTED`, `OFFER_UNAVAILABLE` and
  `OPENER_ERROR`; no URL is logged.
- Built-in playback allowlist with a typed `PlaybackPlan`, validated https
  media, poster, subtitle and source links, and a title-id-only opener for the
  verified item page. The CSP grants `media-src` to archive.org and the two
  sample hosts and `img-src` to http and https artwork for Jellyfin posters and
  the existing TMDB and Internet Archive images.
- Jellyfin client with `System/Info/Public`, `Users/AuthenticateByName`,
  `Users/Me`, library views, item detail, children, search, `PlaybackInfo`,
  playback reports and image URL construction. API requests use `X-Emby-Token`;
  no request or image URL carries a token. Typed mapping covers movie, series,
  season, episode, view and folder, runtime ticks, parent and series ids, season
  and episode numbers, played percentage, playback position ticks and media
  streams.
- Plex client with server info from the root or `/identity`, sections, section
  items, metadata, children, `allLeaves`, playback metadata, timeline and
  scrobble. It sends `X-Plex-Token`, `X-Plex-Client-Identifier:
  marquee-desktop`, `X-Plex-Product: Marquee` and `X-Plex-Version`. JSON is
  preferred and XML is parsed with `roxmltree`; every rating key and part id
  stays TEXT. Typed mapping covers movie, show, season and episode, runtime
  milliseconds, parent and show keys, season and episode numbers, watched
  percentage, Media/Part/Stream trees and section type. Direct play accepts MP4,
  M4V or WebM with H.264 or VP9 video and AAC or Opus audio; no source is
  transcoded.
- Plex server and item cache in the shared `media_servers` and `media_items`
  tables. A 30 second in-memory page and section cache keeps clicks fast without
  hiding a network failure as live data. Removing a Plex server deletes its
  keyring token and cascades its items.
- Jellyfin server and item store. Server ids and item ids are TEXT. Removing a
  server cascades to its items and deletes its keyring token. A 30 second
  in-memory page cache keeps library clicks fast without hiding a network
  failure as live data.
- Loopback media proxy in `src-tauri/src/proxy.rs`: one session per server,
  random path token, loopback bind, GET and HEAD only, exact-origin forwarding,
  per-kind token header injection (`X-Emby-Token` or `X-Plex-Token`), same-origin
  redirect limit, request and body caps, Range and 206 preservation, graceful
  shutdown and no token logging. A Plex session accepts only
  `/library/metadata/<key>/thumb` or `/art` images,
  `/library/parts/<id>/[timestamp/]<file>.mp4`, `.m4v` or `.webm` media parts,
  and the start, child, segment and stop paths of one registered HLS transcode
  session. Playlists are rewritten through the proxy and a foreign host, another
  session or a path escape is rejected. CORS preflight and expose headers let
  hls.js load the loopback origin.
- Jellyfin direct-play plan and transcode error in the Jellyfin service, with a
  90 percent played flag and a local `media_playback` row for resume across
  restarts.
- Plex direct-play plan, HLS transcode plan, resume merge and stop in the Plex
  service. The first compatible part becomes one `Source` variant over the
  proxy. A part outside the matrix starts a universal HLS transcode with a
  random session and an offset, preflights the playlist and returns
  `PLEX_TRANSCODE_FAILED` with a token-free web link on failure. The newer of
  the Plex `viewOffset` and local `media_playback` wins, completed rows start at
  zero. Timeline and scrobble requests use the token header; a completed stop is
  scrobbled once, and the transcode stop is idempotent.
- Local mock Jellyfin HTTP server for offline tests: auth success and failure,
  public info, views, items, runtime mapping, cache hits, image URLs, private
  host policy, PlaybackInfo, raw image and MP4 bytes with Range replies, Plex
  HLS start and child playlists, segments with Range, stop, and token redaction
  on requests and errors.
- Local library, progress, completion math (90 percent movie, 80 percent
  episode), append-only history with soft delete, and clear history.
- Extension package store with `extensions`, `extension_storage` and
  `extension_logs` migrations. The built-in package is seeded at startup with
  its manifest, code bytes, SHA-256, trust and enabled flag. Storage values are
  DPAPI-protected BLOBs with a plaintext byte count for quota; logs are capped
  and redacted. A package delete cascades both tables.
- QuickJS host, manifest and zip validation, result validation and the
  `EXT_TIMEOUT`, `EXT_OOM`, `EXT_DENIED`, `EXT_INVALID`, `EXT_DISABLED` and
  `EXT_UNTRUSTED` errors. `docs/EXTENSION-API.md` is the authoring contract.
- Typed command envelope: `code`, `message`, `diagnosticsId`, optional
  `retryAfterSec`; no raw stacks over IPC.
- Typed wrapper in `src/lib/api.ts` with browser preview and missing-key demo
  fallback. `docs/IPC-V1.md` is the command and type contract.

## Stubbed or absent

- Live TMDB verification for browse, continue and calendar. No key was
  available in the environment. The filters, provider ids, page bounds,
  continue dedupe and completion rules, and calendar date windows are unit
  tested offline.
- Full watched counts across seasons that have not been loaded. Detail counts
  the watched marks known from loaded seasons, the local watched state and the
  server flags.
- Blurhash and dominant-colour paint. The disk cache stores WebP after the
  first fetch, but the UI does not paint a blurhash placeholder yet.
- Jellyfin transcoding and subtitle burn-in. A Jellyfin file outside the
  direct-play matrix opens in Jellyfin. Plex HLS transcodes play a whole file;
  there is no hls.js level picker beyond the one `Transcoded` option; Plex
  returns one variant for the current query, so there is nothing for an hls.js
  level picker to choose. Plex text subtitle tracks work on direct play and HLS,
  and Plex image subtitles such as PGS and VOBSUB burn in on both. Plex PIN
  sign-in is implemented; one real linked completion still needs confirmation.
  No paid service is played or embedded.
- Plex HLS resume is only as good as the server. Marquee sends the Plex
  `offset` and also seeks after metadata when the timeline starts at zero. If
  Plex honors neither, the transcode starts at zero; local progress and
  direct-play resume remain intact.
- Built-in subtitle tracks. The plan and player menu support them, but the
  public-domain film and both samples currently ship none.
- Live Jellyfin resume is wired through `media_playback` and reports to the
  server. The built-in archive film still uses local storage and does not write
  a synthetic live row.
- Audio track selection, autoplay next, skip intro and chapter thumbnails.
- Built-in sources expose one Original variant, so their quality menu is
  informational. Only Jellyfin can offer several direct variants today.
- Exact provider title deep links. Marquee uses a verified provider search or
  the TMDB/JustWatch watch page. No affiliate parameters, no scraping and no
  remote page rendering.
- Extension rollback, signed registry, revocation, developer `local` trust and
  a `.mqx` update available indicator. Local sideload install, same-id update,
  enable/disable and remove are implemented; there is no public registry.
- Extension `net.fetch` against a live third-party API. Allowlist denial,
  redirect policy and the bridge are tested offline; the built-in sample makes
  no network request. No public registry, Plex extension or tracking extension
  exists.
- Trakt, AniList, sync, stats and backup.
- A public update feed. The updater, signed install artifact, portable zip and
  manifest are implemented. The repository is private, so the GitHub endpoint
  serves no release and the Updates panel says so. A real check, download,
  install and restart still needs a published signed release.
- Calendar broadcast times. TMDB gives a date only, so the calendar shows a
  local date and countdown and never invents a clock time.
- Calendar for Jellyfin and Plex libraries. The current feed covers TMDB
  matches for library series and anime, capped at 40 titles per request.
- Plex next-up. Plex search is implemented and capped at 100 titles. One real
  linked Plex sign-in completion and an XML-only Plex server are still
  unverified.
- Jellyfin and Plex image caching. Server posters and stills use the loopback
  proxy and are fetched again on each view. Only TMDB artwork is written to the
  disk cache, and a proxy failure falls back to the designed title artwork.
- Jellyfin series detail loads one page of up to 100 episodes for the item.
  Long series need season paging with the player slice.
- Content ratings. `certification` is empty until release-date or content-rating
  calls are added. Title year `0` is the honest sentinel when TMDB has no date.
- Anime identity and AniList mapping. Anime browse labels TMDB TV results as
  `anime` with genre 16 and origin country JP, but there is no AniList score,
  relation or episode offset mapping yet.
- Manual title links and merges. The external id table is ready for offsets and
  confidence, but the UI does not expose them.
- Light and system themes. They are visible as disabled notes in Settings.
- Blurhash and manual title logo selection. The hero uses a TMDB logo when one
  exists and falls back to the display title.

## Next five tasks

1. Add Plex next-up and Continue. Verify one real linked Plex sign-in
   completion and an XML-only Plex server.
2. Add libmpv for MKV, HEVC and advanced subtitles.
3. Verify Jellyfin play, resume, progress, proxied images and the transcode panel
   against a real Jellyfin server, including several direct sources and every
   quality switch.
4. Wrap Jellyfin and Plex proxy images in the disk cache, then add optional
   blurhash placeholders.
5. Add a signed extension registry with revocation and update rollback, then
   Trakt and AniList sync, stats and backup. Publish a signed update release
   when the repository can serve a public feed.

## Demo data

The catalogue is fictional user state over real TMDB artwork paths and real
titles. Provider availability is illustrative. Demo offers carry a JustWatch
search link, render a Demo tag and do not invent prices, quality or account
claims. Demo state resets from Settings or by reloading the window.
`src/lib/api.ts` reuses this data for the browser preview and for a Tauri app
without a TMDB key; it never presents the result as live data. Tracking writes
in demo mode stay in memory and do not touch the live library tables. The
Jellyfin demo server is named Living Room Jellyfin, uses the sample poster
paths and can switch between a connected library, an empty library and the
setup state from Settings. The Plex demo server is named Living Room Plex, uses
the same sample artwork with Plex `plex:` boundary ids, exposes Movies and Shows
libraries and a Breaking Bad episode list, and switches between connected,
empty and setup from its own Settings panel. Every Plex preview screen says no
Plex server was contacted.
