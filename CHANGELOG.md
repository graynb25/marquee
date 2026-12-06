# Changelog

All notable changes to Marquee. The private build uses
`0.<commit-count>.0`, where the release commit is included in the count.

`0.106.0` is the 106th commit. It contains the Stremio, P-Stream and Aether
source work below, the `pstream.embed` stage and this release commit. The
0.91.0 section records the Plex image subtitle burn-in, 0.89.0 Plex sign-in and
the transcode fallback, 0.86.0 Plex text subtitles and search, 0.83.0 the Plex
JSON metadata fix, 0.81.0 Plex HLS transcoding, 0.76.0 Plex direct playback,
0.72.0 the My List fix, 0.70.0 Plex browsing, 0.66.0 the image cache, 0.62.0
the sideload flow, and 0.55.0 the 54 commits before the first release.

## 0.139.0 - 2026-12-06

The 139th commit. It contains the Jellyfin transcode quality selector, the GUID
dash fix that made transcodes start, and this release commit.

### Added

- Jellyfin HLS transcodes now offer three real qualities. The plan emits 1080p
  at 8 Mbps, 720p at 4 Mbps and 480p at 1.5 Mbps from the server's own
  `TranscodingUrl`, with `MaxHeight` and `VideoBitrate` set per variant. Each
  quality gets its own loopback URL and PlaySessionId derived from the base
  session with a stable suffix. The default is the highest quality that fits
  the source height from PlaybackInfo, or 1080p when the height is unknown. The
  token still stays in `X-Emby-Token` and every token query name is stripped.
  The Q badge shows the selected height instead of HLS.
- Switching a Jellyfin transcode quality probes the new playlist first, then
  swaps the variant, seeks on loadedmetadata and restores play state. The old
  transcode is stopped only after the new playlist answers, and a refused
  switch keeps the current stream with the existing failed-switch chip and typed
  announcement. Back, unmount and end still stop the active session. Plex,
  direct play, pstream and the honest fallback panel are unchanged.

### Fixed

- Jellyfin transcode URLs that spell the item GUID with dashes are accepted. Jellyfin returns item ids without dashes but builds the master playlist path with them, so the path check rejected the server's own URL and every transcode fell back to the panel. The comparison now canonicalizes both forms.

### Tests

- Rust checks the three variant parameters, distinct session ids, labels,
  heights, bitrates and the source-height default rule. The proxy accepts the
  same item path with different quality queries, keeps both sessions scoped to
  one item, stops only the old session on a switch, and still rejects a foreign
  host, another session, a token query and a path escape. Every variant URL is
  token free.

### Verified

- `cargo fmt --check`, `cargo clippy --all-targets -- -D warnings`, `cargo test`
  (398 passed, 1 ignored live TMDB smoke test), `pnpm check` (0 errors, 0
  warnings), `pnpm build` and `pack_check` on the release commit.
- Signed NSIS build at 0.139.0 with its `.sig` carrying `version:0.139.0`, a
  `latest.json` without a BOM that matches the signature, and the portable zip.
- Published to `graynb25/marquee-releases` as `v0.139.0` with the installer,
  signature, portable zip, manifest and `SHA256SUMS.txt`. Anonymous checks: the
  feed returns 200 with version 0.139.0, and the installer downloads and
  matches its SHA-256.
- Desktop pass on the release commit: the Alya episode plays as a Jellyfin
  transcode, and switching between 1080p, 720p and 480p keeps the position,
  restarts the transcode and leaves text subtitles selectable.

## 0.135.0 - 2026-12-06

The 135th commit. It contains the Quick Connect and transcode start fixes from
the live Jellyfin 10.11.11 pass, and this release commit.

### Fixed

- Quick Connect approval now reads the shape Jellyfin actually returns. In
  10.11.11 `GET /QuickConnect/Connect` answers with a `QuickConnectResult`: a
  200 with `Authenticated: false` while waiting, a 200 with
  `Authenticated: true` after the user approves, a 404 for an unknown or expired
  secret, and a 401 when Quick Connect is disabled. The poll body has no token
  and no user. The old parser expected them there and reported "The Jellyfin
  server returned an incomplete Quick Connect response." after a successful
  approval. On approval Rust now posts the secret to
  `POST /Users/AuthenticateWithQuickConnect`, which returns an
  `AuthenticationResult` with `AccessToken`, `User.Id`, `User.Name` and
  `ServerId`. The same keyring and server row path stores it. Pending polls stay
  waiting and never call the token endpoint. The 404 is a typed not found, and
  an incomplete token result is still a typed media server error.
- Jellyfin HLS transcode start now uses the server's own URL. The old code
  hand-built `POST /Videos/{itemId}/master.m3u8`, but Jellyfin 10.11.11 only
  routes that path for GET and HEAD, and real clients first POST
  `/Items/{itemId}/PlaybackInfo` with a device profile and a media source id.
  Rust now posts a Marquee profile whose direct-play entries mirror the
  MP4/H.264/AAC or Opus and WebM/VP9/AAC or Opus matrix and whose one transcode
  entry is HLS in TS with H.264 and AAC. It reads the returned `TranscodingUrl`
  and `PlaySessionId`, removes every token query name including Jellyfin's
  `ApiKey`, keeps the server's settings, adds `StartTimeTicks` from the saved
  position plus the ids and codecs the proxy checks, and registers the result
  with the loopback proxy as before. Direct play still wins before this call.
  A missing URL, including a user policy that disallows transcoding, maps to
  the existing `JELLYFIN_TRANSCODE_REQUIRED` fallback with the "could not start
  a transcode" copy. The token stays in `X-Emby-Token`, progress and stop are
  unchanged, and the Plex path is untouched.

### Tests

- Mock Quick Connect uses the real `QuickConnectResult` on initiate and both
  poll states, the real `AuthenticationResult` on the token exchange, 200 for
  waiting and approved, 401 for disabled and 404 for an unknown or expired
  secret. New cases check that a pending poll does not exchange a token, that
  a correct approval yields the token and user without an incomplete error,
  and that an empty token in the exchange is still typed.
- Mock PlaybackInfo returns a server-built `TranscodingUrl`. Tests check the
  posted profile, the media source id, resume ticks, the header token, token
  stripping and the proxy chain: rewritten master and child playlists, a
  segment with Range and 206, another session and a foreign host refused, and
  direct play preferred before any PlaybackInfo post. A policy refusal with no
  URL maps to the failed-start fallback.

### Verified

- `cargo fmt --check`, `cargo clippy --all-targets -- -D warnings`, `cargo test`
  (396 passed, 1 ignored live TMDB smoke test), `pnpm check` (0 errors, 0
  warnings), `pnpm build` and `pack_check` on the release commit.
- Signed NSIS build at 0.135.0 with its `.sig` carrying `version:0.135.0`, a
  `latest.json` without a BOM that matches the signature, and the portable zip.
- Published to `graynb25/marquee-releases` as `v0.135.0` with the installer,
  signature, portable zip, manifest and `SHA256SUMS.txt`. Anonymous checks: the
  feed returns 200 with version 0.135.0, and the installer downloads and
  matches its SHA-256.

## 0.132.0 - 2026-12-05

The 132nd commit. It contains Quick Connect, Jellyfin HLS transcoding, the
episode still fix, and this release commit.

### Added

- Jellyfin Quick Connect sign-in. Settings keeps password sign-in as the default
  and offers "Sign in with Quick Connect" as a toggle. Start reuses the server
  URL rules, the private-network grant and `System/Info/Public`, then initiates
  Quick Connect. Rust keeps the secret in one pending record per server URL,
  keyed by a random hex handle and expiring after 180 seconds. The page sees
  only the handle and the six character code and polls every 2 seconds. An
  approval stores the token through the same keyring and server row path as
  `AuthenticateByName`; password sign-in and Quick Connect share that storage
  code. Cancel and expiry drop the record before a token can be written. States
  for waiting, expired, canceled, disabled and error use fixed copy, with no
  raw server body over IPC. The browser preview is labelled preview only and
  calls no command.

- Jellyfin files outside the direct-play matrix now start an HLS transcode in
  the app. `media_playback_plan` keeps direct play first, then POSTs
  `/Videos/{itemId}/master.m3u8` with `MediaSourceId`, `DeviceId`,
  `PlaySessionId`, `Container=ts`, `VideoCodec=h264`, `AudioCodec=aac`,
  `TranscodeReasons` and `StartTimeTicks` from the saved position. The token
  stays in `X-Emby-Token` and never enters a URL, plan, log or error. The plan
  carries one `Transcode` variant over the loopback proxy, the session ids,
  duration and resume. The proxy registers one Jellyfin transcode scope per
  server and item, rewrites master and child playlists to proxy URLs, strips
  query token names, forwards Range and 206, injects the token header upstream,
  and refuses another session, a foreign host and a path escape. hls.js
  attaches through the same path as Plex, honours resume, reports `playing`,
  `progress` and `stopped` with the transcode session id and `PlayMethod:
  Transcode`, and stops on back, unmount, end and a failed start.
  `media_transcode_stop` calls `DELETE /Videos/ActiveEncodings` with the device
  and play session ids, treats 404 as stopped and clears the proxy scope. A
  failed start or a playlist that yields no segment in 30 seconds keeps the
  honest "This file needs transcoding" panel with Open in Jellyfin, with copy
  that never claims Plex.

### Fixed

- Jellyfin episode rows show each episode's own still. The row requested the
  episode backdrop, which Jellyfin does not attach to episodes, so every row
  fell back to the series banner. The row now prefers the episode Primary
  image, then the backdrop, then the banner.

### Tests

- Mock Jellyfin covers initiate and code, two waiting polls then approval with
  the token written to the keyring store, redacted debug output, 180 second
  expiry with a typed outcome, cancel before a late approval, unknown and
  replayed handles, the disabled message and the private-network rule.
- Mock Jellyfin playback tests cover direct play preferred over transcode, the
  HLS start query and token placement, `StartTimeTicks` from the 120 second
  resume, a typed failed start, the `Transcode` report method, a stop with both
  ids where 404 counts as stopped, master and child playlist rewriting through
  the proxy, `api_key` removal, segment Range and 206 with the token only in
  the header, another session, a foreign host, a path escape, scope clearing
  and a start with no playlist.

### Verified

- `cargo fmt --check`, `cargo clippy --all-targets -- -D warnings`, `cargo test`
  (393 passed, 1 ignored live TMDB smoke test), `pnpm check` (0 errors, 0
  warnings), `pnpm build` and `pack_check` on the release commit.
- Signed NSIS build at 0.132.0 with its `.sig` carrying `version:0.132.0`, a
  `latest.json` without a BOM that matches the signature, and the portable zip.
- Published to `graynb25/marquee-releases` as `v0.132.0` with the installer,
  signature, portable zip, manifest and `SHA256SUMS.txt`. Anonymous checks: the
  feed returns 200 with version 0.132.0, and the installer downloads and
  matches its SHA-256.

## 0.126.0 - 2026-11-24

The 126th commit. It contains the source verification and player work below, the
extension watch and Up next fixes, the release stack, and this release commit.

### Added

- Source verification separates proved working rows from rows that were not
  answered in time. `extension_verify` takes ids only, re-runs the package
  resolve in Rust and probes every returned file row server side. Headered and
  proxy rows go through the loopback proxy so their headers and playlist rewrite
  apply, headerless HLS and MP4 fetch direct with a browser user agent. MP4 asks
  for one byte first and retries as a plain GET when a host answers a Range with
  403, 416 or 5xx. A row gets eight seconds, four run at once, and the twelve
  second budget only stops new probes from starting. A timeout or an unprobed
  row ends unknown, never dead, and is kept visible after the alive rows with a
  May work badge and an honest note. Only a status, a connection error or a body
  that is not media marks a row dead. The picker and the player's Source menu
  share that ordering and the three states, count alive, may work and hidden
  dead rows, and autoplay picks the first alive row or the first unknown one
  when no alive row exists. Results cache for 120 seconds unless a row was
  unknown, and clear when a package is removed. No URL, header or upstream body
  crosses the bridge or reaches a log.

- The player has a real quality menu for Jellyfin, Plex and P-Stream sources.
  Jellyfin and Plex list the plan variants and switch them client side. P-Stream
  lists the file rows from the source picker and switches with the existing
  `extension_plan` call, with a busy badge, a switching chip, typed failure
  copy and the current option kept on failure. A subtitle menu adds Off plus
  every caption track, burn-in rows stay marked, C toggles captions, and the
  control bar groups transport, volume, time, menus and view actions. Clicking
  the video toggles play, Help lists the current player keys, and the Included
  offer tiles now show the provider name with a logo fallback.

- The Home service filter works on live data. Picking a streaming service shows
  that service's popular titles in the region through the same server-side
  discovery Browse uses, with the hero and shelf headers relabelled to the
  service and honest empty, error and offline states. ALL, demo, Jellyfin and
  Plex behaviour is unchanged.

- Signed auto update runs through `tauri-plugin-updater` with a pinned Minisign
  public key and `requireSignedVersion`. The source repository is private, so
  the signed feed and the release assets are published to the public
  `graynb25/marquee-releases` repository, and the updater reads
  `releases/latest/download/latest.json` from there. Settings has an Updates
  panel with check, download, install and restart states. The browser preview
  shows a labelled preview state and never calls the feed.
- `pnpm package:portable` builds `Marquee_<version>_x64-portable.zip` beside the
  installer from the release exe. The zip keeps the normal per-user data folder,
  so settings and the library survive replacing it. `pnpm release:manifest`
  writes `latest.json` from the signed installer and refuses a signature whose
  trusted comment carries another version.
- `docs/RELEASING.md` records the release runbook: version bump, changelog,
  signing key custody under `%APPDATA%\marquee-signing`, the signed build, the
  portable zip, the manifest, the asset list and the public feed, private source
  split.
- P-Stream sources can now pair a discovered embed link with an installed
  embed package by index. Rust owns the target selection and link, so the page
  still sends neither a URL nor a package id. The resolver receives the local
  catalogue title and year, not page-provided values, for its own-host search.
- `extensions/template-source-pack.json`, a complete worked example of the
  source contract that imports and plays. It shows both stages, season and
  episode handling, a header that routes through the loopback proxy, two
  streams that become two quality options, and a caption track. Every host is
  a verified public-domain or Creative Commons origin.
- `cargo run --example pack_check -- <pack.json>`, an offline contract check
  that runs a pack through the same parser, sandbox and row validation the app
  uses and names the exact rule a result breaks: pack fields, manifest, the
  resolve stage, every returned row, the embed stage and overall coverage. It
  exits non-zero on failure, and it fetches nothing itself.
- P-Stream rows can carry an optional `sourceLabel` from the pack. Validation
  trims it, rejects control characters and a value over 200 bytes, and drops
  only the label, never the row. The detail picker uses it as the row title
  with the package name below, the player quality menu and Q badge use it when
  known, and the youplex pack sends its quality or HLS token per row.
- Continue and Up next cards show the installed extension name from the new
  `sourceLabel` on continue_list, in the last-source position. Rows without a
  label keep their current copy.
- Extension plan and progress writes fill one missing season of episodes from
  TMDB in the background, using the same cached season path as the catalogue.
  One season per title is attempted per process, and a slow or failed fetch
  never delays or fails playback. Cached episodes let Up next resolve the next
  episode of an in-progress extension series.
- Episode rows on a series detail page have a Play button for that exact season
  and episode. The source pickers re-query for the row, the first playable source
  is planned through `extension_plan` and opened in the player, and the row shows
  a busy state or "No source has this episode yet" when nothing is found. A
  requested episode stays until the season chip changes, so the picker asks for
  what plays. Included offer tiles put the logo on a light chip and fall back to
  a monogram when the image is missing or fails, so a tile can never show a blank
  box.

### Fixed

- Verification no longer hides working sources when the whole check passes its
  twelve second budget. The old code collected all probes into one future and
  threw the batch away when the budget fired, so rows that had already answered
  alive were reported dead along with the ones still queued. Answers are now
  written to the result as each probe settles, the budget only stops new probes
  from starting, and slow or unprobed rows end unknown instead of dead. A
  range-hostile MP4 host that answers a one byte Range with 403, 416 or 5xx but
  serves a plain GET falls back and stays alive, and direct probes send a
  browser user agent so a host does not reject them for looking like a bot. Mock
  tests cover the slow probe, the Range fallback, a genuine 404, the budget
  boundary and the alive-then-unknown autoplay pick.
- Episode autoplay no longer plays a previous query's first row. Each autoplay
  token now owns the resolve it started and waits for that resolve to finish
  verification before choosing a row from a snapshot copied after the answer.
  If no source survives verification, the episode row says no source is working
  for that episode right now.
- HLS rows from the youplex proxy now rewrite in the loopback proxy. A master
  served as `text/html` behind a `/proxy?url=` wrapper is recognised by its
  `#EXTM3U` body, so its variants and segments become loopback URLs instead of
  leaking relative paths. `#EXT-X-MAP` and `#EXT-X-KEY` URI attributes take the
  same nested query rewrite, byte ranges and discontinuity markers survive, and
  a leading `./` in a relative path is accepted while `..` escapes, foreign
  hosts and the path token rule stay rejected. Range and 206 still pass through.
  Mock tests cover each shape end to end through the loopback. A source HLS row
  that attaches but never yields a frame now reaches the source failure panel
  after the same 30 second window as Plex, and hls.js fatal errors use source
  neutral copy. The real Plex transcode panel keeps its Plex wording.
- The P-Stream loopback proxy stays up for the whole playback session. Its
  shutdown sender was dropped as soon as the server started, so the graceful
  shutdown signal resolved at once and the loopback port closed before the first
  playlist or caption request. Proxied HLS rows failed the playlist probe and
  caption fetches failed silently, which is why a row promising subtitles showed
  "No subtitles for this source." The sender now lives as long as the proxy. A
  mock-proxy test proves the full chain: a signed youplex-shaped playlist and its
  variant, segment and caption URLs rewrite to loopback URLs, a GET reaches the
  mock with the complete nested query target intact, the stored referer arrives
  upstream on every fetch, and a proxied SRT comes back as WebVTT. Caption fetches
  now run in parallel with `Promise.allSettled` and the CC control shows honest
  loading and failed states while its menu lists the promised rows.
- P-Stream HLS rows now route through the loopback proxy. The youplex pack sets
  a referer header on HLS rows, so the row needs the proxy and the playlist and
  its segments are rewritten server-side where CORS does not apply. MP4 rows
  stay headerless and direct.
- A P-Stream failure no longer opens the Plex transcode panel. The initial open
  and a row that fails through the shared HLS path now open a generic source
  error panel with the source label, "This stream did not start", the typed
  reason, Try again and Back to item. Real Plex transcode failures keep their
  own panel.
- P-Stream picker rows carry only per-row facts: kind, direct or via proxy, and
  a subtitles badge when that row has captions. The pack capability badges no
  longer read as facts about a row. The secondary line names the package only,
  so the fast provider pack no longer renders an Aether suffix.
- The CC button stays visible when a source has no captions. It is disabled with
  "No subtitles for this source." as its title and aria-disabled value, and C
  announces the same line. This reverses the design doc's hidden button rule.
- The player's shared HLS failure strings no longer name Plex. A P-Stream HLS
  row that returns no playlist now says so without pointing at another source.
- Offer tiles show a monogram when a provider logo fails to load. The name line
  below stays the only place that prints the full provider name.
- The Home source strip and the Settings source rows hid their own logos on
  hover. The resting pill inverts every provider mark to white so it reads on
  the dark tile, but hover swapped to the logo's original colours while the
  tile only moved from `#171209` to `#1e1710`, so a dark original such as
  Apple TV+ all but disappeared. Hover and keyboard focus now lift the pill
  onto a light `#f7efe3` tile, which is what the original colours need.
- One `--pill-ink` variable now drives the pill label, the icon and the SUB
  badge, so the text follows the tile instead of staying cream on cream. The
  selected pill keeps its dark raised tile and white mark, and goes light only
  while it is hovered or focused. The Manage pill no longer forces cream text
  on hover.
- The Detail "Where to watch" tiles had the same problem without a hover to
  blame for it: they kept original logo colours on a dark tile permanently, so
  Apple TV+ was invisible and HBO's wordmark barely showed. They now invert to
  white at rest like the source strip, and lift onto a light tile on hover and
  keyboard focus to reveal the original colours. The best tile keeps its ember
  border, in the deeper tone that reads on cream, and the external-link icon
  follows the tile.
- Fork registry import found no usable host for any entry in a real provider
  bundle, so every source came back `Needs review: missing hosts` and nothing
  from the registry was installable. Providers declare no `hosts` field; the
  origin lives in a module level binding such as `const baseUrl$c =
  "https://api.whvx.net"` that the block only mentions by identifier. The
  importer now reads those bindings once per bundle and grants a block the
  origins of the identifiers it references, after the hosts it declared and
  before any origin written inside it. Nothing outside those tiers is granted
  and every result still reaches the permission sheet.
- Against the published `@movie-web/providers@2.4.13` this takes installable
  entries from 0 of 22 to 10 of 22 and drops from 44 to 34. The remaining 12
  either derive their URL from a value handed to them at runtime, so they have
  no host of their own, or are marked `disabled` upstream.
- Generated bridge code is unchanged and is still a starting point rather than
  a working port: it scans an origin page for media links and does not search
  by title, use `tmdbId` or define `pstream.embed`. Recorded in
  `docs/EXTENSION-API.md` 10.2 and 10.3.

### Verified

- `cargo fmt --check`, `cargo clippy --all-targets -- -D warnings`, `cargo test`
  (375 passed, 1 ignored live TMDB smoke test), `pnpm check` (0 errors, 0
  warnings) and `pnpm build` on the release commit.
- Signed NSIS build at 0.126.0: `Marquee_0.126.0_x64-setup.exe` (8,179,344
  bytes), its `.sig` whose trusted comment carries `version:0.126.0`,
  `latest.json` without a BOM whose signature matches the `.sig`, and
  `Marquee_0.126.0_x64-portable.zip`.
- Published to the public `graynb25/marquee-releases` repository as release
  `v0.126.0` with the installer, signature, portable zip, manifest and
  `SHA256SUMS.txt`. Anonymous checks with no token: the feed URL returns 200
  with version 0.126.0, and the installer and portable zip download and match
  their SHA-256 hashes.

## 0.106.0 - 2026-11-23

### Added

- Stremio addon adapter, UI slice and playback through Rust with an opener
  handoff. Catalogue-only addons work with a meta fallback.
- P-Stream style runner: `pstream.resolve` on `apiVersion 1.1`, Rust row
  validation, `extension_plan` and `extension_progress`, and a loopback proxy
  that carries stream headers and turns captions into WebVTT.
- P-Stream playback UI: a source block on the title detail with per-stream
  Play, quality and proxy tags, and the player branch that resolves a pending
  selection.
- Aether pack import: a pasted public HTTPS pack URL or a pack `.json` file,
  mapped one entry per disabled community `pstream` package with the entry
  hosts as `mediaOrigins`.
- Fork registry import from a `providers` `all.ts` or an npm `providers`
  bundle, generating installable bridge code from `makeSourcerer` and
  `makeEmbed` blocks when hosts exist, and a needs-review note when they do not.
- CloudStream `plugins.json` import mapping through the same path.

### Added in this change

- `pstream.embed`, the optional second stage that turns an embed link from
  `pstream.resolve` into playable streams. A source that only finds an embed
  page could not play in Marquee before this; it could only hand off to the
  browser.
- `extension_plan` takes `embedIndex`. The page sends an index and Rust reads
  the link from its own resolve output, so no URL crosses from the WebView.
  `extension_run` refuses `pstream.embed`.
- `extension_list` reports `embedResolver` per package, so the source picker
  can say whether a link will play before you press Play.
- Source rows for a link-only package now offer Play alongside Open link when
  the package defines `pstream.embed`.
- `docs/EXTENSION-API.md` section 10.2, the source contract: every field a pack
  entry needs, the code it must define, the two paths that play, and what is
  dropped by design.
- Committed `extensions/embed-aether-pack.json`, a working example of the
  link-then-stream path with public-domain hosts only.

### Fixed

- `docs/DECISIONS.md` D-11 and the non-negotiable boundaries said Stremio,
  P-Stream and Aether compatibility was rejected, while the build shipped it.
  The decision now records the supported shape: user-installed packs, no
  bundled list, no hardcoded host, no torrent, no DRM, no paid-service host.
- `ARCHITECTURE.md` listed scrapers and arbitrary stream resolvers as
  unsupported and did not name the new `ext` modules. Both corrected.

### Verified

- `cargo fmt --check`, `cargo clippy --all-targets -- -D warnings`,
  `cargo test` (347 passed, 1 ignored live TMDB smoke test), `pnpm check`
  (0 errors, 0 warnings) and `pnpm build`.
- New tests cover the `pstream.embed` operation and its capability, the resolve
  deadline, a full two-stage resolve then embed run, the public HTTPS rule on
  an embed link, `embedResolver` reporting, the bounded `embedIndex` input, and
  both committed packs parsing and mapping to a valid manifest.
- Browser preview at 1440 by 900: Home, the Extensions page with its pack
  import, and a title detail with the P-Stream and Aether block render with 0
  console errors. The Extensions page also renders at 1100 by 720 with no
  horizontal overflow. Captures under `C:\Users\bbush\AppData\Local\Temp\opencode\`:
  `src-home-1440x900.png`, `src-extensions-1440x900.png`,
  `src-detail-1440x900.png`, `src-extensions-1100x720.png`.
- The P-Stream block is desktop only, so the preview shows its desktop-only
  note. The Play path through `pstream.embed` runs in the desktop app and is
  covered by the Rust tests, not by the preview.

### Verified in the desktop app

`pnpm tauri dev` built and launched against live data (`demo_mode=false`,
schema 7, TMDB key present). The WebView was driven over CDP so the real UI and
the real Rust commands were exercised, not a mock:

- `aether_pack_import` on `extensions/embed-aether-pack.json` returned
  `installed: ["app.marquee.aether-embed-sample"]`, `dropped: 0`, no warnings.
- `extension_list` reported the row as `trust: community`,
  `apiVersion: 1.1`, `capabilities: ["pstream"]`,
  **`embedResolver: true`** and `legalKind: third-party-explicit`.
- The Extensions page showed the row and no console errors.
- On `#/detail/tmdb:movie:1726` the source block read
  `0 streams · 0 via proxy · 0 with subtitles · 1 source link`, then
  **`1 of 1 source link plays in Marquee`**, with a Play button labelled
  `Two-stage embed sample · Aether` and `Plays in Marquee`.
- Pressing Play routed to `#/watch/tmdb%3Amovie%3A1726`. The video reached
  `readyState 4`, `paused: false`, `error: null`, `currentTime` advanced from
  0.55 s to 5.57 s across five seconds, `duration` 5717 s, and `currentSrc`
  was the archive.org Night of the Living Dead MP4 returned by `pstream.embed`.
- The player header read `app.marquee.aether-embed-sample · 2008 · MP4`.
- 0 console errors across the whole run.

That is the complete chain: pack import, `embedResolver` reporting, the new
Play action, `extension_plan` with `embedIndex`, Rust reading the link from its
own resolve output, `pstream.embed` returning the file, and playback advancing
in the Ember player.

### Not done

- The `needsProxy` flag only reflects stream headers today. Upstream also
  proxies a stream that lacks `cors-allowed`. Until that widens, a source whose
  streams carry no CORS flag should set a harmless header so the row routes
  through the loopback proxy. Recorded in `docs/EXTENSION-API.md` 10.3.
- The fork importer reads `makeSourcerer` and `makeEmbed` blocks as text and
  writes generic bridge code. It does not translate `playlist`, `qualities` or
  `flags`. Such a row is marked `Generated bridge code. Review hosts before
  enabling.` and is a starting point, not a working port.

### Commit trail

The 14 commits from the 0.91.0 release to this release, oldest first. The
release commit adds this section and the version and README changes.

- `a8452f0` Add Stremio addon adapter backend slice
- `fe5bcea` Add Stremio addon UI slice
- `e6437db` Wire Stremio playback through Rust with opener handoff
- `deca96b` Add P-Stream style runner backend slice 1
- `d6a7581` Add P-Stream playback UI and proxy plan
- `2f49cbe` Add Aether pack import with pstream runner reuse
- `2a045f6` Allow catalog only Stremio addons with meta fallback
- `6a768d8` feat: add fork registry import from providers all.ts
- `577de7a` feat: handle providers-api fallback in fork importer
- `99734fc` fix: handle npm pinned fallback and bundled maker parsing in fork importer
- `9d35433` Generate installable bridge code from npm maker blocks in fork importer
- `ecf0481` Add CloudStream plugins.json import mapping
- `79eb9bf` feat: resolve pstream embed links in Marquee
- `bf1d55b` docs: record the source contract and correct the Aether decisions

## 0.91.0 - 2026-11-21

### Added

- Plex image subtitle tracks (PGS, VOBSUB and DVD subtitles) travel in direct
  and HLS plans as burn-in entries with no fetchable URL. Text subtitle behavior
  is unchanged.
- Selecting an image track re-plans the item as a Plex HLS transcode at the
  current position with `subtitles=burn` and `subtitleStreamID=<id>`. Selecting
  Off or a text track clears the burn decision and reloads the normal plan at
  the same position.
- The player menu labels image tracks as Burn-in and never attaches them as
  `<track>` elements. Progress, keyboard controls, timeline and stop survive a
  re-plan.
- The proxy validates burn and none subtitle decisions and forwards the active
  `X-Plex-Session-Identifier`, so a burn-in decision does not leak into a later
  normal transcode.

### Verified

- Real Plex 1.43.5 direct MP4 test: normal direct play, then Burn-in started HLS
  with `subtitles=burn&subtitleStreamID=14&offset=3`. The burned text was
  visible, the menu marked the image track active, keyboard seek still worked,
  a text track re-planned back to direct play with 5 WebVTT cues, and Off
  returned to direct play at the same position.
- Real Plex 1.43.5 HLS MKV test: selecting Burn-in stopped the old session and
  started a new one with `subtitles=burn&subtitleStreamID=9&offset=3`. The image
  subtitle was visible. Off started a normal HLS session at the current position
  with `subtitles=none` and no burned subtitle. Timeline, stopped and scrobble
  still reported.
- The real Plex token was not present in the SQLite database, app log or Plex
  log. Plans and proxy URLs contain only the random proxy path and transcode
  session.

### Deferred

- Jellyfin image subtitle burn-in, Plex next-up, a real in-app Plex sign-in
  completion, an XML-only Plex server, Jellyfin transcoding and libmpv.

### Commit trail

- `630be95` feat: add Plex image subtitle burn-in

The release commit adds this section and the version and README changes.

## 0.89.0 - 2026-11-21

### Added

- Plex short-code sign-in in Settings. The app shows a 4 character code, opens
  plex.tv/link, polls for up to five minutes, reads the owned server resources
  and connects the chosen server. The account token stays in Rust and only the
  server access token is stored in Windows Credential Manager.
- The sign-in panel has its own LAN grant. An HTTPS local connection is
  preferred; a private HTTP connection needs the grant.

### Fixed

- A Plex transcode that returns a playlist but no playable segment now shows the
  existing "This file needs transcoding" fallback after 30 seconds instead of
  leaving the player at 0:00 forever.

### Verified

- With the transcode test file hidden, the player showed the fallback and the
  Open in Plex action with no console errors. After restoring the file and
  rescanning the Plex library, the same item played again.
- Plex sign-in auth client tests cover PIN start, pending poll, token parsing,
  owned resource filtering, connection preference, private HTTP grant and token
  redaction. The Settings panel displayed a real code and waited for the link;
  a real in-app linked completion is still pending.

### Deferred

- Plex image subtitles and burn-in, Plex next-up, a real in-app sign-in
  completion, an XML-only Plex server, Jellyfin transcoding and libmpv.

### Commit trail

- `304691f` feat: add Plex short-code sign-in
- `c31fca1` fix: show a fallback when a Plex transcode stalls

The release commit adds this section and the version and README changes.

## 0.86.0 - 2026-11-21

### Added

- Plex text subtitle tracks on direct play and HLS. Text streams (`streamType=3`)
  from the selected part travel in the plan with a stable id, language and
  display label. Image codecs such as PGS and VOBSUB are skipped.
- The loopback proxy accepts `/library/streams/<id>`, sends `X-Plex-Token` only
  in the header and converts SRT to WebVTT as `text/vtt`. The player fetches the
  proxied VTT into a same-origin blob track, because the WebView rejects a
  direct cross-origin track URL.
- The player subtitle menu selects tracks by id, so multiple tracks can share a
  language. Cues render above the control bar with Ember styling.
- Plex search from the Plex page. `/hubs/search` results are flattened across
  movie, show, season and episode hubs, duplicate rating keys are dropped, and
  the flat list pages locally with a 100 title cap.

### Verified

- Real Plex Media Server 1.43.5: both generated movies show the English track on
  direct MP4 and MKV/MPEG-2 HLS playback, three cues load, Off disables it, and
  the proxy requests carry no token in the URL.
- Real Plex search for "Marquee" returned both test movies. Clear restored the
  library and a no-match query showed the empty state.
- Real HLS resume with a saved 20 second position sent `offset=20` in the
  transcode start and started at 20.25 seconds.
- Plex returns one variant for the current universal transcode query, so an
  hls.js level picker has nothing to select.

### Deferred

- Plex image subtitles and burn-in, Plex PIN/JWT sign-in, a real failed
  transcode start, an XML-only Plex server, Jellyfin transcoding and libmpv.

### Commit trail

- `3c7cbea` feat: play Plex text subtitles
- `99e90f6` feat: search the Plex library

The release commit adds this section and the version and README changes.

## 0.83.0 - 2026-11-21

### Fixed

- Plex JSON names item arrays `Metadata`. The client only looked for `Video` and
  `Directory`, so a real Plex server reported the correct section count but
  showed an empty library. Section items, item metadata, children, all leaves
  and playback metadata now accept `Video`, `Directory` and `Metadata`.
- The Plex client fixtures now use the real `Metadata` JSON shape.

### Verified

- A local Plex Media Server 1.43.5 on Windows, claimed as Marquee Test Server,
  with two generated 45 second test clips under `D:\Data\Dev\PlexTest\Movies`.
- Connection with a server token and an explicit LAN grant.
- Movie library browse lists both items.
- Direct play: MP4/H.264/AAC through the loopback proxy, 720p, timeline reports,
  stop at 22 seconds and a saved local position.
- HLS transcode: MKV/MPEG-2/AC3, `start.m3u8`, the child playlist, 16 TS
  segments, hls.js playback, timeline reports, stop on back, completion at
  45/45 and a Plex scrobble. The Plex transcode session ends when playback
  stops.
- The Plex token stays in Windows Credential Manager and the header. No token
  appears in a plan, a proxy URL or a log line.

### Deferred

- hls.js level selection, Plex subtitle tracks and burn-in, Plex PIN/JWT sign-in
  and Plex search.

### Commit trail

- `37443a9` fix: read Plex JSON metadata items

The release commit adds this section and the version and README changes.

## 0.81.0 - 2026-11-21

### Added

- Plex universal HLS transcoding for movies and episodes outside the direct-play
  matrix. The plan uses `/video/:/transcode/universal/start.m3u8` with the item
  metadata path, `mediaIndex=0`, `partIndex=0`, `protocol=hls`, `directPlay=0`,
  `directStream=1`, `fastSeek=1`, `copyts=1`, a random 32 hex session and the
  resume offset. The command preflights the start playlist before returning the
  plan.
- The Ember player attaches hls.js for `kind: "hls"` plans, probes the proxied
  playlist, keeps the shared controls, resume note and progress reporting, and
  shows one Transcoded quality option. End, back, unmount and a failed start
  stop the Plex transcode.
- The loopback proxy forwards the start, child playlists, segments and stop for
  one registered transcode session per Plex server. Playlist bodies are
  buffered and rewritten so the WebView only ever loads proxy URLs.
- hls.js is loaded on demand. Startup keeps the 430 kB main bundle, and the
  597 kB player chunk loads only when a Plex transcode plays.

### Security

- The Plex token stays in the Rust proxy and is sent only as `X-Plex-Token`.
  It is never in a plan, playlist, segment URL or the WebView.
- Playlists accept only same-origin absolute URLs, relative URLs and the
  registered session. Foreign hosts, another session and path escapes fail with
  502, and a token query value is removed.
- Playlists are capped at 4 MiB, segments accept only `m3u8`, `ts`, `m4s`, `mp4`
  and `vtt`, and segments keep Range and 206 forwarding.

### Deferred

- hls.js level selection, Plex subtitle burn-in, Jellyfin transcoding, libmpv,
  Plex PIN/JWT sign-in and Plex search.

### Commit trail

- `7a5406b` feat: add Plex HLS transcode plans and proxy
- `04bba19` feat: play Plex HLS transcodes in the Ember player
- `cc3050f` docs: record Plex HLS transcoding
- `179c245` perf: load hls.js only for Plex transcodes

The release commit adds this section and the version and README changes.

## 0.76.0 - 2026-11-21

### Added

- Plex movie and episode direct playback in the existing Ember player. MP4,
  M4V and WebM with H.264 or VP9 video and AAC or Opus audio are selected from
  the first compatible Media/Part.
- Plex parts stream through the loopback proxy with `X-Plex-Token` and Range
  support. The token never enters the plan, the stream URL or the WebView.
- Resume uses the newer of Plex `viewOffset` and the local `media_playback`
  position. Completed rows start from zero.
- Play and Resume on Plex movie and episode detail, with one Source quality
  option and the shared player controls, subtitles state and keyboard map.
- Plex progress writes local position first, then `/:/timeline` with ratingKey,
  state and millisecond time and duration. A completed stop calls `/:/scrobble`
  with the library identifier.
- Incompatible files show a clear "This file needs transcoding" panel with a
  token-free Open in Plex web action.

### Security

- Plex media paths are narrow to the stored server and accept only `library/parts`
  part paths. Foreign hosts, path escapes, unsupported methods and unsafe part
  paths are rejected.
- Plex tokens stay in Windows Credential Manager and are sent only as
  `X-Plex-Token`. Error messages and web links never echo the token.
- Plex viewOffset, local resume and completion rules are covered by tests.

### Deferred

- Plex transcoding, HLS, libmpv, search, PIN/JWT sign-in, next-up and Plex
  image caching. Plex direct play is the only Plex playback path in this build.

### Commit trail

- `7ff2c5d` feat: add Plex direct playback plan and progress
- `1bbb62d` feat: enable Plex playback in the Ember player
- `1e16688` docs: record Plex direct playback and progress

The release commit adds this section and the version and README changes.

## 0.72.0 - 2026-11-21

### Fixed

- The sidebar My List count no longer shows the six demo titles when the app is
  in live mode. The count stays at zero until bootstrap and the live library
  state are ready, then reflects the SQLite library.
- The live library now loads at startup instead of waiting for the My List page,
  so the sidebar count and My List pills are consistent from the first paint.
- Switching between demo and live modes now clears the right bookmarks, keeps
  demo mode's six sample titles, and ignores stale in-flight library responses.
- Demo mode still shows its six sample titles.

### Commit trail

- `cbafe01` fix: keep My List count aligned with live library

The release commit adds this section and the version and README changes.

## 0.70.0 - 2026-11-21

### Added

- Plex connection with a server URL and a pasted Plex token. The token is
  validated, stored in Windows Credential Manager under `plex:<serverId>` and
  sent only as `X-Plex-Token`.
- Plex movie and show sections, poster grids, movie detail, and show seasons and
  episodes. Plex rating keys stay TEXT.
- Plex artwork through the loopback proxy with a narrow image path and no token
  in the URL.
- Plex CONNECTED and SETUP NEEDED states in Sources and Settings, with server
  name, version, last seen and section counts.
- Schema version 6: `media_servers` accepts `kind` `plex`, Plex section counts
  are stored, `media_items.library_type` is added, and existing Jellyfin rows
  are preserved.
- Plex setup, library, empty and detail previews at 1440 by 900 and 1100 by 720.

### Security

- Plex tokens stay in Windows Credential Manager and never enter SQLite, a URL,
  a log line or an error. The token is trimmed and bounded.
- A private Plex LAN address requires the same explicit grant as Jellyfin.
  Credentials, query strings and fragments in the server URL are rejected.
- The proxy selects `X-Emby-Token` or `X-Plex-Token` per media-server kind and
  accepts only the narrow Plex image path. Plex redirects and server errors are
  typed and never echo a body.
- Plex server and item cache failures are shown; they are not hidden as live
  data.

### Deferred

- Plex playback, progress, search, next-up, transcoding, image caching and the
  PIN/JWT account flow. Plex detail disables Play with "Playback arrives with
  the Plex player."

### Commit trail

- `6239236` feat: add Plex server connect and library browsing
- `3e83e03` feat: add Plex settings and library pages
- `9c6e27c` docs: record Plex browsing and deferred playback

The release commit adds this section and the version and README changes.

## 0.66.0 - 2026-11-21

### Added

- A disk cache for TMDB posters, backdrops, stills, hero logos and provider
  marks. JPEG, PNG and WebP decode, optional width resizing keeps alpha, and
  output is lossless WebP.
- The cache is served through the Tauri asset protocol, scoped only to
  `$APPDATA/image-cache/**` and converted with `convertFileSrc`.
- A 512 MB cap, 30 day unused expiry, prune on startup and after writes, a 15
  second timeout, a 10 MB source cap and a strict `https://image.tmdb.org/t/p/`
  allowlist.
- A frontend image helper with in-flight dedupe, a session URL cache and a CDN
  fallback. The browser preview keeps direct TMDB URLs.
- Settings About reports cached files, MB used of 512 MB and the oldest entry.

### Security

- The asset scope is limited to the image cache directory, not the app data
  folder. The WebView never supplies a cache path and no partial file remains
  after a failed fetch.
- Jellyfin proxy images stay on the authenticated proxy. They are not written to
  the TMDB cache.

### Verified

- The desktop asset URL loaded a cached 342 by 513 WebP in the running app, not
  only in the browser preview.
- Settings reported 11 entries and 774 KB used after the Home load.

### Commit trail

- `cf975f5` feat: add disk image cache for TMDB artwork
- `91a8ece` feat: serve cached TMDB artwork in the UI
- `93beac0` docs: record the image cache and its limits

The release commit adds this section and the version and README changes.

## 0.62.0 - 2026-11-21

### Added

- `.mqx` sideload end to end: native file picker, in-memory inspection, a five
  minute one-time token, explicit consent, install and same-id update.
- Permission sheet with trust, capabilities, legal kind, hosts, media origins,
  storage, code size, code hash and an update diff that calls out added hosts,
  origins and capabilities.
- Community extension rows with enable/disable, health, catalog test, logs and
  remove. Installed code runs through the same QuickJS sandbox as the built-in
  package.
- A committed unsigned community sample at `extensions/community-sample.mqx`.
- Built-in package IDs cannot be installed over or removed.

### Security

- Inspect never runs package code. Install only reads the pending bytes from the
  one-time token and re-validates the package.
- Archive and code caps, manifest and legal-kind validation, storage-preserving
  updates and explicit consent remain enforced in Rust.
- Paths and tokens stay out of errors and logs.

### Fixed

- Include added media origins in the update diff.
- Keep the browser preview permission copy honest about a real desktop install.

### Documentation

- Extension API, IPC contract, implementation status and parking lot updated for
  the sideload flow.

### Commit trail

- `61c29cf` feat: add community extension sample package
- `3566fa7` feat: add .mqx inspect and install backend
- `8d7ff02` feat: add extension permission sheet and install controls
- `850eabf` docs: record extension sideload flow
- `932ad5f` fix: include added media origins in extension update diff
- `ba0d53c` fix: keep preview permission copy honest

The release commit adds this section, the version bump and the README and
architecture updates.

## 0.55.0 - 2026-11-21

### Added

- Tauri 2, Rust, Svelte 5, TypeScript, Vite and Tailwind CSS foundation.
- Ember Cinema design tokens, bundled Fraunces and Inter, inline icon set,
  custom Windows titlebar and the cinematic Home hero.
- Shared catalogue, router, demo state, poster cards, rails, service strip,
  command palette and first-run experience.
- Home, Movies, Shows, Anime, My List, History, Calendar, Search, Settings,
  Help, detail and player screens.
- TMDB client with rustls, ETag cache, stale fallback, 429 retry hints, region,
  discover, search, movie and TV detail, seasons, credits, videos, external ids,
  recommendations and watch-provider normalization.
- SQLite schema with WAL, migrations, settings, catalogue, offers, library,
  progress, history, media servers, playback and extension tables.
- Windows Credential Manager wrapper for the TMDB key and Jellyfin tokens.
- Local library, progress, completion rules, append-only history and Continue
  Watching dedupe.
- Typed IPC contract, command envelope, diagnostics ids and a frontend API
  wrapper with browser and missing-key demo fallback.
- Live bootstrap with region, sources, key presence, onboarding and demo state.
- Real Home, Search and Detail data with loading, empty, error, offline and
  stale states.
- Provider link registry and allowlisted official handoff for Netflix, Prime
  Video, Disney+, Max, Hulu, Paramount+, Apple TV+, Peacock and Crunchyroll.
- Browse with service, genre, year, sort and region filters.
- Dedicated Continue list and Calendar with next-up, seven day chips, local
  dates and a Beyond this week group.
- Full-window HTML5 player for legal sources, with resume, play/pause, 10 and
  60 second seeks, scrub, volume, mute, fullscreen, picture in picture,
  subtitles, keyboard controls, buffering, error and ended states.
- Night of the Living Dead (1968) from the Internet Archive as the built-in
  public-domain film, with license notes and progress tracking.
- Jellyfin connection, authentication, library browsing, item detail, episodes
  and source state.
- Jellyfin direct playback through a 127.0.0.1 proxy with authenticated images,
  Range requests, resume, local persistence and Jellyfin progress reporting.
- Clear `JELLYFIN_TRANSCODE_REQUIRED` handoff for unsupported Jellyfin sources.
- Player quality variants, a quality popover, position-preserving switches,
  Q cycling and a persisted default-quality setting.
- Color-coded star rating badges on cards, hero and detail. Green 8.0+, yellow
  7.0+, orange 6.0+, red below 6.0 and NR for no score.
- QuickJS extension foundation with a frozen bridge, host allowlist, deadlines,
  memory cap, DPAPI storage, logs and result validation.
- Built-in Public Domain extension with three legal items, metadata, health
  check and stream resolution.
- Extensions page with trust, capabilities, health, test catalog and logs.

### Fixed

- Scope title offers to the selected region.
- Preserve detail metadata across list refreshes.
- Open the availability block from Where to watch.
- Fall back to the TMDB watch page when no provider link exists.
- Make provider marks readable in Settings with white logos on subtle tiles.
- Keep the player position through quality switches.
- Harden the mock Jellyfin server and the direct-play checks.

### Changed

- Share the custom window controls between shell and player.
- Keep Jellyfin state in the media-server tables.
- Move Browse, Calendar, tracking and settings onto the Rust commands.
- Replace visible TMDB rating text with the color-coded star badge while keeping
  attribution in the tooltip and footer.
- Add the single-source version flow and build-time version check.

### Security

- Tokens stay in Windows Credential Manager, never in SQLite, URLs or logs.
- Loopback Jellyfin proxy rejects bad tokens, foreign hosts, path escapes,
  methods other than GET and HEAD and cross-origin redirects.
- Official handoff rejects non-HTTPS URLs, userinfo, private hosts and
  non-default ports.
- Extension packages are validated for manifest shape, zip safety, capabilities,
  host allowlists and legal source kinds.
- No paid-service playback, DRM bypass, scraping, torrents or public registry.

### Documentation and repository

- Research, product plan, decisions, IPC contract, implementation status,
  parking lot and design directions.
- Ember mockups, Claude design critique and v2 changes.
- Reference screenshots for Home, Browse, Calendar, Detail, My List, History,
  Settings, player, Jellyfin and Extensions.
- MIT license, contribution guide, security policy, privacy policy, code of
  conduct, architecture, editor config and this changelog.
- `VERSION` plus sync and bump scripts, tied to the interface and the commit
  count.

### Commit trail

The first 54 commits, oldest first. The release commit adds this file and the
version and governance files described above.

- `ca3ba31` chore: initialize repository
- `6a30b91` chore: scaffold Tauri, Vite and Svelte foundations
- `c01291b` feat: add demo catalogue, router and typed app state
- `7b412d1` feat: add Ember design primitives and media cards
- `f92001d` feat: add custom window shell and search palette
- `ec6454d` feat: add Home, hero and detail screens
- `bfe45aa` feat: add library, search, settings and help screens
- `0299c17` feat: wire the route shell and app entry
- `74400d1` docs: add implementation status and reference screenshots
- `2f89020` docs: add research, plan and design references
- `725cf4d` feat: add rust data layer and tmdb read path
- `b0131f3` feat: add typed frontend api with demo fallback
- `ff68578` docs: document the v1 ipc contract
- `027b697` docs: update implementation status for the data slice
- `f24d831` fix: scope title offers to the selected region
- `4d65095` fix: preserve detail metadata across list refreshes
- `294e396` docs: park the build for tomorrow
- `8926b36` feat: load runtime settings and TMDB key state
- `cd56173` feat: drive home and browse from catalogue data
- `e9619c4` feat: debounce live catalogue search
- `63aded9` feat: load title and season detail from commands
- `5384c78` feat: persist library progress and history
- `c21e0e5` docs: record the UI integration slice
- `800d587` feat: add provider link registry and opener
- `91e76d9` feat: make availability and continue actions honest
- `fe1637a` docs: record the offer handoff slice
- `272f4bb` fix: open the availability block from where to watch
- `44734d3` fix: fall back to the tmdb watch page
- `d3a1bd1` feat: add browse, continue and calendar commands
- `64e053c` feat: wire browse filters and the continue list
- `4c1d272` feat: add the calendar screen
- `ab56f8c` docs: record the discovery and calendar slice
- `5d17033` feat: add the built-in playback allowlist
- `4da7ae7` refactor: share the custom window controls
- `e16b1fa` feat: add the full-window html5 player
- `3c75112` feat: surface the public-domain film in the shelf
- `8886b86` docs: record the player slice
- `6f65daa` feat: add the Jellyfin connection and library backend
- `43161cd` test: harden the mock Jellyfin server
- `129e33e` feat: browse Jellyfin libraries in the app
- `11715a1` docs: record the Jellyfin browsing slice
- `aa32b95` refactor: keep Jellyfin state in media servers
- `d7d4386` feat: play Jellyfin direct streams through a loopback proxy
- `55a114b` feat: surface Jellyfin play, proxy art and progress in the UI
- `04166a1` docs: record the Jellyfin playback slice
- `1ba1e06` docs: refresh README for the current build
- `5e65650` fix: make provider marks readable in settings
- `2222d2c` feat: add playback quality variants and settings
- `931ae55` feat: add player quality menu and default quality
- `19a05a1` docs: record playback quality selection
- `4bc0eca` feat: add color-coded star rating badges
- `6c60c20` feat: add QuickJS extension host and built-in sample
- `106407a` feat: add the Extensions page and preview sample
- `cb6c811` docs: record the extension host and API
