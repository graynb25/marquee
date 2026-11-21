# Privacy

Marquee is local-first. No account is required. There is no telemetry, ad SDK,
analytics service or Marquee cloud.

## What stays on this machine

- Library status, ratings, notes and favourites.
- Playback positions, watched marks and history.
- My List, Continue Watching and calendar cache.
- Settings, region and source choices.
- Cached metadata and Jellyfin library items.
- Extension code, extension storage and extension logs.
- Diagnostics you export yourself.

## Tokens

The TMDB key and Jellyfin access tokens are stored in Windows Credential
Manager. Extension storage uses DPAPI in the current-user scope. The SQLite
database does not contain those tokens. The WebView never receives them.

## Network calls

Marquee makes requests only for features you use:

- TMDB for metadata, artwork, search, discover and watch-provider data.
- Jellyfin on the server you add, for library browsing, images, playback and
  progress.
- Internet Archive for the built-in public-domain film and its artwork.
- Official service pages when you choose **Open** or **Search**. Those pages
  open in your default browser and are governed by that service.
- GitHub for a future signed update check. Nothing is uploaded.

Provider links may include a title search term. Marquee does not send your
library, history or watch progress to TMDB, JustWatch or a streaming service.

## Logs and diagnostics

Logs are local and redacted. They never contain Authorization headers, cookies,
tokens or response bodies with credentials. A diagnostics export contains app
version, platform, schema version, row counts and coarse feature flags. It does
not contain titles, URLs, hosts, cookies, storage keys or settings values.

## Data you can delete

Settings and the data folder can be cleared from the app. Deleting the app does
not delete the SQLite file automatically. The file lives in the Windows app data
folder for `app.marquee.desktop`. Backups are files you create and control.

## Third parties

- TMDB: metadata and availability. https://www.themoviedb.org/privacy-policy
- JustWatch: availability data through TMDB. https://www.justwatch.com/us/privacy-policy
- Jellyfin: your server, your policy.
- Internet Archive: public-domain media. https://archive.org/about/terms.php
- Streaming services you open are governed by their own privacy policies.

## Contact

Use the repository security advisory channel for a privacy issue that includes
sensitive details.
