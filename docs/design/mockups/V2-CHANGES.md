# Ember v2 — what changed (P0 + P1 from the Claude review)

Home: `ember-home-v2.html` · Detail: `ember-detail-v2.html`.
Static mockups, 1440×900, no app code. Review items below map to `V2-CHANGES` task list §1–12.

| # | Area | v1 | v2 | Tradeoff / note |
|---|---|---|---|---|
| 1 | Titlebar | macOS traffic lights | Windows-only: search pill + avatar + — ▢ ✕, transparent gradient over hero, `data-tauri-drag-region` with controls opted out | Transparent bar needs a scrim-tested pale-artwork pass in implementation |
| 2 | Hero | Framed card, 24px margins, amber border + glow | Bled to main-column edges and under titlebar; slow 14s drift (pauses on window blur, off under reduced motion); title-logo slot with Fraunces-56 fallback; hero-only grain | Drift is cheap (transform-only) but must be measured at 125/150% DPI |
| 3 | Actions | 3 buttons, gradient "Watch Now" | 2: paper `#F7EFE3` primary labeled by state ("Resume · 94 min left") + one glass icon (My List, `aria-pressed`) | One icon means overflow actions (share, etc.) need a menu later |
| 4 | Providers | 86px frosted tile shelf, 7 tiles | 48px strip, all 11 sources, monochrome at rest → colour on hover/focus, `SUB` vs `LOCAL` states, Manage cap, 40px edge fade, scroll-snap; mirrored in sidebar | Strip fits 11 sources only by scrolling; "subscribed" is user-declared (no streaming account APIs exist to verify) |
| 5 | Order/fold | Hero → services → cut-off resume | Resume → Up next → Trending → Top 10; resume thumbs end ≈ y 884: thumb, time chip, in-art 3px bar, title all visible; one position value drives bar + chip (e.g. 43% = 72/166 min) | Tighter hero (500px) leaves less room for rotating-carousel furniture — keep max 5 items / 8s hold if rotated |
| 6 | Tracking | None on Home | Up-next rail (S/E badges, NEXT/NEW pills, ● unwatched / ✓ watched states), My List pills on cards, detail progress (58/62), Mark-watched buttons, 10-pt rating | "Watched" sync is manual unless Jellyfin/Plex supply it — stated under Episodes |
| 7 | Detail honesty | Invented chapters, 98% match, $5.99, 4K, ♥ + download | Series detail (Breaking Bad S5, real E11–E16 + air dates); Where-to-watch = types only; TMDB-labeled scores; no heart/download duplication; no tab bar (stacked sections) | Series-only mock: film detail reuses the same page minus Episodes — needs its own mock before build |
| 8 | Type | 8 sizes, italic amber accent, mono durations | 11 caps / 13 / 15 / 24 / 56 (+96 numerals); Fraunces = section heads + wordmark only; one-colour wordmark; tabular Inter numerals; sentence-case heads | 13px captions are the floor — no smaller text ships |
| 9 | Colour | Amber on ~12 element types, green match, champagne numerals | Amber = progress + focus ring + active nav bar + hero wash only; muted → `#A39680`; paper primary; champagne unused; browns kept, saturation capped | Page is quieter; artwork must carry the colour (it does) |
| 10 | Cards/rails | 11 radii, coloured glow, `box-shadow` transitions, below-art progress | 10px art radius; in-art 3px progress; hover = 2–4px lift + 1.02 art scale + pseudo-element shadow faded by opacity; chevrons on hover/focus only; glass = titlebar + hero icon only | Opacity-faded shadows need the `::after` pattern repeated per card — codify as one component |
| 11 | States | Flat void on missing art; no first run | Appendix panels: zero-services first run (TMDB key input + Jellyfin/Plex connect), missing-backdrop tinted fallback (gradient + serif title, never void), resume skeleton + empty state | First-run key entry is the real onboarding moment — design the validation/error copy next |
| 12 | Trust | Fake rankings, sourceless scores | "TMDB trending today", "TMDB top rated this week", TMDB-labeled scores; footer: TMDB badge + "This product uses the TMDB API but is not endorsed or certified by TMDB." + JustWatch availability credit | Rankings still illustrate layout, not computed data — wire to real endpoints before judging copy |

## Placeholders to resolve before implementation
- **Title logo:** v2's `title-logo` src is intentionally invalid so the `onerror` Fraunces fallback shows. Replace with the `w500` logo path from `/movie/{id}/images` (`include_image_language=en,null`).
- **TMDB badge:** text badge stands in for the approved TMDB logo asset; swap in the official file in About/Credits.
- **Fonts:** mocks link Google Fonts for preview only. Bundle Fraunces (600) + Inter (400–700) as local binaries — a local-first desktop app must not fetch fonts at runtime (offline use, startup cost, no network dependency).
- **Image sizes:** hero `w1280`, thumbs `w780`, rail posters `w342`, detail poster `w500`, provider marks `w300`. Never `original` in UI. Set `object-position` per artwork.

## Open questions (carried from the review — owner decisions)
1. Play or hand off? Jellyfin/Plex play in-app; streaming services hand off — decides CTA labels and whether Download ever appears.
2. Is "watched" manual or synced? Detail UI depends on the answer.
3. Is a personal match score in scope? If not, it stays out (v2 has none).
