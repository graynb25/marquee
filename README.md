# Marquee

A cinematic, local-first Windows app for finding, tracking and watching films, series and anime across the services you already use and the library you own. Built with Tauri 2, Rust, Svelte 5 and Tailwind CSS 4.

Marquee is not a pirate client. Paid services open their official watch page or search page. The in-app player is for Jellyfin direct streams and legal public-domain sources.

Current build: **0.91.0**. See [VERSION](VERSION) and [CHANGELOG.md](CHANGELOG.md).

## Screens

| Home and Continue | Browse and filters |
|---|---|
| ![Home](docs/screenshots/continue-1440x900.png) | ![Browse](docs/screenshots/browse-filters-1440x900.png) |

| Calendar | Player |
|---|---|
| ![Calendar](docs/screenshots/calendar-1440x900.png) | ![Player](docs/screenshots/player-1440x900.png) |

| Jellyfin library | Jellyfin playback |
|---|---|
| ![Jellyfin library](docs/screenshots/jellyfin-library-1440x900.png) | ![Jellyfin player](docs/screenshots/jellyfin-player-1440x900.png) |

| Plex library | Plex detail |
|---|---|
| ![Plex library](docs/screenshots/plex-library-1440x900.png) | ![Plex detail](docs/screenshots/plex-detail-1440x900.png) |

| Plex playback | Plex HLS transcode |
|---|---|
| ![Plex playback](docs/screenshots/plex-player-1440x900.png) | ![Plex HLS transcode](docs/screenshots/plex-hls-player-1440x900.png) |

| Extensions | Playback quality |
|---|---|
| ![Extensions](docs/screenshots/extensions-1440x900.png) | ![Playback quality](docs/screenshots/player-quality-1440x900.png) |

| Extension install | Community extension |
|---|---|
| ![Extension install](docs/screenshots/extensions-install-1440x900.png) | ![Community extension](docs/screenshots/extensions-community-1440x900.png) |

## What it does

- **Discover.** TMDB-powered Home, Movies, Shows and Anime with service, region, genre, year and sort filters.
- **Know where to watch.** Included, free, rent and buy offers with provider marks and allowlisted official links. No invented prices or quality badges.
- **Track.** My List, progress, episode marks, history, Continue Watching and a weekly calendar.
- **Watch what you own.** Jellyfin and Plex connection, Plex sign-in or token setup, library browsing, Plex search, and MP4/WebM playback through a loopback proxy. Plex plays browser-compatible files directly and starts a server-side HLS transcode for the rest, with text subtitles and image subtitle burn-in. Jellyfin files that need transcoding show an honest handoff.
- **Watch legal public-domain film.** Night of the Living Dead (1968) streams from the Internet Archive in the same player.
- **Choose the quality.** Default quality in Settings and a player menu with position-preserving switches.
- **Read the room.** Color-coded star ratings: green 8.0+, yellow 7.0+, orange 6.0+, red below 6.0.
- **Extend.** A built-in Public Domain provider and unsigned `.mqx` sideloading. Every package runs in the QuickJS sandbox and goes through an inspect step and an explicit permission sheet. Stremio addon, P-Stream and Aether sources arrive as a pasted pack or a registry import, install disabled, and show their hosts before you consent.
- **Keep artwork close.** TMDB posters, backdrops, stills and provider marks are cached on disk as WebP, served through a scoped asset protocol and pruned at 512 MB or after 30 days unused.
- **Stay local.** SQLite is the source of truth. TMDB and Jellyfin tokens live in Windows Credential Manager. No telemetry.

## Playback boundary

Paid services are never embedded, scraped or resolved. Marquee opens the official service page and keeps the progress in your local library.

Playable in Marquee:

- Jellyfin direct streams that the WebView can play: MP4, M4V and WebM with H.264 or VP9 and AAC or Opus.
- Plex direct streams in the same containers, or a Plex HLS transcode when the file falls outside that matrix. Plex text subtitle tracks work on both paths.
- Public-domain films from the Internet Archive.
- The built-in browser samples used for player checks.
- Streams from a `pstream` package you installed yourself: a Stremio addon, or a P-Stream or Aether style source. Marquee bundles no source list and hardcodes no source host. A source returns a file directly, or returns an embed link and also defines `pstream.embed` to turn it into one. Torrents, magnets, DRM and paid-service hosts are dropped.

A Jellyfin file that needs transcoding shows a clear "This file needs transcoding" panel with an **Open in Jellyfin** action. There is no fake Play button. If Plex cannot start a transcode or return a playable playlist, the player shows the same honest handoff with **Open in Plex**. hls.js loads only when a Plex transcode plays, so it does not weigh on startup.

## Stack

- Tauri 2 and Rust for the shell, SQLite, TMDB, Jellyfin, keyring, loopback proxy and QuickJS host.
- Svelte 5 with runes, TypeScript, Vite and Tailwind CSS 4 for the interface.
- SQLite in WAL mode. One database file, checked-in migrations.
- Bundled Fraunces and Inter. No runtime font fetch.
- QuickJS through rquickjs with a frozen bridge, host allowlist, deadlines, memory cap and DPAPI storage.
- Sideloaded `.mqx` packages with a native picker, in-memory inspection, a one-time pending token, a permission sheet and community trust.
- Planned: Jellyfin transcoding, libmpv, AniList and Trakt sync and a signed registry.

## Run

```bash
pnpm install
pnpm tauri dev
```

Browser preview with the demo catalogue:

```bash
pnpm dev
```

Checks:

```bash
pnpm check
pnpm build
cargo test --manifest-path src-tauri/Cargo.toml
```

## Configuration

**TMDB.** Open Settings, paste a TMDB v3 API key or v4 read access token, test it and save. The key goes to Windows Credential Manager and never enters the repo.

**Jellyfin.** Open Settings, add the server URL, username and password, grant LAN access when asked, then connect. The access token stays in Windows Credential Manager.

**Plex.** Open Settings and use **Sign in with Plex** for the short-code flow at plex.tv/link, or add the server URL and a pasted Plex token. The server token stays in Windows Credential Manager and is sent only to the stored server through Rust and the loopback proxy. The account token used during sign-in never reaches the page.

The browser preview never contacts TMDB, Jellyfin or Plex. It uses the demo catalogue and says so.

## Status

Active development, Windows first. The current build covers the UI foundation, TMDB catalogue, tracking, official handoff, calendar, public-domain player, Jellyfin browsing plus direct playback, Plex browsing plus direct playback, HLS transcodes and progress, the quality selector, color-coded ratings, the TMDB disk image cache, the QuickJS extension host with a built-in Public Domain provider, unsigned `.mqx` sideloading with a permission sheet, and Stremio, P-Stream and Aether sources through user-installed packs.

Plex playback is verified against a real Plex Media Server 1.43.5: direct MP4, HLS transcode, text subtitles, image subtitle burn-in, search, resume, timeline, scrobble and stop. Plex sign-in with a short code is implemented. The source contract for a Stremio, P-Stream or Aether pack is in [Extension API](docs/EXTENSION-API.md). Still open: live Jellyfin verification, Plex next-up, Jellyfin transcoding, libmpv, AniList and Trakt, a signed registry, stats and backup.

Signed auto update is wired through Tauri's updater with a pinned public key and `requireSignedVersion`. The source repository is private; the signed feed and the release assets live in the public `graynb25/marquee-releases` repository, so installs can check and update without a token. `pnpm package:portable` builds an installer-free zip beside the installer. The portable build keeps the normal per-user data folder, so settings and the library survive replacing it. The release steps are in [Releasing](docs/RELEASING.md).

## Docs

- [Architecture](ARCHITECTURE.md): system map, modules, data model, flows and security boundaries.
- [Contributing](CONTRIBUTING.md): setup, checks, style, commits and legal policy.
- [Security](SECURITY.md): token handling, threat model and extension policy.
- [Privacy](PRIVACY.md): local data, network calls and deletion.
- [Changelog](CHANGELOG.md): every commit through the current release.
- [Releasing](docs/RELEASING.md): signed build, portable zip, manifest, keys and publishing.
- [Research](docs/RESEARCH.md): data sources, legal boundary, extension landscape.
- [Plan](docs/PLAN.md): the wider product, schema, IPC and extension roadmap.
- [Decisions](docs/DECISIONS.md): baseline choices and defaults.
- [IPC contract](docs/IPC-V1.md): implemented commands and types.
- [Implementation status](docs/IMPLEMENTATION-STATUS.md): what works and what is stubbed.
- [Parking lot](docs/PARKING-LOT.md): current stopping point and next tasks.
- [Design](docs/design/DESIGN-DIRECTIONS.md): Ember Cinema, critique and v2 mockups.

## Attribution

This product uses the TMDB API but is not endorsed or certified by TMDB. Availability data by JustWatch. Jellyfin is a separate project and is not affiliated with Marquee. Night of the Living Dead (1968) is public domain in the United States.

## License

MIT. See [LICENSE](LICENSE).
