<script lang="ts">
  import { onMount } from "svelte";
  import { titleById } from "../data/demo";
  import { isTauri } from "../ipc";
  import { router } from "../router.svelte";
  import { app } from "../state/app.svelte";
  import Icon from "./Icon.svelte";

  type TauriWindow = import("@tauri-apps/api/window").Window;

  let appWindow: TauriWindow | null = null;
  let maximized = $state(false);

  async function ensureWindow(): Promise<TauriWindow | null> {
    if (!isTauri()) return null;
    if (!appWindow) {
      const { getCurrentWindow } = await import("@tauri-apps/api/window");
      appWindow = getCurrentWindow();
    }
    return appWindow;
  }

  const route = $derived(router.route);
  const detailTitle = $derived(
    route.name === "detail" ? titleById(route.id)?.title : undefined,
  );
  const pageLabel = $derived.by(() => {
    switch (route.name) {
      case "home":
        return "Home";
      case "movies":
        return "Movies";
      case "shows":
        return "Shows";
      case "anime":
        return "Anime";
      case "my-list":
        return "My List";
      case "history":
        return "History";
      case "settings":
        return "Settings";
      case "help":
        return "Help";
      case "search":
        return "Search";
      case "detail":
        return detailTitle ?? "Title";
      case "not-found":
        return "Not found";
    }
  });

  onMount(() => {
    if (!isTauri()) return;
    let cancelled = false;
    let unlisten: (() => void) | undefined;

    void (async () => {
      const win = await ensureWindow();
      if (!win || cancelled) return;

      void win
        .isMaximized()
        .then((value) => {
          if (!cancelled) maximized = value;
        })
        .catch(() => undefined);

      void win
        .onResized(async () => {
          const value = await win.isMaximized().catch(() => false);
          if (!cancelled) maximized = value;
        })
        .then((stop) => {
          if (cancelled) {
            stop();
          } else {
            unlisten = stop;
          }
        })
        .catch(() => undefined);
    })();

    return () => {
      cancelled = true;
      unlisten?.();
    };
  });

  async function minimize(): Promise<void> {
    const win = await ensureWindow();
    await win?.minimize().catch(() => undefined);
  }

  async function toggleMaximize(): Promise<void> {
    const win = await ensureWindow();
    if (!win) return;
    await win.toggleMaximize().catch(() => undefined);
    maximized = await win.isMaximized().catch(() => maximized);
  }

  async function close(): Promise<void> {
    const win = await ensureWindow();
    await win?.close().catch(() => undefined);
  }

  function goBack(): void {
    router.back("/home");
  }
</script>

<header class="titlebar" data-tauri-drag-region>
  {#if route.name === "detail" || route.name === "not-found"}
    <button class="back" onclick={goBack} aria-label="Go back" title="Back">
      <Icon name="arrow-left" size={16} />
      <span>Back</span>
      {#if detailTitle}
        <span class="back-title">{detailTitle}</span>
      {/if}
    </button>
  {:else}
    <span class="crumb">{pageLabel}</span>
  {/if}

  <button
    class="search-pill"
    onclick={() => {
      app.paletteOpen = true;
    }}
    aria-label="Search titles and actions. Press Control K."
    title="Search (Ctrl K)"
  >
    <Icon name="search" size={16} />
    <span class="search-label">Search movies, shows, anime</span>
    <kbd>Ctrl K</kbd>
  </button>

  <div class="window-controls">
    <button class="capbtn" onclick={minimize} aria-label="Minimize window" title="Minimize">
      <Icon name="minus" size={12} />
    </button>
    <button
      class="capbtn"
      onclick={toggleMaximize}
      aria-label={maximized ? "Restore window" : "Maximize window"}
      title={maximized ? "Restore" : "Maximize"}
    >
      <Icon name={maximized ? "restore" : "maximize"} size={12} />
    </button>
    <button class="capbtn close" onclick={close} aria-label="Close window" title="Close">
      <Icon name="close" size={12} />
    </button>
  </div>
</header>

<style>
  .titlebar {
    position: absolute;
    inset: 0 0 auto;
    z-index: 40;
    display: flex;
    align-items: center;
    gap: 12px;
    height: var(--titlebar-h);
    padding: 0 6px 0 20px;
    background: linear-gradient(rgb(8 5 2 / 0.55), transparent);
    backdrop-filter: blur(16px);
    user-select: none;
  }

  .crumb {
    min-width: 0;
    max-width: 260px;
    overflow: hidden;
    color: var(--ink-2);
    font-size: 13px;
    font-weight: 500;
    text-overflow: ellipsis;
    white-space: nowrap;
  }

  .back {
    display: inline-flex;
    align-items: center;
    gap: 7px;
    min-width: 0;
    max-width: 380px;
    padding: 5px 8px;
    border-radius: 8px;
    color: var(--ink-2);
    font-size: 13px;
    transition: background-color 150ms ease-out;
  }

  .back:hover {
    background: rgb(247 239 227 / 0.07);
  }

  .back-title {
    overflow: hidden;
    color: var(--ink);
    font-weight: 600;
    text-overflow: ellipsis;
    white-space: nowrap;
  }

  .search-pill {
    display: flex;
    flex: 0 1 300px;
    align-items: center;
    gap: 9px;
    min-width: 150px;
    height: 34px;
    margin-left: auto;
    padding: 0 8px 0 11px;
    border: 1px solid var(--line-strong);
    border-radius: 10px;
    background: rgb(12 9 6 / 0.55);
    color: var(--muted);
    font-size: 13px;
    text-align: left;
    transition:
      border-color 150ms ease-out,
      color 150ms ease-out;
  }

  .search-pill:hover {
    border-color: var(--ink-2);
    color: var(--ink-2);
  }

  .search-label {
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
  }

  kbd {
    flex: none;
    margin-left: auto;
    padding: 1px 6px;
    border: 1px solid var(--line-strong);
    border-radius: 5px;
    background: rgb(247 239 227 / 0.08);
    color: var(--ink-2);
    font-family: var(--font-ui);
    font-size: 11px;
    font-weight: 600;
    letter-spacing: 0.04em;
  }

  .window-controls {
    display: flex;
    flex: none;
    align-items: center;
  }

  .capbtn {
    display: grid;
    place-items: center;
    width: 46px;
    height: 32px;
    border-radius: 7px;
    color: var(--ink-2);
    transition:
      background-color 150ms ease-out,
      color 150ms ease-out;
  }

  .capbtn:hover {
    background: rgb(247 239 227 / 0.1);
    color: var(--ink);
  }

  .capbtn.close:hover {
    background: #c42b1c;
    color: #fff;
  }

  @media (max-width: 1180px) {
    .search-label {
      display: none;
    }

    .search-pill {
      flex-basis: 150px;
    }
  }
</style>
