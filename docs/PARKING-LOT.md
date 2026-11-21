# Parking lot

Updated 2026-11-21. UI integration and offer handoff slices are on `master`. No
sessions or dev servers are running.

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
- Verified: `cargo fmt --check`, `cargo clippy --all-targets -- -D warnings`,
  `cargo test` (50 passed, 1 ignored live smoke), `pnpm check`, `pnpm build`, and
  a 1440 by 900 browser preview over Home and Detail with 0 console errors.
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

1. Verify one live Home load, one live search and one live detail load with a
   real TMDB key, including 429 retry and stale cache behavior.
2. Check live TMDB provider offers in a few regions: the search link, the
   Disney+ TMDB/JustWatch fallback and the region-specific JustWatch search.
3. Add the image cache and asset scope, then use TMDB and provider logos end to
   end.
4. Add `catalog_browse`, a Continue list command and a calendar command, then
   move Browse off the Home section cache.
5. Add the player/source contract and the first local or media-server source,
   then Jellyfin and Plex. Keep paid services on the handoff path. Add the
   QuickJS extension host after that.

## Known gaps

- No full discovery browse command. Browse uses the Home sections.
- No Continue list or calendar command. Continue watching derives from
  `libraryList`.
- Watched counts cover loaded seasons and known local marks, not every unloaded
  season.
- No image cache, blurhash or asset protocol scope.
- No player, Jellyfin/Plex client or extension host.
- No exact provider title deep links. The handoff uses verified provider search
  pages or the TMDB/JustWatch watch page; no affiliate parameters and no
  embedded remote pages.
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
