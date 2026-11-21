<script lang="ts">
  import { onMount } from "svelte";
  import { catalogue } from "../data/catalogue.svelte";
  import { providerById } from "../data/demo";
  import { router } from "../router.svelte";
  import { app } from "../state/app.svelte";
  import AttributionFooter from "./AttributionFooter.svelte";
  import DataNotice from "./DataNotice.svelte";
  import Icon from "./Icon.svelte";
  import PageEmpty from "./PageEmpty.svelte";
  import PosterCard from "./PosterCard.svelte";
  import SkeletonRail from "./SkeletonRail.svelte";

  let {
    scope,
  }: {
    scope: "film" | "series" | "anime";
  } = $props();

  onMount(() => {
    void catalogue.load();
  });

  const config = $derived.by(() => {
    switch (scope) {
      case "film":
        return {
          label: "Movies",
          eyebrow: "Browse",
          subtitle: "Films across the services you already use.",
          noun: "film",
          plural: "films",
        };
      case "series":
        return {
          label: "Shows",
          eyebrow: "Browse",
          subtitle: "Series, seasons and the next episode.",
          noun: "series",
          plural: "series",
        };
      case "anime":
        return {
          label: "Anime",
          eyebrow: "Browse",
          subtitle: "Animation from Japan and beyond.",
          noun: "anime title",
          plural: "anime titles",
        };
    }
  });

  const sourceName = $derived(
    app.activeSource === "all" ? undefined : providerById(app.activeSource).name,
  );
  const ready = $derived(
    catalogue.status === "ready" || catalogue.titles.length > 0,
  );
  const failed = $derived(catalogue.status === "error");
  const items = $derived(
    catalogue.titles
      .filter((title) => title.kind === scope)
      .filter((title) => app.matchesSource(title, app.activeSource)),
  );
</script>

<div class="page">
  <header class="browse-head">
    <p class="eyebrow">{config.eyebrow}</p>
    <h1 class="page-title">{config.label}</h1>
    <p class="subtitle">{config.subtitle}</p>
    <div class="head-meta">
      {#if ready}
        <span class="num">{items.length} {config.plural}</span>
      {/if}
      {#if sourceName}
        <span class="dot" aria-hidden="true">·</span>
        <span>Filtering by <b>{sourceName}</b></span>
        <button class="clear" onclick={() => app.setSourceFilter("all")}>Clear</button>
      {/if}
    </div>
  </header>

  <div class="scaffold-note">
    <Icon name="info" size={17} />
    <p>
      {catalogue.demo
        ? "Catalogue browsing is scaffolded. Paging, sorting and full TMDB discovery come next."
        : "Browsing covers the titles loaded on Home. Paging, sorting and full TMDB discovery come next."}
    </p>
  </div>

  {#if failed}
    <div class="notice-wrap">
      <DataNotice
        title={catalogue.offline ? "You are offline" : "The catalogue could not load"}
        body={catalogue.error}
        actionLabel="Try again"
        onAction={() => void catalogue.load(true)}
      />
    </div>
  {/if}

  {#if !ready && !failed}
    <p class="sr-only" role="status">Loading the demo catalogue</p>
    <div class="skeleton-wrap"><SkeletonRail variant="poster" count={7} /></div>
  {:else if items.length === 0}
    <PageEmpty
      icon={scope === "film" ? "film" : scope === "series" ? "tv" : "sparkles"}
      title={sourceName ? `No ${config.noun} on ${sourceName}` : `No ${config.noun} yet`}
      body={sourceName
        ? "This shelf has nothing for that source. Clear the filter to see the whole catalogue."
        : catalogue.demo
          ? "The demo catalogue has no titles in this section."
          : "The loaded catalogue has no titles in this section yet."}
      primaryLabel={sourceName ? "Clear filter" : "Go Home"}
      onPrimary={() => {
        if (sourceName) app.setSourceFilter("all");
        else router.navigate("/home");
      }}
    />
  {:else}
    <div class="shelf">
      {#each items as title (title.id)}
        <PosterCard {title} />
      {/each}
    </div>
  {/if}

  <AttributionFooter flush />
</div>

<style>
  .browse-head {
    margin-bottom: 22px;
  }

  .subtitle {
    margin-top: 6px;
    color: var(--ink-2);
    font-size: 15px;
  }

  .head-meta {
    display: flex;
    flex-wrap: wrap;
    align-items: center;
    gap: 8px;
    margin-top: 12px;
    color: var(--muted);
    font-size: 13px;
  }

  .head-meta b {
    color: var(--ink-2);
    font-weight: 600;
  }

  .dot {
    color: var(--muted);
  }

  .clear {
    padding: 2px 7px;
    border: 1px solid var(--line-strong);
    border-radius: 5px;
    color: var(--ink-2);
    font-size: 11px;
    font-weight: 600;
  }

  .clear:hover {
    border-color: var(--ink-2);
    color: var(--ink);
  }

  .scaffold-note {
    display: flex;
    align-items: center;
    gap: 9px;
    padding: 10px 13px;
    border: 1px solid var(--line);
    border-radius: 10px;
    background: var(--panel);
    color: var(--muted);
    font-size: 13px;
  }

  .scaffold-note :global(svg) {
    flex: none;
    color: var(--ink-2);
  }

  .shelf {
    display: flex;
    flex-wrap: wrap;
    gap: 26px 16px;
    align-items: flex-start;
    margin-top: 24px;
  }

  .skeleton-wrap {
    margin-top: 24px;
  }

  .notice-wrap {
    margin-top: 16px;
  }

  @media (max-width: 1180px) {
    .page-title {
      font-size: 48px;
    }
  }
</style>
