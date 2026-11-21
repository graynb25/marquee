<script lang="ts">
  import { onMount } from "svelte";
  import { catalogue } from "./lib/data/catalogue.svelte";
  import { titleById } from "./lib/data/demo";
  import { router } from "./lib/router.svelte";
  import { app } from "./lib/state/app.svelte";
  import CommandPalette from "./lib/components/CommandPalette.svelte";
  import ErrorState from "./lib/components/ErrorState.svelte";
  import RouteView from "./lib/components/RouteView.svelte";
  import Sidebar from "./lib/components/Sidebar.svelte";
  import TitleBar from "./lib/components/TitleBar.svelte";

  let mainEl: HTMLElement | undefined = $state();

  const route = $derived(router.route);
  const routeKey = $derived.by(() => {
    switch (route.name) {
      case "detail":
        return `detail:${route.id}`;
      case "search":
        return `search:${route.query}`;
      default:
        return route.name;
    }
  });

  const documentTitle = $derived.by(() => {
    if (route.name === "detail") {
      const title =
        titleById(route.id) ??
        catalogue.titles.find((item) => item.id === route.id);
      return title ? `${title.title} · Marquee` : "Title · Marquee";
    }
    const labels: Record<string, string> = {
      home: "Marquee",
      movies: "Movies · Marquee",
      shows: "Shows · Marquee",
      anime: "Anime · Marquee",
      "my-list": "My List · Marquee",
      history: "History · Marquee",
      settings: "Settings · Marquee",
      help: "Help · Marquee",
      search: "Search · Marquee",
      "not-found": "Not found · Marquee",
    };
    return labels[route.name] ?? "Marquee";
  });

  $effect(() => {
    routeKey;
    mainEl?.scrollTo({ top: 0, behavior: "auto" });
  });

  $effect(() => {
    document.title = documentTitle;
  });

  function isEditable(target: EventTarget | null): boolean {
    if (!(target instanceof HTMLElement)) return false;
    const tag = target.tagName.toLowerCase();
    return (
      target.isContentEditable ||
      tag === "input" ||
      tag === "textarea" ||
      tag === "select"
    );
  }

  function onGlobalKeydown(event: KeyboardEvent): void {
    if ((event.ctrlKey || event.metaKey) && event.key.toLowerCase() === "k") {
      event.preventDefault();
      app.paletteOpen = !app.paletteOpen;
      return;
    }
    if (event.key === "?" && !isEditable(event.target) && !app.paletteOpen) {
      event.preventDefault();
      router.navigate("/help");
    }
  }

  onMount(() => {
    void app.initRuntime();
    const stopRouter = router.start();
    window.addEventListener("keydown", onGlobalKeydown);
    return () => {
      stopRouter();
      window.removeEventListener("keydown", onGlobalKeydown);
    };
  });
</script>

<div class="app">
  <button class="skip-link" onclick={() => mainEl?.focus()}>Skip to content</button>
  <Sidebar />

  <div class="maincol">
    <TitleBar />
    <main
      id="main"
      class="main-scroll"
      tabindex="-1"
      bind:this={mainEl}
    >
      <svelte:boundary>
        {#key routeKey}
          <RouteView />
        {/key}

        {#snippet failed(_error, reset)}
          <ErrorState onReset={reset} />
        {/snippet}
      </svelte:boundary>
    </main>
  </div>

  <CommandPalette />

  <div class="sr-only" aria-live="polite" aria-atomic="true">
    {app.announcement}
  </div>
</div>

<style>
  .app {
    display: flex;
    height: 100vh;
    overflow: hidden;
    background: var(--bg);
  }

  .maincol {
    position: relative;
    flex: 1;
    min-width: 0;
    height: 100vh;
  }
</style>
