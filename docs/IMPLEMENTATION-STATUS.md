# Marquee implementation status

Updated 2026-11-20. Foundation build on `master`. No API key, network client
or player is required to run it.

## Verified

- `pnpm install`
- `pnpm check`: 0 errors, 0 warnings
- `pnpm build`: production bundle succeeds
- `cargo check` in `src-tauri` after `pnpm build`: succeeds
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

## Stubbed or absent

- TMDB client. All metadata is in `src/lib/data/demo.ts`. The API key field is
  not persisted and is not validated.
- Playback and provider handoff. Detail actions jump to episodes or sources.
  No player or deep link is created.
- Jellyfin and Plex. Toggles are demo state. No server is contacted.
- Extension host and source adapters.
- SQLite and all persistence. List, history, progress, sources, region and key
  live in memory for the session.
- Live rankings. Trending and Top 10 labels describe the intended source. The
  order is demo data, not a computed TMDB response.
- Remote search, image caching, offline artwork, ratings, watch sync and
  provider deep links.
- Light and system themes. They are visible as disabled notes in Settings.
- Episode stills use the show backdrop with an episode badge. Per-episode still
  paths arrive with the TMDB client.
- Title logos exist for Dune: Part Two and Breaking Bad. Other titles use the
  Fraunces fallback. Oppenheimer and Spirited Away also exercise the missing
  backdrop fallback.

## Next five tasks

1. Add the TMDB client: typed responses, key storage through the OS keyring,
   region, image cache, title logos and provider availability.
2. Add SQLite with migrations and repositories for My List, progress, history,
   sources and settings.
3. Define the player and handoff contract, then make Resume and Where to watch
   act on a real destination.
4. Build Jellyfin and Plex clients with connection checks and watched-state
   sync.
5. Add the extension host and source adapters, then end-to-end and packaging
   tests.

## Demo data

The catalogue is fictional user state over real TMDB artwork paths and real
titles. Provider availability is illustrative. No prices, 4K badges or account
claims are shown. Demo state resets from Settings or by reloading the window.
