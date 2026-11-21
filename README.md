# Marquee

A warm, local-first cinema shelf for Windows. Films, series and anime across
the services you already use. Tauri 2, Rust, Svelte 5.

![Marquee Home at 1440 by 900](docs/screenshots/home-1440x900.png)

Status: foundation build. The shell, Home, detail, library, search, settings
and command palette run against a demo catalogue. The TMDB client, player,
extension host and Jellyfin / Plex clients are not wired yet.

## Run

```bash
pnpm install
pnpm dev
pnpm check
pnpm build
```

Desktop shell:

```bash
cd src-tauri
cargo check
```

To launch the Tauri window:

```bash
pnpm tauri dev
```

## What is here

- Ember Cinema v2 tokens, bundled Fraunces and Inter, one inline icon set.
- Custom Windows titlebar with drag region and real window controls.
- Home with the Dune hero, source strip, Resume, Up next, Trending and Top 10.
- Source filtering with honest SUB and LOCAL states.
- Breaking Bad series detail with season tabs and manual watched state.
- Film detail for Dune and a reusable layout for the rest of the catalogue.
- My List, History, Search, Settings, Help and the Ctrl K command palette.
- Designed first run, loading, empty and missing-backdrop states.
- Typed IPC boundary with an `app_info` command. Demo data stays in the frontend.

## Docs

- [Implementation status](docs/IMPLEMENTATION-STATUS.md)

## Attribution

This product uses the TMDB API but is not endorsed or certified by TMDB.
Availability data by JustWatch. Artwork and metadata in this build are demo
data served from the TMDB image CDN.
