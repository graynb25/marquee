# Marquee implementation status

Updated 2026-11-20. Foundation build plus the Rust data layer and TMDB read path
on `master`. The UI still renders `src/lib/data/demo.ts`; the new commands are
available but components are not wired to them yet. No API key is required to
run the app or the offline test suite.

## Verified

- `pnpm install`
- `pnpm check`: 0 errors, 0 warnings
- `pnpm build`: production bundle succeeds
- `cargo check` in `src-tauri` after `pnpm build`: succeeds
- `cargo fmt --check`: clean
- `cargo clippy --all-targets -- -D warnings`: clean
- `cargo test`: 35 passed, 1 ignored live TMDB smoke test
- Browser preview at 1440 by 900 and 1100 by 720: no horizontal overflow
- Browser preview at 1440 by 900 and 1100 by 720: no horizontal overflow
- Home resume row fully visible at 1440 by 900, meta line ends near y 869
- TMDB images load from the CDN. Service marks are monochrome at rest and
  full colour on hover, focus or selection.
- Command palette: Ctrl K, arrows, Enter, Esc, Tab trap and focus restore
- Source filter, mark watched, My List toggle, season tabs and history clear
- First-run, resume loading skeleton, filtered empty state and missing
  backdrop fallback all render

Reference screenshots live in `docs/screenshots/`:

- `home-1440x900.png`
- `home-loading-1440x900.png`
- `home-filter-empty-1440x900.png`
- `command-palette-1440x900.png`
- `detail-breaking-bad-1440x900.png`
- `detail-dune-1440x900.png`
- `settings-1440x900.png`
- `first-run-1440x900.png`

## Works

### Shell

- Frameless Tauri 2 window, 1440 by 900, minimum 1100 by 720.
- Transparent glass titlebar over the content. Drag region is the window.
  Search pill and caption buttons are separate controls.
- Minimize, maximize and close use `@tauri-apps/api/window` through a lazy
  import so the browser preview does not touch Tauri internals.
- Sidebar with Marquee wordmark, Browse, Library, Sources and Settings / Help.
- Sidebar Sources mirror SUB and LOCAL states. Selecting a source filters Home.
- Dismissible Up next card. Hidden during first run.
- Custom hash router and route stack. No router dependency.
- Skip link, global focus ring, landmarks, reduced-motion handling.

### Home

- Bled 480 px hero under the titlebar. Dune: Part Two logo from TMDB, Fraunces
  fallback before the logo loads and when a title has no logo.
- Hero drift pauses on window blur and is disabled under reduced motion.
- Paper primary action states progress, for example `Resume · 94 min left`.
- Glass My List icon with `aria-pressed`.
- 48 px source strip with all 11 sources plus Manage. Warm-white marks at rest,
  full colour on hover and focus, horizontal snap and a 40 px edge fade.
- Resume cards use one position value for both the time chip and the 3 px
  in-art progress bar. Dune 72/166, Breaking Bad S5 E14 32/47, Mad Max 53/120,
  John Wick 52/169, Interstellar 61/169 and Arcane S2 E3 18/41.
- Up next with S/E badges, NEXT and NEW pills, watched state and My List.
- Trending with TMDB labelled scores, 2:3 posters and in-art progress.
- Top 10 with outlined numerals and the `TMDB top rated this week` label.
- Footer with the TMDB notice and JustWatch availability credit.

### Detail

- Breaking Bad: banner, poster, TMDB score, real 5 season and 62 episode facts,
  episode list for S1 to S5, season tabs, manual watched state, progress and
  Mark watched actions.
- Dune: same page without episodes, with 72 of 166 minutes in progress and
  manual film progress actions.
- Where to watch uses availability types only. No prices, no quality tags.
- More like this, details facts and the TMDB / JustWatch footer.

### Library, search and settings

- My List grid with immediate remove behaviour and a designed empty state.
- History with demo entries, clear action and empty state.
- Search page with local title, genre, year and action search.
- Ctrl K palette with local demo results, keyboard selection and focus trap.
- Settings: dark-only theme note, region, streaming source toggles, local
  server toggles, session-only TMDB key field, demo controls, about, data
  attribution and the `Demo catalogue` chip.
- Help: shortcuts, demo limits, SUB and LOCAL explanation, attribution.
- Not found page and Svelte error boundary with a reset action.

### Data layer

- SQLite at `app_data_dir()/marquee.db`: WAL, foreign keys, 5 second busy
  timeout, `synchronous=NORMAL`, `temp_store=MEMORY`.
- Checked-in migrations for `app_meta`, `settings`, `titles`, `external_ids`,
  `seasons`, `episodes`, `library`, `playback_state`, `history`, `providers`,
  `offers`, `sources` and `api_cache`, with search, library and progress indexes.
- One serialized connection behind a mutex, always accessed through
  `spawn_blocking`; the choice and its v1 limits are documented in the code.
- Curated provider seed for 9 streaming services plus Jellyfin and Plex.
- OS keyring wrapper for the TMDB key at service `app.marquee.desktop`, user
  `tmdb`. v3 keys use the query parameter; v4 read tokens use Bearer. No
  plaintext fallback, no key in SQLite and redacted `Debug` output.
- TMDB client with rustls, gzip/brotli, `Marquee/<version>`, 10 second request
  timeout, 5 second connect timeout, a local rate bucket and typed 401/429
  handling with `Retry-After`.
- TMDB trending, discover, search, movie and TV detail, credits, videos,
  external ids, recommendations, images, watch providers and season detail.
- `api_cache` TTLs: 1 hour trending, 24 hours detail, 6 hours providers, 10
  minutes search, with ETag revalidation and stale fallback.
- Provider normalization for `flatrate`, `free`, `ads`, `rent` and `buy`. No
  prices, quality tags or per-service deep links are invented; the TMDB/JustWatch
  watch page is stored as the fallback.
- Local library, progress, completion math (90 percent movie, 80 percent
  episode), append-only history with soft delete, and clear history.
- Typed command envelope: `code`, `message`, `diagnosticsId`, optional
  `retryAfterSec`; no raw stacks over IPC.
- Typed wrapper in `src/lib/api.ts` with browser preview and missing-key demo
  fallback. `docs/IPC-V1.md` is the command and type contract.

## Stubbed or absent

- UI integration. Home, Browse, Detail, Search, Library and Settings still read
  `src/lib/data/demo.ts` directly. `src/lib/api.ts` is ready but no component
  calls it yet. The Settings key field still says it is session-only.
- Image cache. Posters and provider logos load from the TMDB CDN under the
  current CSP. There is no Rust WebP cache, blurhash or asset protocol scope yet.
- Playback and provider handoff. Offers carry the TMDB/JustWatch fallback link
  but nothing opens a browser or player. Detail actions still jump to episodes
  or sources.
- Jellyfin and Plex clients. Server toggles remain demo state.
- Extension host, Trakt, AniList, sync, calendar, stats, backup and updater.
- Browse commands (`catalog_browse`), a Continue list command and a calendar
  command. Home, search, detail, seasons, providers, library, progress and
  history are the implemented slice.
- Content ratings. `certification` is empty until release-date or content-rating
  calls are added. Title year `0` is the honest sentinel when TMDB has no date.
- Anime identity and AniList mapping. TMDB TV results are `series`, never
  `anime`, until the AniList mapping work lands.
- Manual title links and merges. The external id table is ready for offsets and
  confidence, but the UI does not expose them.
- Light and system themes. They are visible as disabled notes in Settings.
- Provider deep-link opening. No `offer_open` or `deep_link_open` command exists
  in this slice.
- Remote image caching, live search in the UI and title logo selection in the
  UI. The backend returns logo paths when TMDB supplies them.

## Next five tasks

1. Wire Settings to `bootstrap`, `settings_update`, `tmdb_set_key`,
   `tmdb_test_key` and `tmdb_clear_key`; show live or demo state from the real
   key presence instead of the session-only field.
2. Replace demo Home, Search and Detail data with `catalogHome`,
   `catalogSearch`, `titleDetail` and `seasonDetail`, using the adapters in
   `src/lib/api.ts`. Keep the demo fallback visible when `demo` is true.
3. Wire My List, progress, history and region to `libraryList`,
   `libraryUpsert`, `libraryRemove`, `progressSet`, `historyList`,
   `historyClear` and `settingsUpdate`.
4. Add the Rust image cache and asset scope, then use TMDB logos and provider
   logos end to end.
5. Add offer opening and the player/source contract, then Jellyfin and Plex.

## Demo data

The catalogue is fictional user state over real TMDB artwork paths and real
titles. Provider availability is illustrative. No prices, 4K badges or account
claims are shown. Demo state resets from Settings or by reloading the window.
`src/lib/api.ts` reuses this data for the browser preview and for a Tauri app
without a TMDB key; it never presents the result as live data.

