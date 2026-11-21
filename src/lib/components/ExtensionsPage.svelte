<script lang="ts">
  import { onMount } from "svelte";
  import {
    describeApiError,
    extensionHealth,
    extensionList,
    extensionLogs,
    extensionRun,
    type ExtensionCatalogItem,
    type ExtensionHealth,
    type ExtensionInfo,
    type ExtensionLogEntry,
    type ExtensionRunResult,
  } from "../api";
  import { formatHistoryWhen, formatRuntime } from "../format";
  import { isTauri } from "../ipc";
  import Artwork from "./Artwork.svelte";
  import DataNotice from "./DataNotice.svelte";
  import Icon from "./Icon.svelte";

  let extensions = $state<ExtensionInfo[]>([]);
  let loadState = $state<"loading" | "ready" | "error">("loading");
  let loadError = $state("");
  let healthBusy = $state<string | null>(null);
  let catalogBusy = $state<string | null>(null);
  let logsBusy = $state(false);
  let logsOpen = $state(false);
  let logs = $state<ExtensionLogEntry[]>([]);
  let logsError = $state("");
  let catalog = $state<ExtensionRunResult | null>(null);
  let message = $state("");
  let messageTone = $state<"info" | "success" | "error">("info");
  const desktop = $derived(isTauri());
  const builtin = $derived(
    extensions.find((extension) => extension.trust === "builtin") ?? extensions[0],
  );
  const logCount = $derived(logs.length);

  onMount(() => {
    void load();
  });

  async function load(): Promise<void> {
    loadState = "loading";
    loadError = "";
    try {
      extensions = await extensionList();
      const first = extensions[0];
      loadState = "ready";
      if (first) void loadLogs(first.id, false);
    } catch (error) {
      loadError = describeApiError(error);
      loadState = "error";
    }
  }

  async function checkHealth(extension: ExtensionInfo): Promise<void> {
    healthBusy = extension.id;
    message = "";
    try {
      const health = await extensionHealth(extension.id);
      extensions = extensions.map((entry) =>
        entry.id === extension.id ? { ...entry, lastHealth: health, lastError: health.ok ? null : health.message } : entry,
      );
      message = health.ok
        ? `Health check passed in ${health.durationMs} ms. ${health.message}`
        : `Health check failed. ${health.message}`;
      messageTone = health.ok ? "success" : "error";
      await loadLogs(extension.id, false);
    } catch (error) {
      message = describeApiError(error);
      messageTone = "error";
    } finally {
      healthBusy = null;
    }
  }

  async function testCatalog(extension: ExtensionInfo): Promise<void> {
    catalogBusy = extension.id;
    message = "";
    try {
      const result = await extensionRun(extension.id, "catalog.list", {});
      catalog = result;
      message = result.dropped > 0
        ? `Catalog returned ${result.items.length} legal items and dropped ${result.dropped} bad rows. See the log.`
        : `Catalog returned ${result.items.length} legal items. Every row passed boundary validation.`;
      messageTone = "success";
      await loadLogs(extension.id, false);
    } catch (error) {
      message = describeApiError(error);
      messageTone = "error";
    } finally {
      catalogBusy = null;
    }
  }

  async function toggleLogs(extensionId: string): Promise<void> {
    logsOpen = !logsOpen;
    if (logsOpen) await loadLogs(extensionId, true);
  }

  async function loadLogs(extensionId: string, announce: boolean): Promise<void> {
    logsBusy = true;
    logsError = "";
    try {
      logs = await extensionLogs(extensionId, 50);
      if (announce) {
        message = logs.length === 0 ? "No log lines yet." : `${logs.length} log lines loaded.`;
        messageTone = "info";
      }
    } catch (error) {
      logsError = describeApiError(error);
    } finally {
      logsBusy = false;
    }
  }

  function trustLabel(trust: ExtensionInfo["trust"]): string {
    switch (trust) {
      case "builtin":
        return "Built in";
      case "verified":
        return "Verified";
      case "community":
        return "Community";
      default:
        return "Local";
    }
  }

  function legalLabel(kind: string): string {
    switch (kind) {
      case "public-domain":
        return "Public domain";
      case "creative-commons":
        return "Creative Commons";
      case "user-library":
        return "User library";
      case "official-free":
        return "Official free";
      case "local-files":
        return "Local files";
      default:
        return "Unknown";
    }
  }

  function capabilityLabel(capability: string): string {
    return capability.charAt(0).toUpperCase() + capability.slice(1);
  }

  function itemYear(item: ExtensionCatalogItem): string {
    return item.year && item.year > 0 ? String(item.year) : "Year unknown";
  }

  function itemKind(item: ExtensionCatalogItem): string {
    switch (item.kind) {
      case "movie":
        return "Film";
      case "series":
        return "Series";
      case "clip":
        return "Clip";
      default:
        return "Item";
    }
  }

  function itemRuntime(item: ExtensionCatalogItem): string {
    if (!item.runtimeSec || item.runtimeSec <= 0) return "Runtime unknown";
    return formatRuntime(Math.max(1, Math.round(item.runtimeSec / 60)));
  }

  function healthLine(health: ExtensionHealth | null): string {
    if (!health) return "No health check yet.";
    const when = formatHistoryWhen(health.checkedAt);
    return health.ok
      ? `Passed in ${health.durationMs} ms - ${when}. ${health.message}`
      : `Failed - ${when}. ${health.message}`;
  }

  function hostOf(value: string): string {
    try {
      return new URL(value).hostname;
    } catch {
      return value;
    }
  }
</script>

<div class="page">
  <header class="extensions-head">
    <div>
      <div class="eyebrow-row">
        <p class="eyebrow">Sources</p>
        <span class="demo-chip" class:live={desktop}>
          <Icon name="info" size={13} />
          {desktop ? "Desktop host" : "Preview data"}
        </span>
      </div>
      <h1 class="page-title">Extensions</h1>
      <p class="subtitle">
        A narrow QuickJS host for legal catalogues, metadata and stream plans.
      </p>
    </div>
  </header>

  {#if !desktop}
    <div class="page-notice">
      <DataNotice
        tone="info"
        title="Preview data"
        body="This browser preview shows the bundled Public Domain extension and its sample results. The QuickJS host, SQLite package store and DPAPI storage run in the desktop app. No package file is read here."
      />
    </div>
  {/if}

  {#if loadState === "error"}
    <div class="page-notice">
      <DataNotice
        title="Extensions could not load"
        body={loadError}
        actionLabel="Retry"
        onAction={() => void load()}
      />
    </div>
  {/if}

  <div class="extensions-layout">
    <div class="extensions-main">
      <section class="panel" aria-labelledby="installed-title">
        <div class="panel-head">
          <div>
            <h2 id="installed-title">Installed extensions</h2>
            <p>Packages are stored in SQLite and run in a fresh QuickJS context per call.</p>
          </div>
          <span class="state-summary num">
            {extensions.length} {extensions.length === 1 ? "package" : "packages"}
            {#if !desktop}
              <span class="preview-badge">Preview data</span>
            {/if}
          </span>
        </div>

        {#if loadState === "loading"}
          <p class="panel-note">Reading installed packages.</p>
        {:else if extensions.length === 0}
          <p class="panel-note">
            No extensions are installed. The built-in Public Domain sample is
            seeded on the next desktop start.
          </p>
        {:else}
          {#each extensions as extension (extension.id)}
            <article class="extension-card" aria-labelledby={`ext-${extension.id}`}>
              <div class="extension-top">
                <span class="extension-icon" aria-hidden="true">
                  <Icon name="layers" size={24} />
                </span>
                <div class="extension-copy">
                  <div class="extension-title-row">
                    <h3 id={`ext-${extension.id}`}>{extension.name}</h3>
                    <span class="trust-badge" class:builtin={extension.trust === "builtin"}>
                      {trustLabel(extension.trust)}
                    </span>
                    <span class="enabled-badge" class:on={extension.enabled}>
                      {extension.enabled ? "Enabled" : "Disabled"}
                    </span>
                  </div>
                  <p class="extension-id">
                    <span>{extension.id}</span>
                    <span class="dot" aria-hidden="true">·</span>
                    <span class="num">v{extension.version}</span>
                    <span class="dot" aria-hidden="true">·</span>
                    <span>API {extension.apiVersion}</span>
                  </p>
                  <p class="extension-description">{extension.description}</p>
                  <div class="chip-row">
                    {#each extension.capabilities as capability (capability)}
                      <span class="chip">{capabilityLabel(capability)}</span>
                    {/each}
                    <span class="chip legal">{legalLabel(extension.legalKind)}</span>
                  </div>
                </div>
              </div>

              <div class="fact-grid">
                <div class="fact">
                  <span>Trust</span>
                  <span>{trustLabel(extension.trust)}</span>
                </div>
                <div class="fact">
                  <span>Legal kind</span>
                  <span>{legalLabel(extension.legalKind)}</span>
                </div>
                <div class="fact">
                  <span>Storage</span>
                  <span class="num">{extension.storageKb} KB, DPAPI</span>
                </div>
                <div class="fact">
                  <span>Code hash</span>
                  <span class="mono">{extension.codeSha256.slice(0, 16)}...</span>
                </div>
              </div>

              <div class="health-row" class:failed={extension.lastHealth && !extension.lastHealth.ok}>
                <span class="health-icon" aria-hidden="true">
                  <Icon
                    name={extension.lastHealth?.ok ? "check" : extension.lastHealth ? "alert" : "info"}
                    size={16}
                  />
                </span>
                <div class="health-copy">
                  <b>Last health</b>
                  <span>{healthLine(extension.lastHealth)}</span>
                  {#if extension.lastError}
                    <span class="health-error">{extension.lastError}</span>
                  {/if}
                </div>
              </div>

              <div class="extension-actions">
                <button
                  class="button-paper"
                  onclick={() => void checkHealth(extension)}
                  disabled={healthBusy !== null}
                >
                  <Icon name="refresh" size={15} />
                  {healthBusy === extension.id ? "Checking..." : "Health check"}
                </button>
                <button
                  class="button-line"
                  onclick={() => void testCatalog(extension)}
                  disabled={catalogBusy !== null || !extension.enabled}
                >
                  <Icon name="search" size={15} />
                  {catalogBusy === extension.id ? "Testing..." : "Test catalog"}
                </button>
              </div>
            </article>
          {/each}
        {/if}

        {#if message}
          <p
            class="key-message"
            class:error={messageTone === "error"}
            class:success={messageTone === "success"}
            role="status"
          >
            {message}
          </p>
        {/if}
      </section>

      <section class="panel" aria-labelledby="catalog-title">
        <div class="panel-head">
          <div>
            <h2 id="catalog-title">Test catalog</h2>
            <p>Runs <code>catalog.list</code> through the host and validates every row.</p>
          </div>
          {#if catalog}
            <span class="state-summary num">
              {catalog.items.length} items · {catalog.dropped} dropped
            </span>
          {/if}
        </div>

        {#if !catalog}
          <p class="panel-note">
            No result yet. Choose Test catalog on the installed package. The
            sample needs no network request and returns three verified legal
            items.
          </p>
        {:else if catalog.items.length === 0}
          <p class="panel-note">
            The catalog test returned no valid rows. Check the log panel for the
            reason each row was dropped.
          </p>
        {:else}
          <div class="catalog-grid">
            {#each catalog.items as item (item.id)}
              <article class="catalog-card">
                <div class="catalog-art">
                  <Artwork
                    src={item.artworkUrl ?? ""}
                    alt=""
                    title={item.title}
                    accent="#3a2b14"
                    showFallbackTitle={false}
                  />
                  <span class="catalog-mark">{legalLabel(builtin?.legalKind ?? "unknown")}</span>
                </div>
                <div class="catalog-copy">
                  <span class="catalog-kind">{itemKind(item)}</span>
                  <h3>{item.title}</h3>
                  <p class="catalog-meta num">
                    {itemYear(item)} · {itemRuntime(item)}
                  </p>
                  <p class="catalog-license">{item.licenseLabel}</p>
                  <p class="catalog-source">{hostOf(item.sourcePage)}</p>
                </div>
              </article>
            {/each}
          </div>
          {#if catalog.dropped > 0}
            <p class="panel-note warning-note">
              {catalog.dropped} bad {catalog.dropped === 1 ? "row was" : "rows were"} dropped
              with a log line. The host did not crash.
            </p>
          {/if}
        {/if}
      </section>
    </div>

    <aside class="extensions-side">
      <section class="panel" aria-labelledby="logs-title">
        <div class="panel-head">
          <div>
            <h2 id="logs-title">Logs</h2>
            <p>A compact local ring, 500 lines maximum.</p>
          </div>
          <button
            class="text-button"
            aria-expanded={logsOpen}
            aria-controls="extension-logs"
            onclick={() => builtin && void toggleLogs(builtin.id)}
            disabled={!builtin}
          >
            <Icon name="chevron-right" size={14} />
            <span>{logsOpen ? "Hide" : `Open${logCount > 0 ? ` (${logCount})` : ""}`}</span>
          </button>
        </div>
        {#if logsOpen}
          <div class="log-panel" id="extension-logs">
            <div class="log-head">
              <span>Newest first</span>
              <button class="text-button" onclick={() => builtin && void loadLogs(builtin.id, true)} disabled={logsBusy}>
                {logsBusy ? "Refreshing..." : "Refresh"}
              </button>
            </div>
            {#if logsError}
              <p class="log-error">{logsError}</p>
            {:else if logs.length === 0}
              <p class="log-empty">No log lines yet. Run a check or the catalog test.</p>
            {:else}
              <div class="log-list" role="log" aria-label="Extension logs">
                {#each logs as entry (entry.id)}
                  <div class="log-line" class:error={entry.level === "error"} class:warn={entry.level === "warn"}>
                    <span class="log-time num">{formatHistoryWhen(entry.createdAt)}</span>
                    <span class="log-level">{entry.level}</span>
                    <span class="log-message">{entry.message}</span>
                  </div>
                {/each}
              </div>
            {/if}
          </div>
        {:else}
          <p class="panel-note">
            Open the log ring after a health check or catalog test. Entries are
            local, capped and redacted before storage.
          </p>
        {/if}
      </section>

      <section class="panel" aria-labelledby="install-title">
        <div class="panel-head">
          <div>
            <h2 id="install-title">Install a package</h2>
            <p>Sideloaded <code>.mqx</code> files are the next slice.</p>
          </div>
          <span class="next-badge">Next slice</span>
        </div>
        <button class="button-paper install-button" disabled>
          <Icon name="plus" size={15} />
          Install .mqx
        </button>
        <p class="panel-note">
          The manifest and zip validation primitives are built and tested.
          Nothing is installed from a file in this build. There is no file
          picker, permission sheet or code path that accepts a package path.
        </p>
      </section>

      <section class="panel" aria-labelledby="limits-title">
        <div class="panel-head">
          <div>
            <h2 id="limits-title">Host limits</h2>
            <p>The sandbox is enforced in Rust, not by the manifest.</p>
          </div>
        </div>
        <div class="fact"><span>Deadline</span><span>8 s / 15 s for stream</span></div>
        <div class="fact"><span>Memory</span><span class="num">64 MB</span></div>
        <div class="fact"><span>Stack</span><span class="num">1 MB</span></div>
        <div class="fact"><span>Isolation</span><span>Fresh runtime per call</span></div>
        <div class="fact"><span>Network</span><span>Declared origins only</span></div>
        <div class="fact"><span>Storage</span><span>DPAPI, 1 MB maximum</span></div>
      </section>

      <section class="panel" aria-labelledby="legal-title">
        <div class="panel-head">
          <div>
            <h2 id="legal-title">Legal boundary</h2>
            <p>No extension can turn Marquee into a paid-stream player.</p>
          </div>
        </div>
        <p class="panel-note">
          Only catalog, metadata, availability and stream operations exist. A
          stream must be an allowlisted HTTPS media URL with a license label.
          There is no DRM, paid-service stream, torrent, filesystem, process,
          environment or ambient network access.
        </p>
      </section>
    </aside>
  </div>
</div>

<style>
  .extensions-head {
    margin-bottom: 24px;
  }

  .eyebrow-row {
    display: flex;
    align-items: center;
    gap: 10px;
  }

  .demo-chip {
    display: inline-flex;
    align-items: center;
    gap: 5px;
    padding: 2px 8px;
    border: 1px solid var(--line-strong);
    border-radius: 20px;
    color: var(--ink-2);
    font-size: 11px;
    font-weight: 600;
  }

  .demo-chip.live {
    border-color: var(--ink-2);
    color: var(--ink);
  }

  .subtitle {
    margin-top: 6px;
    color: var(--ink-2);
    font-size: 15px;
  }

  .page-notice {
    margin-bottom: 16px;
  }

  .extensions-layout {
    display: flex;
    gap: 28px;
    align-items: flex-start;
  }

  .extensions-main {
    display: flex;
    flex: 1;
    flex-direction: column;
    gap: 16px;
    max-width: 880px;
    min-width: 0;
  }

  .extensions-side {
    display: flex;
    flex: none;
    flex-direction: column;
    gap: 16px;
    width: 330px;
    position: sticky;
    top: 72px;
  }

  .panel {
    padding: 20px;
    border: 1px solid var(--line);
    border-radius: var(--radius-panel);
    background: var(--panel);
  }

  .panel-head {
    display: flex;
    align-items: flex-start;
    justify-content: space-between;
    gap: 16px;
    margin-bottom: 14px;
  }

  .panel-head h2 {
    font-size: 15px;
    font-weight: 600;
  }

  .panel-head p {
    margin-top: 2px;
    color: var(--muted);
    font-size: 13px;
  }

  .panel-head code {
    padding: 1px 4px;
    border-radius: 4px;
    background: var(--code-background, rgb(247 239 227 / 0.06));
    color: var(--ink-2);
    font-family: var(--font-mono, "Cascadia Mono", Consolas, monospace);
    font-size: 12px;
  }

  .state-summary {
    display: inline-flex;
    flex: none;
    align-items: center;
    gap: 8px;
    color: var(--muted);
    font-size: 13px;
    text-align: right;
  }

  .preview-badge {
    padding: 2px 7px;
    border: 1px solid var(--line-strong);
    border-radius: 20px;
    color: var(--ink-2);
    font-size: 10px;
    font-weight: 700;
    letter-spacing: 0.06em;
    text-transform: uppercase;
  }

  .panel-note {
    color: var(--muted);
    font-size: 13px;
    line-height: 1.55;
  }

  .extension-card {
    padding: 16px;
    border: 1px solid var(--line-strong);
    border-radius: 12px;
    background: var(--bg-2);
  }

  .extension-top {
    display: flex;
    gap: 14px;
    align-items: flex-start;
  }

  .extension-icon {
    display: grid;
    flex: none;
    place-items: center;
    width: 54px;
    height: 54px;
    border: 1px solid var(--line-strong);
    border-radius: 10px;
    background: linear-gradient(145deg, rgb(245 165 36 / 0.18), rgb(23 18 9 / 0.9));
    color: var(--champagne);
  }

  .extension-copy {
    min-width: 0;
    flex: 1;
  }

  .extension-title-row {
    display: flex;
    flex-wrap: wrap;
    align-items: center;
    gap: 8px;
  }

  .extension-title-row h3 {
    font-family: var(--font-display);
    font-size: 24px;
    font-weight: 600;
    line-height: 1.1;
  }

  .trust-badge,
  .enabled-badge,
  .next-badge {
    padding: 2px 7px;
    border: 1px solid var(--line-strong);
    border-radius: 20px;
    color: var(--ink-2);
    font-size: 10px;
    font-weight: 700;
    letter-spacing: 0.06em;
    text-transform: uppercase;
    white-space: nowrap;
  }

  .trust-badge.builtin {
    border-color: rgb(232 196 122 / 0.5);
    color: var(--champagne);
  }

  .enabled-badge {
    color: var(--muted);
  }

  .enabled-badge.on {
    color: #b7d6a8;
  }

  .extension-id {
    display: flex;
    flex-wrap: wrap;
    gap: 5px;
    margin-top: 4px;
    color: var(--muted);
    font-size: 12px;
  }

  .extension-description {
    max-width: 640px;
    margin-top: 7px;
    color: var(--ink-2);
    font-size: 13px;
    line-height: 1.5;
  }

  .chip-row {
    display: flex;
    flex-wrap: wrap;
    gap: 6px;
    margin-top: 10px;
  }

  .chip.legal {
    border-color: rgb(232 196 122 / 0.35);
    color: var(--champagne);
  }

  .fact-grid {
    display: grid;
    grid-template-columns: repeat(4, minmax(0, 1fr));
    gap: 1px;
    margin-top: 14px;
    overflow: hidden;
    border: 1px solid var(--line);
    border-radius: 10px;
    background: var(--line);
  }

  .fact-grid .fact {
    display: flex;
    flex-direction: column;
    gap: 2px;
    padding: 9px 10px;
    background: var(--bg);
    font-size: 12px;
  }

  .fact-grid .fact span:first-child {
    color: var(--muted);
    font-size: 11px;
    letter-spacing: 0.04em;
    text-transform: uppercase;
  }

  .mono {
    font-family: var(--font-mono, "Cascadia Mono", Consolas, monospace);
    font-size: 11px;
  }

  .health-row {
    display: flex;
    gap: 10px;
    align-items: flex-start;
    margin-top: 12px;
    padding: 10px 12px;
    border: 1px solid var(--line);
    border-radius: 10px;
    background: var(--panel);
  }

  .health-icon {
    display: grid;
    flex: none;
    place-items: center;
    width: 24px;
    height: 24px;
    border-radius: 50%;
    color: var(--ink-2);
  }

  .health-row:not(.failed) .health-icon {
    color: #b7d6a8;
  }

  .health-row.failed .health-icon {
    color: #e7a08b;
  }

  .health-copy {
    display: flex;
    flex-direction: column;
    gap: 1px;
    min-width: 0;
    font-size: 13px;
  }

  .health-copy b {
    font-size: 11px;
    font-weight: 700;
    letter-spacing: 0.08em;
    text-transform: uppercase;
    color: var(--muted);
  }

  .health-copy span {
    color: var(--ink-2);
    line-height: 1.45;
  }

  .health-copy .health-error {
    color: #e7a08b;
  }

  .extension-actions {
    display: flex;
    flex-wrap: wrap;
    align-items: center;
    gap: 14px;
    margin-top: 14px;
  }

  .extension-actions .button-paper {
    min-height: 38px;
    padding: 8px 16px;
    border-radius: 10px;
    font-size: 13px;
  }

  .extension-actions button:disabled {
    opacity: 0.5;
    cursor: default;
    transform: none;
  }

  .text-button {
    display: inline-flex;
    align-items: center;
    gap: 4px;
    color: var(--muted);
    font-size: 13px;
    font-weight: 500;
  }

  .text-button:hover:not(:disabled) {
    color: var(--ink);
  }

  .log-panel {
    margin-top: 4px;
  }

  .log-head {
    display: flex;
    align-items: center;
    justify-content: space-between;
    gap: 14px;
    color: var(--muted);
    font-size: 12px;
  }

  .log-list {
    display: flex;
    flex-direction: column;
    gap: 1px;
    max-height: 250px;
    margin-top: 8px;
    overflow-y: auto;
    border: 1px solid var(--line);
    border-radius: 10px;
    background: var(--bg);
  }

  .log-line {
    display: grid;
    grid-template-columns: minmax(0, 1fr) auto;
    gap: 2px 8px;
    padding: 7px 9px;
    border-bottom: 1px solid var(--line);
    font-size: 11px;
  }

  .log-line:last-child {
    border-bottom: 0;
  }

  .log-time {
    overflow: hidden;
    color: var(--muted);
    text-overflow: ellipsis;
    white-space: nowrap;
  }

  .log-level {
    color: var(--ink-2);
    font-size: 9px;
    font-weight: 700;
    letter-spacing: 0.06em;
    text-transform: uppercase;
  }

  .log-message {
    grid-column: 1 / -1;
  }

  .log-line.warn .log-level {
    color: #d6a15a;
  }

  .log-line.error .log-level {
    color: #e7a08b;
  }

  .log-message {
    color: var(--ink-2);
    overflow-wrap: anywhere;
  }

  .log-error,
  .log-empty {
    margin-top: 8px;
    color: var(--muted);
    font-size: 12px;
  }

  .log-error {
    color: #e7a08b;
  }

  .catalog-grid {
    display: grid;
    grid-template-columns: repeat(3, minmax(0, 1fr));
    gap: 12px;
  }

  .catalog-card {
    overflow: hidden;
    border: 1px solid var(--line);
    border-radius: var(--radius-art);
    background: var(--bg-2);
  }

  .catalog-art {
    position: relative;
    aspect-ratio: 16 / 9;
    overflow: hidden;
    border-radius: var(--radius-art) var(--radius-art) 0 0;
    background: linear-gradient(135deg, #3a2b14, #1e1710);
  }

  .catalog-mark {
    position: absolute;
    top: 8px;
    left: 8px;
    padding: 3px 7px;
    border: 1px solid rgb(232 196 122 / 0.5);
    border-radius: 20px;
    background: rgb(8 5 2 / 0.74);
    color: var(--champagne);
    font-size: 9px;
    font-weight: 700;
    letter-spacing: 0.08em;
    text-transform: uppercase;
  }

  .catalog-copy {
    padding: 11px 12px 13px;
  }

  .catalog-kind {
    color: var(--muted);
    font-size: 10px;
    font-weight: 700;
    letter-spacing: 0.1em;
    text-transform: uppercase;
  }

  .catalog-copy h3 {
    margin-top: 2px;
    overflow: hidden;
    color: var(--ink);
    font-size: 15px;
    font-weight: 600;
    text-overflow: ellipsis;
    white-space: nowrap;
  }

  .catalog-meta,
  .catalog-source {
    margin-top: 2px;
    overflow: hidden;
    color: var(--muted);
    font-size: 12px;
    text-overflow: ellipsis;
    white-space: nowrap;
  }

  .catalog-license {
    margin-top: 7px;
    color: var(--ink-2);
    font-size: 12px;
    line-height: 1.4;
  }

  .catalog-source {
    margin-top: 5px;
  }

  .key-message {
    margin-top: 12px;
    color: var(--ink-2);
    font-size: 13px;
    line-height: 1.5;
  }

  .key-message.error {
    color: #e7a08b;
  }

  .key-message.success {
    color: #b7d6a8;
  }

  .warning-note {
    margin-top: 10px;
    color: #d6a15a;
  }

  .install-button {
    width: 100%;
    opacity: 0.5;
    cursor: default;
    transform: none;
  }

  .install-button:disabled {
    transform: none;
  }

  .next-badge {
    color: #d6a15a;
    border-color: rgb(214 161 90 / 0.4);
  }

  .fact {
    display: flex;
    justify-content: space-between;
    gap: 14px;
    padding: 7px 0;
    border-bottom: 1px solid var(--line);
    font-size: 13px;
  }

  .fact:last-of-type {
    border-bottom: 0;
  }

  .fact span:first-child {
    color: var(--muted);
  }

  .fact span:last-child {
    text-align: right;
  }

  @media (max-width: 1220px) {
    .extensions-layout {
      flex-direction: column;
    }

    .extensions-main {
      max-width: none;
      width: 100%;
    }

    .extensions-side {
      position: static;
      display: grid;
      grid-template-columns: repeat(2, minmax(0, 1fr));
      width: 100%;
    }
  }

  @media (max-width: 860px) {
    .catalog-grid,
    .extensions-side,
    .fact-grid {
      grid-template-columns: 1fr;
    }
  }
</style>
