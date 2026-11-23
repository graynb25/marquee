# Marquee IPC v1: data, catalog and settings

Status: implemented in the vertical slice on `master`. This is the contract for
the Rust commands and the TypeScript wrapper in `src/lib/api.ts`. Home, Browse,
Search, Calendar, Detail, My List, History, Jellyfin, Plex and Settings call
these functions. The browser preview and a desktop app without a TMDB key still
use the demo payloads in `src/lib/data/demo.ts`.

## 1. Rules

- Every command is async and returns `Result<T, AppError>`.
- Field names are camelCase over IPC. Rust structs use snake_case internally.
- External ids are TEXT on the boundary. Never parse a TMDB, IMDb, TVDB or
  AniList id as a JSON number.
- No raw user-supplied paths, tokens or stack traces cross the bridge. The image
  cache is the only command that returns a path, and Rust derives it under
  `image-cache`; the WebView never supplies one. Offer URLs are returned only by
  `offer_open`, after validation, as a normalized https URL with a display host.
  The stored offer fallback is the TMDB/JustWatch watch page.
- Playback never accepts a URL from the WebView. `player_source` accepts a title
  id and returns a plan only for the built-in legal allowlist. `player_source_open`
  accepts a title id and opens only that source's verified item page.
- A media server access token never crosses the bridge except inside a Rust
  request header. It is not returned by any command, not written to SQLite and
  not put in an image URL or any other query string. Jellyfin and Plex images,
  Jellyfin streams, Jellyfin subtitles and Plex media parts travel through a
  loopback proxy with a separate random path token. The Jellyfin token stays in
  Rust and is added as `X-Emby-Token` on the upstream request; the Plex token is
  added as `X-Plex-Token`.
- All SQLite work runs on `spawn_blocking`. The UI thread never waits on a
  query. v1 uses one serialized connection behind a mutex; see `src-tauri/src/db/mod.rs`.
- SQLite lives at `app_data_dir()/marquee.db` with WAL, `foreign_keys=ON`,
  `busy_timeout=5000`, `synchronous=NORMAL` and `temp_store=MEMORY`.

## 2. Commands

| Command | Arguments | Returns |
|---|---|---|
| `app_info` | none | `AppInfo` |
| `bootstrap` | none | `Bootstrap` |
| `settings_get` | none | `AppSettings` |
| `settings_update` | `{ patch: SettingsPatch }` | `AppSettings` |
| `tmdb_set_key` | `{ key: string }` | `TmdbKeyResult` |
| `tmdb_test_key` | `{ key?: string \| null }` | `TmdbTestResult` |
| `tmdb_clear_key` | none | `TmdbKeyResult` |
| `catalog_home` | none | `HomePayload` |
| `catalog_browse` | `{ input: BrowseInput }` | `BrowsePage` |
| `catalog_search` | `{ input: SearchInput }` | `SearchPage` |
| `title_detail` | `{ input: { id: string } }` | `TitleDetail` |
| `season_detail` | `{ input: { titleId: string; season: number } }` | `SeasonDetail` |
| `providers_list` | none | `Provider[]` |
| `image_cache_resolve` | `{ source: string; width?: number \| null }` | `ResolvedImage` |
| `image_cache_stats` | none | `ImageCacheStats` |
| `offer_open` | `{ input: OfferOpenInput }` | `OfferOpenResult` |
| `player_source` | `{ titleId: string }` | `PlaybackPlan` |
| `player_source_open` | `{ titleId: string }` | `PlaybackSourceLink` |
| `library_list` | `{ input: LibraryListInput \| null }` | `LibraryEntry[]` |
| `library_upsert` | `{ input: LibraryUpsertInput }` | `LibraryEntry` |
| `library_remove` | `{ titleId: string }` | `void` |
| `continue_list` | `{ input?: ContinueListInput \| null }` | `ContinueEntry[]` |
| `progress_set` | `{ input: ProgressSetInput }` | `ProgressSummary` |
| `history_list` | `{ input: HistoryListInput \| null }` | `HistoryEntry[]` |
| `history_clear` | none | `{ cleared: number }` |
| `calendar` | `{ input: CalendarInput }` | `CalendarPayload` |
| `extension_list` | none | `ExtensionInfo[]` |
| `extension_inspect` | `{ path: string }` | `ExtensionInspect` |
| `extension_install` | `{ token: string; consent: boolean }` | `ExtensionInfo` |
| `extension_remove` | `{ extensionId: string }` | `void` |
| `extension_toggle` | `{ extensionId: string; enabled: boolean }` | `ExtensionInfo` |
| `extension_health` | `{ extensionId: string }` | `ExtensionHealth` |
| `extension_run` | `{ extensionId: string; op: string; args?: object \| null }` | `ExtensionRunResult` |
| `extension_open` | `{ extensionId: string; externalUrl: string }` | `ExtensionOpenResult` |
| `extension_logs` | `{ extensionId: string; limit?: number }` | `ExtensionLogEntry[]` |
| `extension_plan` | `{ input: PstreamPlanInput }` | `PlaybackPlan` |
| `extension_progress` | `{ input: PstreamProgressInput }` | `ProgressSummary` |
| `aether_pack_import` | `{ source: string }` | `AetherImportResult` |
| `fork_registry_preview` | `{ source: string }` | `ForkRegistryPreview` |
| `fork_registry_import` | `{ source: string }` | `AetherImportResult` |
| `cloudstream_preview` | `{ source: string }` | `CloudstreamPreview` |
| `cloudstream_import` | `{ source: string; consent: boolean }` | `AetherImportResult` |
| `media_server_list` | none | `MediaServerSummary[]` |
| `media_server_add` | `{ input: MediaServerAddInput }` | `MediaServerSummary` |
| `plex_pin_start` | none | `PlexPinStart` |
| `plex_pin_complete` | `{ pinId: string; allowPrivateNetwork: boolean }` | `MediaServerSummary` |
| `plex_open_link` | none | `void` |
| `media_server_test` | `{ serverId: string }` | `MediaServerHealth` |
| `media_server_remove` | `{ serverId: string }` | `void` |
| `media_server_browse` | `{ input: MediaServerBrowseInput }` | `MediaItemPage` |
| `media_playback_plan` | `{ serverId: string; itemId: string; subtitleStreamId?: string \| null; startPositionSec?: number \| null }` | `PlaybackPlan` |
| `media_transcode_stop` | `{ serverId: string; sessionId: string }` | `void` |
| `media_progress_set` | `{ input: MediaProgressInput }` | `MediaProgressResult` |
| `media_playback_open` | `{ serverId: string; itemId: string }` | `PlaybackSourceLink` |

`catalog_home` and `catalog_search` return `NO_TMDB_KEY` when no key is stored.
The TypeScript wrapper turns that into the demo payload described in section 8.

## 3. Ids

The frontend title id is a stable, prefixed TEXT id:

```
tmdb:movie:550
tmdb:tv:1396
episode:42
jellyfin:jf_0123456789abcdef:2f9c0f5c8b3a4e1f9d0c7a6b5e4d3c2b
plex:px_0123456789abcdef:1042
title:42        internal fallback only
```

`title_detail` also accepts a bare TMDB id. Movie and TV ids can overlap, so a
bare id is resolved through the local external id table and should be avoided
when the kind is known. `progress_set` accepts `episodeId` as `episode:42` or
`"42"`. `episodeId` omitted or `"0"` is the title-level row.

## 4. Core types

`TitleSummary` mirrors the current frontend `Title`, plus remote state:

```ts
type TitleSummary = {
  id: string;                 // tmdb:movie:550
  tmdbId: number;
  kind: "film" | "series" | "anime";
  title: string;
  year: number;               // 0 when TMDB has no date
  endYear?: number;
  certification: string;      // empty until release dates are fetched
  runtimeMin?: number;
  seasonCount?: number;
  episodeCount?: number;
  avgEpisodeMin?: number;
  status: string;
  network: string;
  creators: string[];
  cast: string[];
  genres: string[];
  synopsis: string;
  score: number;
  votes: number;
  posterPath: string;
  backdropPath: string;
  logoPath?: string;
  accent: string;             // warm placeholder derived from the TMDB id
  providers: string[];        // provider slugs, not display names
  availability: { providerId: string; type: "stream" | "rent" | "buy" | "local" }[];
  inLibrary: boolean;
  progress?: ProgressSummary;
};
```

`TitleDetail` is `TitleSummary` flattened plus:

```ts
type TitleDetail = TitleSummary & {
  originalTitle: string | null;
  tagline: string | null;
  seasons: SeasonSummary[];   // summaries only; load episodes with season_detail
  credits: Credit[];
  videos: Video[];            // YouTube trailers, teasers and clips
  externalIds: ExternalId[];  // tmdb, imdb, tvdb, wikidata
  offers: Offer[];
  recommendations: TitleSummary[];
  library: LibraryEntry | null;
  nextUp: NextUp | null;
  stale: boolean;
  lastCheckedAt: number | null;
  demo: boolean;
};
```

`ProgressSummary`:

```ts
type ProgressSummary = {
  episodeId: string | null;
  season: number | null;
  episode: number | null;
  positionSec: number;
  durationSec: number;
  percent: number;            // integer 0 to 100
  updatedAt: number;
};
```

`LibraryEntry` carries `titleId`, `status`, `rating`, `favorite`, `notes`,
`addedAt`, `updatedAt`, `lastActivityAt`, optional `title` and optional
`progress`. `library_list` fills `title`; the copy nested in `title_detail` does
not repeat it.

`HistoryEntry` carries `id`, `titleId`, `episodeId`, the title summary, an
optional episode reference, `watchedAt`, `positionSec`, `durationSec`,
`completed` and `origin`.

`HomePayload`:

```ts
type HomePayload = {
  sections: {
    id: string;
    title: string;            // "TMDB trending today", "TMDB top rated this week"
    kind: "hero" | "continue" | "poster" | "wide" | "top10" | "service" | "list";
    items: TitleSummary[];
    stale: boolean;
  }[];
  region: string;
  generatedAt: number;
  stale: boolean;
  demo: boolean;
};
```

Current sections: `TMDB trending today`, `TMDB top rated this week`,
`Popular movies`, `Popular series`. A section that cannot refresh without a
cache row is omitted; the payload is marked stale if any section failed.

`SearchPage` carries `query`, `page`, `totalPages`, `totalResults`, `items`,
`localOnly`, `stale` and `demo`. Local title matches are merged first and remote
TMDB results are appended by id. If the remote call fails and local matches
exist, the local page is returned with `localOnly=true` and `stale=true`.

### 4.1 Browse

```ts
type BrowseInput = {
  kind: "movie" | "series" | "anime";
  region?: string;            // defaults to settings.region
  language?: string;          // defaults to settings.language
  service?: string | null;    // provider slug or TMDB provider id
  genre?: number | null;      // TMDB genre id
  year?: number | null;       // 1870 to 2100
  sort?: "popular" | "rating" | "recent" | "title";
  page?: number;              // clamped to 1..500
  perPage?: number;           // clamped to 6..20
};

type BrowsePage = {
  items: TitleSummary[];
  page: number;
  totalPages: number;
  totalResults: number;
  hasNext: boolean;
  perPage: number;
  kind: "movie" | "series" | "anime";
  region: string;
  source: string;             // "TMDB" or "TMDB anime"
  stale: boolean;
  demo: boolean;
};
```

`catalog_browse` uses TMDB discover with `watch_region`, `with_watch_providers`,
`with_genres`, the year field and the sort key. A service is a curated provider
slug or a TMDB provider id from the registry. Jellyfin and Plex have no TMDB
provider id, so they are rejected as a discovery filter. Anime uses TV discover
with genre 16 and `with_origin_country=JP`; it is labelled `TMDB anime` and is
not AniList data. Results are cached for 15 minutes with a 7 day stale fallback.

### 4.2 Continue list

```ts
type ContinueListInput = {
  includeCompleted?: boolean; // default false
  limit?: number;             // clamped to 1..20, default 20
};

type ContinueEntry = {
  title: TitleSummary;
  progress: ProgressSummary | null;
  nextEpisode: NextUp | null;
  totalEpisodes: number;
  lastSource: string;         // playback_state.origin
  updatedAt: number;
};
```

`continue_list` joins `library`, the newest `playback_state` row per title and
`titles`. It returns one card per title. A completed movie and a completed
series with no following episode are excluded unless `includeCompleted` is true.
A completed episode with a following episode returns that next episode. The
list is ordered by the newest progress write.

### 4.3 Calendar

```ts
type CalendarInput = {
  from?: string;                  // YYYY-MM-DD local date
  to?: string;                    // YYYY-MM-DD local date
  days?: number;                  // 1..31, default 7 when from/to are absent
  timezoneOffsetMinutes?: number; // minutes east of UTC, -840..840
  region?: string;                // defaults to settings.region
};

type CalendarEntry = {
  id: string;
  title: TitleSummary;
  season: number;
  episode: number;
  name: string;
  overview: string;
  stillPath: string | null;
  airDate: string;                // YYYY-MM-DD from TMDB
  airsAt: number;                 // UTC seconds at 00:00 for that date
  kind: "next" | "last";
  beyondWindow: boolean;
};

type CalendarPayload = {
  entries: CalendarEntry[];
  windowStart: number;
  windowEnd: number;
  fromDate: string;
  toDate: string;
  region: string;
  timezoneOffset: number;
  source: string;                 // "TMDB"
  stale: boolean;
  demo: boolean;
};
```

`calendar` reads the library series and anime titles, requests TMDB TV detail
for `next_episode_to_air` and `last_episode_to_air`, and keeps entries in the
local date window plus future `next` entries beyond it. A missing or invalid
TMDB air date is skipped; no date or clock time is invented. TMDB supplies a
date, not a broadcast time, so the UI groups by the local date and shows a
countdown instead of a false time. Air dates are cached for 30 minutes with a
3 day stale fallback.

### 4.4 Media servers

Jellyfin and Plex share one server store and one browse command. Both can play
browser-compatible direct streams in the Marquee player.

```ts
type MediaServerKind = "jellyfin" | "plex";

type MediaServerSummary = {
  id: string;                 // jf_<hex> or px_<hex>, TEXT
  kind: MediaServerKind;
  name: string;
  baseUrl: string;            // normalized origin, no trailing slash
  userId: string;             // Jellyfin user id or Plex machine id, TEXT
  userName: string | null;
  version: string | null;
  movieLibraries: number | null; // Plex section count
  showLibraries: number | null;  // Plex section count
  createdAt: number;
  lastSeenAt: number | null;
  tokenPresent: boolean;      // Windows Credential Manager has a token
};

type MediaServerAddInput = {
  baseUrl: string;
  kind?: MediaServerKind;     // default jellyfin
  username?: string;          // Jellyfin only
  password?: string;          // Jellyfin only
  token?: string;             // Plex only
  name?: string | null;
  allowPrivateNetwork?: boolean;
};

type MediaServerHealth = {
  serverId: string;
  kind: MediaServerKind;
  ok: boolean;
  serverName: string;
  version: string;
  userName: string;
  movieLibraries: number | null;
  showLibraries: number | null;
  checkedAt: number;
  message: string;
};

type MediaServerBrowseInput = {
  serverId: string;
  parentId?: string | null;   // raw item id or server boundary id
  query?: string | null;      // 200 characters maximum
  page?: number;              // 1..500
  perPage?: number;           // 1..100, default 40
};

type PlexPinStart = {
  id: string;
  code: string;               // 4 character code for plex.tv/link
  expiresAt: string | null;
};

type MediaItemKind = "movie" | "series" | "season" | "episode" | "view" | "folder";

type MediaItem = {
  id: string;                 // jellyfin:<serverId>:<itemId> or plex:<serverId>:<ratingKey>
  serverId: string;
  itemId: string;             // Jellyfin item id or Plex ratingKey, TEXT
  kind: MediaItemKind;
  title: string;
  year: number | null;
  overview: string | null;
  posterUrl: string | null;   // no token, no api_key
  backdropUrl: string | null;
  runtimeSec: number | null;
  parentId: string | null;
  seriesId: string | null;
  season: number | null;
  episode: number | null;
  playedPercent: number | null;
  libraryType?: "movie" | "show" | null; // Plex section rows only
  lastSyncedAt: number;
};

type MediaItemPage = {
  serverId: string;
  parentId: string | null;
  parent: MediaItem | null;
  items: MediaItem[];
  page: number;
  hasNext: boolean;
  total: number;
  source: string;             // "Jellyfin" or "Plex"
  stale: boolean;
  fetchedAt: number;
};
```

`media_server_add` normalizes the address before any request. It accepts only
`http` or `https`, rejects userinfo, query strings, fragments, spaces, control
characters and a hostless value. A loopback, RFC 1918, link-local, CGNAT,
unique-local or local DNS name is a private address and returns
`MEDIA_SERVER_DENIED` unless `allowPrivateNetwork` is true. A public address
must use `https`. `*.plex.direct` names are treated as private because they
usually resolve to a LAN address. `kind` defaults to `jellyfin`.

Jellyfin calls `System/Info/Public`, then `Users/AuthenticateByName`, stores the
token in Windows Credential Manager under `jellyfin:<serverId>`, and inserts the
server row. Plex validates the pasted token, calls the server root or
`/identity`, then `/library/sections`, and stores the token under
`plex:<serverId>`. The Plex machine identifier is the stored `userId`, and the
section counts are stored on `media_servers`. No token is stored in SQLite.
Plex can also sign in with a short code: `plex_pin_start` creates a 4 character
code, `plex_open_link` opens `https://plex.tv/link`, and `plex_pin_complete`
polls for up to 300 seconds, reads the owned server resources, chooses an HTTPS
local connection first, and reuses the same add path. The account token stays in
Rust; only the chosen server access token is stored in Credential Manager.

`media_server_test` calls `System/Info/Public` and `Users/Me` for Jellyfin. For
Plex it calls the server root or `/identity` and `/library/sections`. It updates
`last_seen_at`, the server version and the Plex section counts only after the
calls succeed. `media_server_remove` deletes the keyring entry, the server row
and its cached `media_items` rows. Jellyfin and Plex state is read from
`media_servers`, not from the older `localServers` setting list.

`media_server_browse` for Jellyfin has three shapes:

1. No `parentId` and no `query`: return the account's library views as items of
   kind `view`.
2. `parentId`: fetch that item, then its children. A library view returns movies
   and series. A series or season returns episodes. A movie returns the item
   with no children, which is how the item detail route loads its poster,
   backdrop and overview.
3. `query`: `Users/{userId}/Items` with `SearchTerm`, recursive across movies,
   series and episodes.

For Plex:

1. No `parentId`: call `/library/sections` and return the movie and show
   sections as `view` items with `libraryType`.
2. A section `parentId`: call `/library/sections/{key}/all` and return the
   movies or shows, with `X-Plex-Container-Start` and `X-Plex-Container-Size`
   paging.
3. A show `parentId`: call `/library/metadata/{key}` then
   `/library/metadata/{key}/allLeaves`, and return every episode with its season
   and episode number. A season returns its children; a movie returns no
   children.
4. A query calls `/hubs/search?query=<q>&limit=100`, flattens the movie, show,
   season and episode hubs, drops duplicate rating keys, and pages the flat list
   locally. A search page has no parent and returns at most 100 titles.

Plex responses are read as JSON when the server returns it and as XML otherwise.
One neutral node parser keeps every `ratingKey` as TEXT. Pages and section lists
are cached in memory for 30 seconds per server, parent, page and size. Every
result is upserted into `media_items` with `last_synced_at`; `library_type` is
stored only on a section row. The parent item from a detail request is cached
with its children. `hasNext` follows the Plex `totalSize` or the local episode
count.

Jellyfin poster and backdrop URLs use `/Items/{itemId}/Images/Primary` and
`/Items/{itemId}/Images/Backdrop/0`. Plex posters, backdrops and episode stills
use `/library/metadata/{ratingKey}/thumb` and `/art`. The client builds and
stores the direct server URL, then `media_server_browse` returns a loopback proxy
URL for every image after the page is persisted. The proxy URL has the form
`http://127.0.0.1:<port>/<session-token>/...` and contains no server token. The
proxy adds `X-Emby-Token` upstream for Jellyfin and `X-Plex-Token` for Plex.
A Plex session accepts the image path shape and the direct media part shape. If
the proxy cannot start, the direct URL is left in place and the designed
artwork fallback still applies. The Tauri CSP allows `http://127.0.0.1:*` for
media and connect requests, `blob:` media and workers for hls.js, and `http` and
`https` images.

`media_playback_plan` accepts a Jellyfin or Plex server and item. For Plex it
reads the item metadata and chooses the first direct-play Media/Part where the
container is MP4, M4V or WebM, the video is H.264 or VP9 and the audio is AAC or
Opus. It returns one `Source` variant over the loopback proxy with duration,
title, year, proxied poster, `serverId`, `itemId` and a resume position. Plex
rating keys and part ids stay TEXT. Resume uses the newer of the Plex
`viewOffset` and the local `media_playback` position; a completed row starts at
zero. A part outside that matrix starts a Plex universal HLS transcode instead:
the plan has `kind: "hls"`, one `Transcoded` variant over the proxy, a random
`playSessionId` and the same resume position. A transcode that cannot start
returns `PLEX_TRANSCODE_FAILED` with a token-free Plex web item link. No token
is returned. Plex search uses the browse query shape above; PIN/JWT sign-in is
still deferred.

`Bootstrap` carries `appVersion`, `schemaVersion`, `demoMode`, `region`,
`language`, `theme`, `onboardingComplete`, `settings`, `tmdbKeyPresent`,
`tmdbKeyKind`, `providers`, `sources` and `mediaServers`. `sources` contains
`tmdbEnabled`, `subscribedProviders` and `localServers`. `mediaServers` carries
the typed Jellyfin and Plex summaries, including `tokenPresent`, so the sidebar
can show Connected or Setup needed without another call.

`AppSettings`:

```ts
type AppSettings = {
  region: string;             // ISO 3166-1 alpha-2, default US
  language: string;           // BCP-47, default en-US
  theme: "dark";              // v1 rejects system and light
  defaultQuality: "auto" | "4k" | "1080p" | "720p" | "480p";
  onboardingComplete: boolean;
  subscribedProviders: string[];
  localServers: string[];
};
```

`defaultQuality` defaults to `auto` and is validated in Rust. `settings_update`
accepts `{ defaultQuality }` and returns the saved settings. Bootstrap carries
the same object in `settings`.

## 5. Providers and offers

TMDB watch providers are normalized into five buckets: `flatrate`, `free`,
`ads`, `rent`, `buy`. Unknown buckets are logged and ignored. The v1 offer does
not invent a price, quality tag or per-service deep link. `price` and `quality`
are `null`. `deepLink` is the TMDB/JustWatch watch page from the response, used
as the fallback until a licensed feed or a verified registry entry exists.

Each offer includes provider id (slug), TMDB provider id, name, `logoPath`,
`displayPriority`, region, monetization, source, confidence, `observedAt` and
`expiresAt`. The provider table is seeded with the 9 curated streaming services
plus Jellyfin and Plex, and is extended when TMDB returns another provider.
The current UI `ProviderId` union only covers curated services; `toCatalogueTitle`
in `api.ts` filters unknown slugs out of the card fields while the full offers
remain available.

The provider logo field is a TMDB path, not a URL. The frontend builds the image
URL with `providerLogoUrl` from `src/lib/data/tmdb.ts`.

### 5.1 Offer handoff and opener

`offer_open` is the only way a paid-service link reaches a browser.

```ts
type OfferLinkKind = "search" | "watch-page";

type OfferOpenInput = {
  titleId: string;
  providerId: string;
  offerLink?: string | null;
  kind?: OfferLinkKind | null;
};

type OfferOpenResult = {
  url: string;            // normalized https URL
  displayHost: string;    // host shown in the confirmation notice
  provider: string;       // provider slug
  providerName: string;   // registry display name
  kind: OfferLinkKind;    // what was actually opened
};
```

The registry covers Netflix, Prime Video, Disney+, Max, Hulu, Paramount+,
Apple TV+, Peacock and Crunchyroll. Verified https search URLs exist for
Netflix, Prime Video, Max, Hulu, Paramount+, Apple TV+, Peacock and Crunchyroll.
Disney+ has no verified public search pattern, so it uses the stored
TMDB/JustWatch watch page. Marquee never invents a title deep link and adds no
affiliate parameters.

Link order:

1. A caller-provided URL, validated for its kind.
2. A verified provider search URL.
3. The stored TMDB/JustWatch watch page on the offer.
4. The title's TMDB watch page, built as `/movie/{id}/watch` or
   `/tv/{id}/watch` with the current region locale.
5. A JustWatch search URL for the current region.

Validation rejects anything that is not `https`, carries userinfo, uses a
non-default port, points at localhost or a private IP, or leaves this host
allowlist: the nine provider domains, `justwatch.com` and `themoviedb.org`.
A `search` link must stay on the provider's own domain and search path.
Failures return `OFFER_URL_REJECTED`, `OFFER_UNAVAILABLE` or `OPENER_ERROR`;
the raw URL is never logged.

The opener is `tauri-plugin-opener`, registered for Rust use only. The WebView
capability denies `opener:open_url`, so the validated `offer_open` command is
the only path. The CSP is unchanged because no remote page is rendered or
embedded. A browser preview uses `window.open` for an allowed https URL and
shows a readable notice when the tab is blocked or the opener fails.

## 6. Playback

`player_source` is the only path from a built-in title id to a plan, and
`media_playback_plan` is the only path from a Jellyfin or Plex item to a plan.
The frontend wrapper routes a `jellyfin:<serverId>:<itemId>` or
`plex:<serverId>:<ratingKey>` id to the media server command and every other id
to the compiled-in records in `src-tauri/src/player.rs`. The WebView cannot
supply a URL, headers or a source id of its own.

```ts
type PlaybackKind = "mp4" | "webm" | "hls";

type PlaybackSubtitle = {
  id: string;               // stable track id; two tracks can share a language
  language: string;
  label: string;
  url: string;              // proxied WebVTT URL, or "" for a burned-in image track
  burnIn: boolean;          // true for Plex image subtitles; never a <track>
};

type PlaybackVariant = {
  id: string;
  label: string;            // "Original", "1080p", "720p 4 Mbps"
  url: string;              // validated https URL, or a token-free loopback proxy URL
  kind: PlaybackKind;
  height?: number;           // pixels, when the source reports it
  bitrate?: number;          // bits per second, when the source reports it
};

type PlaybackHeader = {
  name: string;
  value: string;
};

type PlaybackPlan = {
  titleId: string;
  title: string;
  year: number;
  url: string;              // the selected default variant URL, kept for older clients
  kind: PlaybackKind;
  variants: PlaybackVariant[];
  defaultVariantId: string; // id from variants, chosen from AppSettings.defaultQuality
  durationSec: number;
  poster: string;           // validated https image URL, a proxy URL, or ""
  subtitles: PlaybackSubtitle[];
  headers: PlaybackHeader[]; // empty for the current built-in sources
  licenseLabel: string;
  licenseUrl: string;
  sourcePage: string;
  sourceName: string;
  playSessionId?: string;    // Jellyfin only
  itemId?: string;           // Jellyfin item id or Plex rating key
  serverId?: string;         // Jellyfin or Plex server id
  resumePositionSec?: number; // Jellyfin or Plex resume position
};

type PlaybackSourceLink = {
  url: string;
  displayHost: string;
};

type MediaProgressInput = {
  serverId: string;
  itemId: string;
  event: "playing" | "progress" | "stopped";
  positionSec: number;
  durationSec: number;
  paused?: boolean;
  playSessionId?: string | null;
  played?: boolean;
  mediaSourceId?: string | null;
};

type MediaProgressResult = {
  serverId: string;
  itemId: string;
  positionSec: number;
  durationSec: number;
  played: boolean;
  reported: boolean;
  message?: string;
};
```

### 6.1 Jellyfin direct play

`media_playback_plan` loads the item and `Items/{itemId}/PlaybackInfo` with the
stored keyring token. It accepts a media source only when the container is
`mp4`, `m4v` or `webm`, the video codec is H.264 or VP9, and the audio codec is
AAC or Opus (or absent). Every compatible source becomes a `PlaybackVariant`;
a source that fails the matrix is never a variant and a plan with no variants
returns `JELLYFIN_TRANSCODE_REQUIRED`. A plan carries:

- `variants`: one entry per compatible media source. The id is the Jellyfin
  media source id and the label uses the video height and bitrate, for example
  `1080p`, `720p 4 Mbps` or `4K 20 Mbps`.
- `defaultVariantId`: chosen from `defaultQuality`. `auto` takes the best source
  at or below 1080p, `4k` takes the largest source, and `1080p`, `720p` or
  `480p` take the best source at or below that height. If no source is at or
  below the requested height, the smallest source above it is used. Higher
  bitrate breaks a tie. Every variant is direct play, so a transcode is never
  selected.
- `url`: the selected default variant URL, kept as the top-level plan URL for
  backward compatibility.
- `kind: "mp4"`, the selected source duration, title, year and proxied poster
- subtitle tracks from the selected source as proxied WebVTT URLs with a stable
  track id, language and label
- `serverId`, `itemId`, `playSessionId` and `resumePositionSec`

Each variant URL is
`http://127.0.0.1:<port>/<session-token>/Videos/{itemId}/stream.<container>?static=true&mediaSourceId=<sourceId>`.
The URL is built in Rust from the item id and media source id. It never copies a
server `DirectStreamUrl` and never carries `api_key` or the Jellyfin token.
Resume uses the newer of the local `media_playback` row and the item's
`UserData.PlaybackPositionTicks`, ignoring a position at or past 95 percent.

If no source is browser-compatible, the command returns
`JELLYFIN_TRANSCODE_REQUIRED` with a readable message and `externalUrl` set to
the item page on the Jellyfin web app, for example
`http://host:8096/web/#/details?id=<itemId>`. The player shows "This file needs
transcoding" and an "Open in Jellyfin" button. `media_playback_open` validates
the stored server and opens that link in the default browser. No transcoded
stream, HLS manifest or token is returned.

### 6.2 Plex direct play

`media_playback_plan` for a Plex server reads `/library/metadata/{ratingKey}`
with the keyring token. It accepts the first Media/Part where the container is
`mp4`, `m4v` or `webm`, the video codec is H.264 (`h264`, `avc`, `avc1`) or VP9
(`vp9`, `vp09`), and the audio codec is AAC or Opus. A part with no audio stream
is accepted. Other codecs, a container outside that set, an unsafe part path or
a path that is not a direct media part is skipped.

The plan carries one `PlaybackVariant` labelled `Source`. Its id is the Plex
part id as TEXT and its URL is
`http://127.0.0.1:<port>/<session-token>/library/parts/<id>/<timestamp>/<file>`.
The plan also carries the rating key as `itemId`, the stored `serverId`, the
title, year, duration, a proxied poster, the source page and the resume
position. The Plex token is never copied into the plan or the URL. There is no
Plex quality menu: the first compatible part is the one Source, and the player
shows one option with "This source has one quality."

The same plan carries text and image subtitle streams (`streamType=3`) from the
selected part. A text track has a stable `plex-<streamId>` id, the language tag,
the Plex display title, a proxy URL `/library/streams/<id>` and
`burnIn: false`; the proxy returns WebVTT. An image track (PGS, VOBSUB or a DVD
subtitle) has a numeric `plex-<streamId>` id, `burnIn: true` and an empty `url`.
The HLS plan carries the streams from its selected media and part in the same
shape. Image tracks are never attached as `<track>` elements.

Resume compares the local `media_playback.updated_at` with the Plex
`lastViewedAt`. The newer position wins. A completed local row, or a Plex item
with `viewCount > 0`, starts at zero. A position at or below 4 seconds or at or
above 95 percent does not resume. The merged value is the single
`resumePositionSec` used by the player bar and time chip.

If no part is compatible, or `subtitleStreamId` names an image track, the
command starts a Plex universal HLS transcode. It builds a loopback proxy URL
for `/video/:/transcode/universal/start.m3u8` with
`path=/library/metadata/<ratingKey>`, the selected `mediaIndex` and `partIndex`,
`protocol=hls`, `directPlay=0`, `directStream=1`, `fastSeek=1`, `copyts=1`, a
random 32 hex `session`, `subtitles=none`, and an `offset` in seconds when the
item resumes or an explicit `startPositionSec` is supplied. A burn-in request
first writes the part subtitle selection through `PUT /library/parts/<partId>`
and asks `/video/:/transcode/universal/decision` with the same session, then
adds `subtitles=burn` and `subtitleStreamID=<id>` instead of
`subtitles=none`. The numeric stream id is bounded
to 1 through 2147483647. The Plex token is never in a URL; the proxy adds
`X-Plex-Token`, `X-Plex-Client-Identifier`, `X-Plex-Product`, `X-Plex-Version`,
`X-Plex-Platform` and the active `X-Plex-Session-Identifier`. The plan is one
`PlaybackVariant` labelled `Transcoded` with
`kind: "hls"`, the same duration, title, year, proxied poster, `serverId`,
rating key, `playSessionId` and resume position. The Rust command preflights the
start playlist before it returns the plan and registers the session with the
proxy. A playlist that is missing, not `#EXTM3U`, fails its status or redirects
outside the session returns `PLEX_TRANSCODE_FAILED` with `externalUrl` set to the
item page on the stored Plex web app, for example
`http://host:32400/web/index.html#!/server/<machineId>/details?key=%2Flibrary%2Fmetadata%2F<ratingKey>`.
The player shows "This file needs transcoding" and an "Open in Plex" button.
`media_playback_open` validates the stored server and opens that link. An item
with no media tree returns `PLEX_TRANSCODE_REQUIRED` with the same link. No
token is returned. Plex search is implemented; Plex PIN/JWT sign-in remains
deferred.

`media_transcode_stop` calls
`/video/:/transcode/universal/stop?session=<sessionId>` with the token header,
treats 404 as already stopped, clears the proxy scope and is safe to call more
than once. The player calls it on end, back, unmount and a failed HLS start.

Plex HLS resume uses the `offset` query when the position is above 4 seconds and
below 95 percent. The player also applies the resume position after the media
metadata arrives when the transcode timeline starts at zero. If Plex ignores
both, playback starts at zero; the local `media_playback` row and direct-play
resume are not changed.

### 6.3 Loopback proxy

Each server gets one in-process HTTP server bound to `127.0.0.1` on a random
port, with a random 32-byte path token. It forwards only `GET` and `HEAD` to the
exact stored server origin. A Jellyfin session accepts only `Items/`, `Videos/`
and `Audio/` paths and sends `X-Emby-Token`. A Plex session accepts only
`/library/metadata/<ratingKey>/thumb` or `/art` images, with an optional
timestamp segment, and `/library/parts/<id>/[timestamp/]<file>.mp4`, `.m4v` or
`.webm` media parts, and `/library/streams/<id>` text subtitles, and sends
`X-Plex-Token`. The subtitle response is converted from SRT to WebVTT and
returned as `text/vtt; charset=utf-8`; WebVTT bodies pass through unchanged.
A Plex path with another id, a query string, a literal or encoded `..`, a
backslash or another file extension is rejected before an upstream request is
built.

A Plex session also accepts one active transcode session. The allowed shapes are
`/video/:/transcode/universal/start.m3u8` (or `start`) with a
`path=/library/metadata/<ratingKey>` query and the active `session`,
`/video/:/transcode/universal/session/<active-session>/<child>` for `.m3u8`,
`.ts`, `.m4s`, `.mp4` or `.vtt` children, and
`/video/:/transcode/universal/stop?session=<active-session>`. Another session,
another item path, an unsupported extension, a path escape or another method is
rejected. Playlists are buffered, capped at 4 MiB and rewritten. Absolute or
root-relative URLs on the stored server origin become proxy URLs; a foreign host
or another session fails the playlist with 502. Relative child and segment URLs
are left relative so they resolve against the proxy. Any `X-Plex-Token` query
value is removed from a rewritten playlist. A proxy request whose own query
contains `X-Plex-Token` is rejected before an upstream call. Segments keep
Range, 206 and content headers. A successful proxy stop clears the active
transcode scope.

The proxy rejects another
`Host`, other schemes or ports, paths outside the allowed shape, more than eight
concurrent requests and responses over 32 MiB for images or 512 MiB for streams.
It answers a CORS preflight with `GET, HEAD` and `Range, If-Range`, and
`Access-Control-Allow-Origin: *` on proxied responses so hls.js can load the
same loopback origin.
The server token is read in Rust and added only as the kind's header; the
WebView cannot supply an auth header. Range, If-Range, status 206, Content-Type,
Content-Length, Content-Range and Accept-Ranges are preserved, including a
percent-encoded filename. Up to three same-origin redirects are followed and any
redirect outside the server origin is rejected.

The proxy writes no token or full URL to a log. Sessions stop on server removal
and on app exit.

### 6.4 Media server progress

`media_progress_set` saves the position, duration and played flag to
`media_playback` first, then reports to Jellyfin or Plex:

#### Jellyfin

| Event | Endpoint | Notes |
|---|---|---|
| `playing` | `POST Sessions/Playing` | ItemId, MediaSourceId, PlaySessionId, PositionTicks, IsPaused false |
| `progress` | `POST Sessions/Playing/Progress` | Same body; `IsPaused` follows the pause state |
| `stopped` | `POST Sessions/Playing/Stopped` | Final position; a 90 percent position records played locally |

The player reports on start, every 10 seconds, on pause, on stop, on end and
when the window is hidden. A failed report does not stop playback; the local row
is already saved and the result has `reported: false`. Only a connected
Jellyfin server can reach this command. No paid service reports progress.

#### Plex

| Event | Endpoint | Notes |
|---|---|---|
| `playing` | `GET /:/timeline` | `ratingKey`, `state=playing`, `time` and `duration` in milliseconds |
| `progress` | `GET /:/timeline` | `state=playing` or `state=paused` from the pause flag |
| `stopped` | `GET /:/timeline` | `state=stopped` with the final position |
| completion | `GET /:/scrobble` | `key=<ratingKey>` and `identifier=com.plexapp.plugins.library` |

Every Plex request carries the token in `X-Plex-Token` and
`X-Plex-Client-Identifier: marquee-desktop`, plus `X-Plex-Product`,
`X-Plex-Version` and `X-Plex-Platform: Windows`. The timeline, scrobble,
transcode start and transcode stop query strings never contain the token. The local `media_playback` row is written before the network call, so a
failed report keeps the position for the next resume. A completed stop records
`played` locally and calls scrobble once. Only a connected Plex server can reach
this path.

#### Built-in sources

| Title id | Source | License | Notes |
|---|---|---|---|
| `builtin:night-of-the-living-dead-1968` | Internet Archive | Public domain in the United States, Public Domain Mark 1.0 | MP4, 5717 seconds, item `night-of-the-living-dead-1968_202508` |
| `builtin:sintel-trailer` | W3C media examples | CC BY 3.0, Blender Foundation | MP4 sample for player checks |
| `builtin:flower` | MDN Web Docs | CC0 1.0 | Minimal MP4 smoke source |

Built-in sources return one `PlaybackVariant` labelled `Original` with the
source URL and no height or bitrate. `defaultVariantId` is `original` for every
quality preference, so the plan shape matches Jellyfin.

Validation rejects any plan that is not built in, is not `https`, carries
userinfo, points at localhost or a private address, uses a non-default port,
leaves the media host allowlist (`archive.org`, `media.w3.org`,
`interactive-examples.mdn.mozilla.net`) or names a paid service. Failures return
`PLAYBACK_REJECTED`. The CSP adds `media-src` for the same hosts, a loopback
`http://127.0.0.1:*` origin for Jellyfin, and `img-src` for Internet Archive and
Jellyfin artwork; no remote page is rendered or embedded.

### 6.5 Extensions

The QuickJS host is the only path from a provider package to catalog, metadata,
availability or stream data. The contract and authoring guide are in
`docs/EXTENSION-API.md`. The built-in Public Domain package is seeded on start
with trust `builtin`, enabled by default. A `.mqx` file chosen from disk is
stored with trust `community`, source `sideload`, and enabled only after the
permission sheet's Install action.

```ts
type ExtensionTrust = "builtin" | "verified" | "community" | "local";
type ExtensionCapability = "catalog" | "metadata" | "availability" | "stream" | "pstream";
type ExtensionSource = "builtin" | "sideload";
type ExtensionLegalKind =
  | "public-domain"
  | "creative-commons"
  | "user-library"
  | "official-free"
  | "local-files"
  | "third-party-explicit"
  | "unknown";
type ExtensionOp =
  | "health.check"
  | "catalog.list"
  | "catalog.search"
  | "metadata.get"
  | "availability.list"
  | "stream.resolve"
  | "pstream.resolve"
  | "pstream.embed";

type ExtensionHealth = {
  extensionId: string;
  ok: boolean;
  checkedAt: number;
  durationMs: number;
  message: string;
};

type AetherMeta = {
  fourK: boolean;
  dualAudio: boolean;
  subtitles: boolean;
  ads: boolean;
};

type ExtensionInfo = {
  id: string;
  name: string;
  version: string;
  apiVersion: string;
  kind: "provider";
  trust: ExtensionTrust;
  source: ExtensionSource;
  enabled: boolean;
  capabilities: ExtensionCapability[];
  legalKind: ExtensionLegalKind;
  description: string;
  storageKb: number;
  installedAt: number;
  updatedAt: number;
  codeSha256: string;
  lastError: string | null;
  lastHealth: ExtensionHealth | null;
  embedResolver: boolean;   // the code defines pstream.embed
  aether?: AetherMeta | null;
};

type AetherImportResult = {
  installed: string[];
  dropped: number;
  warnings: string[];
};

type ForkRegistryEntryPreview = {
  id: string;
  name: string;
  version: string;
  kind: "source" | "embed";
  hosts: string[];
  meta: AetherMeta | null;
  installable: boolean;
  generated: boolean;
  note: string | null;
};

type ForkRegistryPreview = {
  registry: string;
  sourceUrl: string;
  version: string;
  sources: ForkRegistryEntryPreview[];
  dropped: number;
  warnings: string[];
};

type CloudstreamEntryPreview = {
  id: string;
  name: string;
  version: string;
  kind: "source" | "installer" | "unsupported";
  hosts: string[];
  legalKind: string;
  installable: boolean;
  generated: boolean;
  note: string | null;
};

type CloudstreamPreview = {
  registry: string;
  sourceUrl: string;
  version: string;
  entries: CloudstreamEntryPreview[];
  dropped: number;
  warnings: string[];
};

type ExtensionUpdateDiff = {
  previousVersion: string;
  nextVersion: string;
  codeChanged: boolean;
  nameChanged: boolean;
  descriptionChanged: boolean;
  capabilitiesAdded: string[];
  capabilitiesRemoved: string[];
  hostsAdded: string[];
  hostsRemoved: string[];
  originsAdded: string[];
  originsRemoved: string[];
  networkBefore: boolean;
  networkAfter: boolean;
  storageKbBefore: number;
  storageKbAfter: number;
  legalKindBefore: string;
  legalKindAfter: string;
  permissionWidened: boolean;
};

type ExtensionInspect = {
  token: string;
  id: string;
  name: string;
  version: string;
  apiVersion: string;
  description: string;
  capabilities: ExtensionCapability[];
  legalKind: ExtensionLegalKind;
  network: boolean;
  networkHosts: string[];
  mediaOrigins: string[];
  storageKb: number;
  codeBytes: number;
  archiveBytes: number;
  codeSha256: string;
  iconPresent: boolean;
  trust: "community";
  existingId: string | null;
  existingTrust: ExtensionTrust | null;
  update: ExtensionUpdateDiff | null;
};

type ExtensionCatalogItem = {
  id: string;
  title: string;
  year: number | null;
  kind: "movie" | "series" | "clip" | null;
  overview: string | null;
  runtimeSec: number | null;
  artworkUrl: string | null;
  licenseLabel: string;
  licenseUrl: string;
  sourcePage: string;
};

type ExtensionAvailabilityItem = {
  id: string;
  regions: string[];
  monetization: "free" | "library";
  provider: string;
};

type ExtensionStream = {
  id: string;
  url: string;
  kind: "mp4" | "hls";
  licenseLabel: string;
  licenseUrl: string;
  sourcePage: string;
  sourceName: string;
};

type PstreamHeader = {
  name: string;
  value: string;
};

type PstreamCaption = {
  url: string;
  lang: string;
  label: string;
};

type PstreamStream = {
  url: string;
  kind: "mp4" | "hls";
  headers: PstreamHeader[];
  captions: PstreamCaption[];
  needsProxy: boolean;
};

type ExtensionRunResult = {
  extensionId: string;
  op: ExtensionOp;
  items: ExtensionCatalogItem[];
  availability: ExtensionAvailabilityItem[];
  metadata: ExtensionCatalogItem | null;
  stream: ExtensionStream | null;
  pstreams: PstreamStream[];
  embeds: string[];
  embedResolvers: (string | null)[];
  health: ExtensionHealth | null;
  dropped: number;
};

type ExtensionOpenResult = {
  url: string;
  displayHost: string;
};

type ExtensionLogEntry = {
  id: number;
  level: "info" | "warn" | "error";
  message: string;
  createdAt: number;
};
```

`extension_health` returns a recorded result with `ok: false` for a runtime
failure, so the page can show the last check. An unknown, disabled or untrusted
package returns the matching typed command error. `extension_run` accepts only
the operations in `ExtensionOp`, requires the declared capability, and accepts
no URL, code, path or manifest from the WebView. `pstream.resolve` takes TMDB
and IMDb ids; Rust supplements a locally known title with its stored title and
year before package code runs. `pstream.embed` is parsed but refused on this command: its
link comes from the package's own resolve output, which Rust reads, so only
`extension_plan` can reach it. Built-in and community packages run through
the same host; `verified` and `local` have no install path and are refused with
`EXT_UNTRUSTED`. `extension_open` validates one source page handoff in Rust
and opens it with `tauri-plugin-opener`.

`extension_inspect` reads one local `.mqx` file selected by the page through
`@tauri-apps/plugin-dialog` under the narrow `dialog:allow-open` capability. It
returns a summary and a one-time token; the file path never comes back. The
pending bytes live in memory for five minutes and install re-parses them, so a
file swapped between inspect and consent cannot change the package.
`extension_install` needs `consent: true`, rejects a built-in id with
`EXT_ALREADY_BUILTIN`, and stores `community` trust with `source: "sideload"`.
A same-id update keeps storage, logs and the enabled flag and returns a diff
through the next inspect.

The committed community sample is `app.marquee.community-sample` version
`1.0.0`, API `1.0`, trust `community`, with catalog, metadata and stream
capabilities and legal kind `creative-commons`. It returns the Sintel trailer
and Flower and is packed at `extensions/community-sample.mqx`. The browser
preview shows it as a labelled preview row and can open the same permission
sheet with the desktop Install action disabled.

The built-in sample is `app.marquee.public-domain` version `1.0.0`, API `1.0`,
with catalog, metadata, availability and stream capabilities and the legal kind
`public-domain`. `catalog.list` returns Night of the Living Dead (1968,
Internet Archive), the Sintel trailer (CC BY 3.0, W3C) and Flower (CC0 1.0,
MDN). Each item carries a string id, a license label and a source page.
`stream.resolve` returns the verified HTTPS MP4 URL and license label. The
sample makes no network request. The manifest still lists its media origins:
`archive.org`, `*.archive.org`, `media.w3.org` and
`interactive-examples.mdn.mozilla.net`.

`extension_logs` returns newest first, up to 200 rows. The ring keeps 500 rows
per extension and redacts token-like values before storage. The page loads the
newest 50.

```ts
type PstreamPlanInput = {
  extensionId: string;
  tmdbId: number;
  type: "movie" | "series";
  season?: number | null;
  episode?: number | null;
  streamIndex: number;      // 0 to 200
  embedIndex?: number | null; // 0 to 64, which embeds row to resolve
  startPositionSec?: number | null;
};
```

`extension_plan` reloads `pstream.resolve` in Rust, picks one index, validates
a public HTTPS MP4 or HLS URL inside `mediaOrigins`, and returns a
`PlaybackPlan`. When the input carries `embedIndex`, Rust instead takes that
`embeds` row from the resolve output and reloads the package's optional
`pstream.embed` with it. If the paired `embedResolvers` row names an installed
package, Rust calls that stored package instead. It then picks `streamIndex`
from the returned streams. The page sends an index only; it never names a URL
or resolver package. An index that is
out of range returns `VALIDATION`. `extension_run` refuses `pstream.embed`
outright, so the second stage is reachable through `extension_plan` alone.
Streams with headers return a loopback proxy URL. The WebView never sends
custom headers. Captions return proxied WebVTT URLs. Resume reads
`playback_state`. `extension_progress` writes `playback_state` with origin
`player` and a history row with `source_id` set to the extension id. Films
complete at 90 percent and episodes at 80 percent. The newest write wins.

`aether_pack_import` takes a user pasted pack URL or a local pack file path.
Rust fetches a URL with a 10 second timeout, a 5 MB cap and three redirect
rechecks, validates each entry, maps each valid entry to one community pstream
package with the entry hosts as `mediaOrigins`, and stores it disabled by
default. Paid and DRM hosts are rejected. Bad entries are dropped with a
warning. A pack with no usable entries returns `EXT_INVALID`. The picker groups
Stremio, P-Stream and Aether rows by source label and shows Aether `meta` marks
for 4K, dual audio, subs and ads when present.

`fork_registry_preview` takes a github.com repo URL or an npm package URL
and returns the parsed sources and embeds without writing. Rust fetches the
all.ts registry file with a 10 second timeout, a 5 MB cap and three redirect
rechecks, reads entries as text without running them, and marks each entry
installable or skipped with a note and a generated flag. Maker blocks with id
plus name but no inline code get minimal bridge code when hosts exist. The
bridge uses net.fetch with declared origins, runs in the sandbox with a 15s
deadline and 64MB, uses the proxy for headers and WebVTT captions, and has no
eval and no ambient network. Missing hosts stay not installable with a needs
review note and no invented hosts. Embed URL patterns map to media origins
after HTTPS public host checks. `fork_registry_import` writes each
usable entry as a disabled community pstream package through the same path
as a pack import. Paid, DRM, private and torrent hosts are rejected. A registry with no
Marquee source list returns `FORK_NO_SOURCE_LIST`. The panel shows generated
versus needs review states, shows a third
party explicit warning and needs explicit consent before import. Install writes
disabled entries only.
A providers-api style repo is a deployable Cloudflare Worker, not a source
list. It has no src/all.ts. Its package.json on master depends on the npm
bundle @movie-web/providers. The importer falls back to that npm bundle
through registry.npmjs.org plus unpkg plus jsdelivr and parses bundled
sources and embeds with the same text markers and validation. A pinned
2.2.0 meta 404 falls back to the latest dist-tag and then to 2.4.13.
The bundled runtime defines entries with makeSourcerer and makeEmbed
plus sources and embeds arrays. The parser reads id, name, hosts and
kinds from those shapes with the same paid and DRM checks and dedupe.
An npm package URL uses the same bundle path including lib/index.js.
Preview guidance names the wrapped npm bundle in both the repo fallback
and the direct npm path and explains how to deploy the Worker or paste a
deployed /scrape base URL. Preview never calls a deployed endpoint.

`cloudstream_preview` takes a plugins.json URL and lists each CloudStream CS3
row as Source, Installer or Unsupported without writing. A .cs3 or .jar file
is never fetched and JVM code never runs. Rust fetches the list with a 10
second timeout, a 5 MB cap and three redirect rechecks, then validates name,
a .cs3 url, version and status 1 on each row. Internet Archive maps to a
public-domain package with archive.org origins. Youtube, Twitch and
Dailymotion map to official-free handoff packages that open official pages
through extension_open with no DRM playback. Invidious has no fixed host and
installer rows add repo lists, so both map to guidance only and never become
packages. `cloudstream_import` needs explicit consent and stores each usable
row as a disabled community pstream package through the pack install path.
Paid, DRM and private rows are rejected and no host is invented. A list with
no usable rows returns `EXT_INVALID`. The panel shows Source, Installer and
Unsupported marks with hosts and notes, needs explicit consent before import,
and keeps Import disabled in the browser preview.

### 6.6 Player quality selection

The player starts on `defaultVariantId` and lists every variant in a glass
popover next to subtitles and fullscreen. The current variant is checked. A
single-variant source shows its one option and the note "This source has one
quality." Selecting a variant saves the current position, reloads the video
source, restores the position and play state, and shows a three second
confirmation. The time bar and duration follow the new stream. A load failure
uses the existing media error panel and its Retry action, which restores the
last position. Progress reports carry the selected variant id as
`mediaSourceId`. `Q` cycles variants when more than one is available and Escape
closes the quality menu before the subtitle menu, fullscreen or the player.

Playback progress reuses `progress_set` and `history_list`. The player writes
every 10 seconds while playing, on pause, on end and when the window is hidden.
A film is complete at 90 percent, so `progress_set` appends history once at that
threshold. Resume reads `playback_state` through the title payload for a live
title. The public-domain title is a built-in local record: when it is not in the
live database, the player and the detail screen use local storage and never
write a synthetic title, library row or playback row into live tables.

The player uses HTML5 `<video>` for direct-play MP4 and WebM, and `hls.js` when
`PlaybackPlan.kind` is `hls` and `Hls.isSupported()` is true. The HLS branch
keeps the same Ember controls, time, keyboard map, resume chip, quality menu and
progress reports. The plan lists one `Transcoded` option, so hls.js level
selection is deferred. The player probes the start playlist before attaching
hls.js; a failed probe, an unsupported browser or a fatal HLS error shows the
"This file needs transcoding" panel with Open in Plex and stops the transcode.
It destroys the Hls instance on source change, back and unmount. A preview
sample uses a generated SMPTE test pattern, labelled as such, not a real Plex
transcode. Image subtitle tracks are listed with a Burn-in label. Selecting one
stops any old transcode and re-plans the item at the current video position
with `subtitleStreamId`; selecting Off or a text track re-plans the normal
source at the current position and applies the text track after the new plan
loads. Text tracks stay same-origin blob tracks. Jellyfin files outside the
direct-play matrix return `JELLYFIN_TRANSCODE_REQUIRED` and open in Jellyfin
rather than faking playback. libmpv remains the next advanced-format step for
MKV, HDR, richer subtitles and DASH, per D-10.

### 6.7 Image cache

`image_cache_resolve` accepts only HTTPS sources on `image.tmdb.org` with a path
under `/t/p/`. It rejects userinfo, an explicit port, a query, a fragment and a
path that leaves `/t/p/`. Width is optional and must be 16 through 1920.

On a miss Rust fetches with a 15 second timeout, no redirects, six concurrent
requests and a 10 MB cap. It accepts only JPEG, PNG or WebP content, rejects
responses over 50 megapixels, decodes to RGBA, resizes down to the requested
width when one is given, keeps alpha and writes lossless WebP through a temp
file and rename. A hit touches the file. Files live in
`app_data_dir()/image-cache` with a SHA-256 source hash and width suffix.

```ts
type ResolvedImage = {
  path: string;      // derived by Rust inside image-cache
  bytes: number;
  cached: boolean;
};

type ImageCacheStats = {
  entryCount: number;
  bytesUsed: number;
  byteLimit: number;
  oldestEntryAt: number | null; // unix seconds
};
```

The Tauri asset scope is only `$APPDATA/image-cache/**`, and the page converts
the returned path with `convertFileSrc`. The cache is capped at 512 MB and
prunes entries unused for 30 days, then the oldest files over the cap, on
startup and after writes. `image_cache_stats` returns no URL or path. Jellyfin
images remain on the loopback proxy and are not part of this cache.

## 7. Cache

`api_cache` stores the raw TMDB JSON keyed by path and query without any
credential. TTLs:

| Data | Fresh for | Stale fallback for |
|---|---|---|
| Trending and home discover | 1 hour | 7 days |
| Browse discovery | 15 minutes | 7 days |
| Detail (credits, videos, external ids, recommendations, images) | 24 hours | 90 days |
| Watch providers | 6 hours | 14 days |
| Search | 10 minutes | 1 day |
| Calendar air dates | 30 minutes | 3 days |
| Jellyfin and Plex library pages | 30 seconds (memory) | none |

A fresh row is served without network. An expired row is revalidated with
`If-None-Match` when an ETag exists; a `304` refreshes the timestamps. If the
network fails, an expired row inside its stale window is returned with
`stale=true`. A `429` returns `TMDB_429` with `retryAfterSec` and is never
silently swallowed. Detail and providers are separate cache entries so a 24-hour
detail row cannot hold availability beyond its 6-hour TTL.

## 8. Errors

Every failure is one envelope:

```ts
type AppError = {
  code: AppErrorCode;
  message: string;
  diagnosticsId: string;      // mdiag_<hex>_<seq>
  retryAfterSec?: number;
};
```

Codes implemented by this slice:

| Code | Meaning |
|---|---|
| `NETWORK_OFFLINE` | The request could not connect |
| `NETWORK_TIMEOUT` | The 10 second request timeout expired |
| `NETWORK_ERROR` | Another transport failure |
| `TMDB_401` | TMDB rejected the key |
| `TMDB_429` | Rate limited; read `retryAfterSec` |
| `TMDB_ERROR` | Unexpected TMDB status or response shape |
| `NO_TMDB_KEY` | No key is stored; demo fallback may be used |
| `KEYRING_UNAVAILABLE` | Windows Credential Manager failed |
| `DB_BUSY` | SQLite is locked |
| `DB_CORRUPT` | SQLite could not be read |
| `DB_ERROR` | Another local database failure |
| `NOT_FOUND` | Missing title, season or row |
| `OFFER_URL_REJECTED` | The link failed scheme, host, port, userinfo or private-network checks |
| `OFFER_UNAVAILABLE` | No verified link exists for the provider or offer |
| `OPENER_ERROR` | The default browser could not be opened |
| `PLAYBACK_REJECTED` | The title has no built-in legal source, or the source URL failed the playback allowlist |
| `MEDIA_PLAYBACK_REJECTED` | The Jellyfin or Plex item, event or media path is not valid |
| `MEDIA_PLAYBACK_FAILED` | Jellyfin or Plex returned an incomplete item or media source |
| `MEDIA_PLAYBACK_PROXY` | The loopback proxy could not start or is unavailable |
| `JELLYFIN_TRANSCODE_REQUIRED` | No browser-compatible direct-play source; `externalUrl` points at the Jellyfin web item page |
| `PLEX_TRANSCODE_REQUIRED` | Plex returned no playable media tree; `externalUrl` points at the Plex web item page |
| `PLEX_TRANSCODE_FAILED` | A Plex HLS transcode could not start or return a playlist; `externalUrl` points at the Plex web item page |
| `MEDIA_SERVER_UNREACHABLE` | A Jellyfin or Plex server could not be reached, timed out or returned a server error |
| `MEDIA_SERVER_AUTH` | A server rejected the sign-in or the stored token is missing or belongs to another account |
| `MEDIA_SERVER_INVALID` | The server address, item id or response shape is not valid for that server |
| `MEDIA_SERVER_DENIED` | A private or LAN address was used without the explicit private-network grant |
| `EXT_TIMEOUT` | The extension exceeded 8 seconds, or 15 for a stream resolve |
| `EXT_OOM` | The QuickJS memory cap was hit |
| `EXT_DENIED` | A capability, host, storage quota or media rule was denied |
| `EXT_INVALID` | The package, manifest or result is not valid `.mqx` v1 |
| `EXT_DISABLED` | The extension row is disabled |
| `EXT_UNTRUSTED` | The package has an unsupported trust level |
| `EXT_PENDING_EXPIRED` | The inspection token is missing, used or older than five minutes |
| `EXT_ALREADY_BUILTIN` | The id belongs to a built-in package and cannot be replaced or removed |
| `EXT_PACKAGE_INVALID` | The file is not a readable, valid `.mqx` package inside the caps |
| `EXT_CONSENT_REQUIRED` | Install was called without explicit consent |
| `VALIDATION` | Invalid input such as region, theme or progress |
| `INTERNAL` | Local failure; correlation id is in the log |

`message` is safe for the UI. Raw `reqwest` and `rusqlite` errors stay in Rust.
`src/lib/api.ts` converts the envelope into `ApiCallError`, and unknown bridge
failures become `INTERNAL` with `diagnosticsId: "ipc-unknown"`.

## 9. Demo fallback

There are three fallback paths:

1. **Browser preview.** `isTauri()` is false. `getAppInfo`, `bootstrap`, home,
   browse, search, calendar, detail, seasons, providers, library, history,
   media servers and settings return values built from `src/lib/data/demo.ts`.
   Write commands are no-ops or return the matching demo object. Setting or
   testing a key throws a clear validation error because keys require the
   desktop process. Jellyfin setup simulates a connection and the Settings panel
   can switch between a sample library, an empty library and the setup state;
   every Jellyfin screen carries a Preview data notice. Plex has the same three
   states with a labelled sample library, its own Preview data notice and no
   server contact. The player uses the same built-in source table in
   `src/lib/player/sources.ts`, so the CC-BY sample and the archive film both
   play without a Tauri bridge. A Jellyfin item in the preview returns a
   labelled `Jellyfin preview sample` plan that plays the CC-BY sample, and one
   sample item returns the transcode error so the incompatible-file panel can be
   checked. A Plex movie or episode returns a labelled `Plex preview sample` plan
   with one `Source` variant and the same resume and keyboard behaviour. The
   Interstellar sample returns a labelled `Plex transcode preview sample` plan
   with `kind: "hls"`, one `Transcoded` variant and the generated
   `public/preview/hls/plex-transcode.m3u8` test pattern. The preview never
   claims that a real Plex transcode ran. No preview progress reaches a server.
2. **Browser preview extensions.** `extension_list`, `extension_inspect`,
   `extension_health`, `extension_run` and `extension_logs` return the bundled
   Public Domain package, a labelled preview row for the community sample, a
   simulated health result, the legal catalog items, the sample streams and a
   local log ring. The permission sheet opens from the preview control with
   `Preview data` and a disabled install action. No package file is read, no
   install happens and no QuickJS runtime runs in the browser.
3. **Tauri without a key.** The Rust commands for `catalog_home`,
   `catalog_browse`, `catalog_search`, `title_detail`, `season_detail` and
   `calendar` return `NO_TMDB_KEY`. `src/lib/api.ts` catches exactly that code
   and returns the same demo payload with `demo: true`. Continue uses the local
   library and playback rows in Rust, and falls back to the demo progress seeds
   when the app is in demo mode. Local library, progress, history, settings and
   the seeded provider list still work in Rust without a key.

No fallback invents live data and no fallback hides the demo flag. A caller that
needs to distinguish real and demo data reads `demo` from the payload or
`demoMode` from `bootstrap`.

Demo offers carry a JustWatch search link as their `deepLink`, are marked
`source: "demo"` and render a `Demo` tag. Their tiles open JustWatch, not a
provider account, and no price or quality is implied. The primary CTA can still
name a provider search page because the provider is real and the link is
verified; the offer tile stays the labelled demo fallback.

The browser preview never calls `offer_open`. It validates the same https
allowlist in `src/lib/offers.ts` and calls `window.open`. A blocked tab or an
opener failure becomes a readable notice in the app.

## 10. TMDB key handling

- Service: `app.marquee.desktop`. User: `tmdb`. Windows Credential Manager only.
- v3 API keys are sent as the `api_key` query parameter. v4 read access tokens
  are detected by a JWT-like `eyJ...` value with three dot-separated segments
  and sent as `Authorization: Bearer`.
- The key is read at startup, held in memory as a redacted `Credential`, and
  never written to SQLite, the frontend store, diagnostics or logs.
- `tmdb_set_key` validates the shape, writes the keyring and updates the live
  client. If the keyring fails, the command returns `KEYRING_UNAVAILABLE` and
  does not fall back to plaintext.
- `tmdb_test_key` calls `/configuration` with the supplied or stored key and
  never stores a supplied test key.
- `tmdb_clear_key` deletes the keyring entry and clears the live client.
- `app_info.demo` and `bootstrap.demoMode` are true whenever no usable key is
  loaded.

TMDB requests use `Marquee/<version>`, rustls, gzip and brotli, a 10 second
request timeout, a 5 second connect timeout, JSON responses and a local
40-burst / 20-per-second token bucket. The base URL is
`https://api.themoviedb.org/3/`. `language` comes from settings. `region` is
used for watch providers and stored offers. Attribution is required: TMDB and
JustWatch notices stay in the Home/detail footers and Settings/About.

Jellyfin tokens use the same service, `app.marquee.desktop`, with the user key
`jellyfin:<serverId>`. The token is read only by a command that is about to
make a request, is sent as `X-Emby-Token`, and is never returned to the
WebView. Sign-in uses `Authorization: MediaBrowser Client="Marquee",
Device="Marquee Desktop", DeviceId="marquee-desktop", Version="<app>`. A
keyring failure returns `KEYRING_UNAVAILABLE`; there is no plaintext fallback
and no session-only silent fallback.

Plex tokens use the same service with the user key `plex:<serverId>`. The token
is validated, stored, read only for a Plex request, and sent as `X-Plex-Token`.
It is never returned to the WebView and never placed in a URL, image URL, log or
error message. The client also sends `X-Plex-Client-Identifier:
marquee-desktop`, `X-Plex-Product: Marquee` and `X-Plex-Version: <app>`. The
PIN/JWT account flow is deferred.

## 11. Storage notes

- `settings` stores one canonical JSON row under key `app`.
- `external_ids` is the task's table name. It adds a `kind` column to the unique
  key so TMDB movie and TV ids, which can overlap, never collide.
- `title.external_ids.kind` is `movie` or `tv` for TMDB and empty for IMDb and
  the other sources.
- `seasons` and `episodes` are written from TV detail and lazy season fetches.
  `title_detail` returns season summaries; `season_detail` loads episodes.
- Completion defaults are 90 percent for movies and 80 percent for episodes, per
  `PLAN.md` 2.2. Marking incomplete soft-deletes the latest matching history row.
- `history_clear` soft-deletes all visible history rows and returns the count.
- The migration runner records `schema_migrations`, mirrors the latest version in
  `PRAGMA user_version` and `app_meta.schema_version`, and is idempotent.
- `media_servers` stores the connection metadata only: `id` TEXT, `kind`
  (`jellyfin` or `plex`), `name`, `base_url`, `user_id`, `user_name`,
  `server_version`, Plex `movie_libraries` and `show_libraries` counts,
  `created_at` and `last_seen_at`. The access token lives only in Windows
  Credential Manager.
- `media_items` stores the typed cached page: `server_id`, `item_id` TEXT,
  `kind`, `title`, `year`, `overview`, `poster_url`, `backdrop_url`,
  `runtime_sec`, `parent_id`, `series_id`, `season_number`, `episode_number`,
  `played_percent`, optional Plex `library_type` and `last_synced_at`, unique
  per `(server_id, item_id)`. Deleting a server cascades to its items. No stream
  URL is stored.
- `media_playback` stores the last `position_sec`, `duration_sec`, `played`
  flag, optional `play_session_id` and `updated_at` per `(server_id, item_id)`.
  It holds no token and no stream URL, and a server delete cascades to it.
- `extensions` stores manifest JSON, code BLOB, code SHA-256, trust, enabled,
  storage KB, timestamps, last error and last health. `extension_storage` stores
  DPAPI-encrypted `dpapi:v1:<base64>` BLOBs with a plaintext byte count for
  quota. `extension_logs` stores up to 500 redacted rows per extension. An
  extension delete cascades its storage and logs.

## 12. Tests

Offline unit tests cover key type detection, credential redaction, TMDB URL and
auth building, provider normalization from fixtures, cache keys, completion
math, migration idempotence, provider search URL construction, offer URL
allowlist rejection, browse validation and page bounds, provider id resolution,
continue dedupe and completion exclusion, calendar window and grouping input,
and playback plan validation for schemes, userinfo, private hosts, ports, paid
services and the built-in host allowlist. No live key is needed. The browser
player checks cover play, pause, seek, resume, the keyboard map, fullscreen and
the plan and media error states.

Extension tests cover manifest fields and legal kinds, unsafe ids and media
origins, paid and DRM host rejection, zip size caps, path traversal, absolute
paths, symlinks, duplicate and encrypted entries, capability denial, ambient
escape hatches, the call deadline, the memory cap, host allowlist denial,
DPAPI storage round trip, storage quota, log redaction, the built-in health,
catalog, search, metadata and stream results, dropped bad rows, disabled and
unknown packages, inspect summaries, bad files, pending token expiry, consent
required, built-in rejection, update diffs with added hosts and capabilities,
storage preservation, toggle, remove, installed community code, and the
committed community sample archive. The browser preview checks the Extensions
page, the community row, the permission sheet, Health check, Test catalog, the
expanded log panel and focus restoration at 1440 by 900.

Jellyfin tests run against a local mock HTTP server on a loopback port. They
cover sign-in success, sign-in failure, public info, views, item and episode
mapping, runtime ticks, image URL construction, redirect rejection,
private-host denial and grant, cache hits, and token redaction. Playback tests
cover direct-play selection for MP4/H.264/AAC and WebM/VP9/Opus, rejection of
HEVC, VP8, AC3 and MKV, the transcode error with a token-free web link, proxied
stream and subtitle URLs, and the progress body for playing, progress and
stopped. Proxy tests cover a wrong path token, POST rejection, a foreign Host,
path escapes, non-media paths, Range forwarding with 206 headers, image
Content-Type, token header injection and a cross-origin redirect. Every request
record is checked so no token or `api_key` appears in a path or query. No real
server is needed.

Plex tests use the same loopback mock. They cover the token header, client id,
root and `/identity` server info, section listing, movie items, season children,
show `allLeaves`, TEXT rating keys, JSON and XML responses, a bad token,
redirect and server error mapping, token-free image URLs, narrow image paths,
the Plex token header on the proxy, Plex Range and content headers, section
counts, page caching and the server machine-id check. No real Plex server is
needed.

An ignored smoke test runs only when `TMDB_API_KEY` is set:

```powershell
cd src-tauri
$env:TMDB_API_KEY = "..."
cargo test tmdb_live_smoke -- --ignored
```

Do not commit the key.
