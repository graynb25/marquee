<script lang="ts">
  import { providerById } from "../data/demo";
  import { thumbUrl } from "../data/tmdb";
  import {
    formatEpisodeCode,
    formatRemaining,
    positionPercent,
  } from "../format";
  import {
    providerDisplayName,
    resolveProviderTarget,
  } from "../offers";
  import { app } from "../state/app.svelte";
  import { openOfferTarget } from "../state/offer-actions";
  import type { PlaybackProgress, ProviderId, Title } from "../types";
  import Artwork from "./Artwork.svelte";
  import Icon from "./Icon.svelte";
  import ProviderMark from "./ProviderMark.svelte";

  let {
    title,
    progress,
    sourceLabel,
    providerId,
    season,
    episode,
  }: {
    title: Title;
    progress: PlaybackProgress;
    sourceLabel?: string;
    providerId?: ProviderId;
    season?: number;
    episode?: number;
  } = $props();

  const provider = $derived(
    providerId ? providerById(providerId) : undefined,
  );
  const target = $derived(
    providerId
      ? resolveProviderTarget(providerId, title, app.region)
      : null,
  );
  const remaining = $derived(Math.max(0, progress.totalMin - progress.positionMin));
  const percent = $derived(positionPercent(progress.positionMin, progress.totalMin));
  const meta = $derived(
    (season !== undefined && episode !== undefined
      ? `${formatEpisodeCode(season, episode)} · ${progress.positionMin} of ${progress.totalMin} min`
      : `Film · ${progress.positionMin} of ${progress.totalMin} min`) +
      (sourceLabel ? ` · Continue on ${sourceLabel}` : ""),
  );
  const actionLabel = $derived.by(() => {
    if (sourceLabel) return `Continue on ${sourceLabel}`;
    if (!target) return `Open ${title.title} details`;
    if (target.providerNamed) {
      return `Continue on ${providerDisplayName(target.provider)}`;
    }
    return target.label;
  });
  const ariaLabel = $derived(
    target
      ? `${actionLabel} for ${title.title}. ${formatRemaining(remaining)}. Opens in your browser.`
      : `Open ${title.title} details. ${formatRemaining(remaining)}.`,
  );

  function activate(): void {
    if (target) {
      void openOfferTarget(target, title.id);
    }
  }
</script>

{#snippet cardBody()}
  <span class="thumb">
    <Artwork
      src={title.backdropPath ? thumbUrl(title.backdropPath) : ""}
      alt=""
      title={title.title}
      accent={title.accent}
      objectPosition="center 38%"
    />
    {#if provider}
      <span class="prov" aria-label={`On ${provider.name}`}>
        <ProviderMark provider={provider} height={13} showLocalName={false} />
      </span>
    {/if}
    <span class="remain num">
      {formatRemaining(remaining)}
      {#if target}
        <Icon name="external" size={11} />
      {/if}
    </span>
    <span class="bar" aria-hidden="true"><i style:width="{percent}%"></i></span>
  </span>
  <span class="copy">
    <span class="name">{title.title}</span>
    <span class="meta num">{meta}</span>
  </span>
{/snippet}

{#if target}
  <button
    class="resume-card"
    type="button"
    aria-label={ariaLabel}
    onclick={activate}
  >
    {@render cardBody()}
  </button>
{:else}
  <a
    class="resume-card"
    href={`#/detail/${encodeURIComponent(title.id)}`}
    aria-label={ariaLabel}
  >
    {@render cardBody()}
  </a>
{/if}

<style>
  .resume-card {
    display: block;
    flex: none;
    width: 264px;
    padding: 0;
    border: 0;
    border-radius: var(--radius-art);
    background: none;
    color: inherit;
    font: inherit;
    text-align: left;
    cursor: pointer;
  }

  .thumb {
    position: relative;
    display: block;
    aspect-ratio: 16 / 9;
    overflow: hidden;
    border-radius: var(--radius-art);
    background: linear-gradient(135deg, #3a2b14, #1e1710);
    --provider-filter: none;
    --provider-opacity: 1;
    --art-scale: 1;
    transition: transform 150ms ease-out;
  }

  .thumb::after {
    content: "";
    position: absolute;
    inset: 0;
    z-index: 2;
    border-radius: inherit;
    box-shadow: var(--shadow-soft);
    opacity: 0;
    pointer-events: none;
    transition: opacity 150ms ease-out;
  }

  .resume-card:hover .thumb,
  .resume-card:focus-visible .thumb {
    transform: translateY(-3px);
    --art-scale: 1.02;
  }

  .resume-card:hover .thumb::after,
  .resume-card:focus-visible .thumb::after {
    opacity: 1;
  }

  .prov {
    position: absolute;
    top: 8px;
    left: 8px;
    z-index: 1;
    display: flex;
    align-items: center;
    height: 24px;
    padding: 0 8px;
    border-radius: 7px;
    background: rgb(8 5 2 / 0.74);
  }

  .remain {
    position: absolute;
    bottom: 11px;
    left: 10px;
    z-index: 1;
    display: inline-flex;
    align-items: center;
    gap: 5px;
    padding: 3px 9px;
    border-radius: 7px;
    background: rgb(8 5 2 / 0.74);
    color: var(--ink);
    font-size: 13px;
    font-weight: 600;
  }

  .bar {
    position: absolute;
    right: 0;
    bottom: 0;
    left: 0;
    z-index: 3;
    height: 3px;
    background: rgb(247 239 227 / 0.22);
  }

  .bar i {
    display: block;
    height: 100%;
    background: var(--ember);
  }

  .copy {
    display: block;
    padding-top: 8px;
  }

  .name {
    display: block;
    overflow: hidden;
    color: var(--ink);
    font-size: 15px;
    font-weight: 600;
    text-overflow: ellipsis;
    white-space: nowrap;
  }

  .meta {
    display: block;
    margin-top: 2px;
    overflow: hidden;
    color: var(--muted);
    font-size: 13px;
    text-overflow: ellipsis;
    white-space: nowrap;
  }
</style>
