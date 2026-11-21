# Parking lot

Updated 2026-11-21. UI integration vertical slice is on `master`. No sessions or
dev servers are running.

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
- Demo catalogue remains the fallback in the browser preview, without a key and
  from the Settings switch.
- Verified: `pnpm check`, `pnpm build`, `cargo test` (35 passed, 1 ignored live
  smoke), and a 1440 by 900 browser preview pass over Home, Search, Detail,
  My List, History and Settings with 0 console errors.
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

1. Verify one live Home load, one live search and one live detail load with a
   real TMDB key, including 429 retry and stale cache behavior.
2. Add the image cache and asset scope, then use TMDB and provider logos end to
   end.
3. Add `catalog_browse`, a Continue list command and a calendar command, then
   move Browse off the Home section cache.
4. Add offer opening and the player/source contract, then Jellyfin/Plex.
5. Add the QuickJS extension host, then Trakt and AniList sync.

## Known gaps

- No full discovery browse command. Browse uses the Home sections.
- No Continue list or calendar command. Resume derives from `libraryList`.
- Watched counts cover loaded seasons and known local marks, not every unloaded
  season.
- No image cache, blurhash or asset protocol scope.
- No deep-link opening, player, Jellyfin/Plex client or extension host.
- No Trakt, AniList, sync, stats, backup or updater.
- Anime titles are TMDB series until the AniList mapping lands.
- Light and system themes are disabled.

## References

- `docs/RESEARCH.md`: data sources, legal boundary, extension landscape.
- `docs/PLAN.md`: architecture, schema, IPC, extension API, milestones.
- `docs/DECISIONS.md`: baseline choices and defaults.
- `docs/IPC-V1.md`: implemented command and type contract.
- `docs/IMPLEMENTATION-STATUS.md`: detailed work and stubs.
- `docs/design/`: Ember direction, Claude review and v2 mockups.
- `docs/screenshots/`: current UI captures.

Nothing is pushed. The TMDB key belongs in Windows Credential Manager and must
never be committed.
