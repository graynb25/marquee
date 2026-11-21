<script lang="ts">
  import { onMount } from "svelte";
  import { catalogue } from "../data/catalogue.svelte";
  import {
    episodeKey,
    providerById,
    resumeSeeds,
    titleById,
    topTenIds,
    trendingIds,
    upNextSeeds,
  } from "../data/demo";
  import { positionPercent } from "../format";
  import { router } from "../router.svelte";
  import { app } from "../state/app.svelte";
  import type { PlaybackProgress, ResumeSeed, Title } from "../types";
  import AttributionFooter from "./AttributionFooter.svelte";
  import FirstRun from "./FirstRun.svelte";
  import Hero from "./Hero.svelte";
  import InlineEmpty from "./InlineEmpty.svelte";
  import PosterCard from "./PosterCard.svelte";
  import Rail from "./Rail.svelte";
  import ResumeCard from "./ResumeCard.svelte";
  import ServiceStrip from "./ServiceStrip.svelte";
  import SkeletonRail from "./SkeletonRail.svelte";
  import TopTenCard from "./TopTenCard.svelte";
  import UpNextCard from "./UpNextCard.svelte";

  onMount(() => {
    catalogue.load();
  });

  interface ResumeEntry {
    seed: ResumeSeed;
    title: Title;
    progress: PlaybackProgress;
  }

  const ready = $derived(catalogue.status === "ready");
  const sourceName = $derived(
    app.activeSource === "all" ? undefined : providerById(app.activeSource).name,
  );
  const availableTitles = $derived(
    catalogue.titles.filter((title) => app.matchesSource(title, app.activeSource)),
  );

  const heroTitle = $derived.by(() => {
    const pool =
      catalogue.titles.length > 0
        ? availableTitles
        : // Paint the spotlight immediately while the demo catalogue settles.
          [];
    if (app.activeSource === "all") {
      return titleById("dune-part-two") ?? pool[0];
    }
    if (pool.length === 0) return undefined;
    return [...pool].sort((a, b) => {
      const artScore = Number(Boolean(b.backdropPath)) - Number(Boolean(a.backdropPath));
      return artScore !== 0 ? artScore : b.score - a.score;
    })[0];
  });

  const heroProgress = $derived(
    heroTitle ? app.getProgress(heroTitle.id) : undefined,
  );

  const resumeItems = $derived.by(() => {
    const items: ResumeEntry[] = [];
    for (const seed of resumeSeeds) {
      if (app.activeSource !== "all" && seed.providerId !== app.activeSource) {
        continue;
      }
      const title = titleById(seed.titleId);
      const progress = app.getProgress(seed.titleId);
      if (!title || !progress) continue;
      if (progress.positionMin <= 0 || progress.positionMin >= progress.totalMin) {
        continue;
      }
      items.push({ seed, title, progress });
    }
    return items;
  });

  const upNext = $derived(
    upNextSeeds
      .filter((item) => app.isInMyList(item.titleId))
      .filter(
        (item) =>
          app.activeSource === "all" || item.providerId === app.activeSource,
      )
      .map((item) => ({
        item,
        watched: app.watchedEpisodes.includes(
          episodeKey(item.titleId, item.season, item.number),
        ),
      })),
  );

  const trendingTitles = $derived(
    trendingIds.flatMap((id) => {
      const title = titleById(id);
      return title && app.matchesSource(title, app.activeSource) ? [title] : [];
    }),
  );

  const topTitles = $derived(
    topTenIds.flatMap((id) => {
      const title = titleById(id);
      return title && app.matchesSource(title, app.activeSource) ? [title] : [];
    }),
  );

  function progressPercentFor(title: Title): number | undefined {
    const progress = app.getProgress(title.id);
    if (
      progress &&
      progress.positionMin > 0 &&
      progress.positionMin < progress.totalMin
    ) {
      return positionPercent(progress.positionMin, progress.totalMin);
    }
    if (title.episodeCount && title.episodeCount > 0) {
      const watched = app.watchedCount(title.id);
      if (watched > 0) {
        return positionPercent(watched, title.episodeCount);
      }
    }
    return undefined;
  }

  function clearFilter(): void {
    app.setSourceFilter("all");
  }

  function scrollToTrending(): void {
    const target = document.getElementById("trending-anchor");
    if (!target) return;
    const reduce = window.matchMedia("(prefers-reduced-motion: reduce)").matches;
    target.scrollIntoView({
      behavior: reduce ? "auto" : "smooth",
      block: "start",
    });
  }
</script>

{#if !app.hasSources}
  <FirstRun />
{:else}
  {#if heroTitle}
    <Hero title={heroTitle} progress={heroProgress} />
  {/if}

  <ServiceStrip />

  {#if !ready}
    <p class="sr-only" role="status">Loading the demo catalogue</p>
  {/if}

  <Rail title="Resume" subtitle="Pick up where you left off" seeAllPath="/history">
    {#if !ready}
      <SkeletonRail variant="wide" count={4} />
    {:else if resumeItems.length === 0}
      <InlineEmpty
        icon="play"
        title="Nothing in progress"
        body={sourceName
          ? `Nothing in progress on ${sourceName}. Clear the filter to see the rest of the demo catalogue.`
          : "Pick a title from Trending and your resume row will fill in."}
        actionLabel={sourceName ? "Clear filter" : "Browse Trending"}
        onAction={sourceName ? clearFilter : scrollToTrending}
      />
    {:else}
      {#each resumeItems as entry (entry.seed.titleId)}
        <ResumeCard seed={entry.seed} title={entry.title} progress={entry.progress} />
      {/each}
    {/if}
  </Rail>

  <Rail title="Up next" subtitle="New episodes from My List" seeAllPath="/my-list">
    {#if !ready}
      <SkeletonRail variant="wide" count={4} />
    {:else if upNext.length === 0}
      <InlineEmpty
        icon="tv"
        title={sourceName ? `No new episodes on ${sourceName}` : "No episodes queued"}
        body={sourceName
          ? "Clear the filter to see the full queue."
          : "Add a series to My List and new episodes will collect here."}
        actionLabel={sourceName ? "Clear filter" : "Open My List"}
        onAction={sourceName ? clearFilter : () => router.navigate("/my-list")}
      />
    {:else}
      {#each upNext as entry (entry.item.id)}
        <UpNextCard item={entry.item} watched={entry.watched} />
      {/each}
    {/if}
  </Rail>

  <div id="trending-anchor">
    <Rail title="Trending" subtitle="TMDB trending today" seeAllPath="/movies">
      {#if !ready}
        <SkeletonRail variant="poster" count={7} />
      {:else if trendingTitles.length === 0}
        <InlineEmpty
          icon="film"
          title={sourceName ? `Nothing trending on ${sourceName}` : "Nothing trending yet"}
          body={sourceName
            ? "The demo catalogue has no films or series for this source."
            : "The demo catalogue is empty."}
          actionLabel={sourceName ? "Clear filter" : undefined}
          onAction={sourceName ? clearFilter : undefined}
        />
      {:else}
        {#each trendingTitles as title (title.id)}
          <PosterCard title={title} progressPercent={progressPercentFor(title)} />
        {/each}
      {/if}
    </Rail>
  </div>

  <Rail title="Top 10" subtitle="TMDB top rated this week">
    {#if !ready}
      <SkeletonRail variant="poster" count={5} />
    {:else if topTitles.length === 0}
      <InlineEmpty
        icon="layers"
        title={sourceName ? `No top rated titles on ${sourceName}` : "No titles ranked yet"}
        body={sourceName
          ? "Clear the filter to see the full top ten."
          : "The demo catalogue is empty."}
        actionLabel={sourceName ? "Clear filter" : undefined}
        onAction={sourceName ? clearFilter : undefined}
      />
    {:else}
      {#each topTitles as title, index (title.id)}
        <TopTenCard rank={index + 1} {title} />
      {/each}
    {/if}
  </Rail>
{/if}

<AttributionFooter />
