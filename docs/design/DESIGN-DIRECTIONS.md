# Marquee — Design Directions

Status: research. Visual contract for the Marquee desktop app (working title).
No app implementation. Mockups are static HTML/CSS at 1440×900, no build step —
open them directly in a browser.

## Mockups

| File | Direction | Screen |
|---|---|---|
| `mockups/ember-home.html` | Ember Cinema ★ recommended | Home |
| `mockups/ember-detail.html` | Ember Cinema ★ recommended | Detail (Dune: Part Two) |
| `mockups/midnight-home.html` | Midnight Glass | Home |
| `mockups/aurora-home.html` | Adaptive Aurora | Home |

All mockups share one IA and layout so the directions can be compared
like-for-like: 44px Windows titlebar (traffic, search pill with `Ctrl K`,
avatar, min/max/close) → 232px sidebar → scrollable main column.
Hero (~452px) → service rail → Continue Watching (16:9) → Trending (2:3) →
Top 10 (giant numerals). Posters/backdrops are real TMDB CDN images;
every `<img>` has an `onerror` fallback to a flat surface so a missing
asset never breaks the layout. Service tiles use the TMDB logo URLs from
the brief, rounded 18–20px, frosted, with chevron rail controls.

---

## 1. What feels premium in 2026 (and what is dated)

Synthesized from the current state of Netflix, Apple TV app, Disney+,
Max, Hulu, Prime Video, Plex, Letterboxd, Trakt and JustWatch, plus the
watched.cx reference captures and the Kaminari quality bar.

**Premium now:**

- **One confident hero, not a carousel of equals.** Apple TV and Max both
  converged on a single full-bleed spotlight with a slow zoom/drift, a
  left-weighted scrim, and at most three actions. Auto-advancing carousels
  with seven dots read as 2018.
- **Content-colored atmosphere.** Max and Plex tint scrims, glows and
  ambient washes from the hero artwork. A static chrome color over every
  backdrop feels flat by comparison.
- **Service rails as first-class objects.** JustWatch proved the
  provider strip is the highest-value IA element in an aggregator: logo
  tiles with real brand marks, reachable in one click, filterable. Text
  dropdowns for providers feel dated.
- **Progress you can read at a glance.** Plex/Netflix continue-watching:
  16:9 thumbs, remaining-time chip on the art, thin progress strip,
  provider badge. Percentage labels or bare thumbnails feel unfinished.
- **Top 10 with oversized numerals.** Netflix's giant outlined rank
  numbers are the most-copied pattern in streaming for a reason — they
  turn a poster row into an event. Plain "Popular" grids feel generic.
- **Editorial typography.** 2025–26 premium surfaces pair a distinctive
  display face (serif or tight grotesk) with a neutral UI face. Single
  system-font stacks read as developer placeholders.
- **Glass used sparingly.** Search palettes, player bars, toasts, modal
  sheets — never full-page glass backgrounds. Full-app glassmorphism
  (circa 2021) destroys text contrast over artwork.
- **Tracking is quiet and optimistic.** Letterboxd/Trakt: one-tap
  watched/check-in, diary-style history, no setup wizards, no sync
  ceremony. Ratings shown on one consistent scale with the source named.

**Dated:** autoplay-with-sound heroes, tab metaphors, hamburger menus on
desktop, star ratings with no source, server-setup wizards before first
paint, stacked mobile-first layouts stretched to desktop width, promo
modals and CAPTCHA widgets layered over content on load.

Quality bar inherited from Kaminari's spec: frameless window with real
titlebar drag, 12/16/20/24 radius steps, 1px borders at ~8–10% white,
transform-and-opacity-only animation, four async states per view
(loading/empty/error/offline), reserved aspect ratios with blurhash-first
paint, 2px focus rings, full keyboard map (`Ctrl K`, arrows, `?`).

---

## 2. Direction A — Ember Cinema ★ RECOMMENDED

Warm near-black, amber light, fine film grain, editorial serif accents.
A cinema lobby after the lights go down.

**Palette (tokens):**

```css
--bg: #0C0906;          /* app canvas, warm near-black */
--bg-2: #14100B;
--panel: #171209;      /* cards */
--raised: #1E1710;
--ink: #F7EFE3;        /* warm paper */
--ink-2: #CBBFA9;
--muted: #8A7D68;
--ember: #F5A524;      /* primary */
--ember-2: #FFD08A;   /* highlights, eyebrows */
--ember-deep: #B45309;
--champagne: #E8C47A; /* premieres only */
```

**Type:** Fraunces (600, optical sizing) for display, hero numerals and
rail headings; Inter for UI/body; JetBrains Mono for durations and
timecodes. Display never runs body copy; italic serif reserved for the
hero title accent word.

**Surfaces:** solid warm panels; glass only for overlays (search, toasts,
hero nav). Borders 1px white at 9%. Film grain overlay (`feTurbulence`,
5% alpha, `overlay` blend) over the whole window. Radius 16 cards, 20–24
hero/panels.

**Motion:** card hover 160ms ease-out, lift 4px + inner image 1.03/320ms;
hero crossfade 600ms + slow zoom; button hover 150ms lift 2px; modal
320ms up-12 fade; toast 250ms. Transform/opacity only.

**Hero treatment:** full-bleed backdrop, dual scrim (left 92%→clear,
bottom 90%→clear), ember radial wash bottom-left, eyebrow
`#1 TRENDING` pill + serif 56px title, meta row (score · year · cert ·
runtime · providers), 2-line synopsis, three buttons — amber gradient
Watch Now, glass My List, glass Details. Chevron pair + 3px progress bar.

**Service rail:** frosted tiles (white 10%→3% gradient, 14px blur),
18px radius, logo max 30px, ember under-glow on hover, chevron pair in
the rail header.

**Poster card:** 2:3, radius 16, score chip top-right on scrim,
title 1-line 13px semibold + year/genre caption, 3px ember progress
when continuing, hover lift + 1px ember ring + soft ember shadow.

**Detail page:** 300px banner + scrim into page bg; 196px poster
overlapping by 118px with ember ring; serif 46px title; match score +
quality pill (`4K · HDR · Atmos`); action row (Watch / List / Like /
Download). Tabs (Story · Extras · More Like This · Reviews). Right rail:
Details facts, Top Cast, More Like This. "Where to watch" tiles with the
best option ringed in ember.

**Strengths:** most differentiated from Kaminari's indigo/void identity;
warm + serif is ownable in a sea of blue-black streamers; grain and
ember glow deliver the "wow" at first paint; works over any artwork.
**Risks:** serif display can feel literary rather than cinematic if
overused — contained by using it only for hero/titles/rail heads; amber
on warm bg needs contrast discipline (large/bold only, never small body).

---

## 3. Direction B — Midnight Glass

Cool obsidian, icy blue highlights, sharp glass, bold grotesk. A mission-
control deck for your watchlist.

**Palette:** `--bg #05070D · --panel #0B111D · --ink #F1F6FF ·
--ice #7DD3FC · --ice-2 #38BDF8 · --ice-deep #0284C7`.
**Type:** Space Grotesk 700 uppercase for display/headings; Inter UI.
**Surfaces:** heavier glass — hero info panel is a full-width frosted
sheet (`blur(24px) saturate(1.5)`, 1px ice-tinted border, inner top
highlight). Ambient blue radial glows. Radius 16/20/24.
**Motion:** same timings as Ember but 140ms hovers and snappier 320ms
springs; glow blooms on hover rather than lifts.
**Hero:** backdrop with bottom scrim only; glass sheet docked at the
hero's base carrying eyebrow/title/meta/synopsis + vertical action stack.
Dots top-right.
**Service rail / cards / detail:** same structure, ice ring + blue bloom
on hover; grotesk numerals in Top 10 with ice stroke.
**Strengths:** reads instantly "premium tech"; glass sheet makes text
legible over any backdrop; uppercase grotesk gives strong brand voice.
**Risks:** closest in spirit to Kaminari's cool-dark identity — weakest
differentiation; full-width glass sheets can look frosty/cold and reduce
artwork emotion; blue glow overuse risks a gamer-overlay aesthetic.

---

## 4. Direction C — Adaptive Aurora

Neutral warm-gray shell; the palette is pulled from each title's artwork.
Champagne reserved for premieres. The app feels alive because it changes.

**Palette (shell):** `--bg #121113 · --panel #1C1B1E · --ink #F5F3EE ·
--champagne #E8C47A` + dynamic `--dyn / --dyn-soft / --dyn-deep` sampled
per spotlight (mockup: Dune sand `#E8963F / #F5C98A / #8A4E1B`).
**Type:** Sora 700 for display; Inter UI.
**Surfaces:** neutral solid shell; dynamic accent tints glows, rings,
progress bars, scrims (`color-mix(dyn 13–20%, transparent)`), hero border
and active nav. Sidebar "Aurora" card shows sampled swatches.
**Motion:** same base timings; accent transitions 600ms ease so palette
shifts glide when the hero rotates; everything else identical.
**Hero:** standard scrim + `soft-light` tint wash in `--dyn`; palette
chip row under the synopsis ("sampled from this backdrop").
**Service rail / cards / detail:** structure identical; hover rings and
progress use `--dyn`; champagne appears only on premiere/new badges.
**Strengths:** highest wow-per-session — every hero feels bespoke;
neutral shell never clashes; sampling is a genuine differentiator no
competitor does end-to-end.
**Risks:** hardest to implement well (artwork sampling, contrast guard
rails per accent, fallbacks for monochrome art); dynamic accents can
destroy consistency if unclamped — needs a fixed shell + clamped accent
luminance rules; champagne/dyn relationship must be specced or premieres
lose meaning.

---

## 5. Comparison and recommendation

| | Ember Cinema | Midnight Glass | Aurora |
|---|---|---|---|
| First-paint wow | High (glow + grain) | High (glass sheet) | Highest (living color) |
| Differentiation vs Kaminari | Strong (warm vs indigo) | Weak (cool vs cool) | Strong (dynamic vs static) |
| Implementation risk | Low | Low | Medium (sampling, clamping) |
| Text legibility | High (scrims, solid) | Highest (glass sheet) | Medium (needs guard rails) |
| Fits "cinematic" brief | Exactly | Adjacent | Exactly, but louder |
| Long-term coherence | Easy (static tokens) | Easy | Needs accent governance |

**Recommendation: build Ember Cinema.** It hits the brief's reference
mood directly (frosted tiles on warm ember), is maximally distinct from
Kaminari's indigo/void identity, and is the cheapest to implement
flawlessly — static tokens, no runtime color science. Adopt Aurora's
artwork-tinted ambient wash as a *contained* flourish inside Ember's hero
(the ember wash already does this), and keep full adaptive theming as a
v2 exploration once the token/contrast system is proven.

---

## 6. Shared tokens, typography, components

Recommended base (Ember values; Midnight/Aurora remap the accent set):

- Radii: 12 / 16 / 20 / 24. Borders: 1px white @ 8–10% dark.
- Focus: 2px accent ring + 2px offset, always visible.
- Display: Fraunces 600 (Ember) · Grotesk/Sora 700 (alternates);
  UI: Inter 400/500/600/700; Mono: JetBrains Mono for times.
- PosterCard 2:3 r16, score chip, 1-line title + caption, 3px progress.
- Continue card 16:9 r16, provider badge, remaining-time chip, progress.
- Service tile h86 r18–20, real logo ≤30px, chevron rail controls.
- Top 10: ~92–96px outlined numeral + 112px art.
- Hero: ≤452px, dual scrim, eyebrow pill, ≤3 actions, chevrons + progress.
- Detail: 300px banner, 196px overlapping poster, tabs, right fact rail,
  Where-to-watch tiles with best-option ring.

**Motion timings (all directions):** hover 140–160ms ease-out · image
settle 320ms · hero crossfade 600ms · modal 320ms · toast 250ms ·
scrub 100ms linear · transform/opacity only · `prefers-reduced-motion`
kills drift/zoom/autoplay.

**Accessibility:** body contrast ≥7:1, captions ≥4.5:1; landmarks for
nav/main/dialog; icon buttons labelled; toasts in live regions; player
time polite on pause/seek, silent during play; episodes as options with
selected state; 44px player targets; skip link; focus trap in
palette/modal/player with focus restore; full keyboard map + `?` dialog.

**Performance (adopt Kaminari's bar):** cold start <500ms release;
virtualized rails, 240px thumbs, lazy observer, overscan 4 rows; palette
answers <50ms local / <600ms p95 remote with debounce + abort; play to
first frame <1500ms p95; image disk LRU 512MB/30d TTL; blurhash-first
paint, reserved aspect ratios, no layout shift.

---

## 7. watched.cx critique — and what we do better

Observed from the desktop captures (`watched-desktop`, `watched-home`):

1. **Mobile-first layout stretched to desktop.** A centered phone-width
   column with a floating pill nav wastes a 1440px canvas and buries
   density. → We do desktop-first: fixed sidebar nav, full-width rails,
   content max 1440 with real gutters.
2. **Nav collides with content.** The floating Home/Movies/Shows/Anime
   pill overlaps the service strip, creating visual noise at the most
   important scroll position. → Nav lives in the sidebar; content starts
   clean with the hero.
3. **Service rail is an afterthought.** Small tiles, partially clipped,
   competing with the nav pill. For an aggregator this is the core
   object. → Services get a dedicated chevron rail directly under the
   hero, large frosted tiles, connection state, one-click filtering.
4. **Promo modal + CAPTCHA widget over content.** A gift-card giveaway
   modal and a "verify you are human" box cover the rails on load —
   the worst possible first paint. → No modals on launch, ever. Promos
   (if any) live in a dismissible sidebar card.
5. **Weak hierarchy in rails.** "Top rated / Top shows / Top movies"
   stacks with identical small posters and no clear resume path. →
   Ordered story: Hero → Services → Continue Watching (resume-first,
   remaining time) → Trending → Top 10 event row.
6. **No legible progress or provider context on cards.** → Every
   continue card shows provider badge + remaining time + progress strip;
   posters carry score source chips.

Net: watched.cx has the right IA instincts (services, top lists,
continue) but a mobile-port presentation that undermines them. Marquee
keeps the IA, rebuilds the presentation desktop-first, and wraps it in
an identity (Ember Cinema) that none of the aggregators own.
