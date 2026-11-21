# Contributing

Marquee is a private, Windows-first project. Contributions are by invitation.
Open an issue or contact the maintainer before starting a large change.

## Setup

- Windows 10 22H2 or Windows 11, x64.
- Node 20 or newer and pnpm 10.
- Rust stable with the MSVC toolchain.
- WebView2 runtime. Windows 11 and current Windows 10 installs already have it.
- A TMDB API key for live data. The demo catalogue works without one.
- A Jellyfin server for media-server testing. The browser preview uses sample data.

```bash
pnpm install
pnpm tauri dev
```

Browser preview with the demo catalogue:

```bash
pnpm dev
```

## Checks

Run these before every commit or pull request:

```bash
pnpm check
pnpm build
cargo fmt --manifest-path src-tauri/Cargo.toml --check
cargo clippy --manifest-path src-tauri/Cargo.toml --all-targets -- -D warnings
cargo test --manifest-path src-tauri/Cargo.toml
```

The release checks also cover the Tauri bundle, a clean VM install and a real
Jellyfin server. Do not claim a check passed unless it was run.

## Layout

- `src/` holds the Svelte 5 interface, stores and browser demo fallback.
- `src-tauri/` holds the Rust core, SQLite, TMDB, Jellyfin, keyring, loopback
  proxy and extension host.
- `src-tauri/migrations/` holds checked-in SQLite migrations.
- `docs/` holds the research, plan, decisions, IPC contract, design and status.
- `docs/design/` holds the Ember direction, critique and mockups.

## Architecture rules

- Rust owns network, database, secrets, media-server access, the player proxy
  and the extension host.
- Svelte owns layout, state and interaction. It never receives a TMDB or
  Jellyfin token.
- SQLite is the local source of truth. Use checked-in migrations. Never edit a
  shipped migration.
- Keep ids as text on every boundary.
- Use the typed command envelope. Do not add a command that returns a raw stack.
- A paid service can be opened, not played. No embed, scraper, DRM bypass or
  stream resolver.
- An extension can provide a catalog, metadata, availability or a legal stream.
  It cannot read files, start processes, read the environment or call arbitrary
  hosts.
- Keep the UI honest. A disabled action needs a reason. A missing state needs a
  design.

## Style

Write like a person who cares. Short sentences. Plain words. Specific details.

- No em dashes in code, comments, docs, UI copy or commit messages.
- TypeScript is strict. Do not use `any` across the IPC boundary.
- Rust follows `cargo fmt` and Clippy with warnings as errors.
- Use the Ember tokens in `src/app.css` before adding a one-off value.
- Use tabular Inter numerals for times and counts.
- Icons come from the inline set. No emoji in app chrome.
- Motion is transform and opacity only. Respect reduced motion.

## Commits

Atomic, present tense, one reason. Examples:

- `feat: add Jellyfin direct playback`
- `fix: keep the resume position after a quality switch`
- `docs: record the playback quality slice`

Do not mix a refactor, a behavior change and a version bump in one commit.

## Versioning and changelog

`VERSION` is the only version source. The interface reads the version from the
built app, not from a hardcoded string. Run the version script after the final
commit of a build. Update `CHANGELOG.md` in the same commit as the version bump.
Every visible change needs a changelog line and the commit trail stays linked.

## Legal boundary

Marquee ships no content and no source list. It does not play paid streaming
services, bypass DRM, scrape service catalogs or run torrents. Paid services are
opened through their official pages. In-app playback is for Jellyfin direct
streams and verified public-domain or Creative Commons sources.

An extension with a `stream` capability must declare a playable legal kind:
`public-domain`, `creative-commons`, `user-library`, `official-free` or
`local-files`. `paid-service`, `drm` and `unknown` are rejected.

## Security

- Never commit a TMDB key, Jellyfin token, cookie or personal server URL.
- Tokens live in Windows Credential Manager. Extension storage is encrypted at
  rest. Do not add a plaintext fallback.
- Do not log Authorization, Cookie, X-Emby-Token or search URLs that contain a
  token.
- Keep the loopback proxy bound to 127.0.0.1 and scoped to one stored server.
- Report vulnerabilities through GitHub Security Advisories, not public issues.

## Review checklist

- The four async states exist: loading, empty, error and offline.
- Keyboard paths and focus rings work.
- The layout holds at 1100x720 and 1440x900.
- A missing image has a designed fallback, not a broken icon.
- A paid service still opens through the handoff path.
- The checks above pass.
- `CHANGELOG.md` and the status docs are updated.
