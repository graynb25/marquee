<script lang="ts">
  import { onMount } from "svelte";
  import {
    describeApiError,
    tmdbClearKey,
    tmdbSetKey,
    tmdbTestKey,
  } from "../api";
  import { providers } from "../data/demo";
  import { getAppInfo, isTauri, type AppInfo } from "../ipc";
  import { router } from "../router.svelte";
  import { app } from "../state/app.svelte";
  import AttributionFooter from "./AttributionFooter.svelte";
  import Icon from "./Icon.svelte";
  import ProviderMark from "./ProviderMark.svelte";

  let appInfo = $state<AppInfo | null>(null);
  let keyInput = $state("");
  let keyMessage = $state("");
  let keyTone = $state<"info" | "success" | "error">("info");
  let keyBusy = $state<"save" | "test" | "clear" | null>(null);

  const streaming = $derived(providers.filter((provider) => !provider.local));
  const local = $derived(providers.filter((provider) => provider.local));
  const desktop = $derived(isTauri());
  const live = $derived(!app.demo);

  onMount(() => {
    void app.initRuntime();
    void getAppInfo()
      .then((info) => {
        appInfo = info;
      })
      .catch(() => {
        appInfo = null;
      });
  });

  function keyKindLabel(kind: string): string {
    if (kind === "api_key") return "v3 API key";
    if (kind === "read_token") return "v4 read token";
    return "none";
  }

  async function saveKey(): Promise<void> {
    const candidate = keyInput.trim();
    if (candidate.length === 0) {
      keyMessage = "Enter a TMDB key first.";
      keyTone = "error";
      return;
    }
    keyBusy = "save";
    keyMessage = "";
    try {
      const result = await tmdbSetKey(candidate);
      keyInput = "";
      app.applyKeyResult(result);
      keyMessage = result.demoMode
        ? "The key was saved, but TMDB is not usable yet. Check the key and try Test."
        : "Key saved. Live data is now on.";
      keyTone = result.demoMode ? "error" : "success";
    } catch (error) {
      keyMessage = describeApiError(error);
      keyTone = "error";
    } finally {
      keyBusy = null;
    }
  }

  async function testKey(): Promise<void> {
    const candidate = keyInput.trim();
    keyBusy = "test";
    keyMessage = "";
    try {
      const result = await tmdbTestKey(candidate.length > 0 ? candidate : undefined);
      keyMessage = result.ok
        ? `TMDB accepted the ${keyKindLabel(result.keyKind)}.`
        : result.message;
      keyTone = result.ok ? "success" : "error";
    } catch (error) {
      keyMessage = describeApiError(error);
      keyTone = "error";
    } finally {
      keyBusy = null;
    }
  }

  async function clearKey(): Promise<void> {
    keyBusy = "clear";
    keyMessage = "";
    try {
      const result = await tmdbClearKey();
      keyInput = "";
      app.applyKeyResult(result);
      keyMessage = "Key cleared. Using the demo catalogue.";
      keyTone = "info";
    } catch (error) {
      keyMessage = describeApiError(error);
      keyTone = "error";
    } finally {
      keyBusy = null;
    }
  }

  function resetDemo(): void {
    app.resetDemo();
    keyMessage = "";
    keyTone = "info";
  }

  async function previewFirstRun(): Promise<void> {
    await app.previewFirstRun();
    router.navigate("/home");
  }
</script>

<div class="page">
  <header class="settings-head">
    <div>
      <div class="eyebrow-row">
        <p class="eyebrow">App</p>
        <span class="demo-chip" class:live>
          <Icon name="info" size={13} />
          {app.demo ? "Demo catalogue" : "Live data"}
        </span>
      </div>
      <h1 class="page-title">Settings</h1>
      <p class="subtitle">
        Sources, region, metadata and the shape of this build.
      </p>
    </div>
  </header>

  <div class="settings-layout">
    <div class="settings-main">
      <section class="panel" aria-labelledby="appearance-title">
        <div class="panel-head">
          <div>
            <h2 id="appearance-title">Appearance</h2>
            <p>Ember dark is the signature theme for v1.</p>
          </div>
        </div>
        <div class="theme-row">
          <div class="theme-card active">
            <span class="theme-swatch dark" aria-hidden="true"></span>
            <span class="theme-copy">
              <b>Ember dark</b>
              <span>Warm near-black, paper text, amber signal.</span>
            </span>
            <span class="selected"><Icon name="check" size={14} /> On</span>
          </div>
          <button class="theme-card" disabled title="Ships after the Ember system settles">
            <span class="theme-swatch light" aria-hidden="true"></span>
            <span class="theme-copy">
              <b>Light</b>
              <span>Not in v1.</span>
            </span>
          </button>
          <button class="theme-card" disabled title="Ships after the Ember system settles">
            <span class="theme-swatch system" aria-hidden="true"></span>
            <span class="theme-copy">
              <b>System</b>
              <span>Not in v1.</span>
            </span>
          </button>
        </div>
        <p class="panel-note">
          Light and system themes arrive after the Ember token and contrast
          system is proven. Dark is the signature theme for now.
        </p>
      </section>

      <section class="panel" aria-labelledby="region-title">
        <div class="panel-head">
          <div>
            <h2 id="region-title">Region</h2>
            <p>Where availability is checked for offers and Home.</p>
          </div>
        </div>
        <label class="field">
          <span class="field-icon"><Icon name="globe" size={17} /></span>
          <span class="field-label">Availability region</span>
          <select
            value={app.region}
            onchange={(event) => {
              const target = event.currentTarget;
              if (target instanceof HTMLSelectElement) {
                void app.setRegion(target.value);
              }
            }}
          >
            <option value="US">United States</option>
            <option value="GB">United Kingdom</option>
            <option value="CA">Canada</option>
            <option value="AU">Australia</option>
            <option value="DE">Germany</option>
          </select>
        </label>
        <p class="panel-note">
          Region is saved on this device. Home refreshes the catalogue after a
          change.
        </p>
      </section>

      <section class="panel" aria-labelledby="sources-title">
        <div class="panel-head">
          <div>
            <h2 id="sources-title">Sources</h2>
            <p>Declare subscriptions, or connect a local server.</p>
          </div>
          <span class="state-summary num">
            {app.subscribedCount} subscribed · {app.localCount} connected
          </span>
        </div>

        <div class="source-group">
          <h3>Streaming</h3>
          {#each streaming as provider (provider.id)}
            {@const active = app.sourceState(provider.id) === "subscribed"}
            <div class="source-row">
              <span class="source-logo">
                <ProviderMark provider={provider} height={18} />
              </span>
              <span class="source-state" class:on={active}>{active ? "SUB" : "OFF"}</span>
              <button
                class="switch"
                role="switch"
                aria-checked={active}
                aria-label={`${active ? "Remove" : "Add"} ${provider.name} subscription`}
                onclick={() => app.toggleSubscribed(provider.id)}
              >
                <span class="switch-thumb"></span>
              </button>
            </div>
          {/each}
        </div>

        <div class="source-group local-group">
          <h3>Local servers</h3>
          {#each local as provider (provider.id)}
            {@const active = app.sourceState(provider.id) === "local"}
            <div class="source-row">
              <span class="source-logo local">
                <ProviderMark provider={provider} height={18} />
              </span>
              <span class="source-name">{provider.name}</span>
              <span class="source-state" class:on={active}>{active ? "LOCAL" : "OFF"}</span>
              <button
                class="switch"
                role="switch"
                aria-checked={active}
                aria-label={`${active ? "Disconnect" : "Connect"} ${provider.name}`}
                onclick={() => app.toggleLocal(provider.id)}
              >
                <span class="switch-thumb"></span>
              </button>
            </div>
          {/each}
          <p class="panel-note">
            The toggle is saved on this device. No Jellyfin or Plex server is
            contacted in this slice.
          </p>
        </div>
      </section>

      <section class="panel" aria-labelledby="metadata-title">
        <div class="panel-head">
          <div>
            <h2 id="metadata-title">Metadata</h2>
            <p>TMDB supplies artwork, scores and availability.</p>
          </div>
          <span class="key-status">
            {app.keyPresent
              ? `Key present · ${keyKindLabel(app.keyKind)}`
              : "No key stored"}
          </span>
        </div>
        <label class="field key-field" for="tmdb-key">
          <span class="field-icon"><Icon name="key" size={17} /></span>
          <span class="field-label">TMDB API key</span>
          <input
            id="tmdb-key"
            type="password"
            placeholder={app.keyPresent ? "Enter a new key to replace it" : "Paste your TMDB API key"}
            autocomplete="off"
            spellcheck="false"
            bind:value={keyInput}
            disabled={keyBusy !== null}
          />
        </label>
        <div class="key-actions">
          <button
            class="button-line"
            onclick={() => void saveKey()}
            disabled={keyBusy !== null}
          >
            {keyBusy === "save" ? "Saving..." : "Save key"}
          </button>
          <button
            class="text-button"
            onclick={() => void testKey()}
            disabled={keyBusy !== null}
          >
            {keyBusy === "test" ? "Testing..." : "Test"}
          </button>
          <button
            class="text-button"
            onclick={() => void clearKey()}
            disabled={keyBusy !== null || !app.keyPresent}
          >
            {keyBusy === "clear" ? "Clearing..." : "Clear"}
          </button>
        </div>
        {#if keyMessage}
          <p class="key-message" class:error={keyTone === "error"} class:success={keyTone === "success"} role="status">
            {keyMessage}
          </p>
        {/if}
        <p class="panel-note">
          {desktop
            ? "The key is stored in Windows Credential Manager. It is never written to the database, the page store or logs."
            : "Keys are stored by the desktop app. This browser preview reports a clear validation error and keeps using the demo catalogue."}
        </p>
      </section>

      <section class="panel" aria-labelledby="setup-title">
        <div class="panel-head">
          <div>
            <h2 id="setup-title">Setup and demo</h2>
            <p>Onboarding state, the demo catalogue and the first-run preview.</p>
          </div>
        </div>
        <div class="source-row">
          <span class="source-name">Onboarding complete</span>
          <span class="source-state" class:on={app.onboardingComplete}>
            {app.onboardingComplete ? "DONE" : "OPEN"}
          </span>
          <button
            class="switch"
            role="switch"
            aria-checked={app.onboardingComplete}
            aria-label="Mark onboarding complete"
            onclick={() => void app.setOnboardingComplete(!app.onboardingComplete)}
          >
            <span class="switch-thumb"></span>
          </button>
        </div>
        <div class="demo-actions">
          {#if app.liveData}
            <button class="button-line" onclick={() => app.useDemoCatalogue()}>
              <Icon name="layers" size={15} />
              Use demo catalogue
            </button>
          {:else if app.keyPresent}
            <button class="button-line" onclick={() => app.useLiveCatalogue()}>
              <Icon name="refresh" size={15} />
              Use live TMDB data
            </button>
          {/if}
          <button class="button-line" onclick={resetDemo}>
            <Icon name="refresh" size={15} />
            Reset demo data
          </button>
          <button class="button-line" onclick={() => void previewFirstRun()}>
            <Icon name="layers" size={15} />
            Preview first run
          </button>
        </div>
        <p class="panel-note">
          Preview first run clears subscriptions and local servers, then opens
          the zero-sources Home. Reset brings the demo catalogue state back.
        </p>
      </section>
    </div>

    <aside class="settings-side">
      <section class="panel" aria-labelledby="about-title">
        <div class="panel-head">
          <div>
            <h2 id="about-title">About</h2>
            <p>A local-first cinema shelf for Windows.</p>
          </div>
        </div>
        <div class="fact"><span>Version</span><span class="num">{app.appVersion || appInfo?.version || "0.1.0"}</span></div>
        <div class="fact"><span>Shell</span><span>{appInfo?.platform ?? "browser preview"}</span></div>
        <div class="fact"><span>Build</span><span>{app.demo ? "Demo catalogue" : "Live TMDB data"}</span></div>
        <div class="fact"><span>Stack</span><span>Tauri 2 · Rust · Svelte 5</span></div>
        <p class="panel-note about-note">
          The extension host, player, Jellyfin and Plex clients and provider
          deep links are intentionally not in this slice.
        </p>
      </section>

      <section class="panel" aria-labelledby="attribution-title">
        <div class="panel-head">
          <div>
            <h2 id="attribution-title">Data and attribution</h2>
            <p>Where the metadata comes from.</p>
          </div>
        </div>
        <div class="attribution-row">
          <span class="tmdb-badge">TMDB</span>
          <p>
            This product uses the TMDB API but is not endorsed or certified by
            TMDB. Availability data by JustWatch.
          </p>
        </div>
        <p class="panel-note">
          {app.demo
            ? "Demo metadata lives in the frontend. No TMDB request is made in demo mode."
            : "TMDB requests run in the desktop process. The key stays in Windows Credential Manager."}
        </p>
      </section>
    </aside>
  </div>

  <AttributionFooter flush />
</div>

<style>
  .settings-head {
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

  .settings-layout {
    display: flex;
    gap: 28px;
    align-items: flex-start;
  }

  .settings-main {
    display: flex;
    flex: 1;
    flex-direction: column;
    gap: 16px;
    max-width: 760px;
    min-width: 0;
  }

  .settings-side {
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

  .state-summary,
  .key-status {
    flex: none;
    color: var(--muted);
    font-size: 13px;
    text-align: right;
  }

  .panel-note {
    margin-top: 12px;
    color: var(--muted);
    font-size: 13px;
    line-height: 1.55;
  }

  .theme-row {
    display: grid;
    grid-template-columns: repeat(3, minmax(0, 1fr));
    gap: 10px;
  }

  .theme-card {
    display: flex;
    flex-direction: column;
    gap: 8px;
    align-items: flex-start;
    min-height: 112px;
    padding: 12px;
    border: 1px solid var(--line);
    border-radius: 10px;
    background: var(--bg-2);
    text-align: left;
  }

  .theme-card.active {
    border-color: var(--ink-2);
  }

  .theme-card:disabled {
    cursor: default;
    opacity: 0.55;
  }

  .theme-swatch {
    display: block;
    width: 100%;
    height: 34px;
    border-radius: 7px;
    border: 1px solid var(--line);
  }

  .theme-swatch.dark {
    background: linear-gradient(120deg, #0c0906, #2a1a0c 58%, #8a4e1b);
  }

  .theme-swatch.light {
    background: linear-gradient(120deg, #f7efe3, #d8c9b4);
  }

  .theme-swatch.system {
    background: linear-gradient(120deg, #0c0906 50%, #f7efe3 50%);
  }

  .theme-copy {
    display: flex;
    flex-direction: column;
    gap: 2px;
  }

  .theme-copy b {
    font-size: 13px;
    font-weight: 600;
  }

  .theme-copy span {
    color: var(--muted);
    font-size: 13px;
    line-height: 1.4;
  }

  .selected {
    display: inline-flex;
    align-items: center;
    gap: 4px;
    color: var(--ink-2);
    font-size: 11px;
    font-weight: 600;
  }

  .field {
    display: flex;
    align-items: center;
    gap: 10px;
    padding: 9px 12px;
    border: 1px solid var(--line-strong);
    border-radius: 10px;
    background: var(--bg);
  }

  .field-icon {
    flex: none;
    color: var(--muted);
  }

  .field-label {
    color: var(--ink-2);
    font-size: 13px;
    font-weight: 500;
  }

  select,
  input {
    flex: 1;
    min-width: 0;
    border: 0;
    outline: none;
    background: transparent;
    color: var(--ink);
    font-family: var(--font-ui);
    font-size: 13px;
    text-align: right;
  }

  select {
    cursor: pointer;
  }

  select option {
    background: var(--panel);
    color: var(--ink);
  }

  .key-field input::placeholder {
    color: var(--muted);
    text-align: left;
  }

  .key-actions {
    display: flex;
    align-items: center;
    gap: 14px;
    margin-top: 10px;
  }

  .key-actions button:disabled {
    opacity: 0.5;
    cursor: default;
  }

  .text-button {
    color: var(--muted);
    font-size: 13px;
    font-weight: 500;
  }

  .text-button:hover:not(:disabled) {
    color: var(--ink);
  }

  .key-message {
    margin-top: 8px;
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

  .source-group h3 {
    margin: 6px 0 4px;
    color: var(--muted);
    font-size: 11px;
    font-weight: 700;
    letter-spacing: 0.12em;
  }

  .source-group + .source-group {
    margin-top: 14px;
    padding-top: 8px;
    border-top: 1px solid var(--line);
  }

  .source-row {
    display: flex;
    align-items: center;
    gap: 10px;
    padding: 7px 0;
  }

  .source-logo {
    display: flex;
    flex: none;
    align-items: center;
    width: 92px;
    --provider-filter: none;
    --provider-opacity: 1;
    --provider-label: var(--ink-2);
  }

  .source-logo.local {
    width: 26px;
  }

  .source-name {
    flex: 1;
    min-width: 0;
    overflow: hidden;
    font-size: 13px;
    text-overflow: ellipsis;
    white-space: nowrap;
  }

  .source-state {
    flex: none;
    min-width: 42px;
    margin-left: auto;
    color: var(--muted);
    font-size: 11px;
    font-weight: 700;
    letter-spacing: 0.08em;
    text-align: right;
  }

  .source-state.on {
    color: var(--ink-2);
  }

  .switch {
    position: relative;
    flex: none;
    width: 36px;
    height: 20px;
    border: 1px solid var(--line-strong);
    border-radius: 20px;
    background: var(--bg);
    transition:
      background-color 150ms ease-out,
      border-color 150ms ease-out;
  }

  .switch[aria-checked="true"] {
    background: var(--ink);
    border-color: var(--ink);
  }

  .switch-thumb {
    position: absolute;
    top: 2px;
    left: 2px;
    width: 14px;
    height: 14px;
    border-radius: 50%;
    background: var(--muted);
    transition:
      transform 150ms ease-out,
      background-color 150ms ease-out;
  }

  .switch[aria-checked="true"] .switch-thumb {
    background: var(--bg);
    transform: translateX(16px);
  }

  .demo-actions {
    display: flex;
    flex-wrap: wrap;
    gap: 10px;
    margin-top: 12px;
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

  .about-note {
    margin-top: 10px;
  }

  .attribution-row {
    display: flex;
    gap: 12px;
    align-items: flex-start;
  }

  .attribution-row p {
    color: var(--muted);
    font-size: 13px;
    line-height: 1.55;
  }

  .tmdb-badge {
    flex: none;
    padding: 3px 7px;
    border: 1px solid var(--line-strong);
    border-radius: 5px;
    color: var(--ink);
    font-size: 11px;
    font-weight: 700;
    letter-spacing: 0.1em;
  }

  @media (max-width: 1220px) {
    .settings-layout {
      flex-direction: column;
    }

    .settings-main {
      max-width: none;
      width: 100%;
    }

    .settings-side {
      position: static;
      display: grid;
      grid-template-columns: repeat(2, minmax(0, 1fr));
      width: 100%;
    }

    .page-title {
      font-size: 48px;
    }
  }

  @media (max-width: 760px) {
    .theme-row,
    .settings-side {
      grid-template-columns: 1fr;
    }
  }
</style>
