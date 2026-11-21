# Marquee: design critique of Ember Cinema

Reviewer: Claude · 2026-11-20 · One-time review. Nothing implemented; mock files and DESIGN-DIRECTIONS.md untouched.

**Refs:** `eh` = ember-home.html, `ed` = ember-detail.html, `mh` = midnight-home.html, `ah` = aurora-home.html, `doc` = DESIGN-DIRECTIONS.md. Numbers are line numbers.

**Evidence and limits**
- The captures are 1308×1255 px and cut at the 900 px fold. The 1440 px mock is clipped at the right edge of every capture, so the hero chevrons, the seventh provider tile and the "See all" links are at or past that edge. Trending and Top 10 sit below the fold and aren't in any capture either. I judged those from markup.
- Positions are CSS arithmetic at 1440×900, checked against the captures. I did not render the mocks in a browser.
- Contrast ratios are WCAG values computed from the palette hex codes.
- TMDB and JustWatch facts come from their developer docs: watch providers, FAQ, configuration and images.
- Netflix's button styling is from memory. The claim that streaming services offer no public account APIs is also from memory. Verify it before you ship.

## Short answers

1. **Keep Ember.** The mock is a template in execution. Fix the amber, the italic accent and the framed hero first.
2. **Top changes:** bleed the hero and use title logos with a state-aware paper CTA; turn the provider shelf into a strip; five type sizes; amber as signal, paper as action; quiet hover and a small motion budget.
3. **Biggest risks:** resume is cut at the fold; "Watch Now" ignores progress and destination; the provider rail is a dead end; almost no tracking; the movie detail invents chapters.
4. **Checklist:** §4. The five highest-leverage details are at its top.
5. **Remove:** the 86 px provider tile shelf on Home.

## 1. Is Ember Cinema the right direction?

**Yes, as the direction. No, as the mock.** It isn't ready to put on GitHub with pride yet.

What works and should stay:
- Warm near-black against the blue-black of most streamers. It's ownable.
- The hero works in the capture. The Dune art carries it, and the left scrim keeps the copy legible.
- Fraunces at section-head size reads as editorial.
- Caption buttons follow Windows conventions, and the close button turns Windows red on hover (`eh:45`).

What doesn't:
- The shell stacks ornament on ornament: a gradient CTA with an inset highlight (`eh:99–100`), glow hovers (`eh:130, 137, 159`), an italic amber title word (`eh:92`), frosted tiles, pill eyebrows, a two-tone wordmark (`eh:53–54`), emoji icons in the detail sidebar (`ed:118–124`), and grain over the whole window (`eh:27`).
- The wow in the captures comes from the artwork. The system adds very little on top.
- Amber is on about a dozen element types at rest (logo, active nav, nav count, eyebrow, pill, title accent, score, hero progress, CTA, side-card button, "See all", progress bars, avatar), and more on hover. When everything is ember, the primary action stops winning.

Why not the other two:
- **Midnight Glass:** a cool blue CTA over the orange Dune hero (`mh:66`). The glass sheet covers about 210 px of the 452 px hero (`mh:54–56`). Uppercase grotesk runs everywhere. A "GPU 60 fps · Cache 512 MB · Sync Live" widget (`mh:135`) reads as a gaming overlay. Its muted text (`#5D6F8C`) is 3.95:1 on its background, below the doc's own 4.5:1 caption rule.
- **Aurora:** the Dune capture is nearly identical to Ember's, because the palette is hard-coded (`ah:14–15, 146, 158`). The mock can't show a second title, and that's the case that matters. Runtime sampling is the album-tint pattern music apps use, and it's the hardest part to govern. Lines `ah:154` and `ah:158` also put design notes into UI copy ("ADAPTS TO ARTWORK", "champagne reserved for premieres").

**Hybrid to ship:** Ember's shell, plus Aurora's one good idea, restricted to the hero. Sample the palette once, when a title's metadata is cached: three colours, clamped for luminance, stored with the title. Use them only for the hero wash and the resume progress glow. No runtime sampling and no adaptive shell. That gets the bespoke-hero effect without the governance problem.

## 2. Five changes that would make it feel high-end

### 2.1 Hero: bleed it, use the title logo, state the action
- **Remove the framed card.** The 24 px side margins, 24 px radius, amber border and glow (`eh:78–79`) make it a card on a page. Bleed the backdrop to the main column's edges and up under the titlebar. The titlebar goes transparent over the art.
- **Use the title logo.** Replace the typeset title and italic word (`eh:91–92`) with the title's logo art. TMDB's `/movie/{id}/images` returns logos alongside backdrops and posters, filterable with `include_image_language`. Keep Fraunces 56 px as the fallback only. This is the biggest single step toward Netflix- and Max-level heroes.
- **Two actions, not three.** A primary plus one icon. Drop "Details"; the title and poster already open it.
- **Label the primary by state and destination.** "Resume · 94 min left" when in progress, "Where to watch" otherwise (§3.2).
- **Hero about 500 px tall, measured from the top of the window.** With a 44 px provider strip below it, the resume thumbnails start near y 650–700 and end before y 860, inside the 900 px fold. That's rough arithmetic from the mock's paddings, not a render.
- **Decide: one hero or a rotation.** The mock already behaves like a carousel (32% progress line at `eh:110`, five dots in midnight at `mh:141`), while the doc argues against carousels (`doc` 35–38). If you rotate: at most five items, an 8 s hold, pause on hover and focus, and no auto-advance under reduced motion.
- **Image sizes.** Use `w1280` for backdrops, not `original` (`eh:214`). TMDB's configuration lists w300, w780, w1280 and original. Set `object-position` per artwork. The detail banner uses `center 30%` (`ed:46`); the hero doesn't.

### 2.2 Hierarchy and the provider rail: a strip, not a shelf; 8 px rhythm
- **Home order:** Resume → Up next (My List, new episodes) → Trending → Top 10. Today Home has Continue Watching but no My List or Up-next rail.
- **Providers become a 40–44 px strip:** monochrome marks at rest, full colour on hover or focus, scroll-snap, an edge fade, and a "Manage" end cap. In the captures the HBO wordmark is near-black on a near-black tile, and the HBO Max and Paramount+ card badges are barely legible at 13 px.
- **Show two states, because they mean different things.** For streaming services, "subscribed" is something the user declares. Netflix, Max and the others don't expose account APIs to third-party apps (verify). "Connected" is a real state only for Jellyfin and Plex. The amber dot on Jellyfin (`eh:201`) means nothing.
- **Show all 11 sources:** nine streaming plus Jellyfin and Plex. The mock has seven streaming tiles, with no Peacock and no Crunchyroll. Crunchyroll is the anime specialist, so the Anime tab has no obvious source.
- **Mirror it in the sidebar's Sources group** with the same states, so "where do I browse Netflix?" has an answer. In the strip, providers become a filter on Home, Movies and Shows.
- **Spacing:** 40 px between rails, 16 px from rail head to row, 16 px card gap, 24 px gutters. The mock uses 26 px between rails, 14 px from rail head to row, and 14 to 16 px between cards. Pick one rhythm and keep it.

### 2.3 Typography: five sizes, one display face, no mono
- **Scale:** 11 px tracked caps (labels), 13 px (captions, meta), 15 px (body and UI), 24 px (section heads), 56 px (display). The Top 10 numerals are the only exception. The home mock uses eight UI sizes between 10.5 and 14 px, in half-pixel steps, plus 21, 56 and 96.
- **Fraunces for section heads and the wordmark only.** Cut the italic amber accent (`eh:92`, `ed:58`). It's the most common premium-template device, and the doc calls serif display "literary" when overused (`doc` 134).
- **One-colour wordmark.** The amber "quee" (`eh:54`) is a template habit.
- **Durations in tabular Inter, not JetBrains Mono** (`ed:93`). Mono reads as developer tooling, which works against "cinematic".
- **Sentence-case rail heads.** Keep the grey one-line subtitles ("pick up where you left off"). They're the best microcopy in the set. Drop "across your services" (§3.6).
- **Bundle the fonts.** The mocks load Google Fonts at runtime. A local-first desktop app shouldn't.

### 2.4 Colour: amber signals, paper acts
- **Primary = warm paper** (the existing `--ink`, `#F7EFE3`) with `#0C0906` text: 17.4:1. Netflix's hero uses a white Play beside a translucent More Info. The primary CTA is the loudest element in every mock, and it's a gradient in all three.
- **Amber only for:** resume progress, the focus ring, the active nav indicator, and the hero wash. Remove it from the logo tile, avatar, eyebrows, live pill, nav counts, score chips, "See all" links, card rings and the side-card button. Everything else moves to warm paper or muted ink.
- **Champagne is premieres-only** (`doc` 93), but the Top 10 numerals use it (`eh:169`). The mock has no premieres. Leave champagne unused until it does.
- **Remove the green "98% match"** (`ed:62`). It's off-palette, and it implies a personal model Marquee doesn't have (§3.6).
- **Lift the muted text.** `#8A7D68` is 4.93:1 on the page, 4.63:1 on panels and 4.40:1 on raised surfaces, so it fails 4.5:1 on raised surfaces. Try `#A39680`: 6.84:1 on the page and 6.42:1 on panels.
- **Keep the browns, but cap their saturation.** The warmth should come from the artwork, not the chrome.

### 2.5 Cards and motion: quiet hover, a small motion budget
- **Art radius 12 px, not 16.** The doc specs 16 for poster cards (`doc` 120), and the mock uses eleven radii: 6, 7, 8, 9, 10, 12, 14, 16, 18, 20 and 24 px. Try 12, which stays on the doc's 12/16/20/24 scale, and compare it with 16 at poster size.
- **Remove the coloured glow on hover** (`eh:130, 137, 159`, and the Top 10 text-shadow at `eh:170`). Hover becomes a 2–4 px lift, an art scale of 1.02, and a shadow whose opacity animates.
- **Stop transitioning `box-shadow`.** Every card and tile does it in all three mocks (`eh:128, 136, 158`). The doc says transform and opacity only (`doc` 234). Shadow transitions repaint every frame. Move the glow to a pseudo-element and fade its opacity.
- **Progress lives inside the art:** a 3 px line along the bottom edge. The mock puts it below the thumbnail (`eh:251`), so it lands near y 920, under the fold. The time chip and the bar must read the same value (§3.6).
- **Motion budget:** hero crossfade 600 ms; a slow hero drift (scale 1.00 → 1.04 over about 14 s, paused when the window is unfocused, off under reduced motion); one shared-element morph from the poster to the detail, about 320 ms, transform only. The morph is the motion that makes it feel like an app.
- **Rails:** where a rail runs off the window, fade the edge over about 40 px and snap to cards. Show chevrons on row hover or focus only. The home mock has five chevron pairs (ten buttons); three sit on the first screen.
- **Glass only where it's an overlay.** `backdrop-filter` belongs on the titlebar and the hero actions. The mock also blurs the provider tiles (`eh:126`), the side card (`eh:64–65`) and the detail panels (`ed:95`). The doc says glass is for overlays only (`doc` 101).
- **Drop the grain** over the whole window (`eh:27`). It's barely visible in the captures, and a full-window blend layer costs compositing work on every scroll frame. If you keep it, put it on the hero only and measure.

## 3. Biggest UX risks (home and detail)

1. **Resume is cut at the fold.** The resume cards start at about y 755. Their thumbnails run to about y 920, so the time chips are cut at 900 and the progress line (about y 920–923) sits entirely below the fold. The provider shelf (y 516–680) and a 452 px framed hero push it down. A tracker's main job is resume.
2. **The primary action is ambiguous and partly unbuildable.** "Watch Now" ignores state. The detail page says Dune is 1 h 12 m in (`ed:159`), yet the hero says "Watch Now" and Continue Watching leaves Dune out. It also ignores destination: four services, no choice. TMDB's watch data is JustWatch-powered. The documented payload has provider names, logos, ids, a display priority and an availability type per country, plus a TMDB link. It has no deep links, no prices and no quality tags. So "Watch Now" can't honestly mean "plays in Marquee" or "opens this title in Netflix". The honest label is "Where to watch". TMDB's docs say to link to its per-title watch URL for the actual deep links. A download icon on a streaming title promises something a third-party app can't deliver; those offline modes live in the services' own apps.
3. **The provider rail is a dead end.** It says "9 connected" (`eh:233`) but shows seven tiles, which fit at about 154 px each. Nine tiles at the 150 px minimum need 1,462 px against 1,160 px available, so `overflow: hidden` (`eh:123`) would clip the last tiles once the count is real. There's no state, no filter, and no "subscribed" versus "connected" distinction (§2.2).
4. **Tracking is nearly absent.** Home has no My List, Up next or new-episode rail. The detail has no "Mark watched" and no rating. Tracking shows up as one fact row, "Tracked: List + History ✓" (`ed:170`), plus invented chapter states (§3.5). The sidebar card "Weekend premiere night" (`eh:203–207`) is a promotion, not tracking, and it has no dismiss control, which the doc asks of promos (`doc` 270). Decide early whether "watched" is manual or synced. Jellyfin and Plex expose watch state; streaming services generally don't.
5. **The detail page mixes up movies, series and anime.** A movie gets a "Your progress" list with "Chapter 1 — Return to Arrakis" and "Chapter 2 — The Emperor Arrives" (`ed:160–161`). Both chapters are invented, and their thumbnails are the Mad Max and Blade Runner 2049 backdrops. The page uses four tabs (`ed:145`), which the doc calls dated (`doc` 62). "More Like This" appears as both a tab and a panel (`ed:175`). Four actions compete: Watch, My List, a heart and a download. The heart's meaning is undefined, and it and My List both save. "Where to watch" sits apart from the Watch button.
6. **Data trust and content.** "98% match" implies personalisation Marquee doesn't have. "#1 TRENDING" and "Top 10 Tonight across your services" imply rankings the mock can't compute. Name the source (for example, "TMDB trending, today") or drop the numerals. "Rent $5.99" and "4K" aren't in the documented provider payload (`ed:151, 153–154`). "★ 8.4" has no source label, though the doc requires one (`doc` 60). The bar and the time chip disagree. Mad Max reads "1h 12m in" and "41 min left", which is 64% watched; its bar shows 44% (`eh:255–256`). John Wick is 47% against a 31% bar (`eh:260–261`). Derive both the bar and the chip from one position value. Content repeats as well: Dune is in the hero, Trending #1 and Top 10 #1; Breaking Bad is in Continue, Trending and Top 10.
7. **Interaction is hover-only and div-only.** Play overlays appear only on hover (`eh:146–147`). Cards, tiles and rails are `div`s with `cursor: pointer`. Icon buttons (‹ › ♡ ⤓) have no labels. No mock shows a focus state. Keyboard, touch and screen-reader users lose the main affordance.
8. **Failure states look broken, and first run isn't designed.** The second Continue card is a flat void in all three home captures, with its chips floating on nothing. Empty, loading, error and zero-services states are missing. Zero services connected is the most likely first impression, and nothing designs it. Metadata also needs a TMDB key. That key must not ship in a public repo.

## 4. Polish checklist for the first implementation

**Highest leverage, do these first:** the title logo, the bleed and drift, the paper primary, the in-art progress line, and the poster-to-detail morph.

**P0: before anything is judged**
1. Resume row fully above the fold at 1440×900 and 1280×800: thumbnail, time chip, progress line and title.
2. Primary CTA states its state and destination: "Resume · 94 min left", "Where to watch", "Open on Max".
3. One position value drives both the bar and the time chip.
4. Cards, tiles and rails are real buttons or links. A visible 2 px focus ring with a 2 px offset everywhere, and a full keyboard path.
5. Designed fallbacks: a missing backdrop shows the title on a tinted field, not a void. A designed zero-services first run.
6. Titlebar: remove the macOS traffic-light dots (`eh:33–34, 181`). Caption buttons stay on the right. The drag region excludes the search field and the caption buttons. The maximise button is a real caption hit target, so Windows 11 snap layouts work.
7. Attribution: the approved TMDB logo in About or Credits, and the notice "This product uses the TMDB API but is not endorsed or certified by TMDB." placed prominently in the app. Add JustWatch attribution for availability data. The mock's footer (`eh:298`) meets neither requirement.
8. No TMDB key in the public repo. The first run asks the user for their own key. That's the first real onboarding moment, so design it.

**P1: the details that create perceived quality**
9. Title logos in the hero; typeset title as fallback only.
10. Bleed the hero. Test the scrim on a pale backdrop and a dark one.
11. Paper primary. Amber only for progress, focus, the active bar and the hero wash.
12. Cards: 12 px art radius, no coloured glow, progress line inside the art. Hover is lift, image scale and an opacity-driven shadow.
13. Rail edge fade (about 40 px), scroll-snap, chevrons on hover or focus only.
14. One section-header component: serif 24 px, sentence case, "See all" in muted text with an arrow.
15. Tabular numerals for times and counts.
16. Shared-element poster-to-detail morph (about 320 ms, transform only).
17. Hero drift, paused when unfocused, off under reduced motion.

**P2: performance and craft**
18. Sizes: `w1280` hero, `w780` card thumbnails, `w342` rail posters, `w500` detail poster, title logos at `w500`, provider marks at `w300`. Never `original` in the UI.
19. Reserve every aspect ratio. Paint a blurhash or low-res placeholder first, so nothing shifts.
20. Bundle the fonts.
21. Check 1 px hairlines (at 8–10% alpha), the Top 10 stroke and any grain at 125% and 150% DPI on a real Windows display.
22. Decide what happens below 1440 wide: the strip scrolls and the sidebar collapses to icons. Don't let rails clip silently. The mocks are fixed at 1440×900 with `overflow: hidden`, so they can't show this.

## 5. The one thing to remove

**The 86 px provider tile shelf on Home** (`eh:233–241`). It's why resume is cut at the fold: the shelf and its heading take about 165 px (y 516–680). Keep the providers. Move them into a 44 px strip and the sidebar's Sources group. The shelf is the most brand-forward thing in the captures, so the strip must be just as legible: monochrome marks, state dots, full colour on hover.

## 6. Where the mock breaks the doc's own rules

| Doc rule | Mock |
|---|---|
| Glass only for overlays (`doc` 101) | Glass on provider tiles, side card and detail panels. The doc specs frosted tiles too (`doc` 116). |
| Transform and opacity only (`doc` 234) | Every card and tile transitions `box-shadow` |
| Tab metaphors are dated (`doc` 62) | Detail uses four tabs |
| Champagne is premieres-only (`doc` 93) | Top 10 numerals use champagne |
| Radii 12/16/20/24 (`doc` 220) | Eleven radii in use |
| Captions ≥4.5:1 (`doc` 237) | Midnight muted 3.95:1; Ember muted 4.40:1 on raised surfaces |
| Carousels read as 2018 (`doc` 35–38) | Ember's hero has chevrons and a 32% progress line; Midnight adds five dots |
| Ratings name their source (`doc` 60) | "★ 8.4" and "98% match" name none |
| Attribution required (TMDB and JustWatch) | Footer says "Metadata by TMDB" (`eh:298`); no TMDB logo, no required notice, no JustWatch attribution |

## 7. Open questions for you

1. **Is Marquee's job to play, or to hand off?** Jellyfin and Plex play in-app; streaming services hand off. That decides the CTA labels and whether the detail needs a Download button at all.
2. **Is "watched" manual or synced?** Jellyfin and Plex can sync it; streaming services mostly can't. The detail UI depends on the answer.
3. **Where do "Top 10" and "Trending" come from?** Name the source, or drop the numerals.
4. **Is a personal match score in scope?** If yes, define it and show the reasons. If no, drop "98% match".

## 8. Compliance and release notes
- **TMDB:** the approved logo goes in About or Credits. The non-endorsement notice must be prominent in the app. Free for non-commercial use with attribution; a commercial product needs a licence from TMDB.
- **JustWatch:** attribution is required for availability data.
- **Brand marks** are trademarks. Check each service's usage guidelines before the GitHub release.
