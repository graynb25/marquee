<script lang="ts">
  import {
    breakingBadEpisodes,
    providerById,
    titleById,
    titles,
  } from "../data/demo";
  import { backdropUrl, detailPosterUrl, posterUrl, thumbUrl } from "../data/tmdb";
  import {
    formatCount,
    formatEpisodeCode,
    formatRemaining,
    formatRuntime,
    formatYearRange,
    kindLabel,
    positionPercent,
    pluralize,
  } from "../format";
  import { app } from "../state/app.svelte";
  import type { Availability, Episode, ProviderId, Title } from "../types";
  import Artwork from "./Artwork.svelte";
  import AttributionFooter from "./AttributionFooter.svelte";
  import Icon from "./Icon.svelte";
  import ProviderMark from "./ProviderMark.svelte";

  let {
    title,
  }: {
    title: Title;
  } = $props();

  const seriesEpisodes = $derived(
    title.id === "breaking-bad" ? breakingBadEpisodes : [],
  );
  const isSeries = $derived(
    title.seasonCount !== undefined && title.episodeCount !== undefined,
  );
  const seasonCount = $derived(title.seasonCount ?? 1);
  let selectedSeason = $state(5);

  $effect(() => {
    title.id;
    selectedSeason = title.seasonCount ?? 1;
  });

  const episodesForSeason = $derived(
    seriesEpisodes.filter((episode) => episode.season === selectedSeason),
  );
  const totalEpisodes = $derived(title.episodeCount ?? seriesEpisodes.length);
  const watchedCount = $derived(app.watchedCount(title.id));
  const watchedPercent = $derived(
    positionPercent(watchedCount, totalEpisodes),
  );
  const nextEpisode = $derived(
    seriesEpisodes
      .filter((episode) => episode.season === seasonCount)
      .find(
        (episode) =>
          !app.isEpisodeWatched(title.id, episode.season, episode.number),
      ),
  );
  const seasonWatched = $derived(
    app.markedSeasonWatched(title.id, selectedSeason, seriesEpisodes),
  );
  const filmProgress = $derived(app.getProgress(title.id));
  const inList = $derived(app.isInMyList(title.id));

  const primaryLabel = $derived.by(() => {
    if (nextEpisode) {
      return `Next · ${formatEpisodeCode(nextEpisode.season, nextEpisode.number)} ${nextEpisode.title}`;
    }
    return "Where to watch";
  });

  const bestProviderId = $derived.by((): ProviderId | undefined => {
    const subscribedStream = title.availability.find(
      (item) =>
        item.type === "stream" && app.sourceState(item.providerId) !== "none",
    );
    return (
      subscribedStream?.providerId ??
      title.availability.find((item) => item.type === "stream")?.providerId ??
      title.availability[0]?.providerId
    );
  });

  const moreMap: Record<string, string[]> = {
    "breaking-bad": ["the-shawshank-redemption", "fight-club", "the-matrix"],
    "dune-part-two": ["blade-runner-2049", "interstellar", "the-dark-knight"],
    "dune-2021": ["dune-part-two", "blade-runner-2049", "interstellar"],
    severance: ["andor", "the-bear", "arcane"],
    andor: ["severance", "the-matrix", "the-bear"],
    "the-bear": ["severance", "andor", "fight-club"],
    arcane: ["spirited-away", "frieren", "the-matrix"],
  };

  const moreTitles = $derived.by(() => {
    const mapped = moreMap[title.id];
    if (mapped) {
      return mapped.flatMap((id) => {
        const item = titleById(id);
        return item ? [item] : [];
      });
    }
    return titles
      .filter((item) => item.id !== title.id)
      .sort((a, b) => {
        const sharedA = a.genres.filter((genre) => title.genres.includes(genre)).length;
        const sharedB = b.genres.filter((genre) => title.genres.includes(genre)).length;
        return sharedB - sharedA || b.score - a.score;
      })
      .slice(0, 3);
  });

  function scrollToSection(id: string): void {
    const target = document.getElementById(id);
    if (!target) return;
    const reduce = window.matchMedia("(prefers-reduced-motion: reduce)").matches;
    target.scrollIntoView({
      behavior: reduce ? "auto" : "smooth",
      block: "start",
    });
  }

  function availabilityLabel(item: Availability): string {
    if (item.type === "local") return "Local server";
    if (item.type === "rent") return "Rent";
    if (item.type === "buy") return "Buy";
    return app.sourceState(item.providerId) === "subscribed"
      ? "Stream · subscribed"
      : "Stream";
  }

  function isNextEpisode(episode: Episode): boolean {
    return (
      nextEpisode?.season === episode.season &&
      nextEpisode.number === episode.number
    );
  }

  function mediaMeta(): string {
    if (title.kind !== "film" && title.seasonCount !== undefined) {
      return `${seasonCount} ${pluralize(seasonCount, "season", "seasons")} · ${totalEpisodes} episodes`;
    }
    return title.runtimeMin ? formatRuntime(title.runtimeMin) : "Runtime TBA";
  }
</script>

<article class="detail-page">
  <div class="banner">
    <Artwork
      src={title.backdropPath ? backdropUrl(title.backdropPath) : ""}
      alt=""
      title={title.title}
      accent={title.accent}
      loading="eager"
      objectPosition="center 32%"
      showFallbackTitle={false}
    />
    <div class="banner-scrim" aria-hidden="true"></div>
  </div>

  <div class="detail">
    <header class="top">
      <div class="poster">
        <Artwork
          src={detailPosterUrl(title.posterPath)}
          alt={`${title.title} poster`}
          title={title.title}
          accent={title.accent}
          loading="eager"
        />
      </div>

      <div class="title-block">
        <p class="eyebrow">
          {title.network} · {formatYearRange(title.year, title.endYear)} · {title.genres.join(" · ")}
        </p>
        <h1>{title.title}</h1>
        <div class="meta">
          <span class="num">TMDB {title.score.toFixed(1)}</span>
          <span class="sep" aria-hidden="true">·</span>
          <span class="num">{mediaMeta()}</span>
          <span class="pill">{title.certification}</span>
          {#if isSeries && title.avgEpisodeMin}
            <span class="num">{formatRuntime(title.avgEpisodeMin)} / ep</span>
          {:else}
            <span class="kind">{kindLabel(title.kind)}</span>
          {/if}
        </div>

        <div class="actions">
          <button
            class="button-paper"
            onclick={() => scrollToSection(nextEpisode ? "episodes" : "where-to-watch")}
            title={nextEpisode ? "Jump to episodes" : "Jump to sources"}
          >
            <Icon name="play" size={17} />
            <span>{primaryLabel}</span>
          </button>
          <button
            class="button-glass detail-list"
            aria-pressed={inList}
            aria-label={inList ? `Remove ${title.title} from My List` : `Add ${title.title} to My List`}
            title={inList ? "In My List" : "Add to My List"}
            onclick={() => app.toggleMyList(title)}
          >
            <Icon name="bookmark" size={19} />
          </button>
        </div>
      </div>
    </header>

    <div class="cols">
      <div class="left">
        <section aria-labelledby="story-title">
          <h2 class="sec" id="story-title">Story</h2>
          <p class="synopsis">{title.synopsis}</p>
          <div class="credits">
            <div>
              <b>{isSeries ? "Created by" : "Director"}</b>
              <span>{title.creators.join(", ")}</span>
            </div>
            <div>
              <b>Starring</b>
              <span>{title.cast.join(", ")}</span>
            </div>
            <div>
              <b>{isSeries ? "Network" : "Studio"}</b>
              <span>{title.network}</span>
            </div>
          </div>
        </section>

        {#if seriesEpisodes.length > 0}
          <section class="progress-panel" aria-labelledby="progress-title">
            <div class="progress-head">
              <h2 id="progress-title">Your progress</h2>
              <span class="frac num">{watchedCount} of {totalEpisodes} watched</span>
            </div>
            <div
              class="progress-bar"
              role="img"
              aria-label={`${watchedCount} of ${totalEpisodes} episodes watched`}
            >
              <i style:width="{watchedPercent}%"></i>
            </div>
            <div class="progress-actions">
              {#if nextEpisode}
                <button
                  class="button-line"
                  onclick={() => app.toggleEpisode(nextEpisode)}
                >
                  <Icon name="check" size={14} />
                  Mark {formatEpisodeCode(nextEpisode.season, nextEpisode.number)} watched
                </button>
              {/if}
              <button
                class="button-line"
                onclick={() =>
                  app.markSeason(title.id, selectedSeason, seriesEpisodes, !seasonWatched)}
              >
                {seasonWatched ? `Mark season ${selectedSeason} unwatched` : `Mark season ${selectedSeason} watched`}
              </button>
            </div>
            <p class="panel-note">
              Watched state is manual in this demo. Jellyfin and Plex sync
              arrives with the source clients.
            </p>
          </section>
        {:else if filmProgress}
          <section class="progress-panel" aria-labelledby="film-progress-title">
            <div class="progress-head">
              <h2 id="film-progress-title">Your progress</h2>
              <span class="frac num">
                {filmProgress.positionMin} of {filmProgress.totalMin} min
              </span>
            </div>
            <div
              class="progress-bar"
              role="img"
              aria-label={`Watched ${filmProgress.positionMin} of ${filmProgress.totalMin} minutes`}
            >
              <i style:width="{positionPercent(filmProgress.positionMin, filmProgress.totalMin)}%"></i>
            </div>
            <div class="progress-actions">
              {#if filmProgress.positionMin < filmProgress.totalMin}
                <button class="button-line" onclick={() => app.markFilmWatched(title)}>
                  <Icon name="check" size={14} />
                  Mark watched
                </button>
                <button
                  class="button-line"
                  onclick={() => app.setProgress(title.id, 0, filmProgress.totalMin)}
                >
                  Clear progress
                </button>
                <span class="remaining num">
                  {formatRemaining(filmProgress.totalMin - filmProgress.positionMin)}
                </span>
              {:else}
                <button
                  class="button-line"
                  onclick={() => app.setProgress(title.id, 0, filmProgress.totalMin)}
                >
                  Mark unwatched
                </button>
              {/if}
            </div>
          </section>
        {/if}

        {#if isSeries}
          <section id="episodes" class="episodes" aria-labelledby="episodes-title">
            <h2 class="sec" id="episodes-title">Episodes</h2>
            {#if seriesEpisodes.length > 0}
              <p class="sec-sub">
                Season {selectedSeason} · {episodesForSeason.length} episodes ·
                watched state is manual in this demo
              </p>
              <div class="seasons" role="group" aria-label="Season">
                {#each Array.from({ length: seasonCount }, (_, index) => index + 1) as season}
                  <button
                    aria-pressed={selectedSeason === season}
                    onclick={() => {
                      selectedSeason = season;
                    }}
                  >
                    S{season}
                  </button>
                {/each}
              </div>
              <div class="episode-list">
                {#each episodesForSeason as episode (episode.number)}
                  {@const watched = app.isEpisodeWatched(title.id, episode.season, episode.number)}
                  {@const isNext = isNextEpisode(episode)}
                  <div class="episode" class:next={isNext}>
                    <span class="still">
                      <Artwork
                        src={title.backdropPath ? thumbUrl(title.backdropPath) : ""}
                        alt=""
                        title={episode.title}
                        accent={title.accent}
                        objectPosition="center 42%"
                      />
                      <span class="ep-code num">
                        {formatEpisodeCode(episode.season, episode.number)}
                      </span>
                      {#if isNext}
                        <span class="up-next">UP NEXT</span>
                      {/if}
                    </span>
                    <span class="ep-copy">
                      <span class="ep-title">{episode.title}</span>
                      <span class="ep-meta num">
                        {#if episode.airDate}{episode.airDate}{:else}Season {episode.season}{/if}
                        {#if episode.runtimeMin} · {formatRuntime(episode.runtimeMin)}{/if}
                      </span>
                      <span class="ep-state" class:watched>
                        {#if watched}
                          <Icon name="check" size={12} />
                          Watched
                        {:else}
                          <span class="dot" aria-hidden="true"></span>
                          Unwatched
                        {/if}
                      </span>
                    </span>
                    <button
                      class="watch-toggle"
                      aria-pressed={watched}
                      aria-label={watched
                        ? `Mark ${formatEpisodeCode(episode.season, episode.number)} ${episode.title} unwatched`
                        : `Mark ${formatEpisodeCode(episode.season, episode.number)} ${episode.title} watched`}
                      onclick={() => app.toggleEpisode(episode)}
                    >
                      <Icon name={watched ? "check" : "plus"} size={14} />
                      <span>{watched ? "Watched" : "Mark watched"}</span>
                    </button>
                  </div>
                {/each}
              </div>
            {:else}
              <p class="sec-sub">Season and episode metadata for this title.</p>
              <div class="episode-empty">
                <span class="empty-icon"><Icon name="info" size={20} /></span>
                <div>
                  <h3>Episode list is not indexed in this demo</h3>
                  <p>
                    Breaking Bad is the full series example. The layout supports
                    season tabs, watched state and manual marking for any series
                    once the catalogue index arrives.
                  </p>
                </div>
              </div>
            {/if}
          </section>
        {/if}

        <section id="where-to-watch" class="watch" aria-labelledby="watch-title">
          <h2 class="sec" id="watch-title">Where to watch</h2>
          <p class="sec-sub">
            Availability by JustWatch · types only, no prices or quality tags
          </p>
          {#if title.availability.length > 0}
            <div class="watch-row">
              {#each title.availability as item}
                {@const provider = providerById(item.providerId)}
                <div class="watch-tile" class:best={item.providerId === bestProviderId}>
                  <span class="watch-box">
                    <ProviderMark provider={provider} height={24} />
                  </span>
                  <span class="watch-label">
                    <b>{availabilityLabel(item).split(" · ")[0]}</b>
                    {#if availabilityLabel(item).includes(" · ")}
                      <span>· {availabilityLabel(item).split(" · ")[1]}</span>
                    {/if}
                  </span>
                </div>
              {/each}
            </div>
          {:else}
            <div class="episode-empty">
              <span class="empty-icon"><Icon name="info" size={20} /></span>
              <div>
                <h3>No availability in this demo region</h3>
                <p>Switch region in Settings when the TMDB client is wired.</p>
              </div>
            </div>
          {/if}
        </section>
      </div>

      <aside class="right" aria-label="Title facts">
        <section class="fact-panel">
          <h2>Details</h2>
          <div class="fact"><span>Status</span><span>{title.status}</span></div>
          <div class="fact">
            <span>{isSeries ? "Seasons" : "Runtime"}</span>
            <span class="num">
              {#if isSeries}
                {seasonCount} · {totalEpisodes} episodes
              {:else}
                {title.runtimeMin ? formatRuntime(title.runtimeMin) : "TBA"}
              {/if}
            </span>
          </div>
          <div class="fact"><span>Genres</span><span>{title.genres.join(" · ")}</span></div>
          <div class="fact">
            <span>TMDB</span>
            <span class="num">{title.score.toFixed(1)} · {formatCount(title.votes)} votes</span>
          </div>
          <div class="fact">
            <span>Tracking</span>
            <span>{inList ? "My List" : "Not in My List"}{#if seriesEpisodes.length > 0} · {watchedCount}/{totalEpisodes}{/if}</span>
          </div>
        </section>

        <section class="fact-panel">
          <h2>More like this</h2>
          <div class="more-row">
            {#each moreTitles as item (item.id)}
              <a class="more-card" href={`#/detail/${item.id}`}>
                <span class="more-art">
                  <Artwork
                    src={posterUrl(item.posterPath)}
                    alt={`${item.title} poster`}
                    title={item.title}
                    accent={item.accent}
                  />
                </span>
                <span class="more-name">{item.title}</span>
              </a>
            {/each}
          </div>
        </section>
      </aside>
    </div>

    <AttributionFooter flush />
  </div>
</article>

<style>
  .detail-page {
    --fallback-size: 56px;
  }

  .banner {
    position: relative;
    height: 300px;
    overflow: hidden;
    background: var(--raised);
  }

  .banner-scrim {
    position: absolute;
    inset: 0;
    background:
      linear-gradient(0deg, var(--bg) 2%, rgb(12 9 6 / 0.55) 45%, rgb(12 9 6 / 0.18) 100%),
      linear-gradient(90deg, rgb(8 5 2 / 0.35), transparent 60%);
  }

  .detail {
    position: relative;
    z-index: 2;
    margin-top: -118px;
    padding: 0 24px;
  }

  .top {
    display: flex;
    gap: 26px;
    align-items: flex-end;
  }

  .poster {
    flex: none;
    width: 196px;
    aspect-ratio: 2 / 3;
    overflow: hidden;
    border: 1px solid var(--line-strong);
    border-radius: var(--radius-art);
    background: linear-gradient(160deg, #3a2b14, #1e1710);
    --fallback-size: 18px;
  }

  .title-block {
    flex: 1;
    min-width: 0;
    padding-bottom: 4px;
  }

  .eyebrow {
    color: var(--ink-2);
    text-transform: uppercase;
  }

  h1 {
    margin: 8px 0;
    font-family: var(--font-display);
    font-size: 56px;
    font-weight: 600;
    line-height: 1.02;
    letter-spacing: 0.005em;
    text-wrap: balance;
  }

  .meta {
    display: flex;
    flex-wrap: wrap;
    align-items: center;
    gap: 9px;
    color: var(--ink-2);
    font-size: 13px;
  }

  .sep {
    color: var(--muted);
  }

  .pill {
    padding: 1px 6px;
    border: 1px solid var(--line-strong);
    border-radius: 5px;
    font-size: 11px;
    font-weight: 600;
  }

  .kind {
    color: var(--muted);
  }

  .actions {
    display: flex;
    gap: 12px;
    align-items: center;
    margin-top: 16px;
  }

  .detail-list[aria-pressed="true"] {
    border-color: var(--ink-2);
    background: rgb(247 239 227 / 0.14);
  }

  .detail-list[aria-pressed="true"] :global(svg path) {
    fill: currentColor;
  }

  .cols {
    display: flex;
    gap: 28px;
    align-items: flex-start;
    margin-top: 26px;
  }

  .left {
    flex: 1;
    min-width: 0;
  }

  .sec {
    margin: 26px 0 4px;
    font-family: var(--font-display);
    font-size: 24px;
    font-weight: 600;
    line-height: 1.2;
  }

  .sec-sub {
    margin-bottom: 14px;
    color: var(--muted);
    font-size: 13px;
  }

  .synopsis {
    max-width: 640px;
    color: var(--ink-2);
    font-size: 15px;
    line-height: 1.65;
  }

  .credits {
    display: flex;
    flex-wrap: wrap;
    gap: 22px 28px;
    margin-top: 14px;
    color: var(--muted);
    font-size: 13px;
  }

  .credits b {
    display: block;
    margin-bottom: 2px;
    color: var(--ink-2);
    font-weight: 600;
  }

  .progress-panel {
    margin-top: 18px;
    padding: 16px 18px;
    border: 1px solid var(--line);
    border-radius: var(--radius-panel);
    background: var(--panel);
  }

  .progress-head {
    display: flex;
    align-items: baseline;
    gap: 12px;
  }

  .progress-head h2 {
    font-size: 15px;
    font-weight: 600;
  }

  .frac {
    margin-left: auto;
    color: var(--muted);
    font-size: 13px;
  }

  .progress-bar {
    height: 3px;
    margin: 12px 0 4px;
    overflow: hidden;
    border-radius: 3px;
    background: rgb(247 239 227 / 0.14);
  }

  .progress-bar i {
    display: block;
    height: 100%;
    border-radius: 3px;
    background: var(--ember);
  }

  .progress-actions {
    display: flex;
    flex-wrap: wrap;
    gap: 10px;
    align-items: center;
    margin-top: 12px;
  }

  .remaining {
    margin-left: auto;
    color: var(--ink-2);
    font-size: 13px;
  }

  .panel-note {
    margin-top: 10px;
    color: var(--muted);
    font-size: 13px;
  }

  .episodes,
  .watch {
    scroll-margin-top: 64px;
  }

  .seasons {
    display: flex;
    gap: 8px;
    margin-bottom: 6px;
  }

  .seasons button {
    padding: 6px 14px;
    border: 1px solid var(--line);
    border-radius: 8px;
    color: var(--muted);
    font-size: 13px;
    font-weight: 600;
    transition:
      border-color 150ms ease-out,
      color 150ms ease-out;
  }

  .seasons button:hover,
  .seasons button[aria-pressed="true"] {
    border-color: var(--ink-2);
    color: var(--ink);
  }

  .episode-list {
    display: flex;
    flex-direction: column;
    gap: 2px;
  }

  .episode {
    display: flex;
    gap: 14px;
    align-items: center;
    padding: 10px;
    border: 1px solid transparent;
    border-radius: 12px;
  }

  .episode:hover {
    border-color: var(--line);
    background: rgb(247 239 227 / 0.035);
  }

  .episode.next {
    border-color: var(--line-strong);
    background: rgb(247 239 227 / 0.045);
  }

  .still {
    position: relative;
    flex: none;
    width: 150px;
    aspect-ratio: 16 / 9;
    overflow: hidden;
    border-radius: var(--radius-art);
    background: linear-gradient(135deg, #3a2b14, #1e1710);
    --fallback-size: 13px;
  }

  .ep-code {
    position: absolute;
    bottom: 5px;
    left: 6px;
    padding: 2px 7px;
    border-radius: 6px;
    background: rgb(8 5 2 / 0.78);
    color: var(--ink);
    font-size: 11px;
    font-weight: 600;
    letter-spacing: 0.06em;
  }

  .up-next {
    position: absolute;
    top: 6px;
    left: 6px;
    padding: 2px 6px;
    border-radius: 5px;
    background: var(--ink);
    color: var(--bg);
    font-size: 11px;
    font-weight: 700;
    letter-spacing: 0.08em;
  }

  .ep-copy {
    display: flex;
    flex: 1;
    flex-direction: column;
    min-width: 0;
  }

  .ep-title {
    overflow: hidden;
    color: var(--ink);
    font-size: 15px;
    font-weight: 600;
    text-overflow: ellipsis;
    white-space: nowrap;
  }

  .ep-meta {
    margin-top: 3px;
    color: var(--muted);
    font-size: 13px;
  }

  .ep-state {
    display: inline-flex;
    align-items: center;
    gap: 4px;
    margin-top: 4px;
    color: var(--muted);
    font-size: 13px;
  }

  .ep-state.watched {
    color: var(--ink-2);
  }

  .dot {
    width: 6px;
    height: 6px;
    border-radius: 50%;
    background: var(--muted);
  }

  .watch-toggle {
    display: inline-flex;
    flex: none;
    align-items: center;
    gap: 5px;
    padding: 6px 10px;
    border: 1px solid transparent;
    border-radius: 8px;
    color: var(--muted);
    font-size: 13px;
    font-weight: 600;
    transition:
      border-color 150ms ease-out,
      color 150ms ease-out;
  }

  .watch-toggle:hover,
  .watch-toggle[aria-pressed="true"] {
    border-color: var(--line-strong);
    color: var(--ink);
  }

  .episode-empty {
    display: flex;
    gap: 14px;
    padding: 18px;
    border: 1px solid var(--line);
    border-radius: var(--radius-panel);
    background: var(--panel);
  }

  .empty-icon {
    display: grid;
    flex: none;
    place-items: center;
    width: 42px;
    height: 42px;
    border: 1px solid var(--line-strong);
    border-radius: 50%;
    color: var(--ink-2);
  }

  .episode-empty h3 {
    font-size: 15px;
    font-weight: 600;
  }

  .episode-empty p {
    max-width: 540px;
    margin-top: 3px;
    color: var(--muted);
    font-size: 13px;
    line-height: 1.55;
  }

  .watch-row {
    display: flex;
    flex-wrap: wrap;
    gap: 10px;
  }

  .watch-tile {
    width: 124px;
  }

  .watch-box {
    display: flex;
    align-items: center;
    justify-content: center;
    height: 64px;
    padding: 0 8px;
    border: 1px solid var(--line);
    border-radius: 10px;
    background: var(--panel);
    --provider-filter: none;
    --provider-opacity: 1;
    --provider-label: var(--ink-2);
  }

  .watch-tile.best .watch-box {
    border-color: var(--ink-2);
  }

  .watch-label {
    display: block;
    margin-top: 6px;
    color: var(--muted);
    font-size: 13px;
  }

  .watch-label b {
    color: var(--ink-2);
    font-weight: 600;
  }

  .right {
    flex: none;
    width: 300px;
  }

  .fact-panel {
    margin-bottom: 16px;
    padding: 16px 18px;
    border: 1px solid var(--line);
    border-radius: var(--radius-panel);
    background: var(--panel);
  }

  .fact-panel h2 {
    margin-bottom: 10px;
    color: var(--muted);
    font-family: var(--font-ui);
    font-size: 11px;
    font-weight: 700;
    letter-spacing: 0.14em;
  }

  .fact {
    display: flex;
    justify-content: space-between;
    gap: 14px;
    padding: 7px 0;
    border-bottom: 1px solid var(--line);
    font-size: 13px;
  }

  .fact:last-child {
    border-bottom: 0;
  }

  .fact span:first-child {
    color: var(--muted);
  }

  .fact span:last-child {
    text-align: right;
  }

  .more-row {
    display: flex;
    gap: 12px;
  }

  .more-card {
    flex: none;
    width: 80px;
  }

  .more-art {
    display: block;
    aspect-ratio: 2 / 3;
    overflow: hidden;
    border-radius: var(--radius-art);
    background: linear-gradient(160deg, #3a2b14, #1e1710);
    --fallback-size: 12px;
    --art-scale: 1;
    transition: transform 150ms ease-out;
  }

  .more-card:hover .more-art,
  .more-card:focus-visible .more-art {
    transform: translateY(-2px);
    --art-scale: 1.02;
  }

  .more-name {
    display: block;
    margin-top: 6px;
    overflow: hidden;
    color: var(--ink-2);
    font-size: 13px;
    text-overflow: ellipsis;
    white-space: nowrap;
  }

  @media (max-width: 1240px) {
    .right {
      width: 260px;
    }

    .watch-tile {
      width: 112px;
    }

    h1 {
      font-size: 48px;
    }
  }
</style>
