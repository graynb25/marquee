# Marquee — Decisions

Status: decision log for v1, 2026-11-20. Working title is provisional. This is the short,
opinionated version of `docs/PLAN.md`; evidence is in `docs/RESEARCH.md`.

**How to use this file:** the top section is the recommended baseline. Change a decision only by
editing its entry, writing why, and noting the consequence. The bottom section lists open questions
for the owner; each names the milestone it blocks and the default if unanswered.

---

## 1. Recommended baseline (assume yes unless changed)

| ID | Decision | Why | Consequence / alternative |
|---|---|---|---|
| **D-01** | **Marquee is a discovery, availability and tracking app, not a paid-stream player.** Paid services are deep-linked; legal playback is Jellyfin/Plex, local files, public-domain catalogs, and official free services. | DRM and no third-party playback API make the alternative illegal and fragile. | UI says "Open in Netflix", not "Play". No DRM/resolver/torrent code. The extension host enforces a legal basis. |
| **D-02** | **Windows-first, Tauri 2 + Rust + Svelte 5 Runes + TypeScript + Vite + Tailwind 4.** | Small installer, fast startup, one native trust boundary, continuity with Kaminari. | WebView2 floor and strict IPC. Electron/React/.NET rejected. |
| **D-03** | **SQLite WAL is the local source of truth; no Marquee cloud account in v1.** | Privacy, offline, no server cost or account recovery. | Multi-device sync is Trakt/AniList or the media server, not Marquee. Optional encrypted backup later. |
| **D-04** | **TMDB is the primary movie/TV catalog.** | Broad coverage, region-aware provider data, images, seasons, external IDs; free non-commercial tier. | 6-month cache limit, attribution, ~40 rps ceiling, commercial agreement if monetized. AniList is anime; Jikan fallback; OMDb optional. |
| **D-05** | **AniList is the anime source of truth; Jikan is a read-only fallback.** | Best anime graph, airing, relations, official streaming links, list sync. | 30 req/min in 2026, 1-year tokens, no refresh. Cache/batch. Store episode offsets; never title-merge. |
| **D-06** | **Trakt is the optional cross-service sync; Jellyfin/Plex progress stays on their servers.** | Trakt is the best multi-service mirror and permits user-authorized scrobbling. | 7-day access tokens, single-use refresh. No double-report from Jellyfin/Plex unless opted in. |
| **D-07** | **Availability v1 = TMDB provider data + curated deep-link registry + search fallback + library-only snapshot diffs.** | TMDB is enough for "which service"; exact links/prices are a paid data product. | Buttons may say "Search on Netflix". Prices only with a licensed feed. Watchmode/Streaming Availability are P1. |
| **D-08** | **One canonical title + external IDs with confidence and explicit episode offsets.** | Fixes Kaminari's duplicate Continue Watching and anime numbering drift. | Manual link UI; never auto-merge on title alone. Jellyfin/Plex unmatched items are visible. |
| **D-09** | **One `playback_state` row per title/episode + append-only history + one library row.** | One source of truth prevents duplicate cards and contradictory progress. | Completion 90% movies / 85% episodes, configurable. Unwatch is soft-delete/undo. |
| **D-10** | **libmpv for playback; Jellyfin/Plex/IA/local are first-party adapters, not extensions.** | MKV/HDR/ASS/HLS/DASH, one native surface; matches owner request. | DLL packaging, codec QA, mpv argument safety. WebView-only player rejected as the final surface. The current M5 slice uses HTML5 video for MP4 in the WebView; libmpv is the next step for advanced formats. |
| **D-11** | **QuickJS `.mqx` extensions with capabilities: catalog, metadata, availability, stream and pstream.** | Kaminari proves the runtime; this domain needs a narrower, capability-scoped API. | No Kodi, APK or Aniyomi. No torrents, no DRM, no paid-service hosts. Stremio addon, P-Stream and Aether compatibility is supported as **user-installed config** through `pstream.resolve` and `pstream.embed`: Marquee bundles no source list and hardcodes no source host. Sideload only in v1. |
| **D-12** | **Trust is computed by Rust: builtin, verified, community, local.** | A manifest must not claim trust; updates must not silently widen hosts. | No public registry in v1. Signed curated registry P1, with revocation/takedown. |
| **D-13** | **No extension access to Trakt/AniList tokens; tracking is host-owned.** | Tokens in JS are an exfiltration primitive; history is sensitive. | A future `tracking` capability is P2, verified-only, host-brokered. |
| **D-14** | **Windows SMTC auto-tracking is opt-in and suggestion-only (P1).** | Feasible, but noisy and creepy if silent. | Prompt "Watching X? Update progress?"; never auto-write without confirmation; off by default. |
| **D-15** | **Ember Cinema is the visual direction; 6 sidebar destinations.** | Distinct from Kaminari, fits the cinematic brief; the mockups validate it. | Dark-first. Light theme P1. Stats is a Library tab; Sources is a primary place. |
| **D-16** | **OS keyring for tokens; DPAPI for extension storage; no tokens in SQLite/JS/logs; no raw paths/URLs over IPC.** | Direct fixes for Kaminari review findings. | More Rust plumbing; non-negotiable. SQLite itself unencrypted; document BitLocker reliance. |
| **D-17** | **Typed async IPC with generated bindings; one error envelope; `marquee/v1/*` events.** | Prevents main-thread blocking and type drift. | CI generates bindings and fails on diff. No `any` across the bridge. |
| **D-18** | **Signed updater (Minisign) + NSIS; Authenticode signing required before public 1.0.** | Updater security is critical; SmartScreen trust matters. | Certificate procurement is a launch task, not an afterthought. Unsigned beta must be labeled. |
| **D-19** | **No telemetry by default; local redacted diagnostics only.** | Viewing history is sensitive; privacy is a differentiator. | Product analytics rely on research/opt-in. No ad/analytics SDK. |
| **D-20** | **v1 = Windows, TMDB, AniList, local tracking, availability, Jellyfin/Plex/IA, player, sideloaded extensions, onboarding, release hardening.** | Ships the core promise end-to-end. | Trakt sync, SMTC, registry, stats/history, price feed, local scan, light theme are P1. |

### 1.1 Non-negotiable boundaries

- No DRM bypass, key extraction, Widevine/PlayReady/FairPlay, or paid-service embed.
- No torrent, magnet or unauthorized IPTV path.
- Third-party free sources are user-installed only. Marquee bundles no source
  list, hardcodes no source host, resolves no link the user's own package did
  not return, and drops a row outside the origins that package declared.
- No scraping Netflix/Hulu/Disney+/Prime/Max/Paramount+/Peacock/Crunchyroll.
- No fake "Play" button for a service Marquee cannot legally play.
- No extension token access, raw filesystem, process, environment, or arbitrary network.

### 1.2 Rejected alternatives (recorded so we do not relitigate)

| Alternative | Why rejected |
|---|---|
| Electron | Installer size, memory, startup; no Node needed |
| Node sidecar for extensions | Process/IPC/supply-chain weight; QuickJS is enough |
| Kodi/Python addons | Full system access, piracy, not portable |
| Aniyomi/Mangayomi/APK | Android/JVM, piracy, huge compatibility surface |
| An open FMHY-style source index | No permission model, no owner, dies within a quarter. Sources arrive as user-installed packs instead |
| Bundled Aether or P-Stream source list | Marquee ships no source list and no host. The user pastes a pack and the permission sheet shows its hosts |
| DRM/paid-service playback | No legal API; circumvention; store/payment/legal risk |
| Torrent streaming | Legal, security, ISP, UX |
| Live TV/IPTV | Licensing; not the product |
| Marquee account/cloud | Privacy, cost, offline; service sync is enough |
| SQLCipher | Replaces patched bundled SQLite; backup/portability cost; disk encryption is enough |
| Scraping JustWatch/services | Terms, fragility, legal risk |
| AI recommendations in v1 | Trust/attribution/cost; structured filters first |
| Full-page glassmorphism / neon | Contrast, performance, dated |
| Mobile-first layout on desktop | Wastes canvas; nav collisions |
| 7+ primary nav items | Overload; fold Stats into Library |

---

## 2. Open questions for the owner

Each question has a recommendation, the alternative, what it blocks, and the default if unanswered.
**Bold** means it is a real fork, not a preference.

### Q-01 — Is Marquee commercial?

**Blocks:** M1 (TMDB terms), M8 legal copy, pricing/affiliate.
**Options:** (a) free, no ads, no affiliate, no paid tier; (b) free with ads/affiliate; (c) paid app or subscription; (d) free now, commercial later.
**Recommendation:** **(a) for v1.** Use TMDB's non-commercial terms; obtain a written commercial agreement before any revenue, ads, affiliate links, or paid features. Ask TMDB about donations; "commercial" is at their discretion.
**Why:** TMDB can revoke access; a commercial license changes unit economics and the availability-data budget.
**Default if unanswered:** (a), non-commercial.

### Q-02 — Do we fund an availability feed for v1?

**Blocks:** M3 scope, exact-deep-link promise.
**Options:** (a) TMDB only + deep-link registry; (b) Watchmode (2,500 free credits/month non-commercial; paid tiers); (c) Streaming Availability API (1,000/month free; $49+/mo); (d) JustWatch partner contract.
**Recommendation:** **(a) for v1.** Add (b) in P1 if "Search on Netflix" is not precise enough or price/new-leaving is a launch requirement. Do not sign a JustWatch contract until revenue or a clear data need.
**Why:** Exact links, prices and new/leaving are the most requested availability features, but each adds cost, terms and a dependency.
**Default:** (a), revisit after beta.

### Q-03 — Launch regions

**Blocks:** M1 provider mapping, M3 offers, M5 anime, QA.
**Options:** US only; US + UK + Canada; US + UK + DE + JP; "all TMDB regions" best-effort.
**Recommendation:** **US + UK + Canada** at launch, with a region selector for other TMDB regions and a visible "coverage may be incomplete" note. Add DE/FR/JP after provider/deep-link validation.
**Why:** Provider IDs, free catalogs, ratings, deep links and anime availability differ by region. "All regions" is a support promise TMDB-only data cannot keep.
**Default:** US + UK + CA.

### Q-04 — Extension registry in v1 or v1.1?

**Blocks:** M7 scope, moderation/ops, release timeline.
**Options:** (a) sideload only; (b) curated signed registry at launch; (c) open registry.
**Recommendation:** **(a) in v1, (b) in P1** after the host survives security review and there is a named reviewer + takedown process. Never (c).
**Why:** A registry turns a code feature into a content-moderation and legal operation; it is how a legal provider host becomes a piracy marketplace.
**Default:** (a).

### Q-05 — Windows 10 support and code signing

**Blocks:** M0 CI matrix, M9 release.
**Options:** Windows 11 only; Windows 10 22H2 + 11; Windows 10 1809+.
**Recommendation:** **Windows 10 22H2 + Windows 11**, x64 first, arm64 if CI capacity allows. Budget an **Authenticode standard** certificate for public 1.0; EV is nicer but not required.
**Why:** Windows 10 is still a large base; two OS versions double QA. Unsigned installers trigger SmartScreen and suppress installs.
**Default:** Win 10 22H2 + 11; start certificate procurement immediately; unsigned beta if late.

### Q-06 — Plex auth path

**Blocks:** M4 Plex.
**Options:** legacy `X-Plex-Token` PIN only; JWT/PIN+JWK only; both with a flag.
**Recommendation:** **Both**, JWT default for new connections, legacy fallback. Spike JWT in M4 before committing the UI; if unstable, ship legacy and add JWT in P1.
**Why:** Plex's 2025/26 JWT change is the largest external unknown in media-server work; don't let it block Jellyfin/player.
**Default:** JWT + legacy fallback.

### Q-07 — Local files in v1

**Blocks:** M4 scope.
**Options:** "Open file" only; folder scan + match; full local library with metadata editing.
**Recommendation:** **Open file only** plus a recent-files list in v1. Folder scan/match is P1 once media-server and matching models are proven.
**Why:** Local scanning is a product of its own (naming, duplicates, subtitles, NFO, anime absolute numbering) and can consume the schedule.
**Default:** open file only.

### Q-08 — Light theme

**Blocks:** M8 polish.
**Options:** dark only; dark + designed light at launch; system-follow only.
**Recommendation:** **Dark only at launch**, System follows the OS but resolves to dark. Ship a designed Daylight theme in P1, not a mechanical inversion.
**Why:** A bad light theme undermines the "beautiful" promise more than no light theme; Ember's warm contrast needs a real palette.
**Default:** dark only.

### Q-09 — Anime source of truth when Trakt and AniList are both connected

**Blocks:** M5/M6.
**Options:** AniList wins for anime; Trakt wins for everything; ask per title; mirror both.
**Recommendation:** **AniList wins for anime**, Trakt wins for movies/TV. Mirror anime to Trakt only if the user enables "also sync anime to Trakt".
**Why:** Double-writing with different numbering creates duplicates and conflicts.
**Default:** AniList wins.

### Q-10 — Trakt in v1 or v1.1?

**Blocks:** M6 vs M7 ordering.
**Options:** v1 (M6 before M7), v1.1, none.
**Recommendation:** **v1.1 if time is tight**, but keep the schema/queue ready. If the owner considers Trakt table stakes, move M6 before M7 and accept a later extension registry.
**Why:** Trakt is expected by the target user, but local + AniList already proves the loop.
**Default:** v1.1 if schedule slips; otherwise v1.

### Q-11 — Should extensions ever get a tracking capability?

**Blocks:** P2 API design.
**Options:** never; verified-only host-brokered `pull`/`push`; raw tokens (rejected).
**Recommendation:** **Never raw tokens.** If added, only `verified` packages and high-level operations through the host. Not in v1.
**Why:** Watch history is sensitive; token exfiltration is trivial in JS.
**Default:** no tracking capability.

### Q-12 — Price display without a licensed feed

**Blocks:** M3 copy.
**Options:** show "Rent/Buy available" with no number; hide rent/buy; scrape (rejected).
**Recommendation:** **Show the offer type and link; no number.** Add prices only with Watchmode/Streaming Availability.
**Why:** A stale or invented price is worse than no price; prices vary by quality/storefront.
**Default:** no numeric price.

### Q-13 — SMTC auto-tracking default

**Blocks:** M8 (if in v1) / P1.
**Options:** off by default; on with onboarding explainer; always on.
**Recommendation:** **Off by default**, opt-in, suggestion-only. If precision < 90%, ship a manual "What are you watching?" picker.
**Why:** Silent tracking is a privacy trust breach; false positives corrupt history.
**Default:** off, P1.

### Q-14 — Backup contents

**Blocks:** M9.
**Options:** library only; library + settings; everything including extensions.
**Recommendation:** **Library + settings + account metadata (no tokens)**, extensions excluded by default. A separate full backup may include extension code, but restore installs it disabled as `community`.
**Why:** Restoring arbitrary extension code with a claimed trust level bypasses the install warning. Kaminari's review flagged this.
**Default:** no extensions in backup.

### Q-15 — Provider logos and brand assets

**Blocks:** M1/M3 visual/legal.
**Options:** TMDB logo paths at runtime; bundled official logos; text-only tiles.
**Recommendation:** **TMDB logo paths at runtime + local cache**, with TMDB/JustWatch attribution. Bundle only if TMDB terms allow and asset review is clean. Never imply partnership.
**Why:** Trademark and attribution; provider logos are not ours.
**Default:** runtime TMDB assets.

### Q-16 — Launch marketing and legal review

**Blocks:** M9.
**Options:** soft beta to technical users; public launch with counsel-reviewed Terms/Privacy; wait for signing.
**Recommendation:** **Soft beta first**, with real Terms/Privacy and a beta label. Public 1.0 after signing, clean-VM QA and a support path.
**Why:** The legal boundary is central; placeholder terms are not acceptable for a public launch.
**Default:** soft beta, public 1.0 after signing/QA.

---

## 3. Default-assumption table

If the owner does not answer before the milestone, the plan uses these defaults and records the risk:

| Area | Default |
|---|---|
| Commercial model | Free, non-commercial, no ads/affiliate; revisit before monetizing |
| Availability data | TMDB + deep-link registry; paid feed P1 |
| Regions | US + UK + CA |
| Registry | Sideload only; registry P1 |
| Windows/signing | Win 10 22H2 + 11; start certificate procurement, beta if not ready |
| Plex auth | JWT + legacy fallback |
| Local files | Open file only |
| Light theme | Dark only; Daylight P1 |
| Anime truth | AniList wins; optional Trakt mirror |
| Trakt timing | v1.1 if schedule slips; queue ready |
| Extension tracking | None in v1; verified host-brokered P2 |
| Prices | Offer type only, no number |
| SMTC | Off by default, suggestion only, P1 |
| Backup | Library + settings + account metadata; no extensions by default |
| Logos | TMDB runtime logos + cache; no bundled marks |
| Launch | Soft beta first; public 1.0 after legal/signing/QA |

---

## 4. Assumptions to validate early

These are beliefs that could invalidate the plan. Each has a cheap test.

1. **TMDB provider data is good enough** for the launch regions and 11 services. Test 50 titles in US/GB/CA against the actual service pages.
2. **Users accept "Open in service"** for paid titles if tracking and availability are excellent. Test onboarding copy and a small beta.
3. **Jellyfin/Plex users will connect a server in the first session** if setup is one screen and discovery works. Measure.
4. **AniList 30/min is workable** with cache/batching. Measure anime home/detail/calendar request counts.
5. **Plex JWT is stable enough**, or legacy is acceptable for v1. Spike before M4 UI.
6. **libmpv covers the codecs/HDR/subtitles** the target library uses. Test a real 4K/HDR/ASS sample early.
7. **512MB image cache + SQLite** keeps a 10k-title library under 300MB RAM and a <150MB DB. Generate a test library.
8. **Extension security tests** cover host escape, redirect, zip bomb, huge HTML, OOM, option injection. Run them before any registry.
9. **Ember Cinema survives** 125%/150% DPI and long German/Japanese titles. Test with real strings.
10. **The legal boundary is understandable in one line.** Test comprehension with 5 users; if they still expect paid playback, fix the copy.

---

## 5. Change log

| Date | Change | By |
|---|---|---|
| 2026-11-20 | Initial decision log; v1 baseline and open questions | Research/planning session |
| 2026-11-23 | D-11 widened: Stremio addon, P-Stream and Aether compatibility moved from rejected to supported, as user-installed `pstream` packages with no bundled list and no hardcoded host. Boundaries 1.1 rewritten to match. DRM, torrents and paid services stay out | Maintainer direction |
| — | Answer Q-01…Q-16; update D-06/D-07/D-10 accordingly | Owner |
| — | Record any deviation from D-01/D-11/D-16 with a written reason | Engineering |

When changing a baseline decision, add a row here, update `docs/PLAN.md`, and note the effect on
milestones, tests and legal copy. D-01 (legal boundary), D-11/D-12 (extension trust) and D-16
(secrets) require a security/legal review before changing.
