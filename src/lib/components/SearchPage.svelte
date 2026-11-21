<script lang="ts">
  import { onMount } from "svelte";
  import { titles } from "../data/demo";
  import { router } from "../router.svelte";
  import {
    flattenResults,
    searchLocal,
    type SearchHit,
  } from "../search";
  import { app } from "../state/app.svelte";
  import AttributionFooter from "./AttributionFooter.svelte";
  import Icon from "./Icon.svelte";
  import PageEmpty from "./PageEmpty.svelte";

  let {
    initialQuery = "",
  }: {
    initialQuery?: string;
  } = $props();

  let query = $state("");
  let inputEl: HTMLInputElement | undefined = $state();

  $effect(() => {
    query = initialQuery;
  });

  const results = $derived(searchLocal(query, titles));
  const total = $derived(flattenResults(results).length);
  const suggestions = ["Dune", "Crime", "Netflix", "1999"];

  onMount(() => {
    inputEl?.focus();
  });

  function applySuggestion(value: string): void {
    query = value;
    inputEl?.focus();
  }

  function resultIcon(hit: SearchHit): "arrow-right" | "film" | "tv" | "sparkles" {
    if (hit.kind === "action") return "arrow-right";
    if (hit.title?.kind === "series") return "tv";
    if (hit.title?.kind === "anime") return "sparkles";
    return "film";
  }
</script>

<div class="page">
  <header class="search-head">
    <p class="eyebrow">Search</p>
    <h1 class="page-title">Find something to watch.</h1>
    <p class="subtitle">
      Titles and actions from the local demo catalogue. No remote calls, no
      account needed.
    </p>
  </header>

  <div class="search-box">
    <Icon name="search" size={19} />
    <label class="sr-only" for="search-page-input">Search titles and actions</label>
    <input
      id="search-page-input"
      bind:this={inputEl}
      bind:value={query}
      type="search"
      placeholder="Search titles, genres or actions"
      autocomplete="off"
      spellcheck="false"
    />
    {#if query}
      <button
        class="clear-query"
        onclick={() => {
          query = "";
          inputEl?.focus();
        }}
        aria-label="Clear search"
      >
        <Icon name="close" size={15} />
      </button>
    {/if}
    <kbd>Ctrl K</kbd>
  </div>

  {#if query.trim() === ""}
    <div class="suggestions">
      <span class="suggest-label">Try</span>
      {#each suggestions as suggestion}
        <button onclick={() => applySuggestion(suggestion)}>{suggestion}</button>
      {/each}
    </div>
  {/if}

  {#if total === 0}
    <div class="empty-wrap">
      <PageEmpty
        icon="search"
        title="No matches for that search"
        body="Try a title, genre, year or an action like Settings. Search covers the demo catalogue only."
        primaryLabel="Clear search"
        onPrimary={() => {
          query = "";
          inputEl?.focus();
        }}
        secondaryLabel="Browse Home"
        onSecondary={() => router.navigate("/home")}
      />
    </div>
  {:else}
    <div class="result-groups">
      {#if results.actions.length > 0}
        <section class="result-group" aria-labelledby="search-actions-title">
          <h2 id="search-actions-title">
            {query.trim() ? "Actions" : "Jump to"}
          </h2>
          {#each results.actions as hit (hit.id)}
            <a class="result-row" href={`#${hit.path}`}>
              <span class="result-icon"><Icon name={resultIcon(hit)} size={18} /></span>
              <span class="result-copy">
                <span class="result-label">{hit.label}</span>
                <span class="result-meta">{hit.meta}</span>
              </span>
              <span class="result-badge">{hit.badge}</span>
              <span class="result-arrow"><Icon name="arrow-right" size={16} /></span>
            </a>
          {/each}
        </section>
      {/if}

      {#if results.titles.length > 0}
        <section class="result-group" aria-labelledby="search-titles-title">
          <h2 id="search-titles-title">
            {query.trim() ? "Titles" : "Start with"}
          </h2>
          {#each results.titles as hit (hit.id)}
            <a class="result-row" href={`#${hit.path}`}>
              <span class="result-icon"><Icon name={resultIcon(hit)} size={18} /></span>
              <span class="result-copy">
                <span class="result-label">{hit.label}</span>
                <span class="result-meta">{hit.meta}</span>
              </span>
              <span class="result-badge">{hit.badge}</span>
              <span class="result-arrow"><Icon name="arrow-right" size={16} /></span>
            </a>
          {/each}
        </section>
      {/if}
    </div>
  {/if}

  <p class="palette-note">
    <Icon name="info" size={15} />
    <span>
      The Ctrl K palette does the same search without leaving the screen.
      <button
        onclick={() => {
          app.paletteOpen = true;
        }}
      >Open palette</button>
    </span>
  </p>

  <AttributionFooter flush />
</div>

<style>
  .search-head {
    max-width: 760px;
  }

  .subtitle {
    margin-top: 6px;
    color: var(--ink-2);
    font-size: 15px;
  }

  .search-box {
    display: flex;
    align-items: center;
    gap: 12px;
    max-width: 760px;
    height: 56px;
    margin-top: 24px;
    padding: 0 14px;
    border: 1px solid var(--line-strong);
    border-radius: var(--radius-panel);
    background: var(--panel);
    color: var(--muted);
  }

  input {
    flex: 1;
    min-width: 0;
    border: 0;
    outline: none;
    background: transparent;
    color: var(--ink);
    font-family: var(--font-ui);
    font-size: 15px;
  }

  input::placeholder {
    color: var(--muted);
  }

  .clear-query {
    display: grid;
    place-items: center;
    width: 26px;
    height: 26px;
    border-radius: 7px;
    color: var(--muted);
  }

  .clear-query:hover {
    background: rgb(247 239 227 / 0.07);
    color: var(--ink);
  }

  kbd {
    flex: none;
    padding: 2px 7px;
    border: 1px solid var(--line-strong);
    border-radius: 5px;
    background: var(--bg);
    color: var(--ink-2);
    font-family: var(--font-ui);
    font-size: 11px;
    font-weight: 600;
  }

  .suggestions {
    display: flex;
    flex-wrap: wrap;
    align-items: center;
    gap: 7px;
    max-width: 760px;
    margin-top: 12px;
  }

  .suggest-label {
    color: var(--muted);
    font-size: 11px;
    font-weight: 700;
    letter-spacing: 0.1em;
  }

  .suggestions button {
    padding: 4px 10px;
    border: 1px solid var(--line);
    border-radius: 20px;
    color: var(--ink-2);
    font-size: 13px;
  }

  .suggestions button:hover {
    border-color: var(--ink-2);
    color: var(--ink);
  }

  .result-groups {
    display: flex;
    flex-direction: column;
    gap: 22px;
    max-width: 980px;
    margin-top: 30px;
  }

  .result-group h2 {
    margin-bottom: 8px;
    color: var(--muted);
    font-size: 11px;
    font-weight: 700;
    letter-spacing: 0.13em;
  }

  .result-row {
    display: flex;
    align-items: center;
    gap: 12px;
    padding: 11px;
    border: 1px solid transparent;
    border-radius: 12px;
    transition:
      border-color 150ms ease-out,
      background-color 150ms ease-out;
  }

  .result-row:hover {
    border-color: var(--line);
    background: rgb(247 239 227 / 0.035);
  }

  .result-icon {
    display: grid;
    flex: none;
    place-items: center;
    width: 38px;
    height: 38px;
    border: 1px solid var(--line);
    border-radius: 10px;
    color: var(--ink-2);
  }

  .result-copy {
    display: flex;
    flex: 1;
    flex-direction: column;
    min-width: 0;
  }

  .result-label {
    overflow: hidden;
    color: var(--ink);
    font-size: 15px;
    font-weight: 500;
    text-overflow: ellipsis;
    white-space: nowrap;
  }

  .result-meta {
    overflow: hidden;
    color: var(--muted);
    font-size: 13px;
    text-overflow: ellipsis;
    white-space: nowrap;
  }

  .result-badge {
    flex: none;
    padding: 2px 7px;
    border: 1px solid var(--line);
    border-radius: 5px;
    color: var(--muted);
    font-size: 11px;
    font-weight: 700;
    letter-spacing: 0.06em;
  }

  .result-arrow {
    flex: none;
    color: var(--muted);
    opacity: 0;
    transition: opacity 150ms ease-out;
  }

  .result-row:hover .result-arrow {
    opacity: 1;
  }

  .palette-note {
    display: flex;
    align-items: center;
    gap: 8px;
    max-width: 760px;
    margin-top: 28px;
    color: var(--muted);
    font-size: 13px;
  }

  .palette-note button {
    color: var(--ink-2);
    font-weight: 600;
    text-decoration: underline;
    text-underline-offset: 2px;
  }

  .palette-note button:hover {
    color: var(--ink);
  }

  .empty-wrap {
    max-width: 760px;
    margin-top: 24px;
  }

  @media (max-width: 1180px) {
    .page-title {
      font-size: 48px;
    }
  }
</style>
