<script lang="ts">
  import { titleById } from "../data/demo";
  import { router } from "../router.svelte";
  import { app } from "../state/app.svelte";
  import AttributionFooter from "./AttributionFooter.svelte";
  import PageEmpty from "./PageEmpty.svelte";
  import PosterCard from "./PosterCard.svelte";

  const items = $derived(
    app.myList.flatMap((id) => {
      const title = titleById(id);
      return title ? [title] : [];
    }),
  );
</script>

<div class="page">
  <header class="list-head">
    <div>
      <p class="eyebrow">Library</p>
      <h1 class="page-title">My List</h1>
      <p class="subtitle">
        Saved for later. {items.length} {items.length === 1 ? "title" : "titles"} in this demo list.
      </p>
    </div>
  </header>

  {#if items.length === 0}
    <PageEmpty
      icon="bookmark"
      title="Your list is empty"
      body="Add films or series from Home with the My List pill. The list and its order stay in memory for this demo."
      primaryLabel="Browse Home"
      onPrimary={() => router.navigate("/home")}
      secondaryLabel="Open search"
      onSecondary={() => {
        app.paletteOpen = true;
      }}
    />
  {:else}
    <div class="shelf">
      {#each items as title (title.id)}
        <PosterCard {title} />
      {/each}
    </div>
    <p class="note">
      Removing a title updates Home, Up next and the sidebar count right away.
    </p>
  {/if}

  <AttributionFooter flush />
</div>

<style>
  .list-head {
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

  .shelf {
    display: flex;
    flex-wrap: wrap;
    gap: 26px 16px;
    align-items: flex-start;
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
  }
</style>
