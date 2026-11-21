# Marquee — Product and Technical Plan

Status: draft for review, 2026-11-20. **Marquee is a provisional working title**; a trademark check is an open question. This document is the engineering and product contract. The visual contract is `docs/design/DESIGN-DIRECTIONS.md` (Ember Cinema). Research and source notes are in `docs/RESEARCH.md`. Decisions and open questions are in `docs/DECISIONS.md`.

---

## 0. Summary

Marquee is a Windows-first desktop app to discover, watch and track movies, series and anime across the services people already pay for, plus the libraries they own. It is a **cinematic front door and a local-first tracker**, not a pirate streaming client. It deep-links to Netflix, Hulu, Disney+, Prime Video, HBO Max, Paramount+, Peacock, Apple TV+, Crunchyroll and similar services at the title; it tracks progress locally and syncs to Trakt, AniList, Jellyfin and Plex; it plays legal sources — the user's Jellyfin/Plex library, local files, public-domain catalogs such as the Internet Archive, and official free services through their own players.

The app is built with Tauri 2, Rust, Svelte 5 Runes, TypeScript, Vite and Tailwind 4, with SQLite WAL, the Windows keyring, a disk image cache, background jobs, a typed IPC bridge, an offline-first sync queue, and a QuickJS provider extension host modeled on Kaminari but narrowed to this domain.

v1 ships beautiful and honest: a warm Ember Cinema interface, a real service rail, Continue Watching that resumes, a title page that answers "where can I watch this?", an anime experience that respects AniList numbering, Jellyfin/Plex playback, public-domain playback, Trakt/AniList sync, and a safe sideloaded extension path.

---

## 1. Product requirements

### 1.1 Problem

People watch across five to ten services. Finding a title means checking JustWatch, then each service, then remembering where they stopped. Tracking is split between Netflix's own resume row, Trakt, AniList, Letterboxd and a notes app. Existing aggregators either stop at availability (JustWatch), are mobile-first and cluttered (watched.cx), or drift into unlicensed playback. There is room for a desktop-native, local-first app that is excellent at **discovery, availability and resume**, and honest about playback.

### 1.2 Audience

- **Primary:** a Windows user with 3–8 streaming subscriptions, a Jellyfin or Plex server, and an interest in anime. They care about a beautiful library, accurate availability, and not losing their place.
- **Secondary:** a physical-media or public-domain collector who wants one library across services and local files.
- **Tertiary:** a developer who writes a provider extension for a legal catalog, a media server, or a niche source.

Not for: users looking for free access to paid content, DRM circumvention, torrents, or a Kodi-style anything-goes addon system.

### 1.3 Jobs to be done

1. "What should I watch tonight on the services I already have?"
2. "Where can I watch this title in my region, and is it included, rent, buy or free?"
3. "Resume the exact episode and position I stopped at, on any screen."
4. "Keep one watch history across Netflix, Jellyfin, Trakt and AniList without double-counting."
5. "Track anime without TMDB's season numbering breaking my progress."
6. "See what is coming this week from my library and what is leaving my services."
7. "Play my own files and public-domain films in a beautiful player."
8. "Add a legal source I trust without giving it my whole machine."

### 1.4 Product principles

1. **Resume first.** Continue Watching is the highest-value row and is never buried.
2. **Where to watch is a first-class answer.** Offer type, region, provider and price are visible without a hunt.
3. **Never fake playback.** If Marquee cannot legally play it, the action says "Open in …", not "Play".
4. **Local-first.** The database is the source of truth; the network is enrichment. Every screen works offline with cached data.
5. **One identity per title.** External IDs and explicit links, not title matching. No duplicate Continue cards.
6. **Quiet tracking.** One tap to mark watched, optimistic writes, a visible sync state, no ceremony.
7. **Desktop-native.** Keyboard-first, dense but calm, real window chrome, 60fps rails, no mobile layout stretched to 1440px.
8. **Honest limits.** Stale data is labeled; missing data is explained; errors name the next step.
9. **Beautiful is a requirement.** The first paint is the product. Ember Cinema is the visual contract.
10. **No surveillance.** No telemetry by default; tokens in the OS keyring; diagnostics are local and redacted.

### 1.5 v1 scope (P0)

- Onboarding: region, services, optional Trakt/AniList, optional Jellyfin/Plex, privacy/auto-track choice.
- Home: hero, service rail, Continue Watching, trending, top 10, new/leaving (library-aware), anime, from your servers, public domain.
- Browse: Movies, Shows, Anime with filters, sort, region, service filter.
- Search: full page + `Ctrl K` palette, local FTS + remote TMDB/AniList, recent searches.
- Title detail: movie, series, anime; seasons/episodes; cast; trailers; external IDs; where to watch; library/progress actions.
- Library: statuses, filters, sort, progress, ratings, notes; continue and history.
- Calendar: next episodes from AniList/TMDB for library titles; local timezone; 7-day + beyond.
- Availability: TMDB provider data, region, offer type, deep links, JustWatch attribution; stale labeling.
- Playback: Jellyfin, Plex, Internet Archive public-domain, local files; libmpv; resume; subtitles; next episode.
- Tracking: local progress/history, completion rules, Trakt sync (device OAuth, scrobble, watchlist/history), AniList sync for anime.
- Extensions: sideloaded `.mqx` QuickJS provider with catalog/metadata/availability/stream, permission sheet, logs, remove; built-in Internet Archive sample; no public registry.
- Settings: general, appearance, playback, sources, accounts, privacy, advanced, about; backup/restore; diagnostics export.
- Windows: frameless window, custom titlebar, single instance, deep links, updater, taskbar progress, high-DPI.

### 1.6 Explicit non-goals for v1

- No paid-service playback, embedding, DRM bypass, stream resolver, torrent, IPTV, or credential sharing.
- No Netflix/Hulu/Disney+ catalog scraping.
- No mobile, TV, macOS or Linux build. Windows 10 1809+ and Windows 11 first.
- No public extension registry, signing service, or community store. Sideload only; registry is P1.
- No social network, comments, reviews, or public profiles. Watch party is P2 and trailers/public domain only.
- No recommendation ML. Editorial and rule-based rows only.
- No automatic library import from Netflix (no API/export). Trakt/Letterboxd CSV import is P1.
- No cloud account or Marquee-hosted sync. Sync is peer-to-service (Trakt/AniList) or local media servers.

### 1.7 Success metrics

| Metric | Target |
|---|---|
| Onboarding completion | ≥ 70% of installs |
| Time to first meaningful home | < 2.5s cold, < 800ms warm |
| Continue Watching resume click-through | ≥ 35% of sessions with a resume row |
| Availability panel open rate on detail | ≥ 45% |
| External "Open in service" click-through | ≥ 20% of availability opens |
| Trakt/AniList sync success (no manual retry) | ≥ 98% of queued ops |
| Library titles per active user (30 days) | ≥ 15 |
| 4-week retention | ≥ 35% |
| Crash-free sessions | ≥ 99.5% |
| Cold start (release, warm cache) | < 700ms p95 |
| Search local / remote | < 40ms / < 600ms p95 |
| Installer size | < 22MB before libmpv resources |
| Accessibility | WCAG 2.2 AA, keyboard-complete, axe clean |

### 1.8 Legal boundary

The full boundary and user-facing language are in `docs/RESEARCH.md` §7. The short version:

- Paid services: deep link only; track locally; no playback, embed, scrape or DRM.
- Playable: the user's Jellyfin/Plex, local files, verified public-domain/CC items, official free services through their own players.
- Extensions: catalog/metadata/availability/legal stream only; no DRM, torrents, paid-service streams, or credential theft. The app ships no infringing sources.
- Attribution: TMDB, JustWatch, AniList, Trakt, Jellyfin, Plex, Internet Archive, and any availability provider, in the UI and About.

---

## 2. Product model

### 2.1 Canonical title

Everything hangs off a `titles` row:

- `kind`: `movie`, `series`, `anime`.
- Display fields: title, original title, year, overview, runtime, status, genres, artwork, blurhash, score.
- External IDs: TMDB, IMDb, TVDB, AniList, MAL, Trakt, Wikidata. One primary per source. A `confidence` and optional season/episode offsets for anime mappings.
- Aliases: localized titles, alternate titles, romaji/English/native, search synonyms.
- Source records: seasons, episodes, offers, media items, calendar entries.

**Identity rules:**

1. Never create a duplicate title when an external ID matches. Upsert by `(source, external_id)`.
2. Cross-source matching uses, in order: exact external ID, IMDb/TVDB, AniList map, normalized title + year + runtime, manual link. Title matching alone is never destructive.
3. A manual link always wins and is stored with `confidence = 1.0`, `source = 'manual'`.
4. Merging two titles moves library/progress/history rows, then deletes the loser. It is a user action with an undo snapshot.
5. Source-specific ids stay TEXT on every boundary. AniList ids fit in JS safe integers, but TMDB/TVDB/IMDb and extension ids may not; never parse ids as floats.

### 2.2 Tracking model

- `library`: the user's relationship to a title (`planned`, `watching`, `paused`, `completed`, `dropped`), rating, favorite, notes, timestamps.
- `playback_state`: the current position/completion for a title or episode. One row per `(title, episode)`; `episode_id = 0` means the title-level row for a movie.
- `history`: append-only watch events for the diary/history screen. Soft-deleted on unwatch, so the UI can show an undo.
- Completion: 90% for movies and 80% for episodes by default (configurable). Completing an episode advances the next-up pointer; completing the last episode marks the series completed unless it is still airing.
- `origin`: `player`, `manual`, `smtc`, `trakt`, `anilist`, `jellyfin`, `plex`, `import`. The UI shows the origin on history rows when it matters.
- One Continue Watching query, not two stores. Media-server progress is merged into `playback_state` with a conflict rule: the newest position wins, but a completed mark wins over an older partial position.

### 2.3 Availability model

- Offers per `(title, region, provider, monetization, quality, price)`.
- Monetization: `flatrate`, `free`, `ads`, `rent`, `buy`, `addon`.
- `source`: `tmdb`, `watchmode`, `streaming-availability`, `extension`, `manual`.
- `confidence` and `observed_at`; `expires_at` when known.
- "Included", "Free", "Rent", "Buy" are separate UI groups. A title can have all four.
- Deep links: licensed exact link > provider search URL > TMDB/JustWatch watch page. See `RESEARCH.md` §3.12.
- Staleness: 6h detail, 24h library; stale is labeled, never hidden.

### 2.4 Sources

| Source | Type | Playback | Trust |
|---|---|---|---|
| TMDB | Metadata, availability | No | Built-in |
| AniList | Anime metadata, list sync | No | Built-in |
| Trakt | Tracking sync | No | Built-in |
| Jellyfin | Personal library | Yes | Built-in |
| Plex | Personal library | Yes | Built-in |
| Internet Archive | Public domain / CC | Yes, if license verified | Built-in |
| Local files | User's files | Yes | Built-in |
| Free official services | Availability + deep link | No (their app/site) | Built-in |
| User extensions | Catalog/metadata/availability/stream | Legal sources only | Sideloaded/verified |

---

## 3. Architecture

### 3.1 Stack

| Layer | Choice | Why |
|---|---|---|
| Shell | **Tauri 2** | ~10–15MB installer, Rust security boundary, signed updater, WebView2 evergreen |
| UI | **Svelte 5 Runes** | Fine-grained state for 500-poster grids, small runtime, fast HMR |
| App framework | **Svelte 5 SPA** with a thin typed history router | 12 routes, no SSR, no file-based routing dependency; easy Tauri custom-protocol fallback |
| Build | **Vite 6+** | Fast, standard, static output for Tauri |
| Styling | **Tailwind 4 + CSS tokens** | Token discipline, no runtime CSS-in-JS, Ember theme |
| Language | **TypeScript 5.7+, strict** | No `any` across the bridge |
| Core | **Rust 1.89+ (2021 edition)** | Network, DB, images, extensions, player, updater, keyring |
| DB | **SQLite 3.54+ via rusqlite 0.41, bundled, WAL** | One file, migrations, FTS5, backup; includes the CVE-2026-119375 fix |
| Player | **libmpv via `tauri-plugin-libmpv` 0.3** | MKV/HDR/subs/HLS/DASH, one surface; fallback HTML5 + hls.js for simple cases |
| Extensions | **QuickJS via rquickjs 0.8** | In-process, small, per-call timeout/memory cap, no Node sidecar |
| Auth | **OS keyring (`keyring` 3)** | Windows Credential Manager; tokens never in SQLite/JS |
| IPC | **Tauri commands + events, `tauri-specta` 2 (or `ts-rs`)** | Typed bindings checked in CI |
| Images | **Rust cache + asset protocol** | Offline, resizing, blurhash, no remote image loads in WebView |
| Jobs | **SQLite-backed queue + tokio workers** | Durable, coalesced, offline-aware, visible in diagnostics |
| Updater | **`tauri-plugin-updater` + GitHub Releases + Minisign** | Signed updates, stable/beta channels |

**Why a thin router instead of SvelteKit:** the app is a static SPA inside Tauri; it does not need SSR, server routes or a Node build step. A ~150-line typed history router with a route table, param parsing and error boundary is easier to reason about with Tauri's custom protocol and deep links. If the team later prefers SvelteKit's file-based routing, the rest of the plan is unchanged; the router is the only swap.

### 3.2 System diagram

```
┌────────────────────────────── WebView2 ──────────────────────────────┐
│ Svelte 5 + Runes + Tailwind 4                                        │
│ routes, components, view state, optimistic UI, animation             │
│                                                                      │
│  typed api.ts  ──invoke/events──┐                                    │
└─────────────────────────────────┼────────────────────────────────────┘
                                  │ Tauri IPC (JSON, capabilities, CSP)
┌─────────────────────────────────▼────────────────────────────────────┐
│ Rust core                                                            │
│                                                                      │
│  Commands ──► Services ──► Repositories ──► SQLite (WAL)             │
│     │            │              │                                    │
│     │            ├─ TMDB client (cache, ETag, 429)                   │
│     │            ├─ AniList client (30/min bucket, stale cache)      │
│     │            ├─ Trakt client (device OAuth, scoped queue)        │
│     │            ├─ Jellyfin client (LAN, token header)              │
│     │            ├─ Plex client (PIN/JWT, LAN/relay)                 │
│     │            ├─ Internet Archive client                          │
│     │            ├─ Availability service (offers, diffs)             │
│     │            ├─ Extension host (QuickJS, bridge, grants)         │
│     │            ├─ Image cache (LRU, resize, blurhash)              │
│     │            ├─ Player (libmpv, loopback proxy, sessions)        │
│     │            ├─ SMTC watcher (auto-track suggestions)            │
│     │            ├─ Job queue (refresh, sync, cleanup)               │
│     │            └─ Keyring, updater, diagnostics, backup            │
│     └─ Events ──► WebView (progress, library, sync, player, ext log) │
└──────────────────────────────────────────────────────────────────────┘
```

### 3.3 Process and threading model

- **One process**, one Tauri app, one WebView. No Node sidecar.
- **All Tauri commands are `async`** and return `Result<T, AppError>`. Blocking work (SQLite, QuickJS, file IO, image decode) runs in `spawn_blocking` or a dedicated worker. No command does blocking work on the Tauri main thread. This is a direct lesson from Kaminari H-01.
- **Database:** one writer connection serialized by a writer actor (`mpsc`), plus a pool of 4 read-only connections. WAL allows concurrent readers. Write transactions are short; no network awaits inside a transaction.
- **Network:** Tokio; one `reqwest::Client` per service with rustls, HTTP/2, gzip/brotli, 10s timeout, 5s connect, connection pool. A token bucket per service. No frontend network.
- **Extensions:** one QuickJS runtime per call, on a blocking worker. Global semaphore of 4 calls; one call per extension id at a time. Async methods supported; host drains microtasks and awaits the result with a deadline.
- **Player:** libmpv runs on its own thread/render surface; the loopback proxy is a Tokio task with a per-session bearer token. Playback events are emitted to the UI at 4Hz, not per frame.
- **Jobs:** 2–4 workers; each job is idempotent and keyed. Long jobs check a cancellation flag. Jobs never hold the DB writer across a network call.

### 3.4 Module map (Rust)

```
src-tauri/src/
  main.rs / lib.rs           app setup, plugins, deep links, single instance
  state.rs                   AppState: Db, clients, jobs, player, ext host
  error.rs                   AppError, codes, diagnostics id
  commands/                  thin IPC surface, one module per domain
  domain/                    Title, Episode, Offer, LibraryEntry, Progress...
  db/                        migrations, repositories, writer actor, backup
  tmdb/                      client, models, image urls, changes sync
  anilist/                   GraphQL client, queries, mapping, sync
  trakt/                     device oauth, scrobble, sync, conflict
  jellyfin/                  auth, library, playback info, progress
  plex/                      pin/jwt auth, library, timeline, scrobble
  archive/                   search, metadata, file selection, license check
  availability/              offers, provider registry, deep links, diffs
  ext/                       host, bridge, manifest, package, registry, storage, logs
  images/                    fetch, resize, blurhash, LRU, asset scope
  jobs/                      queue, worker, job kinds, backoff
  player/                    mpv, proxy, session, subtitles, next-up
  smtc/                      watcher, matcher, suggestions
  sync/                      outbox, idempotency, conflict, scheduler
  security/                  keyring, allowlist, ssrf, path authority, redaction
  diagnostics/               local report, log ring, crash recovery
  updater/                   check, download, install, channels
```

### 3.5 Data flow

**Home:** `app_bootstrap()` returns settings/region/accounts/providers. `catalog_home()` reads cached sections from SQLite, schedules refresh jobs if stale, and returns immediately with `stale` flags. The UI paints skeletons only on true cold start; otherwise it shows cached content and refreshes in place.

**Search:** local FTS first (`search_fts`), debounced 200ms; remote TMDB/AniList in parallel if the local result is thin. Results merge by external ID and title similarity. Abort the previous request. Cache query → result ids for 5 minutes.

**Detail:** `catalog_title()` returns the cached title + seasons + episodes + offers. A background job refreshes TMDB detail and offers if stale. The UI never blanks; it shows `stale: true` with the last-checked time.

**Play:** the UI sends `player_open({ titleId, episodeId, sourceId, startPositionSec })`. Rust resolves the source (Jellyfin/Plex/Archive/local) to a validated `StreamPlan`, starts the loopback proxy if headers/tokens are needed, opens libmpv, and emits `player_event`. Progress writes go to `playback_state` and `history` every 10s and on pause/stop. If the user is signed into Trakt and the source is local, queue a scrobble; if the source is Jellyfin/Plex, let the server report its own progress unless the user opts into mirroring.

**Availability:** `availability_for()` reads cached offers; a job refreshes TMDB providers (6h) and optional licensed feeds (1–6h). `offer_open()` validates the URL and opens the browser; it never opens a raw URL from an extension or the WebView.

**Sync:** every local mutation that maps to a sync target enqueues an outbox row with an idempotency key. A single per-account worker drains it, max 20 rows/tick, with exponential backoff and jitter. Pulls run on a separate schedule; conflicts resolve local-first for progress and server-first for library membership unless a local op is pending.

### 3.6 Networking and API clients

- **User agent:** `Marquee/<version> (+https://github.com/<owner>/marquee)` on every request.
- **Timeouts:** 10s request, 5s connect, 30s for image fetch, 15s for Jellyfin/Plex library pages.
- **Retries:** idempotent GETs 3 attempts (1s, 2s, 4s + jitter); mutations 0 automatic retries. Honor `Retry-After`.
- **Rate buckets:** TMDB 10/s sustained, burst 20; AniList 30/min (read `X-RateLimit-Limit` and adapt up to 90); Trakt 1 POST/s and 500 GET/5min; Jikan 3/s; Internet Archive 2/s. A shared limiter per host.
- **Caching:** HTTP ETag/Last-Modified in `http_cache`; service-level TTLs; stale-while-revalidate. TMDB derived metadata refreshed at 30 days and via `/changes`; nothing older than 6 months is served.
- **Errors:** map to `AppError` codes; never surface raw HTML, stack traces, tokens or URLs with credentials. Log with a `mdiag_<ulid>` id.
- **SSRF:** all outbound URLs parsed, HTTPS-only by default, credentials rejected, private/loopback/link-local blocked, DNS resolved and pinned, redirects rechecked per hop. Exceptions only for user-added Jellyfin/Plex origins (explicit private-network grant, exact host+port, TLS preferred; warn on HTTP).
- **Frontend CSP:** `default-src 'self'; img-src 'self' asset: data:; media-src 'self' asset: http://127.0.0.1:<proxy-port>; connect-src 'self' ipc: http://ipc.localhost; style-src 'self' 'unsafe-inline'; script-src 'self'; worker-src 'self' blob:`. No remote images or scripts.

### 3.7 Images

- Rust fetches via a dedicated client (semaphore 6), caps 20MB, verifies content type, decodes with `image`, resizes to the requested display width × DPR, encodes WebP quality 82 (keep JPEG for photos if smaller), writes to `%LOCALAPPDATA%\Marquee\images\<sha256>.webp`.
- Metadata in `images`: URL hash, path, width, height, bytes, format, fetched_at, last_used_at.
- LRU 512MB / 30 days. Evict on startup and when usage exceeds 90%. Never evict an image used in the last 24 hours unless the cache is over 100%.
- Blurhash computed at ingest and stored on `titles`/`episodes`; the UI paints a solid dominant color first, then blurhash, then the image. Reserve aspect ratio; no layout shift.
- Serve through the Tauri asset protocol with a scope limited to the image cache. The WebView never sees a remote image URL.
- Provider logos are fetched and cached the same way; they are tiny and long-lived (30 days).

### 3.8 Secrets and keyring

- Tokens: Trakt access/refresh, AniList JWT, Jellyfin access token, Plex token/JWT, extension secrets (P2).
- Stored in Windows Credential Manager via `keyring`, service `app.marquee.accounts`, account key `<service>:<account-id>`. Values are JSON `{access, refresh, expiresAt, tokenType, scope}`.
- `accounts` in SQLite stores only `keyring_ref`, label, external user id, expiry, status. No tokens.
- On keyring failure: show a clear "Windows Credential Manager is unavailable" state; allow session-only connection; never fall back to plaintext.
- Zeroize token buffers in Rust. Redact `Authorization`, `Cookie`, `Set-Cookie`, `token`, `api_key`, `access_token`, `refresh_token`, `X-Plex-Token`, `X-Emby-Token` in logs.
- Backups exclude tokens; restoring on another machine requires re-auth.

### 3.9 Background jobs

Job kinds and cadence:

| Job | Key | Cadence | Notes |
|---|---|---|---|
| `tmdb.changes` | singleton | 6h | Movie/TV changes for the last 24h; refresh only ids in cache/library |
| `tmdb.trending` | region/kind | 1h | Cache 1h, serve stale 24h |
| `tmdb.detail_refresh` | title id | on demand | 30-day max age; `/changes` can trigger |
| `availability.refresh` | title/region | 6h | Library/watchlist priority |
| `availability.changes` | region | 1–6h | Only if a licensed feed is configured |
| `anilist.airing` | singleton | 30min | Library anime + next airing |
| `anilist.sync` | account | 60s when queued | Pull 15min, push on mutation |
| `trakt.sync` | account | 60s when queued | Pull 15min, push on mutation |
| `jellyfin.refresh` | server | 15min | Library delta; resume state |
| `plex.refresh` | server | 15min | Library delta; resume state |
| `images.cleanup` | singleton | 24h | LRU |
| `db.checkpoint` | singleton | 1h | `PRAGMA wal_checkpoint(TRUNCATE)` when idle |
| `db.backup` | singleton | 24h | `VACUUM INTO` safety copy, keep 3 |
| `ext.revocation` | singleton | 24h | Registry revocation list |
| `ext.logs.cleanup` | singleton | 24h | 30 days / 500 rows per extension |
| `diagnostics.cleanup` | singleton | 24h | Remove old reports |

Behavior: coalesce by `(kind,key)`; jitter ±10%; exponential backoff 30s → 1h → 6h with max 5 attempts; pause on offline; run on AC power by default, expose "allow on battery"; visible in Settings → Advanced → Jobs with last run/next run/error.

### 3.10 Offline and sync

- SQLite is the source of truth for library, progress, history, offers, metadata and settings. The UI reads local first.
- Network failures never block navigation. A global `online_changed` event drives a slim offline banner; individual panels show `stale` with a last-checked time.
- Mutations write locally and enqueue an outbox row. The UI is optimistic with rollback on a hard local error (rare) and a toast with Undo for destructive actions.
- Sync queue rows: `op` (`upsert_history`, `remove_history`, `set_watchlist`, `set_rating`, `set_progress`, `scrobble_start/pause/stop`), `entity`, `entity_key`, `payload`, `idempotency_key` (sha256 of account+op+entity+updated_at), `attempts`, `next_attempt_at`.
- Conflict rules:
  - **Progress:** highest position wins unless a completed mark exists; a local pending op wins over a remote value until it is acknowledged.
  - **Library membership:** remote wins on pull unless a local pending op exists; a local removal creates a tombstone that suppresses re-add for 24h.
  - **Ratings:** last-write-wins by `updated_at`; if equal, local wins.
  - **History:** union by `(title, episode, watched_at day)`; duplicates collapse; removals are tombstones.
- Never sync in the same tick as a manual "Sync now" without a lock. One worker per account; a second trigger waits or returns "already running".
- Backoff: 30s, 2m, 10m, 1h, 6h; max 5; surface `pending` and `last_error` in Settings → Accounts.

### 3.11 Windows integration

- Frameless window with a 44px custom titlebar; drag region; min/max/close at 46×40; Snap Layouts work because the window uses the standard hit-test regions. Min size 1100×720; default 1440×900; restore last size/position/monitor.
- Per-monitor DPI awareness; no blurry text; test 100/125/150/200%.
- Single instance: a second launch focuses the existing window and forwards `marquee://` deep links.
- Deep link scheme `marquee://` registered by the NSIS installer; portable builds use a loopback OAuth redirect or prompt to register. Auth callbacks validate `state`, one use, 10-minute expiry, and bind to the initiating account.
- Taskbar progress during playback? No — progress bar is for jobs/import/export. Thumbnail toolbar buttons (play/pause) P2.
- Toast notifications: sync complete, update ready, availability change, auto-track suggestion. Respect Windows Focus Assist; no notification spam (max 1 per 10 minutes).
- Power: pause image prefetch and long jobs on battery if the setting is off; handle sleep/resume by refreshing the session and rechecking network.
- File associations for `.mkv`, `.mp4` P2; "Open with Marquee" is not v1.
- Installer: NSIS per-user, WebView2 bootstrapper, no admin by default, clean uninstall (keep user data unless "remove my data" is checked).

### 3.12 Windows media-session auto-tracking (P1)

- Opt-in setting: "Suggest what I'm watching from Windows media controls."
- A dedicated SMTC thread polls `GlobalSystemMediaTransportControlsSessionManager` every 2s while enabled and the app is running. It reads app id, title, artist/album, playback status, timeline.
- Normalize the title, detect the service from app id/suffix, match against local FTS, parse `S1E4`, and require a confidence threshold.
- Show a non-modal suggestion card: "Watching **Wednesday** on Netflix? Update to S2E4 at 18:42?" with `Yes`, `Choose another`, `Not now`, and "Don't ask for this title".
- On yes, write `playback_state` with `origin='smtc'` and `history` with `origin='smtc'`. Never auto-write on first detection; a per-title trust flag can enable auto after 3 confirmations.
- Privacy: no upload, no raw title history beyond 24h unless matched, a visible indicator in the titlebar when on, and a "Clear auto-track data" action.
- Feasibility risk is documented in `RESEARCH.md` §6. If precision < 90% on the test library, ship it as a manual "What are you watching?" picker instead.

### 3.13 Updater

- `tauri-plugin-updater` + GitHub Releases + Minisign. Public key pinned in `tauri.conf.json`.
- Channels: stable, beta. Settings shows channel + current version + last check.
- Check on startup (delayed 30s), every 6h, and on demand. Download silently, show "Restart to update" with release notes; never restart without consent.
- Version-bound signature verification: enable the updater's signed-version requirement and test a replay/downgrade. Verify the exact plugin config key against the installed schema; do not assume.
- Windows Authenticode signing is a launch task, not a "later". Budget for an OV/EV certificate; document SmartScreen behavior if unsigned.
- Release artifacts: NSIS installer, `.sig`, `latest.json`, `SHA256SUMS.txt`, release notes. Build from a tag workflow with pinned actions; keep the Minisign private key offline.

### 3.14 Security model

Threats and mitigations:

| Threat | Mitigation |
|---|---|
| Compromised WebView runs arbitrary IPC | Capabilities allowlist invoke names; no raw paths; `PathAuthority` tokens for file dialogs; CSP; no remote content; sanitize all rendered text (Svelte escapes by default); no `{@html}` except a vetted markdown subset |
| Malicious extension | QuickJS sandbox, host allowlist, no fs/process/env, memory/time caps, bounded HTML select, per-extension storage, signed registry, permission sheet, update diff |
| SSRF / DNS rebinding | HTTPS-only, private IP block, DNS pinning, redirect recheck, host allowlist for extensions; explicit LAN grant for Jellyfin/Plex only |
| Token theft | Keyring only, never in SQLite/JS/logs; redaction; zeroize; no tokens in URLs except one-time proxy tokens |
| Stream URL option injection (mpv) | Accept only validated `http/https` URLs from Rust; never pass extension-controlled strings as argv; use `--` and a loopback proxy; validate subtitles too |
| Deep-link CSRF / account confusion | Random `state`, expiry, one use, bind to attempt; confirm replacing an existing account; validate callback scheme/host |
| Zip bomb / path traversal | Size/entry caps, no extraction, reject `..`, absolute paths, symlinks, duplicate names, encrypted entries |
| Malicious image | Decode caps, content-type validation, `image` crate, no SVG from remote sources, disk cache only |
| SQL injection | Parameterized queries only; no string-built SQL |
| Dependency supply chain | Pinned lockfiles, `cargo audit`, `cargo deny`, `pnpm audit`, Dependabot, pinned GitHub Actions by SHA, license generation |
| Data loss | WAL, backups with `VACUUM INTO`, integrity check, safety copy, atomic replace, quarantine on corruption |
| Privacy leak via diagnostics | Fixed queries, no row contents, redacted ids, local only |

### 3.15 Testing and CI

**Test pyramid:**

- **Rust unit:** URL/host rules, SSRF, token redaction, completion math, conflict rules, date/timezone, deep-link validation, mpv args, package parser, manifest validation.
- **Rust integration:** SQLite migrations from every prior schema; repository queries; TMDB/Trakt/AniList/Jellyfin/Plex clients against `wiremock` fixtures; image cache; job queue; backup/restore; extension host with inline packages.
- **Contract fixtures:** recorded, redacted JSON for each API; a fixture refresh script is manual and reviewed. CI is offline.
- **Frontend unit:** formatting, title normalization, deep-link URL builders, store reducers, keyboard handlers.
- **Component:** Vitest + Testing Library for critical components; axe-core for a11y; visual snapshots for PosterCard, ContinueCard, Hero, Detail, Player bar.
- **E2E:** `tauri-driver` + WebdriverIO on Windows: onboarding, search, add to library, progress, deep-link open (mock), extension install, player with a local fixture HLS/MP4 server. Run on PR and nightly.
- **Performance:** startup trace, 500-card scroll (DevTools + Rust metrics), search latency, memory, installer size. Budgets in CI where stable; otherwise a release checklist.
- **Manual:** clean Windows 10/11 VM, no WebView2 (bootstrapper), 125/150% DPI, multi-monitor, sleep/resume, offline, region change, 4K/HDR file, corrupted DB, failed update, keyring unavailable.

**CI:**

- Windows runner only for v1; Linux/macOS `check` jobs are P2.
- `pnpm check`, `pnpm test`, `pnpm build`, `cargo fmt --check`, `cargo clippy -D warnings`, `cargo test`, `cargo audit`, `cargo deny check`, `pnpm audit --prod`.
- Actions pinned to full commit SHAs; `permissions: contents: read`; no secrets in PR jobs.
- `gitleaks` with a checksum-verified binary.
- IPC bindings generated and diffed; schema/migration snapshot checked.
- Installer size budget; license file generated.
- Nightly integration tests (network, marked `#[ignore]` in normal CI) are optional and never block a PR.

---

## 4. Data model

### 4.1 Rules

- SQLite 3.54+ bundled, WAL, `foreign_keys=ON`, `busy_timeout=5000`, `synchronous=NORMAL`, `temp_store=MEMORY`.
- Checked-in migrations, applied in a transaction, tracked by `PRAGMA user_version` plus a `schema_migrations` table for audit. Never edit an applied migration.
- `STRICT` tables for new data; `INTEGER` timestamps in Unix seconds UTC; ISO dates as `TEXT` only for calendar dates.
- All ids from external sources are `TEXT`; internal ids are `INTEGER` for joins. Extension ids are `TEXT` and namespaced.
- Soft delete only where the UI needs undo/history (`history.deleted_at`, `library` removal is hard delete plus a tombstone for sync).
- No tokens, cookies, or raw file paths in logs. `media_items.path` is allowed locally but never exported in diagnostics.
- One writer, short transactions, no network in a transaction.

### 4.2 Schema (v1)

```sql
PRAGMA journal_mode = WAL;
PRAGMA foreign_keys = ON;
PRAGMA busy_timeout = 5000;
PRAGMA synchronous = NORMAL;
PRAGMA temp_store = MEMORY;

CREATE TABLE schema_migrations (
  version INTEGER PRIMARY KEY,
  applied_at INTEGER NOT NULL,
  note TEXT
) STRICT;

CREATE TABLE app_meta (
  key TEXT PRIMARY KEY,
  value TEXT NOT NULL
) STRICT;

CREATE TABLE settings (
  key TEXT PRIMARY KEY,
  value_json TEXT NOT NULL,
  updated_at INTEGER NOT NULL
) STRICT;

-- ---------------------------------------------------------------- titles

CREATE TABLE titles (
  id INTEGER PRIMARY KEY,
  kind TEXT NOT NULL CHECK (kind IN ('movie','series','anime')),
  title TEXT NOT NULL,
  original_title TEXT,
  sort_title TEXT NOT NULL,
  year INTEGER,
  end_year INTEGER,
  overview TEXT,
  tagline TEXT,
  runtime_min INTEGER,
  status TEXT,
  original_language TEXT,
  content_rating TEXT,
  poster_path TEXT,
  backdrop_path TEXT,
  logo_path TEXT,
  blurhash TEXT,
  dominant_color TEXT,
  vote_average REAL,
  vote_count INTEGER,
  popularity REAL,
  adult INTEGER NOT NULL DEFAULT 0 CHECK (adult IN (0,1)),
  metadata_json TEXT,
  fetched_at INTEGER NOT NULL,
  updated_at INTEGER NOT NULL
) STRICT;

CREATE INDEX idx_titles_kind_year ON titles(kind, year DESC);
CREATE INDEX idx_titles_popularity ON titles(popularity DESC);
CREATE INDEX idx_titles_updated ON titles(updated_at DESC);

CREATE TABLE title_external_ids (
  title_id INTEGER NOT NULL REFERENCES titles(id) ON DELETE CASCADE,
  source TEXT NOT NULL CHECK (source IN ('tmdb','imdb','tvdb','anilist','mal','trakt','wikidata')),
  external_id TEXT NOT NULL,
  is_primary INTEGER NOT NULL DEFAULT 0 CHECK (is_primary IN (0,1)),
  confidence REAL NOT NULL DEFAULT 1.0,
  season_offset INTEGER NOT NULL DEFAULT 0,
  episode_offset INTEGER NOT NULL DEFAULT 0,
  updated_at INTEGER NOT NULL,
  PRIMARY KEY (source, external_id)
) STRICT;

CREATE INDEX idx_title_ext_title ON title_external_ids(title_id);
CREATE INDEX idx_title_ext_source ON title_external_ids(source, is_primary);

CREATE TABLE title_aliases (
  id INTEGER PRIMARY KEY,
  title_id INTEGER NOT NULL REFERENCES titles(id) ON DELETE CASCADE,
  alias TEXT NOT NULL,
  language TEXT,
  region TEXT,
  source TEXT NOT NULL,
  UNIQUE (title_id, alias, language, region)
) STRICT;

CREATE INDEX idx_alias_text ON title_aliases(alias);
CREATE INDEX idx_alias_title ON title_aliases(title_id);

CREATE TABLE search_docs (
  id INTEGER PRIMARY KEY,
  title_id INTEGER NOT NULL UNIQUE REFERENCES titles(id) ON DELETE CASCADE,
  body TEXT NOT NULL
) STRICT;

CREATE VIRTUAL TABLE search_fts USING fts5(
  body,
  content = 'search_docs',
  content_rowid = 'id',
  tokenize = 'unicode61 remove_diacritics 2'
);

CREATE TRIGGER search_docs_ai AFTER INSERT ON search_docs BEGIN
  INSERT INTO search_fts(rowid, body) VALUES (new.id, new.body);
END;
CREATE TRIGGER search_docs_ad AFTER DELETE ON search_docs BEGIN
  INSERT INTO search_fts(search_fts, rowid, body) VALUES ('delete', old.id, old.body);
END;
CREATE TRIGGER search_docs_au AFTER UPDATE ON search_docs BEGIN
  INSERT INTO search_fts(search_fts, rowid, body) VALUES ('delete', old.id, old.body);
  INSERT INTO search_fts(rowid, body) VALUES (new.id, new.body);
END;

-- --------------------------------------------------------------- episodes

CREATE TABLE seasons (
  title_id INTEGER NOT NULL REFERENCES titles(id) ON DELETE CASCADE,
  season_number INTEGER NOT NULL,
  name TEXT,
  overview TEXT,
  poster_path TEXT,
  air_date TEXT,
  episode_count INTEGER,
  PRIMARY KEY (title_id, season_number)
) STRICT;

CREATE TABLE episodes (
  id INTEGER PRIMARY KEY,
  title_id INTEGER NOT NULL REFERENCES titles(id) ON DELETE CASCADE,
  season_number INTEGER NOT NULL,
  episode_number INTEGER NOT NULL,
  name TEXT,
  overview TEXT,
  still_path TEXT,
  air_date TEXT,
  runtime_min INTEGER,
  absolute_number INTEGER,
  special INTEGER NOT NULL DEFAULT 0 CHECK (special IN (0,1)),
  updated_at INTEGER NOT NULL,
  UNIQUE (title_id, season_number, episode_number)
) STRICT;

CREATE INDEX idx_episodes_title ON episodes(title_id, season_number, episode_number);
CREATE INDEX idx_episodes_air ON episodes(air_date);

-- ------------------------------------------------------------- providers

CREATE TABLE providers (
  id INTEGER PRIMARY KEY,
  slug TEXT NOT NULL UNIQUE,
  name TEXT NOT NULL,
  tmdb_provider_id INTEGER,
  kind TEXT NOT NULL CHECK (kind IN ('subscription','free','library','personal','public')),
  logo_path TEXT,
  homepage TEXT,
  deep_link_template TEXT,
  deep_link_kind TEXT CHECK (deep_link_kind IN ('search','title','none')),
  display_priority INTEGER NOT NULL DEFAULT 100,
  updated_at INTEGER NOT NULL
) STRICT;

CREATE TABLE provider_aliases (
  provider_id INTEGER NOT NULL REFERENCES providers(id) ON DELETE CASCADE,
  alias TEXT NOT NULL,
  region TEXT,
  PRIMARY KEY (provider_id, alias, region)
) STRICT;

CREATE TABLE user_providers (
  provider_id INTEGER PRIMARY KEY REFERENCES providers(id) ON DELETE CASCADE,
  enabled INTEGER NOT NULL DEFAULT 1 CHECK (enabled IN (0,1)),
  region TEXT,
  tier TEXT,
  updated_at INTEGER NOT NULL
) STRICT;

CREATE TABLE offers (
  id INTEGER PRIMARY KEY,
  title_id INTEGER NOT NULL REFERENCES titles(id) ON DELETE CASCADE,
  episode_id INTEGER REFERENCES episodes(id) ON DELETE CASCADE,
  region TEXT NOT NULL,
  provider_id INTEGER NOT NULL REFERENCES providers(id) ON DELETE CASCADE,
  monetization TEXT NOT NULL CHECK (monetization IN ('flatrate','free','ads','rent','buy','addon')),
  quality TEXT,
  price_cents INTEGER NOT NULL DEFAULT -1,
  currency TEXT,
  deep_link TEXT,
  source TEXT NOT NULL CHECK (source IN ('tmdb','watchmode','streaming-availability','extension','manual')),
  confidence REAL NOT NULL DEFAULT 1.0,
  observed_at INTEGER NOT NULL,
  expires_at INTEGER,
  fingerprint TEXT NOT NULL UNIQUE
) STRICT;

CREATE UNIQUE INDEX idx_offers_unique
  ON offers(title_id, region, COALESCE(episode_id, 0), provider_id, monetization, COALESCE(quality, ''), price_cents);
CREATE INDEX idx_offers_title_region ON offers(title_id, region);
CREATE INDEX idx_offers_expiry ON offers(expires_at) WHERE expires_at IS NOT NULL;
CREATE INDEX idx_offers_provider ON offers(provider_id, region);

CREATE TABLE offer_changes (
  id INTEGER PRIMARY KEY,
  title_id INTEGER NOT NULL REFERENCES titles(id) ON DELETE CASCADE,
  region TEXT NOT NULL,
  provider_id INTEGER REFERENCES providers(id) ON DELETE SET NULL,
  change_type TEXT NOT NULL CHECK (change_type IN ('new','updated','removed','expiring','upcoming')),
  monetization TEXT,
  effective_at INTEGER,
  detected_at INTEGER NOT NULL,
  source TEXT NOT NULL,
  payload_json TEXT
) STRICT;

CREATE INDEX idx_offer_changes_detected ON offer_changes(detected_at DESC);

-- --------------------------------------------------------------- library

CREATE TABLE library (
  title_id INTEGER PRIMARY KEY REFERENCES titles(id) ON DELETE CASCADE,
  status TEXT NOT NULL CHECK (status IN ('planned','watching','paused','completed','dropped')),
  rating REAL CHECK (rating IS NULL OR (rating >= 0 AND rating <= 10)),
  favorite INTEGER NOT NULL DEFAULT 0 CHECK (favorite IN (0,1)),
  notes TEXT,
  added_at INTEGER NOT NULL,
  updated_at INTEGER NOT NULL,
  last_activity_at INTEGER
) STRICT;

CREATE INDEX idx_library_status ON library(status, updated_at DESC);

-- episode_id = 0 means "the title itself" (movies, or a title-level resume point).
CREATE TABLE playback_state (
  title_id INTEGER NOT NULL REFERENCES titles(id) ON DELETE CASCADE,
  episode_id INTEGER NOT NULL DEFAULT 0,
  position_sec INTEGER NOT NULL DEFAULT 0 CHECK (position_sec >= 0),
  duration_sec INTEGER NOT NULL DEFAULT 0 CHECK (duration_sec >= 0),
  completed INTEGER NOT NULL DEFAULT 0 CHECK (completed IN (0,1)),
  origin TEXT NOT NULL CHECK (origin IN ('player','manual','smtc','trakt','anilist','jellyfin','plex','import')),
  updated_at INTEGER NOT NULL,
  PRIMARY KEY (title_id, episode_id)
) STRICT;

CREATE INDEX idx_playback_updated ON playback_state(updated_at DESC);

CREATE TABLE history (
  id INTEGER PRIMARY KEY,
  title_id INTEGER NOT NULL REFERENCES titles(id) ON DELETE CASCADE,
  episode_id INTEGER NOT NULL DEFAULT 0,
  watched_at INTEGER NOT NULL,
  position_sec INTEGER NOT NULL DEFAULT 0,
  duration_sec INTEGER NOT NULL DEFAULT 0,
  completed INTEGER NOT NULL DEFAULT 0 CHECK (completed IN (0,1)),
  origin TEXT NOT NULL,
  source_id TEXT,
  deleted_at INTEGER
) STRICT;

CREATE INDEX idx_history_watched ON history(watched_at DESC);

CREATE TABLE collections (
  id INTEGER PRIMARY KEY,
  name TEXT NOT NULL,
  kind TEXT NOT NULL DEFAULT 'custom',
  created_at INTEGER NOT NULL,
  updated_at INTEGER NOT NULL
) STRICT;

CREATE TABLE collection_items (
  collection_id INTEGER NOT NULL REFERENCES collections(id) ON DELETE CASCADE,
  title_id INTEGER NOT NULL REFERENCES titles(id) ON DELETE CASCADE,
  added_at INTEGER NOT NULL,
  position INTEGER NOT NULL DEFAULT 0,
  PRIMARY KEY (collection_id, title_id)
) STRICT;

-- -------------------------------------------------------------- calendar

CREATE TABLE calendar_entries (
  id INTEGER PRIMARY KEY,
  title_id INTEGER NOT NULL REFERENCES titles(id) ON DELETE CASCADE,
  episode_id INTEGER,
  airs_at INTEGER NOT NULL,
  region TEXT,
  source TEXT NOT NULL,
  fetched_at INTEGER NOT NULL,
  UNIQUE (title_id, episode_id, airs_at)
) STRICT;

CREATE INDEX idx_calendar_airs ON calendar_entries(airs_at);

-- -------------------------------------------------------------- accounts

CREATE TABLE accounts (
  id INTEGER PRIMARY KEY,
  service TEXT NOT NULL CHECK (service IN ('trakt','anilist')),
  account_label TEXT,
  external_user_id TEXT,
  keyring_ref TEXT NOT NULL,
  scopes TEXT,
  expires_at INTEGER,
  status TEXT NOT NULL DEFAULT 'connected' CHECK (status IN ('connected','expired','error','disabled')),
  last_sync_at INTEGER,
  created_at INTEGER NOT NULL,
  UNIQUE (service, external_user_id)
) STRICT;

CREATE TABLE sync_queue (
  id INTEGER PRIMARY KEY,
  account_id INTEGER NOT NULL REFERENCES accounts(id) ON DELETE CASCADE,
  op TEXT NOT NULL,
  entity TEXT NOT NULL,
  entity_key TEXT NOT NULL,
  payload_json TEXT NOT NULL,
  idempotency_key TEXT NOT NULL UNIQUE,
  attempts INTEGER NOT NULL DEFAULT 0,
  next_attempt_at INTEGER NOT NULL,
  last_error TEXT,
  created_at INTEGER NOT NULL
) STRICT;

CREATE INDEX idx_sync_due ON sync_queue(next_attempt_at);

CREATE TABLE sync_state (
  account_id INTEGER PRIMARY KEY REFERENCES accounts(id) ON DELETE CASCADE,
  cursor TEXT,
  last_full_at INTEGER,
  last_delta_at INTEGER,
  last_error TEXT
) STRICT;

CREATE TABLE sync_tombstones (
  account_id INTEGER NOT NULL REFERENCES accounts(id) ON DELETE CASCADE,
  entity TEXT NOT NULL,
  entity_key TEXT NOT NULL,
  deleted_at INTEGER NOT NULL,
  PRIMARY KEY (account_id, entity, entity_key)
) STRICT;

-- --------------------------------------------------------- media servers

CREATE TABLE media_servers (
  id TEXT PRIMARY KEY,
  kind TEXT NOT NULL CHECK (kind IN ('jellyfin','plex','local')),
  name TEXT NOT NULL,
  base_url TEXT NOT NULL,
  external_user_id TEXT,
  device_id TEXT,
  keyring_ref TEXT,
  capabilities_json TEXT,
  last_seen_at INTEGER,
  created_at INTEGER NOT NULL
) STRICT;

CREATE TABLE media_items (
  id INTEGER PRIMARY KEY,
  server_id TEXT NOT NULL REFERENCES media_servers(id) ON DELETE CASCADE,
  external_id TEXT NOT NULL,
  title_id INTEGER REFERENCES titles(id) ON DELETE SET NULL,
  kind TEXT NOT NULL CHECK (kind IN ('movie','episode','series')),
  season_number INTEGER,
  episode_number INTEGER,
  path TEXT,
  duration_sec INTEGER,
  streams_json TEXT,
  last_seen_at INTEGER NOT NULL,
  UNIQUE (server_id, external_id)
) STRICT;

CREATE INDEX idx_media_items_title ON media_items(title_id);

CREATE TABLE playback_sessions (
  id TEXT PRIMARY KEY,
  title_id INTEGER REFERENCES titles(id) ON DELETE SET NULL,
  episode_id INTEGER,
  source_kind TEXT NOT NULL,
  source_id TEXT,
  started_at INTEGER NOT NULL,
  ended_at INTEGER,
  position_sec INTEGER NOT NULL DEFAULT 0,
  duration_sec INTEGER NOT NULL DEFAULT 0,
  completed INTEGER NOT NULL DEFAULT 0 CHECK (completed IN (0,1)),
  origin TEXT NOT NULL,
  reported_to_json TEXT
) STRICT;

CREATE INDEX idx_sessions_started ON playback_sessions(started_at DESC);

-- ------------------------------------------------------------ extensions

CREATE TABLE extensions (
  id TEXT PRIMARY KEY,
  name TEXT NOT NULL,
  version TEXT NOT NULL,
  api_version TEXT NOT NULL,
  kind TEXT NOT NULL DEFAULT 'provider' CHECK (kind IN ('provider','metadata')),
  manifest_json TEXT NOT NULL,
  code BLOB NOT NULL,
  code_sha256 TEXT NOT NULL,
  signature TEXT,
  trust TEXT NOT NULL CHECK (trust IN ('builtin','verified','community','local')),
  enabled INTEGER NOT NULL DEFAULT 0 CHECK (enabled IN (0,1)),
  installed_at INTEGER NOT NULL,
  updated_at INTEGER NOT NULL,
  last_error TEXT,
  source_url TEXT
) STRICT;

CREATE TABLE extension_grants (
  extension_id TEXT NOT NULL REFERENCES extensions(id) ON DELETE CASCADE,
  capability TEXT NOT NULL,
  scope_json TEXT NOT NULL,
  granted_at INTEGER NOT NULL,
  PRIMARY KEY (extension_id, capability)
) STRICT;

CREATE TABLE extension_storage (
  extension_id TEXT NOT NULL REFERENCES extensions(id) ON DELETE CASCADE,
  key TEXT NOT NULL,
  value BLOB NOT NULL,
  updated_at INTEGER NOT NULL,
  PRIMARY KEY (extension_id, key)
) STRICT;

CREATE TABLE extension_logs (
  id INTEGER PRIMARY KEY,
  extension_id TEXT NOT NULL REFERENCES extensions(id) ON DELETE CASCADE,
  level TEXT NOT NULL CHECK (level IN ('info','warn','error')),
  message TEXT NOT NULL,
  context_json TEXT,
  created_at INTEGER NOT NULL
) STRICT;

CREATE INDEX idx_ext_logs ON extension_logs(extension_id, created_at DESC);

-- ------------------------------------------------------------------ jobs

CREATE TABLE jobs (
  id INTEGER PRIMARY KEY,
  kind TEXT NOT NULL,
  key TEXT NOT NULL,
  payload_json TEXT,
  run_at INTEGER NOT NULL,
  attempts INTEGER NOT NULL DEFAULT 0,
  max_attempts INTEGER NOT NULL DEFAULT 5,
  state TEXT NOT NULL DEFAULT 'queued' CHECK (state IN ('queued','running','done','failed','cancelled')),
  locked_at INTEGER,
  last_error TEXT,
  created_at INTEGER NOT NULL,
  updated_at INTEGER NOT NULL,
  UNIQUE (kind, key)
) STRICT;

CREATE INDEX idx_jobs_due ON jobs(state, run_at);

-- ----------------------------------------------------------------- caches

CREATE TABLE http_cache (
  key TEXT PRIMARY KEY,
  etag TEXT,
  last_modified TEXT,
  status INTEGER,
  body BLOB NOT NULL,
  fetched_at INTEGER NOT NULL,
  expires_at INTEGER NOT NULL
) STRICT;

CREATE TABLE images (
  url_hash TEXT PRIMARY KEY,
  url TEXT NOT NULL,
  path TEXT NOT NULL,
  width INTEGER,
  height INTEGER,
  bytes INTEGER NOT NULL,
  format TEXT,
  fetched_at INTEGER NOT NULL,
  last_used_at INTEGER NOT NULL
) STRICT;

CREATE INDEX idx_images_lru ON images(last_used_at);

CREATE TABLE recent_searches (
  query TEXT PRIMARY KEY,
  last_used_at INTEGER NOT NULL,
  count INTEGER NOT NULL DEFAULT 1
) STRICT;

CREATE TABLE notifications (
  id INTEGER PRIMARY KEY,
  kind TEXT NOT NULL,
  title_id INTEGER REFERENCES titles(id) ON DELETE CASCADE,
  payload_json TEXT,
  created_at INTEGER NOT NULL,
  read_at INTEGER
) STRICT;
```

### 4.3 Derived queries

```sql
-- Continue Watching: started, not complete, at least 30 seconds in.
CREATE VIEW v_continue AS
SELECT title_id, episode_id, position_sec, duration_sec, updated_at
FROM playback_state
WHERE completed = 0
  AND position_sec >= 30
  AND (duration_sec = 0 OR position_sec < duration_sec * 0.95)
ORDER BY updated_at DESC;

-- Library counts for the filter chips.
CREATE VIEW v_library_counts AS
SELECT status, COUNT(*) AS n FROM library GROUP BY status;

-- Titles whose offers expire within 30 days, for "Leaving soon".
CREATE VIEW v_expiring AS
SELECT DISTINCT o.title_id, o.region, o.provider_id, o.expires_at
FROM offers o
WHERE o.expires_at IS NOT NULL
  AND o.expires_at BETWEEN strftime('%s','now') AND strftime('%s','now') + 30*86400;
```

Next-up logic lives in Rust, not SQL: for a series, the first episode with no completed `playback_state` in season order, or the next episode after the latest completed one. Specials are excluded unless the user enables them.

### 4.4 Migrations, backup and recovery

- Migrations: `migrations/0001_init.sql`, `0002_...`, applied in order in a transaction; `schema_migrations` records version/applied_at/note; `PRAGMA user_version` mirrors the latest. A migration test opens a DB at every prior version and upgrades.
- Backup: `VACUUM INTO 'marquee-backup-<ts>.db'` to a temp file, `PRAGMA integrity_check`, fsync, atomic rename. Keep the newest 3 automatic safety copies; user exports go through a native save dialog.
- Backup contents: library, progress, history, settings, collections, accounts metadata (no tokens), offers, calendar, extensions (optional, disabled on restore). Images are not included.
- Restore: open read-only, check `integrity_check`, `user_version <= current`, required tables/columns, size cap. Copy to a temp DB, run migrations, then swap on restart. Make a safety copy first. Restore extensions disabled and `community` until reviewed. Never import a backup with `trust='verified'` without a signature.
- Corruption: startup quarantine (rename `marquee.db` + `-wal`/`-shm` to a timestamped folder), start fresh, show a native recovery dialog with Retry / Open data folder / Quarantine. Never delete silently.
- Portable mode P2: data beside the executable, with a clear warning; OAuth scheme registration is the blocker.

### 4.5 Retention

| Data | Default | Setting |
|---|---|---|
| History | Forever | 30/90/365 days |
| Playback sessions | 365 days | — |
| Offers | 180 days | — |
| Offer changes | 365 days | — |
| Jobs done | 30 days | — |
| Extension logs | 30 days / 500 per ext | — |
| Images | 512MB / 30 days | Cache size |
| Recent searches | 50 | Clear |
| Notifications | 90 days | — |
| Sync tombstones | 90 days | — |

"Clear all local data" removes the DB, WAL/SHM, image cache, settings, WebView profile and keyring entries; it does not remove user downloads or backups unless separately confirmed.

---

## 5. IPC contract

### 5.1 Rules

- Rust command names `snake_case`; serde `rename_all = "camelCase"` for fields; TS types generated.
- Event names prefixed `marquee/v1/`.
- Every command returns `Result<T, AppError>`; no exceptions cross the bridge.
- No `any`; no raw paths for sensitive operations; no URLs accepted from the WebView for playback or opening without validation.
- All commands `async`; the UI never blocks on a sync command.
- Capabilities allowlist invoke names; asset scope only the image cache; shell open only validated HTTPS URLs.
- IPC bindings checked in CI; a command without a binding fails the build.

### 5.2 Core types

```ts
export type MediaKind = "movie" | "series" | "anime";
export type LibraryStatus = "planned" | "watching" | "paused" | "completed" | "dropped";
export type Monetization = "flatrate" | "free" | "ads" | "rent" | "buy" | "addon";
export type Origin = "player" | "manual" | "smtc" | "trakt" | "anilist" | "jellyfin" | "plex" | "import";

export type AppError = {
  code: AppErrorCode;
  message: string;
  diagnosticsId: string;
  retryAfterSec?: number;
  details?: Record<string, unknown>;
};

export type AppErrorCode =
  | "NETWORK_OFFLINE" | "NETWORK_TIMEOUT" | "TMDB_429" | "TMDB_401"
  | "ANILIST_429" | "TRAKT_429" | "AUTH_REQUIRED" | "AUTH_EXPIRED"
  | "DB_BUSY" | "DB_CORRUPT" | "NOT_FOUND" | "CONFLICT" | "VALIDATION"
  | "GEO_UNAVAILABLE" | "REGION_UNSUPPORTED"
  | "MEDIA_SERVER_UNREACHABLE" | "MEDIA_SERVER_AUTH"
  | "PLAYER_ERROR" | "STREAM_HOST_DENIED" | "STREAM_INVALID"
  | "EXT_TIMEOUT" | "EXT_OOM" | "EXT_DENIED" | "EXT_INVALID" | "EXT_UNTRUSTED"
  | "PATH_DENIED" | "UPDATE_FAILED" | "INTERNAL";

export type Bootstrap = {
  appVersion: string;
  schemaVersion: number;
  region: string;
  language: string;
  theme: "system" | "dark" | "light";
  onboardingComplete: boolean;
  providers: Provider[];
  accounts: AccountSummary[];
  servers: MediaServerSummary[];
  features: FeatureFlags;
  lastSyncAt: number | null;
};

export type TitleSummary = {
  id: number;
  kind: MediaKind;
  title: string;
  year: number | null;
  posterUrl: string | null;
  backdropUrl: string | null;
  blurhash: string | null;
  voteAverage: number | null;
  genres: string[];
  providers: ProviderBadge[];
  inLibrary: boolean;
  progress: ProgressSummary | null;
};

export type ProgressSummary = {
  episodeId: number;
  season: number | null;
  episode: number | null;
  positionSec: number;
  durationSec: number;
  percent: number;
  updatedAt: number;
};

export type TitleDetail = TitleSummary & {
  originalTitle: string | null;
  overview: string | null;
  tagline: string | null;
  runtimeMin: number | null;
  status: string | null;
  contentRating: string | null;
  originalLanguage: string | null;
  externalIds: ExternalId[];
  seasons: SeasonSummary[];
  credits: Credit[];
  videos: Video[];
  offers: Offer[];
  recommendations: TitleSummary[];
  mediaSources: MediaSourceSummary[];
  library: LibraryEntry | null;
  nextUp: NextUp | null;
  stale: boolean;
  lastCheckedAt: number | null;
};

export type Offer = {
  id: number;
  region: string;
  provider: Provider;
  monetization: Monetization;
  quality: string | null;
  price: { amountCents: number; currency: string } | null;
  deepLink: string | null;
  source: string;
  confidence: number;
  observedAt: number;
  expiresAt: number | null;
};

export type Section = {
  id: string;
  title: string;
  kind: "hero" | "continue" | "poster" | "wide" | "top10" | "service" | "list";
  items: TitleSummary[];
  stale: boolean;
};

export type HomePayload = {
  sections: Section[];
  region: string;
  generatedAt: number;
  stale: boolean;
};
```

### 5.3 Commands

| Command | Signature | Notes |
|---|---|---|
| `app_bootstrap` | `() => Promise<Bootstrap>` | Settings, region, accounts, servers, feature flags |
| `app_set_region` | `(region: string) => Promise<void>` | Invalidates offers; schedules refresh |
| `app_set_theme` | `(theme: "system"\|"dark"\|"light") => Promise<void>` | Writes setting; applies immediately |
| `catalog_home` | `(input: { region: string; force?: boolean }) => Promise<HomePayload>` | Cached first, jobs refresh |
| `catalog_search` | `(input: SearchInput) => Promise<SearchPage>` | Local + remote merge; `page`, `kind`, `region` |
| `catalog_browse` | `(input: BrowseInput) => Promise<Page<TitleSummary>>` | Discover filters |
| `catalog_title` | `(input: { id: number; force?: boolean }) => Promise<TitleDetail>` | Cached; stale flag |
| `catalog_title_by_external` | `(input: { source: string; externalId: string; kind?: MediaKind }) => Promise<TitleDetail>` | Resolve/upsert |
| `catalog_season` | `(input: { titleId: number; season: number }) => Promise<SeasonDetail>` | Episodes |
| `catalog_resolve_extension` | `(input: { extensionId: string; ref: MediaRef }) => Promise<TitleDetail>` | Imports a source title into canonical cache, marked |
| `library_list` | `(input?: { status?: LibraryStatus; query?: string }) => Promise<LibraryEntry[]>` | |
| `library_upsert` | `(input: LibraryUpsert) => Promise<LibraryEntry>` | Status/rating/favorite/notes |
| `library_remove` | `(titleId: number) => Promise<void>` | Keeps history; tombstone for sync |
| `progress_set` | `(input: ProgressSet) => Promise<ProgressSummary>` | Position/duration/completed |
| `progress_mark_watched` | `(input: { titleId: number; episodeId?: number; watched: boolean }) => Promise<void>` | Toggle |
| `progress_mark_all` | `(input: { titleId: number; throughEpisode: number }) => Promise<void>` | Capped at 10,000 |
| `history_list` | `(input?: { limit?: number; before?: number }) => Promise<HistoryEntry[]>` | |
| `history_remove` | `(historyId: number) => Promise<void>` | Soft delete |
| `continue_list` | `() => Promise<ContinueEntry[]>` | One row per title |
| `calendar_range` | `(input: { from: number; to: number }) => Promise<CalendarEntry[]>` | Local timezone grouping in UI |
| `availability_for` | `(input: { titleId: number; region: string; force?: boolean }) => Promise<Offer[]>` | |
| `availability_changes` | `(input: { since: number; region: string }) => Promise<OfferChange[]>` | Library-aware |
| `providers_list` | `(region: string) => Promise<Provider[]>` | With user enabled flags |
| `provider_set_enabled` | `(input: { providerId: number; enabled: boolean }) => Promise<void>` | |
| `offer_open` | `(offerId: number) => Promise<void>` | Validates and opens the browser |
| `deep_link_open` | `(input: { titleId: number; providerId: number }) => Promise<void>` | Exact or search URL |
| `account_connect` | `(service: "trakt"\|"anilist") => Promise<AccountSummary>` | Opens browser/device flow |
| `account_disconnect` | `(accountId: number) => Promise<void>` | Revokes + deletes keyring |
| `account_sync_now` | `(accountId: number) => Promise<SyncResult>` | Single-flight |
| `accounts_list` | `() => Promise<AccountSummary[]>` | |
| `media_server_add` | `(input: MediaServerAdd) => Promise<MediaServerSummary>` | Jellyfin/Plex/local |
| `media_server_test` | `(serverId: string) => Promise<MediaServerHealth>` | |
| `media_server_remove` | `(serverId: string) => Promise<void>` | |
| `media_server_browse` | `(input: { serverId: string; parentId?: string; query?: string }) => Promise<MediaItem[]>` | |
| `media_server_match` | `(input: { mediaItemId: number; titleId: number }) => Promise<void>` | Manual match |
| `player_open` | `(input: PlaybackRequest) => Promise<void>` | Rust resolves and validates |
| `player_command` | `(command: PlayerCommand, value?: number) => Promise<void>` | play/pause/seek/volume/subs/next |
| `player_stop` | `() => Promise<void>` | |
| `player_state` | `() => Promise<PlayerState>` | |
| `smtc_status` | `() => Promise<SmtcStatus>` | Enabled/supported/last suggestion |
| `smtc_set_enabled` | `(enabled: boolean) => Promise<void>` | Opt-in |
| `smtc_resolve` | `(input: { suggestionId: string; action: "accept"\|"dismiss"\|"choose" }) => Promise<void>` | |
| `extensions_list` | `() => Promise<ExtensionSummary[]>` | |
| `extension_install` | `() => Promise<ExtensionSummary>` | Native file dialog; PathAuthority |
| `extension_enable` | `(input: { id: string; enabled: boolean; grants: string[] }) => Promise<void>` | Permission sheet |
| `extension_remove` | `(id: string) => Promise<void>` | Deletes code/storage/logs |
| `extension_update` | `(id: string) => Promise<ExtensionSummary>` | File dialog; diff prompt |
| `extension_logs` | `(id: string, limit?: number) => Promise<ExtensionLog[]>` | |
| `extension_run` | `(input: { id: string; op: string; args: unknown }) => Promise<unknown>` | Dev/test panel |
| `settings_get` | `() => Promise<Settings>` | |
| `settings_set` | `(patch: Partial<Settings>) => Promise<Settings>` | Validated |
| `backup_export` | `() => Promise<{ path: string; bytes: number }>` | Native dialog |
| `backup_restore` | `() => Promise<void>` | Native dialog + validation + restart |
| `diagnostics_export` | `() => Promise<{ path: string; bytes: number }>` | Redacted local JSON |
| `clear_local_data` | `() => Promise<void>` | Confirmed in UI; restart |
| `updater_check` | `() => Promise<UpdateStatus>` | |
| `updater_install` | `() => Promise<void>` | Downloads + restarts on consent |

### 5.4 Events

| Event | Payload | When |
|---|---|---|
| `marquee/v1/progress` | `{ titleId, episodeId, positionSec, durationSec, completed }` | Player/SMTC/manual update |
| `marquee/v1/library_changed` | `{ titleId, status }` | Upsert/remove |
| `marquee/v1/sync_status` | `{ accountId, state, pending, lastError? }` | Queue changes |
| `marquee/v1/account_changed` | `AccountSummary` | Connect/disconnect/expiry |
| `marquee/v1/availability_changed` | `{ titleId, region }` | Offer refresh |
| `marquee/v1/job_status` | `{ kind, key, state, lastRun, nextRun, error? }` | Diagnostics/settings |
| `marquee/v1/ext_log` | `{ extensionId, level, message, at }` | Live log viewer |
| `marquee/v1/online_changed` | `{ online: boolean }` | Network probe |
| `marquee/v1/player_event` | `PlayerEvent` | Position/state/ended/error |
| `marquee/v1/smtc_candidate` | `SmtcSuggestion` | Auto-track detection |
| `marquee/v1/update_available` | `UpdateStatus` | Updater |
| `marquee/v1/toast` | `{ tone, title, body?, action? }` | Non-blocking notices |

### 5.5 Path and URL authority

- File dialogs run in Rust and return a one-use `PathAuthority` token bound to the chosen path and operation. The WebView never sends a raw path for backup, restore, extension install, or export.
- `offer_open`/`deep_link_open` validate `https`, host, provider match, and no credentials; then `tauri-plugin-opener`. Never open `file:`, `javascript:`, `data:`, or a custom scheme from a title/offer.
- `player_open` does not accept a URL from the WebView. It accepts a source id; Rust resolves the stream and passes it to the player.
- Extension stream URLs go through `security::stream::validate`: scheme, host against `mediaOrigins`, private IP block, no credentials, no `--` prefix, max length, no control characters. Headers are allowlisted (`Authorization`, `Cookie`, `Referer`, `User-Agent`, `Origin`); values are capped and redacted in logs.
- Local file playback uses a one-use file token from the native dialog, not an arbitrary path.

---

## 6. Extension API (draft v1.0)

### 6.1 Goals

- Let a user add a legal catalog, a metadata source, an availability source, or a personal media source without shipping that code in the app.
- Keep the host small enough to audit. One bridge, no filesystem, no process, no ambient network.
- Make trust visible and revocable.
- Never become a vehicle for paid-service piracy.

### 6.2 Package

A `.mqx` file is a zip:

```
manifest.json
index.js          bundled, max 2MB
icon.png          optional, 256×256, max 256KB
README.md         optional
LICENSE           optional
```

Limits: archive 4MB, 64 entries, no path traversal, no absolute paths, no symlinks, no duplicate names, no encrypted entries, no nested archives. Code is stored as a BLOB in SQLite and never extracted to disk. Name the file `<id>-<version>.mqx`.

### 6.3 Manifest

```json
{
  "id": "app.marquee.archive",
  "name": "Internet Archive — Public Domain",
  "version": "1.0.0",
  "apiVersion": "1.0",
  "kind": "provider",
  "entry": "index.js",
  "icon": "icon.png",
  "description": "Public-domain films from the Internet Archive.",
  "license": "MIT",
  "homepage": "https://archive.org",
  "minAppVersion": "0.1.0",
  "capabilities": ["catalog", "metadata", "stream"],
  "content": {
    "types": ["movie"],
    "regions": ["*"],
    "languages": ["en"]
  },
  "permissions": {
    "network": [
      {
        "origin": "https://archive.org",
        "paths": ["/advancedsearch.php", "/metadata/*", "/download/*"],
        "methods": ["GET"]
      }
    ],
    "mediaOrigins": ["https://archive.org", "https://*.archive.org"],
    "storageKb": 512,
    "privateNetwork": false
  },
  "legal": {
    "kind": "public-domain",
    "statement": "Only plays items whose item-level license is public domain or Creative Commons.",
    "termsUrl": "https://archive.org/about/terms.php",
    "contact": "https://archive.org/about/contact.php"
  }
}
```

Rules:

- `id` is stable reverse-DNS. `apiVersion` is `1.0`. `minAppVersion` uses semver.
- `capabilities` is a subset of `catalog`, `metadata`, `availability`, `stream`, `tracking` (reserved), `artwork` (reserved).
- `content.types` uses `movie`, `series`, `anime`.
- `permissions.network` rules are origin + path prefix, optional trailing `*`, default HTTPS port only, explicit port narrows. Redirects must also match. `mediaOrigins` is a separate, narrower list for stream/subtitle/image hosts.
- `permissions.privateNetwork` is only allowed for `user-library` sources and requires a second explicit user grant at install; it never permits arbitrary LAN scanning.
- `legal.kind` is one of `public-domain`, `creative-commons`, `user-library`, `official-free`, `local-files`, `metadata-only`. A `stream` capability requires one of the playable kinds. `paid-service`, `drm`, `unknown` are rejected.
- The manifest cannot choose its trust level. Rust computes `builtin`, `verified`, `community`, or `local`.
- A package cannot change its `id` on update. A different id is a separate install.

### 6.4 Provider interface

The package assigns one frozen global, `globalThis.marquee`. Methods may be sync or return a Promise; the host drains the microtask queue and awaits with a deadline.

```ts
type MaybePromise<T> = T | Promise<T>;

export interface MarqueeProvider {
  readonly id: string;
  readonly name: string;
  readonly version: string;

  catalog?: {
    list(input: CatalogListInput): MaybePromise<CatalogPage>;
    search(input: CatalogSearchInput): MaybePromise<CatalogPage>;
  };

  metadata?: {
    get(ref: MediaRef): MaybePromise<MediaDetail>;
  };

  availability?: {
    list(ref: MediaRef, region: string): MaybePromise<Offer[]>;
  };

  stream?: {
    resolve(ref: PlaybackRef): MaybePromise<StreamSource[]>;
  };

  // Reserved. Not available to community packages in v1.
  tracking?: never;
}

export type CatalogListInput = {
  kind: "movie" | "series" | "anime";
  page: number;
  region?: string;
  language?: string;
  genre?: string;
  sort?: "popular" | "recent" | "rating" | "title";
};

export type CatalogSearchInput = {
  query: string;
  kind?: "movie" | "series" | "anime";
  page: number;
  region?: string;
  language?: string;
};

export type CatalogPage = {
  items: MediaSummary[];
  page: number;
  hasNext: boolean;
  total?: number;
};

export type MediaSummary = {
  id: string;                 // extension-local, stable, never a float
  kind: "movie" | "series" | "anime";
  title: string;
  originalTitle?: string;
  year?: number;
  posterUrl?: string;
  backdropUrl?: string;
  overview?: string;
  score?: number;             // 0–10
  genres?: string[];
  externalIds?: ExternalId[];
};

export type MediaRef = {
  id: string;
  kind: "movie" | "series" | "anime";
  season?: number;
  episode?: number;
  externalIds?: ExternalId[];
};

export type ExternalId = {
  source: "tmdb" | "imdb" | "tvdb" | "anilist" | "mal" | "trakt";
  id: string;
};

export type MediaDetail = MediaSummary & {
  status?: "airing" | "finished" | "upcoming" | "unknown";
  runtimeMin?: number;
  contentRating?: string;
  languages?: string[];
  seasons?: Season[];
  cast?: { name: string; role?: string; imageUrl?: string }[];
  videos?: { name: string; url: string; site: "youtube" | "vimeo" | "other"; type: string }[];
  legal?: LegalInfo;
};

export type Season = {
  number: number;
  name?: string;
  episodes: Episode[];
};

export type Episode = {
  id: string;
  season: number;
  number: number;
  title?: string;
  overview?: string;
  stillUrl?: string;
  airDate?: string;           // YYYY-MM-DD
  runtimeMin?: number;
};

export type PlaybackRef = {
  media: MediaRef;
  episode?: { id?: string; season: number; number: number };
};

export type Offer = {
  region: string;             // ISO 3166-1 alpha-2
  providerSlug: string;       // canonical slug; host maps to provider row
  monetization: "flatrate" | "free" | "ads" | "rent" | "buy";
  quality?: "sd" | "hd" | "fhd" | "uhd";
  price?: { amountCents: number; currency: string };
  deepLink?: string;          // https only
  expiresAt?: string;         // ISO 8601
};

export type StreamSource = {
  kind: "hls" | "dash" | "mp4" | "mkv" | "webm";
  url: string;                // https only, or a host-approved LAN origin
  quality?: "sd" | "hd" | "fhd" | "uhd";
  headers?: Record<string, string>;
  subtitles?: Subtitle[];
  audio?: { language: string; label?: string }[];
  expiresAt?: string;
  legal: LegalInfo;
};

export type Subtitle = {
  language: string;
  label?: string;
  url: string;                // https or data:text/vtt; no file paths
  format?: "vtt" | "srt" | "ass";
};

export type LegalInfo = {
  kind: "public-domain" | "creative-commons" | "user-library" | "official-free" | "local-files";
  licenseUrl?: string;
  attribution?: string;
  sourceUrl?: string;
};
```

Validation at the boundary:

- Drop malformed rows with a log, never crash.
- Cap arrays: 200 catalog items, 100 seasons, 500 episodes, 50 offers, 20 streams, 50 subtitles.
- Cap strings: title 4KB, id 2KB, overview 32KB, URL 8KB, header value 4KB, header name 256B.
- Drop duplicate ids, negative episode numbers, NaN/∞ scores, prices below 0, invalid regions, non-HTTPS links.
- A stream must have a legal kind and a URL that passes the host check. A stream with `drm`, `licenseUrl`, `infoHash`, `magnet`, `torrent`, `embed`, `iframe`, `file`, `exec`, or a `javascript:`/`data:` video URL is rejected with `EXT_INVALID` and logged as a policy violation.

### 6.5 Operations and deadlines

| Operation | Required capability | Deadline | Max response |
|---|---|---|---|
| `catalog.list` | catalog | 8s | 1MB |
| `catalog.search` | catalog | 8s | 1MB |
| `metadata.get` | metadata | 8s | 1MB |
| `availability.list` | availability | 8s | 256KB |
| `stream.resolve` | stream | 15s | 256KB |
| `health.check` | any | 3s | 64KB |

One call at a time per extension; global semaphore 4; a queue with a 30s cap. Cold runtime target < 50ms; warm call overhead < 5ms. If cold start exceeds 50ms, cache compiled bytecode before adding features.

### 6.6 Bridge globals (frozen)

- `net.fetch(url, opts)` — GET/POST only, host allowlist checked on the URL and every redirect, 10s timeout, 5MB body cap, no cookies/host auth, headers allowlist. Returns `{ status, headers, body }`.
- `html.select(html, selector, opts?)` — Rust `scraper`, not a JS DOM. Caps: 500 nodes, 64KB text/node, 256KB html/node only with `{ html: true }`, 64 attrs, 1MB total, deadline check inside the loop. Default returns text + attrs.
- `html.attr(html, selector, name)` — first match or `null`.
- `crypto.sha256(text)`, `crypto.hmacSha256(key, text)`, `crypto.randomBytes(n)`.
- `base64.encode/decode`.
- `storage.get/set/remove` — namespaced, 1MB total, keys 256B, values 256KB; DPAPI-encrypted at rest; plaintext to the extension.
- `log.info/warn/error` — redacted, 4KB per line, ring buffer.
- No `fs`, `process`, `env`, `require`, `eval`, `Function`, `WebSocket`, `XMLHttpRequest`, `fetch` (alias to `net.fetch`), `setTimeout`/`setInterval` (host deadlines only), `console` (mapped to log). No DOM.

### 6.7 Trust levels

| Trust | How | UI | Capabilities |
|---|---|---|---|
| `builtin` | Compiled into the app, signed by the app build | "Built in" | All built-in providers |
| `verified` | Signed registry entry, Ed25519 verified, reviewed | "Verified" + publisher | Catalog/metadata/availability/stream; tracking P2 |
| `community` | Sideloaded `.mqx`, unsigned | Amber "Unsigned" + permission sheet | Catalog/metadata/availability/stream; no tracking |
| `local` | Developer mode, loaded from a folder | "Developer" + reload | Same as community, with devtools/logs |

Trust is computed by Rust; a manifest cannot request a level. A backup restore cannot produce `verified`; restored packages are `community` and disabled until reviewed. A registry revocation disables the package immediately and keeps its data for 30 days.

### 6.8 Install, update, remove, revoke

**Install:**

1. User clicks Install; Rust opens the file dialog and returns a `PathAuthority` token.
2. Read the zip with caps; reject traversal, symlinks, duplicates, encrypted entries, oversize.
3. Parse and validate the manifest; check `apiVersion`, `minAppVersion`, capability/host grammar, legal attestation.
4. If the id exists, treat as an update: compare manifest and code hash.
5. Verify signature if present: Ed25519 over a canonical JSON manifest + code sha256; registry key pinned by URL. Invalid signature → refuse (`EXT_UNTRUSTED`).
6. Compute trust from the source, never from the file.
7. Show a permission sheet: publisher, trust, capabilities, hosts, media origins, storage, private-network flag, legal kind, what it can read, what it cannot do. Enable only after explicit consent.
8. Store code/manifest/grants; run `health.check`; show the result. A failed health check leaves it disabled with a readable error.

**Update:**

- Same id required. A different id is a new install.
- If code, name, version, apiVersion, capabilities, hosts, media origins, private-network or legal kind changed, show a diff sheet. Added hosts/capabilities are called out separately. No silent escalation.
- Keep the previous code BLOB for one rollback generation. If the new version fails health check, offer Roll back.
- A byte-identical package is a no-op.

**Remove:**

- Delete code, manifest, grants, storage, logs. Remove `media_items` for the extension. Keep canonical titles/library entries that were matched, but mark the source relation gone. A source-only title with no other source is hidden from browse and shown as "source removed" in the library with a Remove action.
- Do not leave orphan Continue cards. This is a direct lesson from Kaminari M-08.

**Revoke:**

- Registry revocation list (`id`, `version range`, `reason`, `signature`). Check daily. Disable immediately, toast once, keep data 30 days, show the reason and an uninstall action.

### 6.9 Limits and failure modes

- Memory 64MB, stack 1MB, timeout 8s/15s; one runtime per call; fresh context.
- Timeout kills the context, returns `EXT_TIMEOUT`, greys out the source for 60s, and logs a diagnostics id.
- OOM returns `EXT_OOM`, disables the extension, and suggests an update.
- A bridge denial returns `EXT_DENIED`, logs the host and reason, and never retries.
- A crash in the host is caught; the app stays up. A bad extension cannot take down the UI.
- Rate limit per extension: 60 bridge calls/minute, 30 fetch calls/minute; a burst cap of 10. Exceed → `RATE_LIMITED` with a retry hint.
- Logs: 500 entries/30 days, messages 4KB, context 8KB, redacted. No response bodies, tokens, or cookies.

### 6.10 Registry (P1)

A signed JSON file:

```json
{
  "schema": 1,
  "generatedAt": "2026-11-20T00:00:00Z",
  "keys": [{ "id": "marquee-registry-1", "alg": "ed25519", "publicKey": "base64..." }],
  "extensions": [
    {
      "id": "app.marquee.archive",
      "name": "Internet Archive — Public Domain",
      "version": "1.0.0",
      "apiVersion": "1.0",
      "minAppVersion": "0.1.0",
      "downloadUrl": "https://.../app.marquee.archive-1.0.0.mqx",
      "sha256": "hex...",
      "signature": "base64...",
      "capabilities": ["catalog", "metadata", "stream"],
      "legal": { "kind": "public-domain" },
      "publisher": "Marquee"
    }
  ],
  "revoked": [
    { "id": "bad.example", "reason": "Policy violation", "at": "2026-11-01T00:00:00Z", "signature": "base64..." }
  ]
}
```

Rules: pinned keys per registry URL; no arbitrary registry URLs in v1; a registry entry is not a security review by itself; the app still shows the permission sheet. Moderation policy: no paid-service streams, DRM, torrents, credential phishing, malware, private-network scanning, or unlicensed catalogs. Takedown contact and a 30-day review SLA. The app ships no registry entries that violate the policy.

### 6.11 Sample packages

- `extensions/archive-public-domain/` — Internet Archive search, metadata, episode/file selection, public-domain license check, mp4 stream. This is the reference package and the install test.
- `extensions/template/` — a skeleton with `manifest.json`, `index.js`, `README.md`, and fixture tests.
- `extensions/local-fixture/` — a developer package that serves a local HLS/MP4 fixture; only loads in developer mode; used by E2E tests.

### 6.12 Kaminari mapping

| Kaminari | Marquee |
|---|---|
| `.kext` | `.mqx` |
| `search(q, page)` | `catalog.search({ query, page })` |
| `getShow(id)` + `getEpisodes(showId)` | `metadata.get(ref)` returning seasons/episodes |
| `resolveEpisode(ep)` | `stream.resolve({ media, episode })` |
| `net.fetch`, `html.select`, `crypto`, `storage`, `logger` | Same names and caps, plus `mediaOrigins` |
| Trust `builtin`/`sideloaded` | `builtin`/`verified`/`community`/`local` |
| No package signature | Ed25519 registry signature + pinned keys |
| Mangayomi/Aniyomi shim | Removed |
| Embed proxy | Removed; no third-party WebView |
| Sync via the extension | Host-owned Trakt/AniList/Jellyfin/Plex only |
| 5s/10s timeouts | 8s/15s (async-capable) |
| One runtime per call | Same |
| 64MB memory, 1MB stack | Same |
| DPAPI extension storage | Same |
| `max 2MB code`, 4MB archive | Same |

---

## 7. Product and UX

### 7.1 Visual direction

**Ember Cinema** is the chosen direction (`docs/design/DESIGN-DIRECTIONS.md`): warm near-black, ember amber, Fraunces display, Inter UI, JetBrains Mono timecodes, fine film grain, solid warm panels, glass only for overlays. It is deliberately distinct from Kaminari's indigo/void identity. Tokens are defined in that document; this plan does not duplicate them.

The design contract:

- 44px custom titlebar, 232px sidebar, content max 1600px (main), 1440px (reading).
- Hero ≤ 452px, dual scrim, one primary action, at most three actions.
- Service rail directly under the hero, frosted tiles, real brand marks, chevrons.
- Continue Watching as 16:9 wide cards with remaining time and provider badge.
- Poster cards 2:3, score chip, one-line title, caption, 3px progress.
- Top 10 with oversized outlined numerals.
- Detail: 300px banner, 196px overlapping poster, serif title, tabs, right fact rail, where-to-watch tiles.
- Motion: 140–160ms hover, 320ms image settle, 600ms hero crossfade, 320ms modal, 250ms toast; transform/opacity only; reduced motion kills drift/zoom/autoplay.
- Every async view has loading, empty, error and offline states. No blank panels. No layout shift.

### 7.2 Navigation and IA

Six primary destinations in the sidebar:

1. **Home** — resume, discover, services, new/leaving.
2. **Browse** — Movies / Shows / Anime tabs, filters, sort, service filter.
3. **Library** — statuses, progress, history, stats tab.
4. **Calendar** — next episodes, week view, beyond.
5. **Extensions** — installed providers, install, logs.
6. **Settings** — general, appearance, playback, sources, accounts, privacy, advanced, about.

Global: search palette (`Ctrl K`), profile/accounts menu, sync indicator, offline banner, update chip, `?` shortcuts. Stats lives as a Library tab and a `/stats` route. The palette is the only modal on launch (and only when invoked); no promo modals, no CAPTCHA, no setup wizard after onboarding.

2026 guidance says four to five primary destinations for mobile/TV. Desktop sidebars can carry six without hiding content; the test is whether each is a place, not a settings page. Extensions and Settings are places in this product. If usability testing shows overload, fold Extensions into Settings → Sources and keep five.

### 7.3 Screen inventory

| # | Screen | Route | Priority | Purpose | Key elements | States |
|---|---|---|---|---|---|---|
| 1 | Onboarding | `/onboarding` | P0 | Set region, services, accounts, servers, privacy | 6 steps, progress, skip, back, finish | loading (region detect), error (network), offline (local-only) |
| 2 | Home | `/` | P0 | Resume and discover | Hero, service rail, continue, trending, top 10, new/leaving, anime, servers, public domain | skeleton, empty (new user), error, offline, stale |
| 3 | Browse — Movies | `/browse/movies` | P0 | Discover movies | Filters (genre, year, service, sort), grid, infinite scroll | loading, empty, error, offline |
| 4 | Browse — Shows | `/browse/shows` | P0 | Discover series | Same + airing filter | same |
| 5 | Browse — Anime | `/browse/anime` | P0 | Discover anime | Season, format, status, AniList score, service | same |
| 6 | Search results | `/search?q=` | P0 | Full results | Grouped Library/TMDB/AniList, filters, recent | loading, empty, error, offline, rate-limited |
| 7 | Title — movie | `/title/:id` | P0 | Decide and act | Hero, poster, actions, where to watch, story, cast, trailer, more like this | loading, not found, error, stale, offline, no offers |
| 8 | Title — series | `/title/:id` | P0 | Pick an episode | Seasons, episode list, progress, next up, where to watch per season | same + season loading |
| 9 | Title — anime | `/title/:id` (`kind=anime`) | P0 | Anime-specific tracking | AniList score, relations, airing, official links, episode offset | same + mapping warning |
| 10 | Library | `/library` | P0 | Manage the collection | Status chips + counts, sort, grid/list, progress, rating, notes | loading, empty, error, offline |
| 11 | History | `/library/history` | P1 | Recent activity | Day groups, title, episode, origin, relative time | loading, empty, error |
| 12 | Stats | `/library/stats` | P1 | Insight | Hours, titles, episodes, services, streak, top genres | loading, empty (no data) |
| 13 | Calendar | `/calendar` | P0 | Know what's next | Next-up card, 7-day chips, timeline, beyond week, timezone note | loading, empty, error, offline |
| 14 | Search palette | overlay | P0 | Fast navigation | Input, grouped results, actions, recents, keyboard | loading, empty, error, offline |
| 15 | Extensions | `/extensions` | P0 | Install and manage providers | Installed list, trust badge, hosts, enable, logs, install | empty, error, disabled, update available, revoked |
| 16 | Extension detail | `/extensions/:id` | P1 | Inspect and test | Manifest, permissions, hosts, legal, health, test search, logs | loading, error, disabled, timeout |
| 17 | Settings — General | `/settings/general` | P0 | Region, language, startup, updates | Region, language, startup view, update channel | saved, error |
| 18 | Settings — Appearance | `/settings/appearance` | P0 | Theme, density, motion | System/Dark/Light, reduced motion, grain | saved |
| 19 | Settings — Playback | `/settings/playback` | P0 | Player behavior | Autoplay next, skip intro? (P1), subtitle size, hardware decode, audio | saved, unavailable |
| 20 | Settings — Sources | `/settings/sources` | P0 | Services and servers | Provider toggles, Jellyfin/Plex, local folders, extension list | loading, error, offline |
| 21 | Settings — Accounts | `/settings/accounts` | P0 | Trakt/AniList | Connect, status, last sync, pending, disconnect | connected, expired, error, syncing |
| 22 | Settings — Privacy | `/settings/privacy` | P0 | Control data | History retention, auto-track, diagnostics, clear data | saved, confirm |
| 23 | Settings — Advanced | `/settings/advanced` | P1 | Diagnostics, jobs, backup | Job queue, logs, export, backup/restore, cache | loading, error |
| 24 | Settings — About | `/settings/about` | P0 | Attribution and version | Logos, notices, licenses, version, update | — |
| 25 | Player | `/watch/:titleId/:episodeId?` | P0 | Watch | libmpv surface, controls, subs, audio, next up, error | buffering, playing, paused, ended, error, offline |
| 26 | Where to watch | sheet | P0 | Choose a legal option | Offer groups, provider, price, quality, open, attribution | loading, empty, error, stale |
| 27 | Add to library | sheet | P0 | Set status/rating | Status, rating, favorite, notes, save | saving, error |
| 28 | Sync conflict | dialog | P1 | Resolve a mismatch | Local vs remote, keep one, keep both, remember | — |
| 29 | Diagnostics | `/settings/diagnostics` | P1 | Support | Report summary, copy, export, redaction note | generating, error |
| 30 | Fatal / recovery | native | P0 | Recover from DB failure | Error code, data folder, retry, quarantine | — |

### 7.4 Onboarding flow

1. **Welcome** — one sentence: "One library for everything you watch." Explain the legal model in one line: "We open the service you already pay for; we never bypass DRM." Continue.
2. **Region and language** — detect Windows region/locale; allow override; explain that availability is region-specific.
3. **Your services** — a grid of provider logos. Select the ones you have. This drives Home and availability. "None yet" is allowed.
4. **Connect tracking (optional)** — Trakt and AniList cards, with "Skip for now". Trakt device code shown inline; AniList opens the browser.
5. **Your media (optional)** — Jellyfin/Plex discovery/manual URL, or "Add local folder later". Explain that playback happens from the user's server.
6. **Privacy and auto-track** — history retention, auto-track off by default, diagnostics off. "Finish" starts the first sync and lands on Home with skeletons.

Skip is available after step 2; the app is usable local-only. Re-run onboarding from Settings.

### 7.5 Core flows

**Find → decide → watch:**

1. Search or browse → title detail.
2. The where-to-watch panel groups "Included with your services", "Free", "Rent", "Buy".
3. Best option is ringed in ember; shows quality/price/expiry.
4. Click "Open in Netflix" → validation → browser. A first-time sheet says "Opening Netflix in your browser."
5. On return, a toast: "Watched it? Mark it." Or the auto-track suggestion, if enabled.
6. Mark watched → optimistic library/progress update → sync queue if Trakt/AniList connected.

**Resume from Jellyfin:**

1. Home Continue shows the Jellyfin card with position and server badge.
2. Click → `player_open` with the media item id; Rust fetches PlaybackInfo, starts the stream, seeks to the saved position.
3. Progress posts to Jellyfin every 10s and writes locally; no Trakt scrobble unless the user opts into mirroring.
4. End → next episode sheet with a 10s countdown.

**Anime:**

1. Anime browse uses AniList seasonal/trending, TMDB artwork.
2. Detail shows AniList score, relations, airing schedule, official streaming links.
3. Episode numbering uses the AniList offset; a small "Numbering" note explains when TMDB differs.
4. Progress syncs to AniList if connected; Trakt only if the title is mapped and the user chooses.

**Install an extension:**

1. Extensions → Install → file picker.
2. Permission sheet: publisher, unsigned/verified, capabilities, hosts, legal kind, storage, private network.
3. Enable → health check → test search panel (developer surface).
4. The extension's catalog appears in Browse under "Sources" with a badge.
5. Update → diff sheet if anything changed; rollback available.
6. Remove → confirm; code/storage/logs deleted; library entries matched to canonical titles remain.

**Region change:**

1. Settings → General → Region.
2. Offers are marked stale; a job refreshes the new region.
3. Home rows re-filter; "Not available in <region>" explains gaps.
4. Keep old offers for 30 days for history? No; delete non-current region offers after refresh, keep `offer_changes`.

### 7.6 States and microcopy

| State | Treatment |
|---|---|
| Loading | Shape-matched skeleton, shimmer 1200ms; no spinner on first paint if cached data exists |
| Empty | Icon, H3, one body line naming the cause, one primary action + one link |
| Error | Code + plain message + Retry + "Copy diagnostics"; never a raw stack |
| Offline | Slim banner "Offline — showing cached data from <time>"; local actions still work |
| Stale | Inline "Checked 4h ago" + refresh icon; amber dot, not a modal |
| Rate limited | "AniList is limiting requests. Showing cached results. Retry in 42s." |
| Auth expired | "Trakt session expired. Reconnect." + button; no data loss |
| No offers | "Not on your services in <region>." + "See all providers" + "Set your services" |
| No region data | "We don't have availability for <region> yet." + change region |
| Server unreachable | "Jellyfin at 192.168.1.10 didn't answer. Check the server or try again." |
| Extension disabled | Grey card, last error, Enable/Update/Remove; no crash |
| Player error | Code, Retry, Try next source, Copy diagnostics; no infinite spinner |
| DB corrupt | Native dialog: Retry, Open data folder, Quarantine and start fresh |
| Update ready | Chip in titlebar + Settings; "Restart to update" |

Empty-state examples:

- Search: `No results for "frieren". Try romaji, an English title, or check the spelling.`
- Library: `Your library is empty. Add a title from Home or search.`
- Calendar: `Nothing airing in the next 7 days for your library.`
- Continue: `Nothing in progress. Start something from Home.`
- Extensions: `No extensions installed. Marquee works without them.`
- Offers: `No legal streaming option found in the US. Try another region or add the service you use.`

### 7.7 Component inventory

- **Shell:** `TitleBar`, `Sidebar`, `NavItem`, `SearchTrigger`, `SyncChip`, `OfflineBanner`, `UpdateChip`, `ToastHost`, `CommandMenu`.
- **Media:** `PosterCard`, `WideCard`, `ContinueCard`, `Hero`, `ServiceRail`, `ServiceTile`, `TopTenRow`, `Shelf`, `RatingChip`, `ProviderBadge`, `ProgressBar`, `BlurhashImage`, `PosterSkeleton`.
- **Detail:** `TitleHero`, `ActionRow`, `WhereToWatch`, `OfferGroup`, `OfferRow`, `SeasonPicker`, `EpisodeList`, `EpisodeRow`, `NextUpCard`, `CastRail`, `TrailerCard`, `ExternalLinks`, `RelationRail`.
- **Library:** `StatusChips`, `LibraryGrid`, `LibraryList`, `LibraryCard`, `HistoryList`, `StatsCards`, `CalendarStrip`, `CalendarTimeline`.
- **Player:** `PlayerSurface`, `PlayerControls`, `Scrubber`, `Volume`, `SubtitleMenu`, `AudioMenu`, `UpNext`, `PlayerError`.
- **Overlays:** `SearchPalette`, `Sheet`, `Dialog`, `ConfirmDialog`, `PermissionSheet`, `UpdateDiffSheet`, `SyncConflictDialog`.
- **Forms:** `RegionSelect`, `ProviderGrid`, `ServerForm`, `RatingInput`, `NotesField`, `ToggleRow`, `SettingRow`.
- **Feedback:** `EmptyState`, `ErrorState`, `Skeleton`, `Spinner`, `Toast`, `InlineNotice`, `StaleBadge`.

Each component has a Svelte 5 props interface, a keyboard contract, an aria contract, and a visual state matrix in Storybook-like fixtures (Vitest + Playwright screenshots). No component fetches directly; data comes from route loaders/stores.

### 7.8 Accessibility

- WCAG 2.2 AA: body contrast ≥ 7:1, captions ≥ 4.5:1, large text ≥ 3:1. Ember on warm black passes; verify with a token test in CI.
- Full keyboard map:
  - `Ctrl K` / `/` search; `Esc` closes the top layer; `?` shortcuts.
  - `1–6` nav; `G H` Home, `G B` Browse, `G L` Library, `G C` Calendar.
  - Grid: arrows move, `Enter` opens, `P` plays, `L` toggles library, `W` where to watch.
  - Detail: `Tab` through actions, `Enter` activates, `[`/`]` switch seasons, `N` next episode.
  - Player: `Space/K` play, `J/L` ±10s, arrows ±10s, `Shift+arrows` ±60s, `Up/Down` volume, `M` mute, `F` fullscreen, `T` fill, `V` subs, `,/.` speed, `0` reset, `N` next, `D` diagnostics, `Esc` back.
- Focus: 2px ember ring + 2px offset; focus trap in palette/sheets/player; restore focus on close; skip link.
- Screen readers: landmarks, labelled icon buttons, `aria-pressed` for toggles, `aria-selected` for tabs/episodes, live regions for toasts and player time on pause/seek (not during play).
- Motion: `prefers-reduced-motion` kills drift, zoom, shimmer, autoplay; all durations near zero.
- Zoom: 200% text, no clipping; 44px touch targets in the player and sheets.
- No color-only status: icons/text accompany green/amber/red.
- Captions: subtitle menu with language, size, background, position; remember per profile.
- High contrast theme P2; Windows forced-colors support P2.

### 7.9 Performance budgets

| Budget | Target | Measure |
|---|---|---|
| Cold start to interactive | < 700ms p95 | Release build, warm cache, mid-range laptop |
| Warm route transition | < 120ms | Home → detail |
| Poster grid | 60fps at 500 items | Virtualized, 240px thumbs, overscan 4 rows |
| Search local | < 40ms | FTS5 query + render |
| Search remote | < 600ms p95 | TMDB/AniList with debounce 200ms, abort |
| Detail paint | < 250ms cached | Blurhash + cached JSON |
| Play to first frame | < 1500ms p95 | Cached Jellyfin/Plex/Archive stream |
| Idle memory | < 300MB | Windows Task Manager, 10k library |
| Image cache | 512MB / 30 days | Disk usage |
| Installer | < 22MB | Before libmpv resources |
| DB size | < 150MB for 10k titles + 100k episodes | — |
| Battery | < 2% / hour idle | No polling when hidden |

Rules: virtualize every grid over 60 items; lazy-load images with IntersectionObserver; reserve aspect ratio; no layout shift; use `content-visibility` for offscreen rails; avoid backdrop blur on large surfaces; animate transform/opacity only; measure with release builds, not dev.

### 7.10 2026 streaming UI trends

**Adopt:**

- Continue Watching first and readable: wide cards with time left, provider badge, progress.
- Four to six primary destinations; sidebar on desktop; no hamburger.
- One confident hero, not a carousel of equals; slow zoom; one primary action.
- Service rail as a first-class filter, with real logos and user-selected services.
- Top 10 with oversized numerals; ranking is information.
- Editorial typography and a distinctive display face; warm/cinematic palette.
- Quiet tracking: one-tap watched, optimistic UI, clear sync status.
- Availability transparency: offer type, price, expiry, region, attribution.
- Semantic/typo-tolerant search; local-first recents; `Ctrl K`.
- Ambient, content-colored hero wash; grain; restrained glass overlays.

**Avoid:**

- Vertical short-video feeds (rights, attention, and desktop fit are wrong for v1).
- Autoplay with sound; autoplay carousels with seven dots.
- Full-page glassmorphism; blue-black sameness.
- Promo modals, CAPTCHA widgets, newsletter popups on launch.
- Star ratings with no source; 0–100 numbers presented as stars.
- Fake "Play" buttons for services the app cannot play.
- Mobile-first stretched layouts; 9px metadata lines.
- AI chat as the primary discovery surface; optional natural-language search is P2.

---

## 8. Implementation plan

### 8.1 Milestones

Estimates assume one experienced developer with AI assistance, part-time design review, and no major API surprises. Add 20–30% for a solo first Tauri app.

| Milestone | Duration | Scope | Exit criteria |
|---|---|---|---|
| **M0 Foundations** | 1 week | Repo, Tauri/Svelte shell, Tailwind/Ember tokens, router, typed IPC, DB + migrations, keyring, logging, error envelope, CI, updater skeleton | App launches, navigates 6 empty routes, DB migrates, a test command round-trips, CI green |
| **M1 Catalog** | 2 weeks | TMDB client, cache, images/blurhash, Home, Browse (Movies/Shows), search, title detail, seasons/episodes, offline states | Real TMDB data on Home/Browse/Detail; search < 600ms; images cached; offline works |
| **M2 Tracking** | 1.5 weeks | Library, statuses, progress, history, Continue, calendar (TMDB air dates), stats basic, search palette | Add/remove/progress/history; Continue resumes; calendar groups by local day |
| **M3 Availability** | 1.5 weeks | Provider registry, TMDB watch providers, offer groups, deep links, region, stale policy, attribution, library-aware new/leaving | Where-to-watch correct for US/GB/DE; deep links open; JustWatch/TMDB credits; stale labeled |
| **M4 Anime** | 1 week | AniList client, anime browse/detail, mapping offsets, airing, official links, AniList list sync | Anime browse/detail works; progress writes to AniList; 30/min respected |
| **M5 Media + Player** | 2 weeks | Jellyfin, Plex, libmpv, loopback proxy, Internet Archive, local files, resume, subs, next up, Jellyfin/Plex progress | Play a real Jellyfin and Plex item; Archive public-domain item; resume; no mpv injection |
| **M6 Extensions** | 2 weeks | QuickJS host, bridge, manifest/package, install/permissions, storage, logs, sample, developer test panel | Install sample `.mqx`, search/play Archive; timeout/OOM/deny tests pass; no registry |
| **M7 Sync** | 1.5 weeks | Trakt device OAuth, scrobble, watchlist/history pull/push, queue/conflicts, AniList hardening | Trakt connect/sync/scrobble; conflict tests; no double-report from Jellyfin/Plex |
| **M8 Auto-track + Stats** | 1 week | SMTC watcher, matcher, suggestion UI, privacy; stats screen | Precision ≥ 90% on test library or ship as manual picker; opt-in/off works |
| **M9 Polish + Release** | 2 weeks | Onboarding, empty/error/offline, a11y, performance, updater, signing, backup/restore, legal, clean VM | All P0 acceptance criteria; installer < 22MB; a11y/keyboard pass; clean VM install/update |

**v1 = M0–M6 + M9 (P0).** M7–M8 are P1 but are likely expected in the first public release; if time is tight, ship v1 without Trakt auto-sync (local + AniList only) and add Trakt in 1.1. Auto-track can ship as a manual "What are you watching?" picker if SMTC precision is poor.

### 8.2 Ordered task breakdown

Priorities: **P0** blocks v1; **P1** should ship in v1.x; **P2** later.

**M0 — Foundations**

| ID | P | Task |
|---|---|---|
| F-01 | P0 | Create Tauri 2 + Svelte 5 + Vite shell; pnpm; strict TS; Tailwind 4 |
| F-02 | P0 | Ember tokens, global CSS, fonts (self-hosted), grain, theme init |
| F-03 | P0 | Frameless window, titlebar, sidebar, 6 routes, 404, fatal state |
| F-04 | P0 | `AppError`, diagnostics ids, logging + redaction, panic hook |
| F-05 | P0 | SQLite open/WAL/migrations/`schema_migrations`; writer actor + read pool |
| F-06 | P0 | Keyring wrapper; no plaintext fallback; token redaction tests |
| F-07 | P0 | Typed IPC generation (`tauri-specta`/`ts-rs`), event names, CI diff |
| F-08 | P0 | Capabilities allowlist, CSP, asset scope, path authority |
| F-09 | P0 | Settings store, theme/region/language, bootstrap command |
| F-10 | P0 | CI: fmt, clippy, test, check, build, audit, gitleaks, size budget |
| F-11 | P0 | Updater skeleton + channels + `latest.json` script |
| F-12 | P1 | Crash-safe startup recovery dialog; log ring buffer |

**M1 — Catalog**

| ID | P | Task |
|---|---|---|
| C-01 | P0 | TMDB client: auth, UA, timeout, retry, 429, ETag, token bucket |
| C-02 | P0 | TMDB models + fixtures: trending, discover, search, detail, season, videos, external ids, providers |
| C-03 | P0 | Upsert repository: titles, external ids, aliases, seasons, episodes, FTS |
| C-04 | P0 | Image cache: fetch, resize, WebP, blurhash, LRU, asset serving |
| C-05 | P0 | `catalog_home` with sections; cached-first + stale flags + jobs |
| C-06 | P0 | Browse Movies/Shows: filters, sort, service filter, infinite scroll |
| C-07 | P0 | Search: local FTS + TMDB remote merge, debounce, abort, recents |
| C-08 | P0 | Title detail movie/series: hero, actions, seasons, episodes, cast, trailer |
| C-09 | P0 | Skeleton/empty/error/offline components for every view |
| C-10 | P1 | `/changes` incremental refresh; 30-day metadata refresh job |
| C-11 | P1 | Title merge/manual link; duplicate detection tests |
| C-12 | P2 | Person pages, collections, advanced filters |

**M2 — Tracking**

| ID | P | Task |
|---|---|---|
| T-01 | P0 | Library repository + `library_upsert/remove/list`; optimistic UI |
| T-02 | P0 | Progress repository + `progress_set/mark_watched/mark_all`; completion math |
| T-03 | P0 | History repository + list/remove; soft delete + undo |
| T-04 | P0 | Continue query + one-card-per-title dedupe; next-up logic |
| T-05 | P0 | Calendar: TMDB air dates, 7-day grouping, local timezone, beyond |
| T-06 | P0 | Library screen: status chips, counts, sort, grid/list, rating, notes |
| T-07 | P0 | Search palette: `Ctrl K`, groups, actions, keyboard, recents |
| T-08 | P1 | Stats screen: hours, titles, episodes, services, streak |
| T-09 | P1 | History screen + filters; origin badges |
| T-10 | P2 | Collections/custom lists; CSV import (Trakt/Letterboxd) |

**M3 — Availability**

| ID | P | Task |
|---|---|---|
| A-01 | P0 | Provider table + seed registry (TMDB ids, aliases, logos, deep link templates) |
| A-02 | P0 | TMDB watch providers fetch/normalize; region validation; `flatrate/free/ads/rent/buy` |
| A-03 | P0 | Offers repository + upsert/dedupe/expiry; stale policy |
| A-04 | P0 | Where-to-watch sheet + groups + price/quality/expiry + provider links |
| A-05 | P0 | Deep-link service: exact > search > TMDB watch page; URL validation; opener |
| A-06 | P0 | Region setting, re-filter home, "not in region" copy |
| A-07 | P0 | JustWatch + TMDB attribution components; About credits |
| A-08 | P1 | Library-aware new/leaving diffs from snapshots; notifications |
| A-09 | P1 | Optional Watchmode adapter (key, deep links, prices, changes) |
| A-10 | P2 | Streaming Availability adapter; JustWatch partner data; charts |

**M4 — Anime**

| ID | P | Task |
|---|---|---|
| AN-01 | P0 | AniList GraphQL client + 30/min bucket + stale cache + 429 |
| AN-02 | P0 | Anime browse: seasonal, trending, popular, search, filters |
| AN-03 | P0 | Anime detail: score, relations, airing, official links, episodes |
| AN-04 | P0 | TMDB↔AniList mapping with offsets; manual link; confidence |
| AN-05 | P0 | Anime calendar from `airingSchedule`/`nextAiringEpisode` |
| AN-06 | P1 | AniList OAuth + list sync (status, progress, score) |
| AN-07 | P1 | Jikan fallback for MAL ids/extra metadata; 3/s bucket |
| AN-08 | P2 | MAL sync (not via Jikan; needs OAuth), anime recommendations |

**M5 — Media servers and player**

| ID | P | Task |
|---|---|---|
| P-01 | P0 | Jellyfin client: auth, views, items, episodes, playback info, image URLs |
| P-02 | P0 | Jellyfin progress: Playing/Progress/Stopped; 10s cadence; resume read |
| P-03 | P0 | Plex client: client id, PIN/JWT + legacy token, sections, metadata, children |
| P-04 | P0 | Plex progress: timeline/scrobble; `viewOffset` reconciliation |
| P-05 | P0 | Media server UI: add/test/discover/browse/match; private-network grant |
| P-06 | P0 | libmpv integration: surface, commands, events, error mapping |
| P-07 | P0 | Loopback proxy: per-session token, headers, cookies, Range, HLS children, redirect recheck |
| P-08 | P0 | Player UI: controls, scrub, volume, subs, audio, next up, keyboard |
| P-09 | P0 | Internet Archive built-in: search, metadata, file pick, license check, stream |
| P-10 | P0 | Local files: native picker, file token, direct play, subtitle discovery |
| P-11 | P0 | Resume/next-up, completion, playback sessions, history |
| P-12 | P1 | Subtitle search/download (OpenSubtitles) with user key |
| P-13 | P1 | Intro/credits skip markers for local/Jellyfin; chapter thumbnails |
| P-14 | P2 | External mpv/VLC fallback; downloads; cast |

**M6 — Extensions**

| ID | P | Task |
|---|---|---|
| E-01 | P0 | QuickJS host: runtime, context, bridge, JSON dispatch, limits |
| E-02 | P0 | Manifest validation; host/media allowlist parser (boundary, port, wildcard, encoded dots) |
| E-03 | P0 | `.mqx` zip reader: caps, traversal, symlink, duplicate, zip bomb |
| E-04 | P0 | Install/enable/remove; permission sheet; trust computation; update diff |
| E-05 | P0 | Extension storage (DPAPI), logs ring, redaction, diagnostics |
| E-06 | P0 | `catalog/metadata/availability/stream` ops + result validation |
| E-07 | P0 | Stream URL validation + loopback proxy; no mpv argv injection |
| E-08 | P0 | Sample Archive extension + template; health/test panel |
| E-09 | P0 | Host security tests: deny, timeout, OOM, oversized select, SSRF redirect, zip bomb |
| E-10 | P1 | Ed25519 registry + revocation + pinned keys; verified trust |
| E-11 | P1 | Developer mode: load folder, reload, devtools, fixture tests |
| E-12 | P2 | Extension settings UI; tracking capability (host-brokered, verified only) |

**M7 — Sync**

| ID | P | Task |
|---|---|---|
| S-01 | P0 | Sync outbox schema/repository; idempotency; per-account lock |
| S-02 | P0 | Trakt device OAuth; keyring; refresh rotation; expiry UX |
| S-03 | P0 | Trakt scrobble start/pause/stop; 1 POST/s bucket |
| S-04 | P0 | Trakt watchlist/history pull/push; mapping via TMDB/IMDb |
| S-05 | P0 | Conflict rules + tombstones + tests |
| S-06 | P0 | AniList list sync hardening; 30/min; no token in JS |
| S-07 | P1 | Jellyfin/Plex mirror toggle; avoid double-report |
| S-08 | P1 | Sync status UI, pending count, last error, "Sync now" |
| S-09 | P2 | Letterboxd CSV import; MAL import; backup sync config |

**M8 — Auto-track and stats**

| ID | P | Task |
|---|---|---|
| X-01 | P1 | SMTC watcher thread; app id/title/timeline; 2s poll; opt-in |
| X-02 | P1 | Title normalizer + service detector + FTS match + episode parser |
| X-03 | P1 | Suggestion card + accept/dismiss/choose; per-title trust; undo |
| X-04 | P1 | Privacy indicator, 24h raw-title retention, clear data |
| X-05 | P1 | Precision test on 50-title library; fallback manual picker |
| X-06 | P1 | Stats screen: hours, episodes, services, streak, top genres |
| X-07 | P2 | Windows thumbnail toolbar, jump list, toast actions |

**M9 — Polish and release**

| ID | P | Task |
|---|---|---|
| R-01 | P0 | Onboarding 6 steps; first-run empty states; region/service setup |
| R-02 | P0 | Every screen: loading/empty/error/offline/stale; copy review |
| R-03 | P0 | Accessibility: keyboard map, focus traps, labels, contrast, reduced motion |
| R-04 | P0 | Performance: virtualization, image budget, startup trace, memory |
| R-05 | P0 | Updater: signed artifacts, channels, restart UX, downgrade test |
| R-06 | P0 | Backup/restore, integrity check, quarantine, clear data |
| R-07 | P0 | Legal: Terms, Privacy, EULA, notices, licenses dialog, counsel review |
| R-08 | P0 | Installer: NSIS, WebView2 bootstrapper, per-user, uninstall, icon |
| R-09 | P0 | Code signing certificate + Authenticode; SmartScreen note if deferred |
| R-10 | P0 | Clean Windows 10/11 VM; no WebView2; 125/150% DPI; sleep/resume |
| R-11 | P0 | Docs: README, install, privacy, extension authoring, troubleshooting |
| R-12 | P1 | Beta channel, crash reporting (opt-in), telemetry-free diagnostics bundle |
| R-13 | P2 | Portable mode; macOS/Linux spike; TV layout |

### 8.3 File tree

```
marquee/
├─ package.json
├─ pnpm-lock.yaml
├─ svelte.config.js
├─ vite.config.ts
├─ tsconfig.json
├─ tailwind.config.ts                 # if Tailwind 4 needs a config; tokens live in CSS
├─ index.html                         # Svelte 5 SPA shell
├─ src/
│  ├─ app.html
│  ├─ app.css                         # Ember tokens, base, grain, focus
│  ├─ app.d.ts
│  ├─ routes/
│  │  ├─ +layout.svelte               # shell, titlebar, sidebar, toasts
│  │  ├─ +layout.ts                   # ssr=false
│  │  ├─ +page.svelte                 # Home
│  │  ├─ onboarding/+page.svelte
│  │  ├─ browse/[kind]/+page.svelte
│  │  ├─ search/+page.svelte
│  │  ├─ title/[id]/+page.svelte
│  │  ├─ library/+page.svelte
│  │  ├─ library/history/+page.svelte
│  │  ├─ library/stats/+page.svelte
│  │  ├─ calendar/+page.svelte
│  │  ├─ extensions/+page.svelte
│  │  ├─ extensions/[id]/+page.svelte
│  │  ├─ settings/+layout.svelte
│  │  ├─ settings/general/+page.svelte
│  │  ├─ settings/appearance/+page.svelte
│  │  ├─ settings/playback/+page.svelte
│  │  ├─ settings/sources/+page.svelte
│  │  ├─ settings/accounts/+page.svelte
│  │  ├─ settings/privacy/+page.svelte
│  │  ├─ settings/advanced/+page.svelte
│  │  ├─ settings/about/+page.svelte
│  │  └─ watch/[titleId]/[episodeId]/+page.svelte
│  ├─ lib/
│  │  ├─ api/
│  │  │  ├─ bindings.ts               # generated, checked in
│  │  │  ├─ client.ts                 # invoke/event wrappers, error mapping
│  │  │  ├─ events.ts
│  │  │  └─ types.ts
│  │  ├─ state/
│  │  │  ├─ app.svelte.ts             # bootstrap, region, theme
│  │  │  ├─ library.svelte.ts
│  │  │  ├─ player.svelte.ts
│  │  │  ├─ search.svelte.ts
│  │  │  ├─ toasts.svelte.ts
│  │  │  └─ sync.svelte.ts
│  │  ├─ components/
│  │  │  ├─ shell/…
│  │  │  ├─ media/…
│  │  │  ├─ detail/…
│  │  │  ├─ library/…
│  │  │  ├─ player/…
│  │  │  ├─ overlays/…
│  │  │  ├─ forms/…
│  │  │  └─ feedback/…
│  │  ├─ utils/
│  │  │  ├─ format.ts
│  │  │  ├─ dates.ts
│  │  │  ├─ titles.ts
│  │  │  ├─ deepLinks.ts
│  │  │  ├─ keyboard.ts
│  │  │  └─ a11y.ts
│  │  ├─ i18n/
│  │  │  ├─ en.ts
│  │  │  └─ index.ts
│  │  └─ styles/
│  │     ├─ tokens.css
│  │     └─ motion.css
│  └─ tests/
│     ├─ unit/
│     ├─ components/
│     └─ e2e/
├─ src-tauri/
│  ├─ Cargo.toml
│  ├─ build.rs
│  ├─ tauri.conf.json
│  ├─ capabilities/default.json
│  ├─ icons/
│  ├─ migrations/
│  │  ├─ 0001_init.sql
│  │  ├─ 0002_offers.sql
│  │  ├─ 0003_extensions.sql
│  │  └─ …
│  ├─ src/
│  │  ├─ main.rs
│  │  ├─ lib.rs
│  │  ├─ state.rs
│  │  ├─ error.rs
│  │  ├─ commands/
│  │  │  ├─ mod.rs
│  │  │  ├─ app.rs
│  │  │  ├─ catalog.rs
│  │  │  ├─ library.rs
│  │  │  ├─ progress.rs
│  │  │  ├─ availability.rs
│  │  │  ├─ accounts.rs
│  │  │  ├─ media_servers.rs
│  │  │  ├─ player.rs
│  │  │  ├─ extensions.rs
│  │  │  ├─ settings.rs
│  │  │  └─ diagnostics.rs
│  │  ├─ domain/
│  │  ├─ db/
│  │  │  ├─ mod.rs
│  │  │  ├─ writer.rs
│  │  │  ├─ migrations.rs
│  │  │  ├─ backup.rs
│  │  │  └─ repos/
│  │  ├─ tmdb/
│  │  ├─ anilist/
│  │  ├─ trakt/
│  │  ├─ jellyfin/
│  │  ├─ plex/
│  │  ├─ archive/
│  │  ├─ availability/
│  │  ├─ ext/
│  │  ├─ images/
│  │  ├─ jobs/
│  │  ├─ player/
│  │  ├─ smtc/
│  │  ├─ sync/
│  │  ├─ security/
│  │  └─ diagnostics/
│  ├─ tests/
│  │  ├─ fixtures/
│  │  ├─ migrations.rs
│  │  ├─ ext_host.rs
│  │  ├─ proxy.rs
│  │  └─ …
│  └─ icons/
├─ extensions/
│  ├─ archive-public-domain/
│  │  ├─ manifest.json
│  │  ├─ index.js
│  │  ├─ icon.png
│  │  └─ README.md
│  ├─ template/
│  └─ local-fixture/
├─ scripts/
│  ├─ gen-ipc.mjs
│  ├─ sync-version.mjs
│  ├─ latest-json.mjs
│  ├─ check-size.mjs
│  ├─ licenses.mjs
│  └─ fixture-refresh.mjs
├─ docs/
│  ├─ RESEARCH.md
│  ├─ PLAN.md
│  ├─ DECISIONS.md
│  ├─ design/…
│  ├─ TERMS.md
│  ├─ PRIVACY.md
│  ├─ EXTENSION-AUTHORING.md
│  └─ TROUBLESHOOTING.md
├─ assets/
│  └─ brand/
└─ .github/
   └─ workflows/
      ├─ ci.yml
      ├─ release.yml
      └─ nightly.yml
```

### 8.4 Acceptance criteria

**M0**

- App launches on a clean Windows 11 VM with WebView2; no console window in release.
- Six routes navigate; back/forward and deep links work; window restores size/position.
- DB creates at `%LOCALAPPDATA%\Marquee\marquee.db`, WAL on, migrations idempotent.
- A test command round-trips a typed payload; a deliberate error returns `AppError` with a diagnostics id.
- CI is green on Windows; clippy `-D warnings`; `pnpm check`; `cargo test`.
- No tokens in SQLite/logs; keyring round-trip test.

**M1**

- Home shows real TMDB hero + at least 5 rails; cached load < 250ms.
- Browse Movies/Shows filters and paginates; 500-card scroll holds 60fps.
- Search returns local + remote results in < 600ms p95; empty/error/offline states.
- Detail shows poster, backdrop, overview, cast, trailer, seasons/episodes.
- Images are cached and served from disk; no remote image requests from the WebView.
- TMDB attribution visible in About/credits.

**M2**

- Add/remove library; five statuses; rating/notes; optimistic UI.
- Mark watched/progress/history; completion at 90%/80%; Continue shows one card per title.
- Calendar groups by local day; next-up correct; no duplicate cards.
- `Ctrl K` palette works with keyboard only; recents persist.
- History undo works; no data loss on restart.

**M3**

- Where-to-watch shows Included/Free/Rent/Buy for US, GB, DE with correct provider logos.
- Deep link opens the right service search/title; every URL is HTTPS and validated.
- JustWatch and TMDB attribution present; About credits complete.
- Stale offers show "Checked X ago"; offline shows cached offers.
- Region change refreshes offers and re-filters Home.
- No "Play" label for a paid service.

**M4**

- Anime browse/detail uses AniList scores and relations; TMDB artwork; official links.
- Anime progress writes to AniList and reads back; 30/min respected; 429 shows cached data.
- Mapping offset correct for a long-running show with a known offset; manual link works.
- Anime calendar shows next airing in local time.

**M5**

- Jellyfin auth/library/browse/play/resume works against a real server.
- Plex PIN/JWT (or legacy fallback) auth/library/play/resume works.
- libmpv plays MP4/MKV/HLS; subtitles load; audio tracks switch; seek/volume/next.
- Internet Archive public-domain item plays with license shown.
- Local file picker plays a file; no arbitrary path from the WebView.
- Progress posts to Jellyfin/Plex; local state matches; no double Trakt scrobble.
- Malicious stream URL (`--script`, `file:`, private IP) is rejected.

**M6**

- Install sample `.mqx`; permission sheet lists hosts/legal; enable; search Archive; play.
- Update with a new host shows a diff and requires consent; rollback works.
- Timeout/OOM/host-denied/oversized-select tests pass; app stays responsive.
- Remove deletes code/storage/logs and removes orphan Continue cards.
- No package can claim `verified` without a valid signature.
- No registry, no infringing source shipped.

**M7**

- Trakt device connect, token refresh (single-use), disconnect/revoke.
- Scrobble start/pause/stop at correct progress; 1 POST/s respected.
- Watchlist/history pull/push with idempotency; no duplicates after restart.
- Conflict rules pass fixtures; pending/last error visible.
- AniList sync no token in WebView; expired token re-auth path.

**M8**

- SMTC opt-in detects at least 3 services; suggestion precision ≥ 90% on the test library or fallback manual picker.
- Accept writes progress; dismiss doesn't; "don't ask" persists; no raw titles after 24h.
- Stats correct for a fixture library; no query over 100ms.

**M9**

- All P0 screens have loading/empty/error/offline/stale states.
- Keyboard-only pass through onboarding, search, detail, library, player.
- axe clean on 10 key screens; contrast tokens pass; reduced motion works.
- Cold start < 700ms p95; idle memory < 300MB; installer < 22MB.
- Signed updater installs a newer version; downgrade/replay rejected.
- Backup/restore with integrity check; corrupt DB quarantine; clear data.
- Clean VM install, update, uninstall; no admin prompt; no orphan files.
- Terms/Privacy/EULA/notices reviewed; licenses dialog complete.

### 8.5 Test plan

**Unit (Rust):**

- Host rule parser: exact host, subdomain, port, path boundary, encoded dots, trailing `*`, redirect hop.
- SSRF: loopback, RFC1918, link-local, IPv6, DNS rebinding, credentials, HTTP downgrade.
- Stream validation: `--` prefix, `file:`, `javascript:`, `data:`, control chars, header injection.
- Completion/next-up: 79/80/81%, movies 89/90/91%, specials, season gaps, finale.
- Conflict: local vs remote progress, completed vs partial, tombstone vs re-add.
- Date/timezone: DST, local day grouping, week start, ISO parsing.
- Manifest/package: missing fields, bad semver, host grammar, duplicate zip entries, zip bomb, traversal.
- Redaction: Authorization, Cookie, tokens, query params, URLs with credentials.
- Backup: integrity, version, missing tables, extension trust reset.

**Integration (Rust, wiremock):**

- TMDB: 200/401/429/500, ETag 304, pagination, append_to_response, region provider payloads.
- AniList: GraphQL data/errors, 429, burst, partial data, long titles.
- Trakt: device flow, token rotation, 401 refresh, 429, scrobble payloads.
- Jellyfin: auth, views, items, playback info, progress, 10.11 header.
- Plex: PIN/JWT, sections, children pagination, timeline, scrobble.
- Archive: search, metadata, file selection, license rejection.
- Extension host: inline packages for success/timeout/OOM/deny/storage/async.
- Jobs: coalescing, backoff, offline pause, cancellation.
- Image cache: resize, WebP, LRU, corrupt response.

**Contract fixtures:**

- Store redacted JSON per endpoint and region; a manual `fixture-refresh` script updates them; review the diff. Do not run network in CI.

**Frontend:**

- Vitest for utils/stores; Testing Library for key components; axe; visual snapshots.
- Keyboard map tests; focus restoration; reduced motion; empty/error/offline render.

**E2E (tauri-driver + WebdriverIO):**

- Onboarding → Home with real fixtures; search → detail → add → progress.
- Library filters, Continue, history undo, calendar.
- Extension install sample → search → play fixture.
- Jellyfin/Plex fixture server → play → progress.
- Deep link `marquee://title/...` routes correctly; bad state rejected.
- Update flow with a local update feed.

**Performance:**

- Startup trace (Rust `Instant`, WebView marks), 10 runs, p95.
- 500-poster scroll with DevTools FPS + dropped frames.
- Search 100 queries, p50/p95.
- Memory after 30 minutes of browsing.
- Installer size and image cache size.

**Manual release checklist:**

- Clean Windows 10 22H2 and Windows 11; no WebView2; 100/125/150/200% DPI; multi-monitor; sleep/resume.
- Offline start, offline search, offline playback (cached/local), reconnect.
- Region US/GB/DE/JP; language en/de/ja.
- Trakt/AniList connect/disconnect/expire; Jellyfin/Plex unreachable/auth fail.
- Corrupt DB; full disk; keyring unavailable; failed update; downgrade attempt.
- 4K/HDR MKV, ASS subtitles, multiple audio tracks, long HLS.
- Screen reader spot check (NVDA); keyboard-only; high contrast.

### 8.6 Risks

| Risk | Likelihood | Impact | Mitigation |
|---|---|---|---|
| TMDB commercial terms block monetization | Medium | High | Decide free vs paid before launch; get a commercial agreement if needed; keep TMDB attribution and 6-month cache |
| Availability is stale or wrong | High | High | Label freshness; refresh library offers 6h; licensed feed for exact links; "not available" copy with alternatives |
| No exact deep links from TMDB | Certain | Medium | Provider search registry + optional Watchmode/Streaming Availability; TMDB watch page fallback |
| Plex auth changes break integration | Medium | High | PIN/JWT + legacy fallback; auth spike early; fixture tests; clear error/relink |
| Jellyfin versions/headers drift | Medium | Medium | Authorization header; version negotiation; test 10.8/10.10/10.11 |
| libmpv packaging/HDR/subs issues | Medium | High | Early spike on Windows; bundle known-good libs; fallback HTML5 for simple HLS; clear error |
| Extension abuse / piracy | Medium | High | Narrow capabilities, legal attestation, no registry v1, signed verified tier, moderation, revocation |
| SSRF / stream URL injection | Medium | High | Central validator, DNS pinning, loopback proxy, no argv from extensions, tests |
| Windows SMTC precision/creepiness | High | Medium | Opt-in, suggestion not auto, precision test, manual fallback, visible indicator |
| Scope creep (social, downloads, mobile) | High | High | P0/P1/P2 gates; v1 non-goals; ship a beautiful core first |
| Design ambition vs implementation time | Medium | Medium | Ember is static tokens; reuse mockups; component fixtures; no dynamic theming v1 |
| API rate limits (AniList 30/min) | High | Medium | 30/min bucket, cache, stale serve, batch queries, no background fan-out |
| Trakt token rotation bugs | Medium | Medium | Atomic keyring writes, single-flight refresh, tests for reuse/expiry |
| Legal/reputation risk from "aggregator" framing | Medium | High | Clear legal page, no infringing sources, "open in service" language, counsel review |
| Code signing cost/procurement | High | Medium | Start certificate process early; document unsigned beta; Minisign updater independent |
| SQLite corruption/data loss | Low | High | WAL, backups, integrity check, quarantine, atomic replace, tests |
| Dependency supply chain | Medium | Medium | Pinned actions, audits, lockfiles, Dependabot, no curl-pipe installs |

### 8.7 Open questions

These are tracked with recommendations in `docs/DECISIONS.md`:

1. Is Marquee free, paid, or ad-supported? This determines the TMDB commercial agreement and the availability data budget.
2. Is there budget for Watchmode/Streaming Availability (≈$49–99/month) or JustWatch? If not, v1 ships baseline availability + search deep links.
3. Which regions launch first? US/GB/CA/AU/DE are the practical set; anime needs JP/US.
4. Is a public extension registry in scope for v1.x, and who moderates it? Without moderation, no registry.
5. Code signing certificate: OV/EV, budget, timeline? Unsigned beta is possible but SmartScreen hurts.
6. Local files in v1: picker only, or folder scan + matching? Picker is P0; scan is P1.
7. Auto-track default: off (recommended) or on with a first-run explainer? Off.
8. Anime source of truth: AniList only, or AniList + MAL (Jikan read-only)? AniList only for v1.
9. Does Trakt sync ship in v1 or v1.1? Recommended v1.1 if time is tight; local + AniList first.
10. Is a Marquee account/cloud sync ever needed? Recommended no; local-first + service sync.
11. Windows 10 support floor: 1809, 21H2, or 11 only? Recommended 10 21H2+ and 11.
12. Name/trademark: "Marquee" is provisional; check before branding assets and domain.

---

## 9. Release checklist (v1.0)

- [ ] All P0 acceptance criteria pass.
- [ ] Clean Windows 10/11 VM install, update, uninstall; no admin; no orphan files.
- [ ] Installer signed; updater signature and version binding verified; downgrade rejected.
- [ ] WebView2 bootstrapper works offline/online; clear error if installation fails.
- [ ] Cold start, memory, installer size, search latency budgets met.
- [ ] axe clean; keyboard-only pass; NVDA spot check; reduced motion; 200% zoom.
- [ ] Every screen has loading/empty/error/offline/stale; no blank panels.
- [ ] TMDB/JustWatch/AniList/Trakt/Jellyfin/Plex/Archive attribution and licenses complete.
- [ ] Terms, Privacy, EULA, third-party notices reviewed by counsel; contact/jurisdiction real.
- [ ] No tokens in SQLite/logs/backups; keyring failure UX; clear-data works.
- [ ] Extension install/update/remove/revoke; no infringing source; legal attestation.
- [ ] Backup/restore/integrity/quarantine tested; corrupt DB recovery documented.
- [ ] Rate-limit/offline/auth-expired/server-unreachable states tested.
- [ ] Deep links validated; bad `state` rejected; account replacement confirmed.
- [ ] `cargo audit`, `cargo deny`, `pnpm audit`, gitleaks clean; actions pinned.
- [ ] Release notes, SHA256SUMS, `latest.json`, rollback plan.

---

## Appendix A — Provider seed list

| Slug | Display name | TMDB ids (region) | Kind | Deep link |
|---|---|---|---|---|
| `netflix` | Netflix | 8 (US), 1796 (some regions) | subscription | search |
| `prime` | Prime Video | 9 / 119 (US) | subscription | search |
| `disney` | Disney+ | 337 | subscription | search |
| `max` | HBO Max | 384 / 1899 | subscription | search |
| `hulu` | Hulu | 15 | subscription | search |
| `paramount` | Paramount+ | 531 / 2303 / 1853 | subscription | search |
| `apple` | Apple TV+ | 350 | subscription | search |
| `peacock` | Peacock | 386 / 387 | subscription | search |
| `crunchyroll` | Crunchyroll | 283 | subscription | search / AniList |
| `starz` | Starz | 43 / 1794 | subscription | search |
| `amc` | AMC+ | 528 / 526 | subscription | search |
| `tubi` | Tubi | 73 | free/ads | search |
| `pluto` | Pluto TV | 300 | free/ads | search |
| `kanopy` | Kanopy | 191 | library | search |
| `hoopla` | Hoopla | 212 | library | search |
| `jellyfin` | Jellyfin | — | personal | direct |
| `plex` | Plex | — | personal | direct |
| `archive` | Internet Archive | — | public | direct |
| `local` | Local files | — | public | direct |

TMDB provider ids are not stable across regions; verify with `/watch/providers/{movie|tv}?watch_region=`. The seed table is a starting point, not a contract. Keep aliases and a fixture per launch region.

## Appendix B — Attribution copy

- **TMDB:** "This product uses the TMDB API but is not endorsed or certified by TMDB." + approved logo, About/Credits.
- **JustWatch:** "Streaming availability data by JustWatch." + link where required.
- **AniList:** "Anime metadata by AniList." + link.
- **Trakt:** "Tracking sync powered by Trakt." + link.
- **Jellyfin:** "Jellyfin is a trademark of the Jellyfin project. Marquee is not affiliated with the Jellyfin project."
- **Plex:** "Plex is a trademark of Plex, Inc. Marquee is not affiliated with Plex."
- **Internet Archive:** item title, creator, license, source link; "Public domain / CC" badge only when verified.
- **Watchmode / Streaming Availability:** per their current attribution requirements; check before release.
- **Services:** "Netflix", "Disney+", "HBO Max", "Hulu", "Prime Video", "Apple TV+", "Paramount+", "Peacock", "Crunchyroll" and their logos are trademarks of their owners, used to identify availability. No endorsement implied.
