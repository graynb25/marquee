<script lang="ts">
  import { titleById } from "../data/demo";
  import { thumbUrl } from "../data/tmdb";
  import { router } from "../router.svelte";
  import { app } from "../state/app.svelte";
  import Artwork from "./Artwork.svelte";
  import AttributionFooter from "./AttributionFooter.svelte";
  import Icon from "./Icon.svelte";
  import PageEmpty from "./PageEmpty.svelte";

  const entries = $derived(
    app.history.flatMap((entry) => {
      const title = titleById(entry.titleId);
      return title ? [{ entry, title }] : [];
    }),
  );
</script>

<div class="page">
  <header class="history-head">
    <div>
      <p class="eyebrow">Library</p>
      <h1 class="page-title">History</h1>
      <p class="subtitle">Recent activity from the demo catalogue.</p>
    </div>
    {#if entries.length > 0}
      <button class="button-line" onclick={() => app.clearHistory()}>
        <Icon name="trash" size={15} />
        Clear history
      </button>
    {/if}
  </header>

  {#if entries.length === 0}
    <PageEmpty
      icon="clock"
      title="History is clear"
      body="Resume or mark something watched and it will show up here. This demo keeps history in memory only."
      primaryLabel="Browse Home"
      onPrimary={() => router.navigate("/home")}
    />
  {:else}
    <div class="history-list">
      {#each entries as { entry, title } (entry.id)}
        <a class="history-row" href={`#/detail/${title.id}`}>
          <span class="thumb">
            <Artwork
              src={title.backdropPath ? thumbUrl(title.backdropPath) : ""}
              alt=""
              title={title.title}
              accent={title.accent}
              objectPosition="center 38%"
            />
          </span>
          <span class="copy">
            <span class="name">{title.title}</span>
            <span class="detail">{entry.detail}</span>
          </span>
          <span class="kind">{title.kind === "film" ? "Film" : title.kind === "series" ? "Series" : "Anime"}</span>
          <span class="when num">{entry.when}</span>
          <span class="arrow"><Icon name="arrow-right" size={16} /></span>
        </a>
      {/each}
    </div>
    <p class="note">
      History is manual in this demo. Jellyfin and Plex sync arrives with the source clients.
    </p>
  {/if}

  <AttributionFooter flush />
</div>

<style>
  .history-head {
    display: flex;
    align-items: flex-end;
    justify-content: space-between;
    gap: 20px;
    margin-bottom: 24px;
  }

  .subtitle {
    margin-top: 6px;
    color: var(--ink-2);
    font-size: 15px;
  }

  .history-list {
    display: flex;
    flex-direction: column;
    gap: 2px;
    max-width: 980px;
  }

  .history-row {
    display: flex;
    align-items: center;
    gap: 14px;
    padding: 10px;
    border: 1px solid transparent;
    border-radius: 12px;
    transition:
      border-color 150ms ease-out,
      background-color 150ms ease-out;
  }

  .history-row:hover {
    border-color: var(--line);
    background: rgb(247 239 227 / 0.035);
  }

  .thumb {
    flex: none;
    width: 132px;
    aspect-ratio: 16 / 9;
    overflow: hidden;
    border-radius: var(--radius-art);
    background: linear-gradient(135deg, #3a2b14, #1e1710);
    --fallback-size: 13px;
  }

  .copy {
    display: flex;
    flex: 1;
    flex-direction: column;
    min-width: 0;
  }

  .name {
    overflow: hidden;
    font-size: 15px;
    font-weight: 600;
    text-overflow: ellipsis;
    white-space: nowrap;
  }

  .detail {
    margin-top: 2px;
    overflow: hidden;
    color: var(--muted);
    font-size: 13px;
    text-overflow: ellipsis;
    white-space: nowrap;
  }

  .kind {
    flex: none;
    padding: 2px 7px;
    border: 1px solid var(--line);
    border-radius: 5px;
    color: var(--muted);
    font-size: 11px;
    font-weight: 600;
  }

  .when {
    flex: none;
    min-width: 90px;
    color: var(--muted);
    font-size: 13px;
    text-align: right;
  }

  .arrow {
    flex: none;
    color: var(--muted);
  }

  .note {
    margin-top: 22px;
    color: var(--muted);
    font-size: 13px;
  }

  @media (max-width: 1180px) {
    .page-title {
      font-size: 48px;
    }

    .thumb {
      width: 110px;
    }
  }
</style>
