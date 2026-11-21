# Marquee — Research

Status: research complete for v1 planning. Working title, provisional.
Research date: 2026-11-20. Owner: Marquee.
Companion documents: `docs/PLAN.md`, `docs/DECISIONS.md`, `docs/design/DESIGN-DIRECTIONS.md`.

Marquee is a Windows-first desktop app to discover, watch and track movies, series and
anime across the streaming services a person already pays for, plus the legal libraries
they own: Jellyfin, Plex, local files, public-domain catalogs and free official services.

This document records what was inspected, what the APIs actually allow, what is legal to
reproduce, and which engineering lessons from Kaminari apply.

---

## 1. Executive findings

1. **watched.cx is a useful IA reference, not a data or playback reference.** It is a
   Next.js/React app using TMDB metadata and images, AniList for anime mapping, and a
   private `/api/vod/*` backend with `vega` and `moviebox-fallback` resolver names. That
   backend is not an official streaming-service API. It must not be reproduced. Its
   service rail, continue-watching model, top lists and editorial layout are reproducible
   with licensed metadata and official deep links.
2. **TMDB is the right primary catalog.** Free for non-commercial use with attribution,
   broad film/TV coverage, images, videos, external IDs, seasons, episodes, changes and
   watch providers. It does **not** provide per-service deep links or prices, and watch
   provider data requires JustWatch attribution.
3. **Trakt is the right optional tracking sync layer.** Device OAuth is desktop-friendly;
   scrobble, history, watchlist and playback endpoints map cleanly. In 2026 access tokens
   last 7 days and refresh tokens are single-use, so refresh rotation must be exact.
4. **AniList is the right anime catalog and anime tracking layer.** Its
   `streamingEpisodes` and `externalLinks` also give official anime service links. The API
   is degraded to **30 requests/minute** in 2026, so anime calls must be pooled, cached and
   scheduled, not fanned out per card.
5. **Jellyfin and Plex are first-class playback sources, not extensions.** Both expose
   authenticated REST APIs with progress reporting. Jellyfin 10.11+ accepts API keys through
   the `Authorization: MediaBrowser Token="..."` header; `X-Emby-Token` still works in many
   builds but is being deprecated. Implement the modern header with a fallback.
   Plex is moving to 7-day JWT tokens with a JWK-backed PIN flow.
6. **Paid streaming services cannot be played inside Marquee.** Netflix, Disney+, Max,
   Hulu, Prime Video, Apple TV+, Paramount+, Peacock and Crunchyroll are DRM-protected and
   expose no third-party playback API. Marquee deep-links to the official service,
   records progress locally, and optionally syncs it. It never bypasses DRM.
7. **Availability is the most perishable data in the product.** TMDB gives provider-level
   availability by region with no deep links and no prices. Exact deep links, prices and
   new/leaving feeds require a licensed feed such as Watchmode or Streaming Availability
   API, or a direct JustWatch agreement. v1 should ship honest provider-level availability
   with search-link fallbacks, not invented precision.
8. **A general QuickJS extension host is viable and safer than Stremio/Kodi models.** One
   runtime per call, host-mediated network, bounded HTML parsing, capability-scoped
   manifests, signed registry packages, no DRM, no filesystem, no process, no raw iframe.
   Built-in adapters cover Jellyfin, Plex, Internet Archive and local files. Extensions add
   catalogs and legal providers, not piracy resolvers.
9. **Windows SMTC auto-tracking is feasible but not trustworthy enough to be silent.**
   GSMTC exposes title, app id, playback status and a timeline. Browser and app titles are
   noisy and positions can be stale. Ship it as an opt-in suggestion flow, never an
   automatic write, and only after a confidence check.
10. **The Kaminari production review is a direct checklist.** Its highest findings —
    synchronous extension commands blocking the UI, unbounded native HTML selection,
    mpv argument injection, silent extension replacement, host-allowlist gaps, unbounded
    extension strings and duplicate Continue Watching identities — all have design
    answers in `docs/PLAN.md`.

---

## 2. Legal boundary

### 2.1 What Marquee will do

- Show where a title is available by region, with provider, monetization type, quality
  when known, and an official link.
- Open the official service in the user's default browser at the title page when an exact
  deep link exists, otherwise at the provider's search page for that title, clearly
  labelled as a search.
- Track watch state locally: library status, episode progress, ratings, notes, history,
  continue watching, calendar and stats.
- Sync that state, with explicit consent, to Trakt and AniList; read state back.
- Play legal sources inside Marquee: the user's Jellyfin and Plex libraries, local files,
  public-domain catalogs such as the Internet Archive, and free official catalogs that
  permit direct playback or official embeds.
- Support user-installed provider extensions that return legal catalogs, metadata,
  availability and streams.

### 2.2 What Marquee will not do

- No DRM bypass, decryption, key extraction, Widevine/PlayReady/FairPlay handling, or
  credential sharing.
- No pirate stream resolvers, scraped embed endpoints, unauthorized IPTV, torrent
  streaming, or "moviebox/vega"-style VOD backends.
- No scraping of Netflix, Disney+, Max, Hulu, Prime Video, Apple TV+, Paramount+,
  Peacock or Crunchyroll catalogs or players.
- No shipping or endorsing a source list of infringing providers. Extensions are user
  installed; the app ships only built-in legal adapters and a public-domain sample.
- No "download this from a paid service" feature. Downloads are limited to content the
  user is entitled to play through a configured source and that the source permits.
- No VPN detection evasion or region spoofing advice.

### 2.3 Extension-host legal policy

The host is general, like a browser. The product is not a piracy tool. Concretely:

- A package manifest carries a **legal basis** attestation: `public-domain`, `owned`,
  `licensed`, `free-official`, or `local`. `unknown` is rejected for the `stream`
  capability.
- The `stream` capability is unavailable to `community` packages until the user grants it
  per package after a plain-language warning. `tracking` is host-brokered and limited to
  `verified` packages (see `docs/PLAN.md`).
- There is no `drm`, `widevine`, `license`, `torrent`, `exec`, `fs`, or raw-iframe bridge.
- The registry is curated and signed. It can revoke packages. It does not list
  infringing sources, and it publishes a takedown contact.
- The app ships no source list, no resolver, no playlist, and no third-party catalog
  beyond the built-in public-domain Internet Archive adapter.
- Onboarding says, in one sentence: "Marquee does not host or unlock paid streaming
  content. It links you to the service you already use and keeps your own watch history."

This is a product boundary, not a technical claim of unbreakability. A general JS host can
always be abused by a user who installs hostile code. The design goal is that Marquee
never supplies the infringing piece and never makes the illegal path the easy path.

---

## 3. watched.cx teardown

Artifacts inspected:

- `C:\Users\bbush\AppData\Local\Temp\watched-home.html` — server-rendered home page.
- `C:\Users\bbush\AppData\Local\Temp\watched-js\*.js` — Next.js client chunks.

### 3.1 Stack and rendering

- Next.js App Router + React, React Query (`@tanstack/query`), Tailwind utility classes
  with CSS Modules for components, Lucide icons, Next Image.
- Server-rendered HTML with streamed React flight payloads (`$RC`, `$RS` scripts).
- Cloudflare Turnstile is loaded for signup, watch and VOD clearance
  (`challenges.cloudflare.com/turnstile/v0/api.js`, action `watch`, site key tied to
  `watched.cx` / `watched.cv`).
- Client fetches are same-origin `/api/*`; the service catalog and stream resolution are
  server-side. The browser never talks to Netflix or Disney+ APIs.

### 3.2 Data sources observed

| Data | Source | Evidence |
|---|---|---|
| Film/TV metadata, posters, backdrops, ratings | TMDB | `image.tmdb.org/t/p/w500/...`, TMDB numeric IDs in routes (`/movie/1368337`, `/tv/37854`), TMDB vote averages shown to one decimal |
| Anime identity and episode offsets | AniList GraphQL | `https://graphql.anilist.co` query in chunk `9982`, `media(id_in:...)`, `status_not: NOT_YET_RELEASED`; `/anime-map.json` |
| Search index | Own static shards | `/search-index/{shard}.json`, typed-array/trie index code in chunk `9982` |
| Episode artwork | Own server proxy | `/api/tv/art?ids=...` in chunk `7232` |
| Streams | Own VOD backend | `/api/vod/access`, `/api/vod/server`, `/api/vod/vega`, `/api/vod/moviebox-fallback`, `x-clearance`, `x-guard` in chunks `1406`/`44475` |
| Watch parties | Own backend + YouTube | `/api/party`, `/api/party/channels`, `/api/party/youtube?id=` |
| Auth/account sync | Own backend | sign-in/sign-up routes, account menu, `myList`/`progress` reconcile flow in layout chunk |

The VOD resolver names and the Turnstile-gated `/api/vod/clearance` endpoint show a
private stream backend. There is no official third-party playback API for the paid
services in the rail, so these streams are not licensed service playback. **No part of
that backend is reproduced.**

Availability presentation is provider-first: a rail of service tiles links to
`/netflix`, `/prime`, `/disney`, `/hbomax`, `/hulu`, `/paramount`, `/apple`, `/peacock`,
`/starz`, `/amc`, `/crunchyroll`, and a home rail titled `On Disney+`. The client chunks
do not expose a JustWatch call; provider pages are likely rendered server-side from TMDB
watch-provider data. This was not confirmed and does not change the legal conclusion.

### 3.3 Information architecture

Top navigation: **Home, Movies, Shows, Anime, Live TV**, then Search and Menu.

Routes observed or inferred from links:

```
/                       -> redirect / home
/home
/movies
/shows
/anime
/live
/search
/movie/{tmdbId}
/tv/{tmdbId}
/anime/{anilistId}
/browse/movie/{tmdbId}
/browse/tv/{tmdbId}
/tv/{tmdbId}?s={season}&e={episode}
/watch/...              (player, auth/clearance gated)
/party/{code}
/signin
/signup
/{serviceSlug}          (netflix, prime, disney, hbomax, hulu, paramount, apple, peacock, starz, amc, crunchyroll)
```

Home composition, in order:

1. Hero carousel, 7 slides, full-bleed backdrop, title, year, genre, synopsis, Play.
2. Service rail (11 services, logos, one-click service pages).
3. `Top rated` — 20 posters.
4. `Top shows of the week` — 20 posters.
5. `Top movies of the week` — 20 posters.
6. `On Disney+` — 20 posters.
7. `Top rated shows` — 20 posters.

Poster cards are 2:3, 120–170px wide responsive, with a play overlay on hover, title,
year, star icon and one-decimal rating. Cards link twice: the poster to
`/browse/{type}/{id}` and the play button to the title page.

This is a mobile-first presentation stretched to desktop: the floating pill nav overlaps
the service strip, the rails are narrow, and a promo modal plus Turnstile widget can cover
content on first load. `docs/design/DESIGN-DIRECTIONS.md` already critiques this and sets
a desktop-first alternative.

### 3.4 Tracking model

The tracking code is local-first and worth learning from, not copying:

- Progress is stored in `localStorage` under versioned keys. The progress record is keyed
  by `mediaType:tmdbId` for movies and `tv:tmdbId:seasonxepisode` for episodes.
- A record holds `tmdbId`, `mediaType`, `season`, `episode`, `positionSec`, `durationSec`,
  `completed` and `updatedAt`.
- The library (`myList`) holds `tmdbId`, `mediaType`, `title`, `poster`, `releaseDate`,
  `rating`, `addedAt`, capped at 200 entries.
- A local mutation queue (`unsent`) and `reconcile` function merge server `progress` and
  `myList` after sign-in. Local wins for position; server supplies `addedAt`.
- Resume uses a season/episode heuristic: it finds the latest episode record and derives
  the next episode, with an AniList episode-offset map for anime whose TMDB and AniList
  numbering differ.
- Completed is inferred when duration is known and position passes a threshold; the code
  also treats a near-end position as complete.
- There is no server-side canonical library; TMDB IDs are the identity.

What is good: local-first writes, small versioned records, a sync queue, optimistic UI,
one identity per media item, and explicit reconciliation. What is missing: durable
cross-source identity, conflict policy, tombstones, per-episode watched state independent
of position, and a clear distinction between "watched" and "played to 92%".

### 3.5 What is legally reproducible

| Reproducible | How |
|---|---|
| Desktop-first IA with Home, Movies, Shows, Anime, Library, Calendar, Stats | Original layout; no copied assets or code |
| Service-first discovery rail | Provider logos and names via TMDB/JustWatch terms, or original text chips |
| Hero, continue watching, top lists, editorial detail | Original visual design (Ember Cinema) |
| Local-first tracking with a sync queue | Original schema and code; the concept is generic |
| TMDB metadata, images, ratings | TMDB API with attribution and 6-month cache limit |
| Anime identity and official links | AniList public GraphQL, with rate limits and attribution |
| Deep links to official services | Official web URLs; provider search fallback; no scraping |
| Export/import of the user's own library | Original format; user-initiated |

| Not reproducible | Reason |
|---|---|
| `/api/vod/*`, `vega`, `moviebox-fallback`, `x-clearance` | Private unlicensed stream backend; no official service API |
| Live TV streams | No licensed source; likely unauthorized retransmission |
| Embedded players or proxied paid streams | Circumvents DRM and service terms |
| Turnstile bypass or clearance replay | Abuse of Cloudflare's access control |
| Scraped service catalogs, ratings or artwork outside TMDB/AniList | Terms and copyright |
| Watch party over unlicensed streams | Infringing public performance |
| Any "one-click play" for a paid service inside Marquee | DRM and no third-party playback API |

**Conclusion:** keep watched.cx's service-first IA and local-first tracking instincts;
replace its mobile layout, its stream backend and its legal ambiguity with licensed
metadata, official deep links, owned media servers and a transparent extension boundary.

---

## 4. Data APIs

### 4.1 Comparison

| API | Role | Auth | Limits | Terms | Verdict |
|---|---|---|---|---|---|
| TMDB | Film/TV catalog, images, videos, external IDs, seasons, episodes, watch providers | API key or v4 bearer | ~40 req/s ceiling; respect 429 | Free non-commercial with attribution; commercial agreement; cache ≤6 months; JustWatch attribution for providers; no deep links | **Primary** |
| Trakt | Tracking sync, scrobble, history, watchlist, lists, playback | OAuth device or auth code; client id | 1 authed POST/s; 500 authed GET/5 min; 500 unauthed/5 min per client+IP | Free standard tier, commercial allowed; no bulk harvesting/resale | **Secondary (sync)** |
| AniList | Anime catalog, airing, relations, official streaming links, anime lists | None for public reads; OAuth for lists | 90/min nominal, **30/min degraded in 2026**, burst limiter | Public API; OAuth token 1 year, no scopes, no refresh | **Primary anime** |
| Jikan | MAL IDs, extra anime metadata, schedules | None | 60/min, 3/s | Unofficial MAL scraper; read-only | Optional fallback |
| OMDb | IMDb/RT/Metascore ratings | Key | 1,000/day free | CC BY-NC 4.0; poster API paid; non-commercial | Optional, not core |
| Jellyfin | User's own media server, playback, progress | Username/password or API key | Self-hosted | User's server; GPL server | **Primary playback** |
| Plex | User's own media server, playback, progress | PIN + token/JWT | Self-hosted; plex.tv auth | User's server; proprietary API docs | **Primary playback** |
| Internet Archive | Public-domain films, metadata, direct MP4 | None | 10k paged search cap; use scrape cursor | Item-level rights; verify license | **Built-in legal source** |
| Watchmode | Availability, deep links, prices, new/leaving, 54 countries | Key | 2,500 free credits/mo non-commercial; paid tiers | Commercial plans; attribution on free tier | Optional P1 |
| Streaming Availability API | Availability, deep links, prices, changes | Key | 1,000 req/mo free; $49+/mo | Check desktop-app terms | Optional P1 |
| JustWatch Partner API | Offers, deep links, charts | Contract token | Contract | Contract + branded links | Not for v1 |
| Tubi, Pluto, PBS, Kanopy, Hoopla, Roku, iPlayer, CBC Gem | Free official catalogs | Mostly none public | No public catalog API | Deep link/search only; do not scrape | Deep-link targets |

### 4.2 TMDB

Base: `https://api.themoviedb.org/3`.
Auth: v3 `api_key` query parameter, or v4 `Authorization: Bearer <read token>`. Use the
bearer token in Rust; never put it in a URL that can be logged. A desktop app's key is
extractable, so treat it as an application identifier, enforce a local rate limit, and
allow a user-supplied key in Settings > Advanced.

Rate limit: the legacy 40-requests-per-10-seconds limit was removed in 2019. TMDB now
describes an upper bound "somewhere in the 40 requests per second range" and asks clients
to respect `429`. Use a token bucket of 20/s with burst 40, and exponential backoff.

Terms:

- Free for non-commercial use with attribution.
- Commercial use requires a written agreement with TMDB. Ads, subscriptions, affiliate
  revenue, or charging for the app can count as commercial. Decide the business model
  before shipping; do not assume "free app" is automatically non-commercial.
- Attribution: TMDB logo plus "This product uses the TMDB API but is not endorsed or
  certified by TMDB." Put it in About/Credits and the footer. The logo must be less
  prominent than Marquee's own mark.
- Cache TMDB content for **no longer than 6 months**. Refresh titles with
  `/movie/changes` and `/tv/changes` (last 24 hours, queryable up to 14 days, 100 per
  page) and a lazy 30-day refresh. Do not build a permanent mirror.
- Watch provider data is powered by JustWatch and **requires JustWatch attribution**.
  TMDB does not return per-service deep links; the `link` field points at a TMDB
  `/watch` page. Link there, or use a licensed availability feed for exact links.

Useful endpoints:

```
/configuration
/trending/{movie|tv|all}/{day|week}
/discover/movie, /discover/tv
/search/multi, /search/movie, /search/tv, /search/person
/movie/{id}, /movie/{id}/credits, /movie/{id}/videos, /movie/{id}/images,
/movie/{id}/external_ids, /movie/{id}/watch/providers, /movie/{id}/recommendations
/tv/{id}, /tv/{id}/aggregate_credits, /tv/{id}/videos, /tv/{id}/images,
/tv/{id}/external_ids, /tv/{id}/watch/providers, /tv/{id}/recommendations,
/tv/{id}/season/{n}, /tv/{id}/season/{n}/episode/{e}, /tv/{id}/content_ratings
/tv/on_the_air, /tv/airing_today
/watch/providers/movie?watch_region=US, /watch/providers/tv?watch_region=US
/movie/changes, /tv/changes
/person/{id}/combined_credits
```

Key parameters:

- `language` BCP-47 (`en-US`), `region` ISO 3166-1 alpha-2, `watch_region` same.
- `append_to_response` supports up to 20 sub-requests. Do not use it to fetch huge
  payloads on list screens; fetch detail on demand.
- `include_adult=false` by default.
- `with_watch_providers=<provider ids separated by |>`, `with_watch_monetization_types=`
  `flatrate|rent|buy|free|ads`, `with_genres`, `with_original_language`,
  `primary_release_date.gte/lte`, `vote_average.gte`, `sort_by`.
- `page` max 500 for discover.

Watch provider response shape:

```json
{
  "id": 550,
  "results": {
    "US": {
      "link": "https://www.themoviedb.org/movie/550-fight-club/watch?locale=US",
      "flatrate": [{ "provider_id": 384, "provider_name": "HBO Max", "logo_path": "/...", "display_priority": 4 }],
      "rent":   [{ "provider_id": 2, "provider_name": "Apple TV", "logo_path": "/...", "display_priority": 1 }],
      "buy":    [{ "provider_id": 3, "provider_name": "Google Play Movies", "logo_path": "/...", "display_priority": 3 }],
      "free":   [],
      "ads":    []
    }
  }
}
```

Notes:

- The five monetization buckets are `flatrate`, `rent`, `buy`, `free`, `ads`. `free` and
  `ads` appear in newer responses. Treat an unknown bucket as `flatrate` only if the UI
  can explain it; otherwise ignore it and log.
- Provider names are not stable identifiers. Use `provider_id` as the key and keep a
  slug/alias table for display and deep links.
- TMDB images: `https://image.tmdb.org/t/p/{size}{path}`. Common poster sizes are
  `w92`, `w154`, `w185`, `w342`, `w500`, `w780`; backdrops `w300`, `w780`, `w1280`;
  `original` for hero. Company/network logos may be SVG; request `original` for SVG.
- Videos: YouTube `key`, `site`, `type` (`Trailer`, `Teaser`, `Clip`, `Featurette`),
  `official`, `published_at`. Do not autoplay video with sound; open a modal or external.
- External IDs: `imdb_id`, `tvdb_id`, `wikidata_id`, `facebook_id`, `instagram_id`,
  `twitter_id`. **No Netflix/Disney/Amazon IDs.** Exact service deep links need another
  source.
- TV episode stills and air dates are available on season detail; use them for the
  calendar. `tv/{id}/season/{n}` returns episodes with `air_date`, `runtime`, `still_path`.
- `tv/on_the_air` and `tv/airing_today` are global, not library-aware. Use season air
  dates for the user's calendar.

### 4.3 Trakt

Base: `https://api.trakt.tv`. Required headers:

```
Content-Type: application/json
trakt-api-version: 2
trakt-api-key: <client_id>
Authorization: Bearer <access_token>   # when authenticated
```

Device OAuth (recommended for desktop):

```
POST /oauth/device/code          { "client_id": "..." }
  -> { device_code, user_code, verification_url, expires_in, interval }

POST /oauth/device/token         { "code": device_code, "client_id": "...", "client_secret": "..." }
  -> 200 { access_token, refresh_token, expires_in, token_type, scope, created_at }
  -> 400 pending, 404 invalid, 409 already used, 410 expired, 418 denied, 429 slow down
```

Poll at `interval` seconds, stop at `expires_in`, show the code and verification URL.
Do not poll faster than instructed.

Tokens in 2026:

- Access token lifetime: **7 days**.
- Refresh tokens are **single-use**. Every successful refresh returns a new access token
  and a new refresh token. Persist both atomically; the old refresh token is immediately
  invalid.
- Refresh proactively at 80% of lifetime and on `401`. If refresh fails with
  `invalid_grant`, ask the user to reconnect once.

Rate limits:

- Authenticated `POST`/`PUT`/`DELETE`: 1 call/second.
- Authenticated `GET`: 500 calls/5 minutes.
- Unauthenticated `GET`: 500 calls/5 minutes per client id + public IP.
- Read `X-Ratelimit` and `Retry-After`; do not hardcode beyond the documented floor.

Endpoints:

```
/scrobble/start, /scrobble/pause, /scrobble/stop
   body: { movie: { ids: { tmdb, imdb, trakt } }, progress: 0..100 }
         { episode: { season, number, ids: {...} }, show: { ids: {...} }, progress: 0..100 }
   headers: trakt-api-key, Authorization, trakt-api-version
/sync/history, /sync/watchlist, /sync/collection, /sync/playback, /sync/ratings
   pagination: ?page=&limit=&extended=full
   date windows: ?start_at=&end_at=
/search?query=&type=movie,show,episode,person&extended=full
/movies/trending, /shows/trending, /movies/popular, /shows/popular
/recommendations/movies, /recommendations/shows
/users/{id}/stats
```

Use Trakt as a sync target, not as the canonical catalog. Its metadata is thinner than
TMDB, and its IDs are not a stable primary key for the local library. Map by TMDB/IMDb
IDs when available, Trakt ID otherwise.

Policy: no scraping, bulk harvesting, mirroring or resale. Caching and background updates
are explicitly acceptable when they support user-requested features. A media player
scrobbling to the user's own account is a named permitted use.

### 4.4 AniList

Endpoint: `POST https://graphql.anilist.co`, JSON `{ query, variables }`.
Public reads need no auth. Mutations and private data need `Authorization: Bearer <jwt>`.

Rate limits:

- Nominal 90 requests/minute.
- **Degraded to 30 requests/minute in 2026** ("temporary measure until the API is fully
  restored"). Plan for 30, read `X-RateLimit-Limit` and `X-RateLimit-Remaining`, honor
  `Retry-After` and `X-RateLimit-Reset`.
- Separate burst limiter. Do not fire parallel card queries.

OAuth:

- Authorization Code or Implicit Grant; no PKCE documented.
- No scopes; a token grants almost full account access. Treat it as sensitive.
- Access tokens are JWTs valid for **1 year**; no refresh tokens. Expiry means reconnect.
- Always send and verify a random `state`; reject mismatches. Do not accept a token from
  an unsolicited deep link.

Useful fields:

```graphql
Media(id: $id, type: ANIME) {
  id idMal
  title { romaji english native userPreferred }
  coverImage { extraLarge large color }
  bannerImage
  description(asHtml: false)
  season seasonYear format status episodes duration
  averageScore meanScore popularity favourites
  genres tags { name rank isMediaSpoiler }
  nextAiringEpisode { airingAt episode timeUntilAiring }
  airingSchedule(notYetAired: true) { nodes { airingAt episode } }
  relations { edges { relationType node { id type title { romaji english } } } }
  recommendations { nodes { mediaRecommendation { id title { romaji english } } } }
  externalLinks { id url site type language }
  streamingEpisodes { title thumbnail url site }
  trailer { id site thumbnail }
  studios { nodes { name } }
  characters { edges { role node { id name { full } image { large } } } }
}
```

`streamingEpisodes` and `externalLinks` are the best free source of official anime
streaming links. They are community-maintained and can be stale or region-wrong. Present
them as "Official link (AniList)" without claiming availability in the user's region;
combine with TMDB watch providers or let the user click through.

Anime identity is the hard part. AniList `idMal` maps to MAL. TMDB has `tvdb_id` and
`imdb_id`, not AniList. Build a mapping table with explicit confidence:

1. Exact external ID match (IMDb/TVDB/MAL) — high.
2. AniList title + year + episode count vs TMDB — medium.
3. Manual link in the UI — certain.

Never auto-merge two titles from a fuzzy title alone. Preserve both records and let the
user link them. This is the durable fix for Kaminari's duplicate Continue Watching issue.

### 4.5 Jikan

Base: `https://api.jikan.moe/v4`. No auth; read-only; unofficial MyAnimeList scraper.

Limits: 60 requests/minute, 3 requests/second. Use a 350ms minimum interval and a queue.
Cache aggressively. Use for MAL IDs, episode lists where AniList is thin, and seasonal
schedules; do not use it as the primary anime source or for write operations. Treat
outages as normal and fall back to AniList/TMDB.

### 4.6 OMDb

Base: `https://www.omdbapi.com/?apikey=...`. Free key: 1,000 requests/day.
Data is CC BY-NC 4.0; commercial use is not permitted by the free terms. The poster API is
a paid Patreon feature. Use only as an optional ratings enrichment (IMDb, Rotten Tomatoes,
Metascore) with a user-supplied key, cached per title for 30 days. Do not make it a core
dependency or a launch blocker.

### 4.7 Jellyfin

A user's own server. Base URL is user-configured, usually `http://host:8096` on the LAN.

Auth:

```
POST /Users/AuthenticateByName
Authorization: MediaBrowser Client="Marquee", Device="Windows", DeviceId="<stable>", Version="<app>"
Content-Type: application/json
{ "Username": "...", "Pw": "..." }

-> { "AccessToken": "...", "ServerId": "...", "User": { "Id": "..." } }
```

Jellyfin 10.11+ accepts API keys through `Authorization: MediaBrowser Token="<token>"` on
subsequent calls. `X-Emby-Token` and `X-MediaBrowser-Token` still work in many builds but are
being deprecated. Send the modern header and keep `X-Emby-Token` as a compatibility fallback.

Browse:

```
GET /Users/{userId}/Views
GET /Users/{userId}/Items?IncludeItemTypes=Movie,Series&Recursive=true&Fields=...
GET /Shows/{seriesId}/Episodes?userId={userId}&Fields=...
GET /Items/{itemId}
GET /Items/{itemId}/PlaybackInfo
```

`PlaybackInfo` returns `MediaSources` with `Id`, `Path`, `Container`, `RunTimeTicks`,
`DirectStreamUrl`, `TranscodingUrl`, `MediaStreams`. Ticks are 100 ns; 10,000,000 ticks
per second.

Playback reporting:

```
POST /Sessions/Playing
POST /Sessions/Playing/Progress
POST /Sessions/Playing/Stopped
```

Body includes `ItemId`, `PlaySessionId`, `PositionTicks`, `IsPaused`, `IsMuted`,
`PlayMethod` (`DirectPlay`, `DirectStream`, `Transcode`). Report start, every 10 seconds
while playing, on pause/seek, and on stop. This keeps the Jellyfin server's resume state
correct and is the legal equivalent of scrobbling for owned media.

Discovery: UDP 7359 probe (`Who is JellyfinServer?`), mDNS `_jellyfin._tcp.local.`, or a
manual URL. v1 can start with manual URL + optional LAN discovery.

Security: allow HTTP only for explicitly added private/LAN servers, with a warning. Block
plain HTTP for public hosts. Never send the Jellyfin token to an origin other than the
configured server. Store it in the OS keyring.

### 4.8 Plex

Plex Media Server (PMS) API is documented at `https://developer.plex.tv/pms/` with an
OpenAPI spec. JSON is returned when `Accept: application/json` is sent; XML is the default.

Headers:

```
X-Plex-Client-Identifier: <stable uuid>
X-Plex-Product: Marquee
X-Plex-Version: <app version>
X-Plex-Platform: Windows
X-Plex-Device: <machine name>
X-Plex-Token: <token>
```

Auth in 2025–2026 is moving to **JWT tokens valid for 7 days**, backed by an Ed25519 key
registered with plex.tv. The PIN flow:

1. `POST https://clients.plex.tv/api/v2/pins` with the client identifier and JWK.
2. Open `https://app.plex.tv/auth#?clientID=...&code=...` for the user.
3. Poll the PIN; exchange for `authToken` (JWT in the new flow).
4. Refresh every 7 days with the nonce/JWT exchange.

Legacy `X-Plex-Token` still works with the PIN flow; new apps should implement the JWT
path and fall back to the legacy token if the server or account does not support it.
Store the token and refresh material in the keyring.

Browse:

```
GET /library/sections
GET /library/sections/{key}/all?type=1        # movies
GET /library/sections/{key}/all?type=2        # shows
GET /library/metadata/{ratingKey}
GET /library/metadata/{ratingKey}/children    # seasons
GET /library/metadata/{ratingKey}/allLeaves   # episodes
GET /library/metadata/{ratingKey}/images
```

Playback:

```
GET  {base}{Part.key}?X-Plex-Token=...        # direct play
GET  /video/:/transcode/universal/start.m3u8  # transcoded HLS
POST /:/timeline?ratingKey=&state=playing&time=&duration=
PUT  /:/scrobble?key={ratingKey}&identifier=com.plexapp.plugins.library
PUT  /:/unscrobble?key={ratingKey}&identifier=com.plexapp.plugins.library
```

`/:/timeline` reports progress; `/:/scrobble` marks watched. Do not call scrobble on every
tick. Scrobble once at the completion threshold or on stop when the user confirms.

Discovery: `https://plex.tv/api/v2/resources?includeHttps=1&includeRelay=1` with the
account token returns owned/shared servers, their `clientIdentifier`, connections and
`accessToken`. Local GDM is UDP 32410/32412/32413/32414. Remote servers may use
`*.plex.direct` TLS names. Direct play may be unavailable when the server requires
transcoding; Plex Pass affects hardware transcoding, not direct play.

### 4.9 Internet Archive

Search:

```
GET https://archive.org/advancedsearch.php
  ?q=collection:feature_films AND mediatype:movies AND format:(MPEG4)
  &fl[]=identifier&fl[]=title&fl[]=year&fl[]=description&fl[]=licenseurl
  &rows=50&page=1&output=json
```

Sorted paging is capped at 10,000 results. For deeper paging use the scrape API:
`https://archive.org/services/search/v1/scrape?q=...&fields=...&count=100&cursor=...`.

Item metadata: `GET https://archive.org/metadata/{identifier}`. It returns `metadata`
(title, description, year, collection, licenseurl, rights) and `files` (name, format,
size, md5, sha1). Pick one video file per item; prefer MP4/H.264 for direct play, then
OGV/MPEG. Thumbnail: `https://archive.org/services/img/{identifier}`.

Playback: `https://archive.org/download/{identifier}/{file}` supports range requests.

Rights: **not every Archive movie is public domain.** Check `licenseurl`, `rights`,
`collection` and the item page. Build the built-in catalog from curated collections
(`feature_films`, `classic_tv`, `prelinger`, `publicmovies`, `moviesandfilms`) and show the
license on the detail page. Do not present "Internet Archive" as a blanket legal label.

### 4.10 Free official catalogs

These are legal to link to; most have no public catalog API. Do not scrape them.

| Service | Model | API reality | Marquee treatment |
|---|---|---|---|
| Tubi | Free ad-supported | No public catalog API | Provider link + search fallback; TMDB availability where present |
| Pluto TV | Free ad-supported, linear + VOD | No public API | Deep link; live TV not in v1 |
| PBS / PBS Kids | Free, public broadcaster | TVSS API restricted to stations/partners | Deep link; no catalog ingestion |
| Kanopy | Free with library card | Institutional; no public API | Deep link; explain library card |
| Hoopla | Free with library card | Partner API requires agreement | Deep link only unless a library agreement exists |
| Roku Channel | Free ad-supported | No public API | Deep link |
| BBC iPlayer | Free, UK, licence fee | No public API | Deep link with region note |
| CBC Gem | Free, Canada | No public API | Deep link with region note |
| ITVX / Channel 4 | Free, UK | No public API | Deep link with region note |
| Freevee | Merged into Prime Video (2025) | — | Treat as Prime Video; do not list separately |
| YouTube official channels | Free | YouTube Data API, quota | P2; official trailers and full films only, no generic YouTube search |

Public-domain sources with APIs or direct files: Internet Archive, Library of Congress
(JSON APIs for some collections), Wikimedia Commons (MediaWiki API), Prelinger Archives
(via Internet Archive), NFB (Canada; free but licensed, no bulk API), NASA (public domain
imagery/video). Verify rights per item.

### 4.11 Availability data providers

TMDB is enough to answer "which services have this title in my region" at provider level.
It is not enough for "open the exact episode on Netflix", "show the rental price", or
"tell me what left Netflix yesterday".

**Watchmode** (`https://api.watchmode.com/`):

- 2,500 free monthly credits for non-commercial use with attribution.
- Paid Startup 40,000 credits / Business 100,000 / Enterprise.
- 54 countries, 436 services, title sources with deep links, prices, new/leaving feeds.
- Up to 3 countries on the free/developer plan.
- Returns web links and deep links; explicitly does not provide playback.

**Streaming Availability API** (`https://www.movieofthenight.com/about/api/`):

- Free 1,000 requests/month; Starter $49/mo 25,000; Growth $99/mo 100,000; Scale $299/mo
  1M.
- Deep links (including video links), quality, audio/subtitle languages, prices,
  expiry dates, addon/channel info, changes feed.
- Changes: new/updated/removed/expiring/upcoming; past and future windows limited to 31
  days; 25 changes per page. `upcoming` only for Apple TV, Disney+, HBO Max, Netflix,
  Prime Video and Mubi.
- Most data updated daily; Top 10 hourly.

**JustWatch Partner API** (`https://apis.justwatch.com/docs/api/`): requires a contract
and partner token; returns offers and `full_path` for branded links; attribution rules are
strict. Not a v1 option for a free app.

**Recommendation:** ship v1 on TMDB provider-level availability, a hand-maintained
provider/deep-link registry, and a clear "Search on {service}" fallback. Add Watchmode or
Streaming Availability in P1 only if the owner accepts a recurring cost and verifies the
desktop-app terms. Do not scrape JustWatch or the services.

---

## 5. Availability mechanics

### 5.1 Offer model

An offer is a tuple:

```
(title or episode, region, provider, monetization, quality, price, deep link, source, observed_at, expires_at)
```

Monetization values:

- `flatrate` — included with a subscription the user may already have.
- `rent` — transactional rental; price may be known.
- `buy` — transactional purchase; price may be known.
- `free` — free without a subscription (ad-free or unknown).
- `ads` — free with ads.
- `channel` — available through a provider add-on channel (Prime Video Channels, Apple
  TV Channels). Keep the parent provider and the addon name separate.

Deduplicate by provider + monetization + quality + price. A title can be on the same
service as both a channel add-on and a standalone subscription; present the simplest
option first and disclose the add-on.

### 5.2 Regions and languages

- Store the user's region as ISO 3166-1 alpha-2. Default from Windows locale, editable in
  onboarding and Settings.
- Store metadata language as BCP-47. TMDB `language` and `watch_region` are independent.
- A title page shows offers for the selected region. If there are none, say "No legal
  offers found in {region}" and offer to change region; never silently show US offers.
- Do not help users evade regional restrictions. A region selector is for travel and for
  users who genuinely live in another region, not a VPN workaround.
- Language affects titles, synopses, posters and audio/subtitle metadata, not availability
  legality. Prefer the user's language, fall back to English, preserve the original title.

### 5.3 Service mapping

- Key providers by TMDB `provider_id`. Maintain a local `providers` table with `slug`,
  display name, logo, homepage, `display_priority`, and deep-link templates.
- Alias examples: Amazon Prime Video vs Amazon Video vs Amazon Channel; Apple TV vs
  Apple TV+; HBO Max vs Max vs Max Amazon Channel; Paramount+ vs Paramount+ Amazon
  Channel; Starz vs Starz Amazon Channel. Never match by display name alone.
- `display_priority` is a hint, not a ranking of the user's subscriptions. The user's
  "My services" list controls ordering and filtering.
- Provider logos come from TMDB `logo_path` under TMDB/JustWatch terms. Do not bundle
  unlicensed brand assets.

### 5.4 Deep links

Reality on Windows:

- There is no reliable, documented, stable per-title deep link for every service.
- Store apps register URI schemes, but Windows resolution can be hijacked or missing, and
  the schemes change. Web URLs are the safe default.
- TMDB does not provide service deep links. The `link` field is a TMDB/JustWatch watch
  page. Use it when you have nothing better, and attribute JustWatch.
- A licensed availability feed (Watchmode / Streaming Availability) is the only reliable
  source of exact per-title, per-episode deep links and prices.

Recommended v1 behavior:

1. If a licensed offer has a validated `https` deep link, show "Open on {service}".
2. Else if the provider registry has a verified per-title URL pattern and the required
   ID is known, build it at runtime and validate the host and path.
3. Else show "Search on {service}" with the title (and season/episode) encoded into the
   provider's official search URL.
4. Always open in the default browser through `tauri-plugin-opener`; never inside a
   WebView, never with an injected script.
5. Offer a per-provider "Try the app" toggle in P2. Treat it as best-effort; fall back to
   web on failure. Never let a custom scheme come from an extension without host
   validation.

Deep-link templates belong in a versioned registry, not in UI code. Each entry has
`provider_slug`, `kind` (`movie|series|episode`), `template`, `required_ids`, `host`,
`verified_at`, `notes`. A build-time smoke test checks host and path shape; a runtime
check rejects `javascript:`, `file:`, credentials, and non-allowlisted hosts.

### 5.5 Prices

- Only display a price when the source provides a currency and amount and the offer is
  `rent` or `buy`.
- Show currency and "from" when the price varies by quality. Never invent a price.
- TTL 24 hours. Hide a stale price and show "Check price on {service}" instead.
- Do not imply that Marquee processes the transaction. The button opens the service.
- Affiliate links are a business decision; if added, disclose them and revisit TMDB's
  commercial terms.

### 5.6 New and leaving

- TMDB has no availability-change feed. `/movie/changes` and `/tv/changes` are metadata
  changes, not "left Netflix" events.
- Watchmode and Streaming Availability expose new/leaving/expiring feeds. These are the
  correct source for a global "New on Netflix" or "Leaving this month" rail.
- Without a paid feed, compute a **library-only** diff: snapshot offers daily for titles
  in the user's library and watchlist, compare, and show "Now on {service}" / "No longer
  on {service}" for those titles. Label it "Detected by Marquee" with the observation
  date. Do not present it as a complete catalog feed.
- Honour `expires_at` when provided. Show "Leaves {date}" only when the source is
  confident; otherwise show "Leaving soon" with no date.

### 5.7 Refresh and stale strategy

| Data | TTL | Strategy |
|---|---|---|
| Trending / popular | 1 hour | Background refresh; serve stale on failure |
| Title metadata | 30 days | Lazy refresh on open; `/changes` for tracked titles |
| Season/episode metadata | 7 days | Refresh on season open; air-date changes for calendar |
| Availability, hot title | 6 hours | Refresh on title open if stale; background for library |
| Availability, long tail | 7 days | Lazy; hide after 14 days without confirmation |
| Prices | 24 hours | Hide when stale |
| Airing calendar | 6 hours | Refresh library + watchlist; keep past 48 hours |
| Trakt/AniList sync | 60 seconds after a local change | Queue with backoff; manual "Sync now" |
| Image cache | 30 days LRU, 512 MB | Re-fetch on miss; never block text |

Rules:

- Every availability row carries `observed_at` and `source`. The UI can say "Checked 2
  hours ago" on hover or in the sheet.
- Never show an expired offer as current. Keep it in history for "leaving" detection.
- On 429 or offline, serve cached data with a `stale` flag and a timestamp. Do not blank
  the page.
- A stale availability answer is worse than no answer when the user is about to act.
  After 14 days, degrade to "Check on {service}" rather than asserting availability.

---

## 6. Extension landscape

### 6.1 Models compared

| Model | Runtime | Distribution | Strengths | Risks | Marquee |
|---|---|---|---|---|---|
| Kaminari `.kext` | QuickJS in-process | Zip file, later registry | No server, offline, tight bridge, one runtime per call | Sync commands block UI; native HTML bridge can blow memory; silent updates; trust spoofing | **Base to adapt** |
| Stremio addons | Remote HTTP service | URL manifest, central collection | Easy authoring, language-agnostic, huge ecosystem | Remote code/data, SSRF, privacy, no offline, piracy ecosystem, no permission model | Not in v1 |
| Kodi addons | Python in-process | Repo zip | Extremely capable | Full system access, piracy, fragile scrapers | No |
| Jellyfin plugins | C# server plugin | Server plugin repo | Deep server integration | Server-side, not a client provider model | No |
| Plex agents | Metadata agent | Legacy bundle | Metadata enrichment | Legacy, server-side, limited | No |
| Mihon / Aniyomi | Android/Kotlin | APK repos | Mature source ecosystem | Android runtime, piracy, APK/JVM | No |
| Playwright scrapers | Headless browser | Bundled scripts | Handles JS sites | Heavy, brittle, Cloudflare, security | No |

### 6.2 Why QuickJS, adapted

Keep Kaminari's core:

- `rquickjs`, one runtime and fresh context per call.
- 64 MB memory, 1 MB stack, wall-clock deadline, `spawn_blocking` so the UI thread is
  never blocked.
- Host-mediated `net.fetch` with a host allowlist, redirect re-checks, response cap.
- Bounded HTML selection implemented in Rust, not a JS DOM.
- Storage in SQLite, DPAPI-encrypted at rest on Windows.
- Zip package read in memory, never extracted to disk.
- Code stored as bytes, not executed from a user-writable path.

Change for this domain:

- Methods may be async; the host drains the microtask queue and awaits with a deadline.
  This fits HTTP APIs better than Kaminari's sync-first v0.1.
- Capabilities are explicit: `catalog`, `metadata`, `availability`, `stream`, `tracking`.
  A package cannot call an operation it did not declare and the user did not grant.
- A `stream` result must declare a legal basis and pass media-origin validation. There is
  no DRM/license/embed/torrent capability.
- `tracking` is host-brokered: the host owns OAuth tokens and exposes high-level
  pull/push operations, never the token. Only `verified` packages can request it.
- Trust is computed by Rust: `builtin`, `verified`, `community`, `local`. A manifest
  cannot claim a trust level.
- Updates compare manifest, code hash and capability/host diffs; host expansion requires a
  fresh prompt. Keep one previous version for rollback.
- Per-extension ring-buffer logs (500 entries, 7 days) with redaction, plus a diagnostics
  export. No silent failures.
- Registry packages are Ed25519-signed with a pinned key and a revocation list. v1 can
  ship built-in + sideloaded only; the registry is P1.

### 6.3 What not to port

- Mangayomi/Aniyomi compatibility. It is an Android anime-source ecosystem with a piracy
  gravity well, and the shim adds a huge compatibility surface for no legal benefit.
- `embedProxy` and raw iframes. Paid services forbid framing; embeds are a security and
  legal liability.
- Torrents, `edl://`, external mpv option passthrough, arbitrary local file paths.
- A `hosts: ["*"]` compat mode. Every host must be declared; private networks require an
  explicit user-granted media-server origin.
- A registry browser that lists sources before they are signed and reviewed.

---

## 7. Lessons from Kaminari's production review

Source: `D:\Data\Dev\Open Projects\kaminari-production-review-2026-11-10.md`.

| Kaminari finding | Marquee design answer |
|---|---|
| H-01 sync extension commands block the Tauri main thread for 60–120s | All extension commands are `async` and run QuickJS + network in `spawn_blocking`; per-extension semaphore; cancellation token; UI never blocks |
| H-02 `html.select` builds unbounded Rust output outside QuickJS limits | Hard caps: 500 nodes, 64 KiB text/node, 256 KiB HTML/node, 64 attrs, 1 MiB total; deadline checked in the loop; `html:false` default |
| H-03 extension URL passed as bare mpv argv enables option injection | Validate stream URLs as `https` with no leading `-`; use loopback proxy URLs; pass `--` before the URL; reject subtitles outside http/https/data; no arbitrary headers |
| M-01 arbitrary-path read/write from webview | No raw paths over IPC; Rust-owned file dialogs return one-use `PathAuthority` tokens; all writes go through `atomic_file` |
| M-02 AniList OAuth without `state` | Random state, one-use, 10-minute expiry, exact match; reject unsolicited token deep links; prefer auth code where supported |
| M-04 SSRF via redirects/DNS | Central safe-fetch: HTTPS only, resolve and reject private/loopback/link-local, pin resolved addrs, manual redirects re-checked, 5 MB stream cap |
| M-05 proxy O(n²) child reconciliation | `Arc` entries, map-keyed children, 512-child cap, rendered playlist cap, request budget |
| M-06 silent extension replacement, spoofable trust | Trust enum computed in Rust; install/update diff prompt; host expansion prompt; backup restores extensions disabled as `community`; no caller-supplied trust |
| M-08 orphan source rows | All source-owned rows have `ON DELETE CASCADE` or an explicit archive policy; remove is transactional |
| M-09 unbounded episode loops | Validate episode counts ≤10,000; clamp progress; batch inserts; async commands |
| M-10 sync concurrency/backoff | Single-flight per account, queue with attempts/next_attempt_at/jitter, cap rows per tick, no overlapping manual/background push |
| M-11 unwatch writes unexpected AniList state | Only enqueue a remote mutation when the title is in the library and the user's action implies a remote change; preview destructive sync actions |
| M-12 updater downgrade/key handling | `requireSignedVersion` where supported, pinned key, offline signing, release workflow with checksums, clean-VM update test |
| M-15 host allowlist not boundary-aware | Parse with `url`; exact host or `*.` subdomain rule; path boundary; explicit port; reject encoded dot segments; tests for each |
| M-16 unbounded extension strings | Length caps at the IPC boundary: title 4 KiB, ID 2 KiB, episode title 512 B, synopsis 32 KiB, URLs 4 KiB; truncate at render with accessible full text |
| M-18 duplicate Continue Watching | One `playback_state` table keyed by `(title_id, episode_id)`; `title_external_ids` with confidence; no title-based destructive merge; manual link UI |
| M-19 bundled SQLite CVE | `rusqlite 0.41` / `libsqlite3-sys 0.39` (SQLite 3.54.0+) from day one; `PRAGMA integrity_check` before restore; restore into a temp DB and swap |
| L-08 silent startup failure | Native recovery dialog before the event loop: Retry, Open data folder, Quarantine DB; no panic-only startup |
| L-06 CSP/worker gap | CSP includes `worker-src 'self' blob:` for hls.js; no remote script; no inline eval |
| L-09 unsigned installer | Document SmartScreen honestly; sign when the owner is ready; updater signature is separate |

---

## 8. Windows media session auto-tracking

### 8.1 What Windows exposes

`Windows.Media.Control.GlobalSystemMediaTransportControlsSessionManager` (GSMTC) is the
same session model behind the Windows media overlay. From Rust via the `windows` crate:

```rust
use windows::Media::Control::{
    GlobalSystemMediaTransportControlsSessionManager,
    GlobalSystemMediaTransportControlsSessionPlaybackStatus,
};
```

- `RequestAsync()` obtains the manager.
- `GetSessions()` lists sessions; `GetCurrentSession()` is the one the OS media keys act
  on.
- Per session: `SourceAppUserModelId()`, `TryGetMediaPropertiesAsync()` (title, artist,
  album, thumbnail), `GetPlaybackInfo()` (status, rate, controls),
  `GetTimelineProperties()` (`Position`, `StartTime`, `EndTime`, `LastUpdatedTime`).
- `SessionsChanged` and `CurrentSessionChanged` events exist. Polling every 2 seconds is
  also acceptable and simpler.
- SMTC calls have a documented quirk: run them on a threadpool thread, not synchronously
  from the console main thread. A Tauri command should use `spawn_blocking`.

### 8.2 What it can and cannot tell us

Can: that a media session is playing, which app owns it, a title string, often a duration
and position, sometimes artwork.

Cannot: a content ID, the exact episode, whether the title is a movie or a series, whether
the position is accurate, or whether the user is watching a trailer, a clip, or a
different localized title. Browser titles are page titles (`Watch X | Netflix`) and vary
by service and language. The Netflix Windows app may expose different metadata than the
web player. Position can be extrapolated from `LastUpdatedTime`, but apps update it at
different cadences.

### 8.3 Feasibility verdict

**Feasible as an opt-in suggestion, not as silent automation.**

Design:

1. Off by default. Onboarding offers "Notice what I watch on this PC" with a plain
   explanation; Settings > Privacy can disable it and clear the session history.
2. Watch only while Marquee is running and not in incognito/private mode. Do not run a
   background service.
3. Recognize app ids for the services in the rail plus browsers (Chrome, Edge, Firefox,
   Brave, Vivaldi) and Jellyfin/Plex clients.
4. Normalize the title: strip service suffixes, season/episode patterns (`S2 E5`,
   `Season 2 Episode 5`, `EP 05`), and bracketed site names. Match against library and
   recently viewed titles with exact/strong fuzzy matching and a year check.
5. Confidence:
   - High: recognized app id + normalized exact title in library + duration within 10%.
   - Medium: recognized app id + title match, duration unknown or episode parsed.
   - Low: title-only fuzzy match.
6. High/medium show a non-modal toast after 3 minutes of playback: "Watching
   **Severance** S2E5? Update progress?" with Update / Not this / Always for this show.
   Low never prompts; it only appears in a "Detected" section of History if the user opens
   it.
7. Never auto-mark complete. Never write a remote sync mutation without the local write.
   Never scrape window titles or process memory.
8. Store an `smtc_link` (`app_id`, normalized title pattern, `title_id`, optional episode)
   after the user confirms, so the next prompt is a single tap.
9. Pause detection for 10 minutes ends the session; a 5% progress delta is the minimum
   for an update.

This is P1. It is valuable for the paid services Marquee cannot play, but it is the
easiest feature to make feel creepy or wrong. Ship it after the manual tracking loop is
excellent.

---

## 9. Search, discovery and recommendation inputs

- TMDB trending day/week, discover with provider/genre/year filters, recommendations and
  similar. This is enough for v1.
- Trakt trending/popular and recommendations add a second signal for users who connect.
- AniList seasonal, trending, popular and recommendations for anime.
- The user's own library and history are the strongest signal. "Because you watched X"
  rows should name X, not pretend to be magic.
- No AI-generated summaries or recommendations in v1. If natural-language search arrives
  in P2, it should translate a query into structured filters and show the filters it
  used.
- No short-form vertical clip feed in v1. It is a 2026 mobile pattern, but the rights and
  encoding cost are high, and Marquee is a desktop library app.

---

## 10. Attribution and legal copy checklist

| Source | Required copy / action | Where |
|---|---|---|
| TMDB | TMDB logo + "This product uses the TMDB API but is not endorsed or certified by TMDB." | About, footer, Settings > About |
| JustWatch | "Streaming availability data by JustWatch" with a branded link where the data appears | Where to watch sheet, availability footer |
| Trakt | "Tracking sync by Trakt" + link to trakt.tv | Settings > Accounts, sync chip |
| AniList | "Anime metadata and links by AniList" + link | Anime pages, About |
| Jikan | "Supplemental anime data by Jikan (unofficial MyAnimeList API)" | About, anime detail data source line |
| OMDb | "Ratings data by OMDb" + CC BY-NC notice when enabled | Ratings tooltip, About |
| Internet Archive | Item title, creator, license/rights, link to the item page | Public-domain detail and player |
| Jellyfin | "Your Jellyfin server" + server name | Source badge, Settings |
| Plex | "Your Plex server" + server name; Plex marks are Plex's | Source badge, Settings |
| Extensions | Package name, version, author, trust, permissions, legal basis | Extension detail |
| Marquee itself | "Marquee does not host or unlock paid streaming content." | Onboarding, About, footer |

The footer should carry the short version; About carries the full notices and open-source
licenses. Do not bury the legal boundary in a modal the user sees once.

---

## 11. Open research items

These are tracked in `docs/DECISIONS.md`; they are not blockers for the architecture.

1. Is Marquee non-commercial? TMDB's free tier depends on it, and it changes whether the
   app may show ads, take affiliate revenue, or charge.
2. Is there budget for Watchmode or Streaming Availability API? Exact deep links, prices
   and new/leaving feeds depend on it.
3. Which region(s) launch first? Provider IDs, deep links and free catalogs differ.
4. Does the owner accept "provider-level availability + search fallback" for v1?
5. Is the extension registry in v1 or v1.1? A registry multiplies review and abuse work.
6. Is Windows 10 still supported, or Windows 11 only? WebView2 and SMTC differ slightly.
7. Does Plex JWT rollout cover the servers in the test matrix, or is the legacy token path
   still required for all users?
8. Does AniList's 30/min degradation lift before launch? Plan for 30 either way.
9. Is a light theme in v1, or is Ember Cinema dark-only with a later Daylight theme?
10. Is local-file scanning in v1, or only "open a file" plus Jellyfin/Plex?

---

## 12. Sources

Primary documentation and references consulted:

- TMDB API terms: https://www.themoviedb.org/api-terms-of-use
- TMDB FAQ and attribution: https://developer.themoviedb.org/docs/faq
- TMDB rate limiting: https://developer.themoviedb.org/docs/rate-limiting
- TMDB watch providers: https://developer.themoviedb.org/reference/movie-watch-providers
- TMDB changes: https://developer.themoviedb.org/reference/changes-movie-list
- TMDB images: https://developer.themoviedb.org/docs/image-basics
- JustWatch Partner API: https://apis.justwatch.com/docs/api/
- Trakt API docs: https://developer.trakt.tv/
- Trakt auth: https://developer.trakt.tv/docs/authentication-oauth
- Trakt rate limits: https://developer.trakt.tv/docs/rate-limiting
- Trakt use policy: https://developer.trakt.tv/docs/api-use-policy
- AniList docs: https://docs.anilist.co/
- AniList rate limiting: https://docs.anilist.co/guide/rate-limiting
- AniList auth: https://docs.anilist.co/guide/auth/
- Jikan docs: https://docs.api.jikan.moe/
- OMDb: https://www.omdbapi.com/
- Jellyfin API: https://jellyfin.org/docs/
- Jellyfin SDK playstate: https://docs.rs/jellyfin-sdk/latest/jellyfin_sdk/api/struct.PlaystateApi.html
- Plex PMS API: https://developer.plex.tv/pms/
- Plex auth blog: https://www.plex.tv/blog/plex-pro-week-25-api-unlocked/
- Internet Archive search: https://archive.org/advancedsearch.php
- Internet Archive metadata: https://archive.org/developers/md-read.html
- Watchmode: https://api.watchmode.com/
- Streaming Availability API: https://www.movieofthenight.com/about/api/
- Streaming Availability changes: https://docs.movieofthenight.com/resource/changes
- Hoopla developer API: https://developer.hoopladigital.com/
- PBS TVSS API: https://docs.pbs.org/space/tvsapi/3964930/TVSS%20API
- Windows GSMTC manager: https://microsoft.github.io/windows-docs-rs/doc/windows/Media/Control/struct.GlobalSystemMediaTransportControlsSessionManager.html
- Windows timeline properties: https://learn.microsoft.com/en-us/uwp/api/windows.media.control.globalsystemmediatransportcontrolssessiontimelineproperties.position
- Stremio addon protocol: https://stremio.github.io/stremio-addon-sdk/protocol.html
- Kaminari docs: `D:\Data\Dev\Open Projects\kaminari\docs\ARCHITECTURE.md`,
  `EXTENSION-API.md`, `PLAN-JS-EXTENSIONS.md`, `DESIGN-SPEC.md`
- Kaminari production review:
  `D:\Data\Dev\Open Projects\kaminari-production-review-2026-11-10.md`
