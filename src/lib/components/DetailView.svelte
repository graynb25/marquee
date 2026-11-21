<script lang="ts">
  import {
    describeApiError,
    seasonDetail,
    toCatalogueProvider,
    type ApiEpisode,
    type CatalogueDetail,
  } from "../api";
  import { providerById } from "../data/demo";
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
  import type { AvailabilityType, Episode, Provider, ProviderId } from "../types";
  import Artwork from "./Artwork.svelte";
  import AttributionFooter from "./AttributionFooter.svelte";
  import DataNotice from "./DataNotice.svelte";
  import Icon from "./Icon.svelte";
  import ProviderMark from "./ProviderMark.svelte";

  let {
    detail,
  }: {
    detail: CatalogueDetail;
  } = $props();

  interface WatchItem {
    provider: Provider;
    type: AvailabilityType;
  }

  const isSeries = $derived(
    detail.kind !== "film" &&
      (detail.seasonCount !== undefined || detail.seasons.length > 0),
  );
  const seasonNumbers = $derived.by(() => {
    const numbered = detail.seasons
      .filter((season) => season.seasonNumber > 0)
      .map((season) => season.seasonNumber);
    if (numbered.length > 0) return numbered;
    const count = detail.seasonCount ?? 1;
    return Array.from({ length: count }, (_, index) => index + 1);
  });
  const seasonCount = $derived(seasonNumbers.length);
  let selectedSeason = $state(0);

  let episodes = $state<Episode[]>([]);
  let episodeStatus = $state<"idle" | "loading" | "ready" | "error">("idle");
  let episodeError = $state("");
  let loadedSeason = $state<number | null>(null);
  let failedSeason = $state<number | null>(null);
  let episodeSeq = 0;

  $effect(() => {
    const next =
      detail.nextUp?.season ??
      seasonNumbers[seasonNumbers.length - 1] ??
      1;
    selectedSeason = next;
  });

  $effect(() => {
    if (!isSeries) return;
    const season = selectedSeason;
    if (season <= 0) return;
    if (loadedSeason === season || episodeStatus === "loading") return;
    if (failedSeason === season) return;
    void loadSeason(season);
  });

  const episodesForSeason = $derived(
    episodes.filter((episode) => episode.season === selectedSeason),
  );
  const totalEpisodes = $derived.by(() => {
    if (detail.episodeCount !== undefined) return detail.episodeCount;
    const counted = detail.seasons.reduce(
      (total, season) => total + season.episodeCount,
      0,
    );
    return counted > 0 ? counted : episodes.length;
  });
  const watchedCount = $derived(app.watchedCount(detail.id));
  const watchedPercent = $derived(
    positionPercent(watchedCount, totalEpisodes),
  );
  const nextEpisode = $derived.by(() => {
    if (!isSeries) return undefined;
    if (detail.nextUp && detail.nextUp.season === selectedSeason) {
      const highlighted = episodesForSeason.find(
        (episode) => episode.number === detail.nextUp?.episode,
      );
      if (highlighted) return highlighted;
    }
    return episodesForSeason.find(
      (episode) =>
        !app.isEpisodeWatched(detail.id, episode.season, episode.number),
    );
  });
  const seasonWatched = $derived(
    app.markedSeasonWatched(detail.id, selectedSeason, episodesForSeason),
  );
  const filmProgress = $derived.by(() => {
    if (isSeries) return undefined;
    const local = app.getProgress(detail.id);
    if (local) return local;
    const summary = detail.progress ?? detail.library?.progress;
    if (summary && summary.durationSec > 0) {
      return {
        positionMin: Math.round(summary.positionSec / 60),
        totalMin: Math.round(summary.durationSec / 60),
      };
    }
    return undefined;
  });
  const inList = $derived(app.isInMyList(detail.id));

  const primaryLabel = $derived.by(() => {
    if (nextEpisode) {
      return `Next · ${formatEpisodeCode(nextEpisode.season, nextEpisode.number)} ${nextEpisode.title}`;
    }
    return "Where to watch";
  });

  const watchItems = $derived.by((): WatchItem[] => {
    const items: WatchItem[] = [];
    const seen = new Set<string>();
    for (const offer of detail.offers) {
      const provider = toCatalogueProvider(offer.provider);
      if (!provider) continue;
      const type: AvailabilityType =
        offer.monetization === "rent"
          ? "rent"
          : offer.monetization === "buy"
            ? "buy"
            : "stream";
      const key = `${provider.id}:${type}`;
      if (seen.has(key)) continue;
      seen.add(key);
      items.push({ provider, type });
    }
    if (items.length === 0) {
      for (const item of detail.availability) {
        const provider = providerById(item.providerId);
        const key = `${provider.id}:${item.type}`;
        if (seen.has(key)) continue;
        seen.add(key);
        items.push({ provider, type: item.type });
      }
    }
    return items;
  });

  const bestProviderId = $derived.by((): ProviderId | undefined => {
    const subscribedStream = watchItems.find(
      (item) =>
        item.type === "stream" && app.sourceState(item.provider.id) !== "none",
    );
    return (
      subscribedStream?.provider.id ??
      watchItems.find((item) => item.type === "stream")?.provider.id ??
      watchItems[0]?.provider.id
    );
  });

  const moreTitles = $derived(detail.recommendations);
  const creators = $derived(
    detail.creators.length > 0
      ? detail.creators
      : detail.credits
          .filter((credit) => {
            const role = credit.role.toLowerCase();
            return role.includes("creator") || role.includes("director");
          })
          .map((credit) => credit.name),
  );
  const cast = $derived(
    detail.cast.length > 0
      ? detail.cast
      : detail.credits
          .filter((credit) => credit.role === "Actor")
          .map((credit) => credit.name),
  );
  const externalLabel = $derived(
    detail.externalIds
      .filter((external) => external.primary || external.source === "imdb")
      .map((external) => `${external.source.toUpperCase()} ${external.id}`)
      .join(" · "),
  );
  const trailer = $derived(
    detail.videos.find(
      (video) =>
        video.site === "YouTube" &&
        video.official &&
        (video.type === "Trailer" || video.type === "Teaser"),
    ) ?? detail.videos.find((video) => video.site === "YouTube"),
  );

  async function loadSeason(season: number): Promise<void> {
    const current = ++episodeSeq;
    episodeStatus = "loading";
    episodeError = "";
    episodes = [];
    try {
      const payload = await seasonDetail({
        titleId: detail.id,
        season,
      });
      if (current !== episodeSeq) return;
      const mapped: Episode[] = payload.episodes.map((episode: ApiEpisode) => ({
        id: episode.id,
        titleId: episode.titleId,
        season: episode.season,
        number: episode.number,
        title: episode.name,
        airDate: episode.airDate ?? undefined,
        runtimeMin: episode.runtimeMin ?? undefined,
        stillPath: episode.stillPath ?? undefined,
        watched: episode.watched,
      }));
      episodes = mapped;
      loadedSeason = season;
      failedSeason = null;
      episodeStatus = "ready";
      app.syncEpisodeWatchState(detail.id, season, mapped);
    } catch (error) {
      if (current !== episodeSeq) return;
      episodeError = describeApiError(error);
      failedSeason = season;
      episodeStatus = "error";
    }
  }

  function retrySeason(): void {
    failedSeason = null;
    void loadSeason(selectedSeason);
  }

  function scrollToSection(id: string): void {
    const target = document.getElementById(id);
    if (!target) return;
    const reduce = window.matchMedia("(prefers-reduced-motion: reduce)").matches;
    target.scrollIntoView({
      behavior: reduce ? "auto" : "smooth",
      block: "start",
    });
  }

  function availabilityLabel(item: WatchItem): string {
    if (item.type === "local") return "Local server";
    if (item.type === "rent") return "Rent";
    if (item.type === "buy") return "Buy";
    return app.sourceState(item.provider.id) === "subscribed"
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
    if (isSeries) {
      return `${seasonCount} ${pluralize(seasonCount, "season", "seasons")} · ${totalEpisodes} episodes`;
    }
    return detail.runtimeMin ? formatRuntime(detail.runtimeMin) : "Runtime TBA";
  }

  function episodeStill(episode: Episode): string {
    if (episode.stillPath) return thumbUrl(episode.stillPath);
    return detail.backdropPath ? thumbUrl(detail.backdropPath) : "";
  }
</script>

<article class="detail-page">
  <div class="banner">
    <Artwork
      src={detail.backdropPath ? backdropUrl(detail.backdropPath) : ""}
      alt=""
      title={detail.title}
      accent={detail.accent}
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
          src={detailPosterUrl(detail.posterPath)}
          alt={`${detail.title} poster`}
          title={detail.title}
          accent={detail.accent}
          loading="eager"
        />
      </div>

      <div class="title-block">
        <p class="eyebrow">
          {detail.network || "Independent"} · {formatYearRange(detail.year, detail.endYear)} · {detail.genres.join(" · ")}
        </p>
        <h1>{detail.title}</h1>
        {#if detail.tagline}
          <p class="tagline">{detail.tagline}</p>
        {/if}
        <div class="meta">
          <span class="num">TMDB {detail.score.toFixed(1)}</span>
          <span class="sep" aria-hidden="true">·</span>
          <span class="num">{mediaMeta()}</span>
          {#if detail.certification}
            <span class="pill">{detail.certification}</span>
          {/if}
          {#if isSeries && detail.avgEpisodeMin}
            <span class="num">{formatRuntime(detail.avgEpisodeMin)} / ep</span>
          {:else}
            <span class="kind">{kindLabel(detail.kind)}</span>
          {/if}
          {#if detail.stale}
            <span class="stale">Stale cache</span>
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
            aria-label={inList ? `Remove ${detail.title} from My List` : `Add ${detail.title} to My List`}
            title={inList ? "In My List" : "Add to My List"}
            onclick={() => void app.toggleMyList(detail)}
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
          <p class="synopsis">{detail.synopsis}</p>
          <div class="credits">
            <div>
              <b>{isSeries ? "Created by" : "Director"}</b>
              <span>{creators.join(", ") || "Not listed"}</span>
            </div>
            <div>
              <b>Starring</b>
              <span>{cast.join(", ") || "Not listed"}</span>
            </div>
            <div>
              <b>{isSeries ? "Network" : "Studio"}</b>
              <span>{detail.network || "Not listed"}</span>
            </div>
          </div>
        </section>

        {#if isSeries}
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
              {#if episodesForSeason.length > 0}
                <button
                  class="button-line"
                  onclick={() =>
                    app.markSeason(detail.id, selectedSeason, episodesForSeason, !seasonWatched)}
                >
                  {seasonWatched ? `Mark season ${selectedSeason} unwatched` : `Mark season ${selectedSeason} watched`}
                </button>
              {/if}
            </div>
            <p class="panel-note">
              {detail.demo
                ? "Watched state is kept by this demo session."
                : "Watched state is saved on this device."}
              Jellyfin and Plex sync arrives with the source clients.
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
                <button class="button-line" onclick={() => app.markFilmWatched(detail)}>
                  <Icon name="check" size={14} />
                  Mark watched
                </button>
                <button
                  class="button-line"
                  onclick={() => app.setProgress(detail.id, 0, filmProgress.totalMin)}
                >
                  Clear progress
                </button>
                <span class="remaining num">
                  {formatRemaining(filmProgress.totalMin - filmProgress.positionMin)}
                </span>
              {:else}
                <button
                  class="button-line"
                  onclick={() => app.setProgress(detail.id, 0, filmProgress.totalMin)}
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
            {#if episodeStatus === "loading"}
              <p class="sec-sub" role="status">
                Loading season {selectedSeason} episodes...
              </p>
            {:else if episodeStatus === "error"}
              <p class="sec-sub">Season {selectedSeason} could not load.</p>
            {:else if episodesForSeason.length > 0}
              <p class="sec-sub">
                Season {selectedSeason} · {episodesForSeason.length} episodes ·
                {detail.demo ? "watched state is kept by this demo" : "watched state is saved locally"}
              </p>
            {:else}
              <p class="sec-sub">Season {selectedSeason} episodes.</p>
            {/if}

            <div class="seasons" role="group" aria-label="Season">
              {#each seasonNumbers as season (season)}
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

            {#if episodeStatus === "error"}
              <DataNotice
                title="Episodes could not load"
                body={episodeError}
                actionLabel="Try again"
                onAction={retrySeason}
              />
            {:else if episodeStatus === "loading"}
              <div class="episode-loading" role="status">
                <span class="episode-skeleton"></span>
                <span class="episode-skeleton"></span>
                <span class="episode-skeleton"></span>
              </div>
            {:else if episodesForSeason.length > 0}
              <div class="episode-list">
                {#each episodesForSeason as episode (episode.number)}
                  {@const watched = app.isEpisodeWatched(detail.id, episode.season, episode.number)}
                  {@const isNext = isNextEpisode(episode)}
                  <div class="episode" class:next={isNext}>
                    <span class="still">
                      <Artwork
                        src={episodeStill(episode)}
                        alt=""
                        title={episode.title}
                        accent={detail.accent}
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
              <div class="episode-empty">
                <span class="empty-icon"><Icon name="info" size={20} /></span>
                <div>
                  <h3>No episodes for this season</h3>
                  <p>
                    {detail.demo
                      ? "This demo title has no episode index. Breaking Bad is the full series example."
                      : "TMDB has no episode list for this season yet."}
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
          {#if watchItems.length > 0}
            <div class="watch-row">
              {#each watchItems as item (item.provider.id + item.type)}
                <div class="watch-tile" class:best={item.provider.id === bestProviderId}>
                  <span class="watch-box">
                    <ProviderMark provider={item.provider} height={24} />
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
                <h3>No availability in this region</h3>
                <p>Switch region in Settings to check another country.</p>
              </div>
            </div>
          {/if}
        </section>
      </div>

      <aside class="right" aria-label="Title facts">
        <section class="fact-panel">
          <h2>Details</h2>
          <div class="fact"><span>Status</span><span>{detail.status || "Unknown"}</span></div>
          <div class="fact">
            <span>{isSeries ? "Seasons" : "Runtime"}</span>
            <span class="num">
              {#if isSeries}
                {seasonCount} · {totalEpisodes} episodes
              {:else}
                {detail.runtimeMin ? formatRuntime(detail.runtimeMin) : "TBA"}
              {/if}
            </span>
          </div>
          <div class="fact"><span>Genres</span><span>{detail.genres.join(" · ") || "Not listed"}</span></div>
          <div class="fact">
            <span>TMDB</span>
            <span class="num">{detail.score.toFixed(1)} · {formatCount(detail.votes)} votes</span>
          </div>
          {#if externalLabel}
            <div class="fact"><span>External ids</span><span>{externalLabel}</span></div>
          {/if}
          {#if trailer}
            <div class="fact"><span>Trailer</span><span>{trailer.name}</span></div>
          {/if}
          <div class="fact">
            <span>Tracking</span>
            <span>{inList ? "My List" : "Not in My List"}{#if isSeries} · {watchedCount}/{totalEpisodes}{/if}</span>
          </div>
        </section>

        <section class="fact-panel">
          <h2>More like this</h2>
          {#if moreTitles.length > 0}
            <div class="more-row">
              {#each moreTitles as item (item.id)}
                <a class="more-card" href={`#/detail/${encodeURIComponent(item.id)}`}>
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
          {:else}
            <p class="more-empty">No recommendations yet.</p>
          {/if}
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

  .tagline {
    max-width: 620px;
    margin-bottom: 8px;
    color: var(--ink-2);
    font-size: 15px;
    font-style: italic;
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

  .stale {
    padding: 2px 8px;
    border: 1px solid var(--line-strong);
    border-radius: 20px;
    color: var(--muted);
    font-size: 11px;
    font-weight: 700;
    letter-spacing: 0.06em;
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

  .episode-loading {
    display: flex;
    flex-direction: column;
    gap: 8px;
    margin-top: 8px;
  }

  .episode-skeleton {
    display: block;
    height: 64px;
    border: 1px solid var(--line);
    border-radius: 12px;
    background: var(--panel);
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

  .more-empty {
    color: var(--muted);
    font-size: 13px;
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
