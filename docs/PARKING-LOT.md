# Parking lot

Parked 2026-11-20 for DeepSeek peak hours. Branch `master`. No sessions or dev
servers are running.

## Last verified state

- UI foundation: Home, detail, My List, History, Search, Settings, Help, Ctrl K
  palette, first-run, loading, empty and error states.
- Rust data layer: SQLite WAL, migrations, keyring, settings, catalog cache,
  offers, library, progress and history.
- TMDB read path: typed models, ETag cache, stale fallback, 429 retry hint and
  provider normalization.
- Frontend wrapper in `src/lib/api.ts` with browser and missing-key demo
  fallback. No component calls it yet.
- Verified: `cargo fmt --check`, `cargo clippy --all-targets -- -D warnings`,
  35 tests plus 1 ignored live smoke, `pnpm check`, `pnpm build`.

## Run it

```bash
pnpm install
pnpm dev            # browser preview, demo catalogue
pnpm tauri dev      # desktop shell
```

The current screens still read `src/lib/data/demo.ts`. The Settings key field is
session-only. Live TMDB data is wired in the backend but not yet connected to
the UI.

## Start here tomorrow

1. Wire Settings to `bootstrap`, `settings_update`, `tmdb_set_key`,
   `tmdb_test_key`, `tmdb_clear_key` and show real key presence.
2. Replace demo Home, Search and Detail data with `catalogHome`,
   `catalogSearch`, `titleDetail` and `seasonDetail`, keeping the demo fallback
   when `demo` is true.
3. Move My List, progress, history and region to the persistence commands.
4. Add the image cache and asset scope, then use TMDB and provider logos end to
   end.
5. Add offer opening and the player/source contract, then Jellyfin/Plex, then
   the QuickJS extension host.

## Known gaps

- No `catalog_browse`, Continue list or calendar command yet.
- No image cache, blurhash or asset protocol scope.
- No deep-link opening, player, Jellyfin/Plex or extension host.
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
