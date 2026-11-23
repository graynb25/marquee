<script lang="ts">
  import {
    describeApiError,
    extensionList,
    extensionRunPstream,
    isOfflineError,
    setPendingPstreamSelection,
    type ExtensionInfo,
    type PstreamPickerGroup,
    type PstreamPickerStream,
  } from "../api";
  import { aetherMarks, aetherSourceLabel } from "../aether";
  import { watchPath } from "../player/sources";
  import { router } from "../router.svelte";
  import { app } from "../state/app.svelte";
  import { isTauri } from "../ipc";
  import { openPstreamExternalUrl, pstreamQualityLabel } from "../pstream";
  import DataNotice from "./DataNotice.svelte";
  import Icon from "./Icon.svelte";

  let {
    titleId,
    tmdbId,
    mediaType,
    season = null,
    episode = null,
    imdbId = null,
  }: {
    titleId: string;
    tmdbId: number | null;
    mediaType: "movie" | "series";
    season?: number | null;
    episode?: number | null;
    imdbId?: string | null;
  } = $props();

  let status = $state<"loading" | "ready" | "error">("loading");
  let groups = $state<PstreamPickerGroup[]>([]);
  let extensionMeta = $state<Record<string, ExtensionInfo>>({});
  let error = $state("");
  let offline = $state(false);
  let openingId = $state<string | null>(null);
  let seq = 0;

  const desktop = $derived(isTauri());
  const streams = $derived(groups.flatMap((group) => group.streams));
  const embeds = $derived(
    groups.flatMap((group) =>
      group.embeds.map((url, embedIndex) => ({
        url,
        embedIndex,
        extensionId: group.extensionId,
        extensionName: group.extensionName,
        canPlay: (() => {
          const resolver = extensionMeta[group.embedResolvers[embedIndex] ?? group.extensionId];
          return resolver?.enabled === true && resolver.embedResolver;
        })(),
      })),
    ),
  );
  const playableEmbeds = $derived(embeds.filter((item) => item.canPlay).length);
  const proxyCount = $derived(streams.filter((item) => item.needsProxy).length);
  const subtitleCount = $derived(streams.filter((item) => item.hasCaptions).length);

  function groupSourceLabel(extensionId: string): string {
    const info = extensionMeta[extensionId];
    if (!info) return "P-Stream";
    return aetherSourceLabel(info);
  }

  function groupMarks(extensionId: string): string[] {
    const info = extensionMeta[extensionId];
    if (!info) return [];
    return aetherMarks(info.aether ?? null);
  }

  $effect(() => {
    void load(tmdbId, mediaType, season, episode, imdbId);
  });

  async function load(
    tmdb: number | null,
    type: "movie" | "series",
    seasonValue: number | null,
    episodeValue: number | null,
    imdb: string | null,
  ): Promise<void> {
    const current = ++seq;
    status = "loading";
    error = "";
    offline = false;
    groups = [];
    if (!desktop) {
      status = "ready";
      return;
    }
    if (tmdb === null || tmdb <= 0) {
      status = "ready";
      return;
    }
    try {
      const installed = await extensionList();
      const pstreamExtensions = installed.filter(
        (entry: ExtensionInfo) =>
          entry.enabled &&
          entry.apiVersion === "1.1" &&
          entry.capabilities.includes("pstream"),
      );
      if (current !== seq) return;
      const meta: Record<string, ExtensionInfo> = {};
      for (const entry of installed) meta[entry.id] = entry;
      extensionMeta = meta;
      if (pstreamExtensions.length === 0) {
        if (current !== seq) return;
        groups = [];
        status = "ready";
        return;
      }
      const collected: PstreamPickerGroup[] = [];
      for (const extension of pstreamExtensions) {
        try {
          const result = await extensionRunPstream(extension.id, {
            tmdbId: tmdb,
            type,
            season: type === "series" ? (seasonValue ?? 0) : null,
            episode: type === "series" ? (episodeValue ?? 1) : null,
            imdbId: imdb,
          });
          const mapped: PstreamPickerStream[] = result.pstreams.map((stream, index) => ({
            url: stream.url,
            kind: stream.kind,
            needsProxy: stream.needsProxy,
            hasCaptions: stream.captions.length > 0,
            captions: stream.captions.map((caption) => ({
              url: caption.url,
              lang: caption.lang,
              label: caption.label,
            })),
            sourceLabel: extension.name,
            extensionId: extension.id,
            extensionName: extension.name,
            streamIndex: index,
          }));
          collected.push({
            extensionId: extension.id,
            extensionName: extension.name,
            streams: mapped,
            embeds: result.embeds ?? [],
            embedResolvers: result.embedResolvers ?? [],
          });
        } catch (caught) {
          if (isOfflineError(caught)) throw caught;
          // One bad package never blocks the rest. The log keeps the reason.
        }
      }
      if (current !== seq) return;
      groups = collected;
      status = "ready";
    } catch (caught) {
      if (current !== seq) return;
      error = describeApiError(caught);
      offline = isOfflineError(caught);
      status = "error";
    }
  }

  function retry(): void {
    void load(tmdbId, mediaType, season, episode, imdbId);
  }

  function streamKey(item: PstreamPickerStream): string {
    return `${item.extensionId}:${item.streamIndex}:${item.kind}`;
  }

  function playStream(item: PstreamPickerStream): void {
    if (!tmdbId) return;
    setPendingPstreamSelection({
      extensionId: item.extensionId,
      tmdbId,
      type: mediaType,
      season: mediaType === "series" ? (season ?? 0) : null,
      episode: mediaType === "series" ? (episode ?? 1) : null,
      streamIndex: item.streamIndex,
      embedIndex: null,
      titleId,
    });
    router.navigate(watchPath(titleId));
  }

  /**
   * A source that only finds an embed link plays it in Marquee when the
   * package also defines `pstream.embed`. The page sends the index of the link;
   * Rust reloads the resolve result and reads the URL itself.
   */
  function playEmbed(item: {
    extensionId: string;
    embedIndex: number;
    canPlay: boolean;
  }): void {
    if (!tmdbId || !item.canPlay) return;
    setPendingPstreamSelection({
      extensionId: item.extensionId,
      tmdbId,
      type: mediaType,
      season: mediaType === "series" ? (season ?? 0) : null,
      episode: mediaType === "series" ? (episode ?? 1) : null,
      streamIndex: 0,
      embedIndex: item.embedIndex,
      titleId,
    });
    router.navigate(watchPath(titleId));
  }

  async function openEmbed(extensionId: string, url: string): Promise<void> {
    openingId = `${extensionId}:${url}`;
    try {
      const opened = await openPstreamExternalUrl(extensionId, url);
      app.showNotice({
        tone: "info",
        title: "Source link opened",
        body: `Your browser is opening ${opened.displayHost}.`,
      });
    } catch (caught) {
      app.showNotice({
        tone: "warning",
        title: "The source link could not open",
        body: describeApiError(caught),
      });
    } finally {
      openingId = null;
    }
  }
</script>

<div class="pstream-block">
  {#if !desktop}
    <p class="pstream-note">P-Stream and Aether run in the desktop app. This preview keeps a desktop only note.</p>
  {:else if status === "loading"}
    <p class="pstream-note" role="status">Reading enabled P-Stream and Aether extensions.</p>
    <div class="pstream-loading" aria-hidden="true">
      <span></span><span></span>
    </div>
  {:else if status === "error"}
    <DataNotice
      title={offline ? "You are offline" : "P-Stream results could not load"}
      body={error}
      actionLabel="Try again"
      onAction={retry}
    />
  {:else if tmdbId === null || tmdbId <= 0}
    <div class="pstream-empty">
      <span class="empty-icon" aria-hidden="true"><Icon name="info" size={18} /></span>
      <div>
        <h4>No P-Stream match for this title</h4>
        <p>This title has no TMDB id yet, so no P-Stream or Aether package can be queried.</p>
      </div>
    </div>
  {:else if streams.length === 0 && embeds.length === 0}
    <div class="pstream-empty">
      <span class="empty-icon" aria-hidden="true"><Icon name="info" size={18} /></span>
      <div>
        <h4>No P-Stream results for this title</h4>
        <p>Enabled API 1.1 pstream packages returned no playable file and no source link. A package plays in Marquee when <code>pstream.resolve</code> returns a file, or returns a link and also defines <code>pstream.embed</code>. Add a package in Sources, or use an official handoff below.</p>
      </div>
    </div>
  {:else}
    <p class="pstream-meta num">
      {streams.length} {streams.length === 1 ? "stream" : "streams"} · {proxyCount} via proxy · {subtitleCount} with subtitles · {embeds.length} source {embeds.length === 1 ? "link" : "links"}
    </p>
    {#if streams.length > 0}
      <ul class="pstream-list">
        {#each streams as item (streamKey(item))}
          <li class="pstream-row">
            <div class="pstream-main">
              <span class="pstream-quality">{pstreamQualityLabel(item)}</span>
              <span class="pstream-addon">{item.sourceLabel} · {groupSourceLabel(item.extensionId)}</span>
              <span class="pstream-tags">
                <span class="tag kind">{item.kind.toUpperCase()}</span>
                {#if item.needsProxy}
                  <span class="tag proxy">Via proxy</span>
                {:else}
                  <span class="tag direct">Direct</span>
                {/if}
                {#if item.hasCaptions}
                  <span class="tag subs">Subtitles ({item.captions.length})</span>
                {/if}
                {#each groupMarks(item.extensionId) as mark (mark)}
                  <span class="tag subs">{mark}</span>
                {/each}
                <span class="tag handoff-note">Plays in Marquee</span>
              </span>
            </div>
            <button
              class="button-line pstream-open"
              type="button"
              onclick={() => playStream(item)}
              disabled={openingId !== null}
              aria-label={`Play ${pstreamQualityLabel(item)} from ${item.sourceLabel} in Marquee`}
              title="Play this P-Stream file in Marquee. Proxy streams never expose headers to the page."
            >
              <Icon name="play" size={14} />
              <span>Play</span>
            </button>
          </li>
        {/each}
      </ul>
    {/if}
    {#if embeds.length > 0}
      <p class="pstream-sub">
        {#if playableEmbeds > 0}
          {playableEmbeds} of {embeds.length} source {embeds.length === 1 ? "link plays" : "links play"} in Marquee. The rest open in your browser.
        {:else}
          Source links open in your browser. These packages find a link but do not define <code>pstream.embed</code>, so Marquee cannot turn one into a file.
        {/if}
      </p>
      <ul class="pstream-list">
        {#each embeds as embed (embed.extensionId + embed.url)}
          <li class="pstream-row">
            <div class="pstream-main">
              <span class="pstream-quality">Source link</span>
              <span class="pstream-addon">{embed.extensionName} · {groupSourceLabel(embed.extensionId)}</span>
              <span class="pstream-tags">
                <span class="tag handoff"><Icon name="external" size={11} /> Web link</span>
                {#if embed.canPlay}
                  <span class="tag handoff-note">Plays in Marquee</span>
                {:else}
                  <span class="tag handoff-note">Opens in browser</span>
                {/if}
              </span>
            </div>
            <div class="pstream-actions">
              {#if embed.canPlay}
                <button
                  class="button-line pstream-open"
                  type="button"
                  onclick={() => playEmbed(embed)}
                  disabled={openingId !== null}
                  aria-label={`Play the source link from ${embed.extensionName} in Marquee`}
                  title="Resolve this source link and play it in Marquee. The page sends the index, never the URL."
                >
                  <Icon name="play" size={14} />
                  <span>Play</span>
                </button>
              {/if}
              <button
                class="button-line pstream-open"
                type="button"
                onclick={() => void openEmbed(embed.extensionId, embed.url)}
                disabled={openingId !== null}
                aria-label={`Open source link from ${embed.extensionName} in your browser`}
                title="Open the source link in your browser. It never plays inside Marquee."
              >
                <Icon name="external" size={14} />
                <span>Open link</span>
              </button>
            </div>
          </li>
        {/each}
      </ul>
    {/if}
    <p class="pstream-foot">Proxy streams load through the loopback proxy. The page never sends custom headers.</p>
  {/if}
</div>

<style>
  .pstream-block {
    margin-top: 10px;
  }

  .pstream-note {
    color: var(--muted);
    font-size: 13px;
  }

  .pstream-loading {
    display: flex;
    flex-direction: column;
    gap: 8px;
    margin-top: 8px;
  }

  .pstream-loading span {
    display: block;
    height: 56px;
    border: 1px solid var(--line);
    border-radius: 12px;
    background: var(--panel);
  }

  .pstream-meta {
    color: var(--muted);
    font-size: 12px;
  }

  .pstream-sub {
    margin-top: 10px;
    color: var(--muted);
    font-size: 12px;
  }

  .pstream-list {
    display: flex;
    flex-direction: column;
    gap: 8px;
    margin: 10px 0 0;
    padding: 0;
    list-style: none;
  }

  .pstream-row {
    display: flex;
    gap: 12px;
    align-items: center;
    justify-content: space-between;
    padding: 10px 12px;
    border: 1px solid var(--line);
    border-radius: 12px;
    background: var(--panel);
  }

  .pstream-main {
    display: flex;
    flex-wrap: wrap;
    align-items: baseline;
    gap: 4px 8px;
    min-width: 0;
  }

  .pstream-quality {
    color: var(--ink);
    font-size: 14px;
    font-weight: 600;
  }

  .pstream-addon {
    color: var(--muted);
    font-size: 12px;
  }

  .pstream-tags {
    display: flex;
    flex-wrap: wrap;
    gap: 6px;
    align-items: center;
  }

  .tag {
    display: inline-flex;
    align-items: center;
    gap: 4px;
    padding: 2px 7px;
    border: 1px solid var(--line-strong);
    border-radius: 20px;
    font-size: 10px;
    font-weight: 700;
    letter-spacing: 0.06em;
    text-transform: uppercase;
  }

  .tag.kind {
    border-color: rgb(232 196 122 / 0.4);
    color: var(--champagne);
  }

  .tag.proxy {
    border-color: rgb(232 196 122 / 0.4);
    color: var(--champagne);
  }

  .tag.direct,
  .tag.subs {
    border-color: var(--line-strong);
    color: var(--ink-2);
  }

  .tag.handoff {
    border-color: var(--line-strong);
    color: var(--ink-2);
  }

  .tag.handoff-note {
    border: 0;
    padding-left: 0;
    color: var(--muted);
    font-weight: 500;
    text-transform: none;
    letter-spacing: 0;
  }

  .pstream-open {
    flex: none;
    min-height: 36px;
  }

  .pstream-actions {
    display: flex;
    flex: none;
    gap: 8px;
    align-items: center;
  }

  .pstream-open:disabled {
    opacity: 0.5;
    cursor: default;
    transform: none;
  }

  .pstream-foot {
    margin-top: 10px;
    color: var(--muted);
    font-size: 12px;
    line-height: 1.5;
  }

  .pstream-empty {
    display: flex;
    gap: 12px;
    padding: 14px;
    border: 1px solid var(--line);
    border-radius: 12px;
    background: var(--panel);
  }

  .empty-icon {
    display: grid;
    flex: none;
    place-items: center;
    width: 36px;
    height: 36px;
    border: 1px solid var(--line-strong);
    border-radius: 50%;
    color: var(--ink-2);
  }

  .pstream-empty h4 {
    font-size: 14px;
    font-weight: 600;
  }

  .pstream-empty p {
    margin-top: 3px;
    color: var(--muted);
    font-size: 13px;
    line-height: 1.55;
  }

  @media (prefers-reduced-motion: reduce) {
    .pstream-row,
    .pstream-open {
      transition: none;
    }
  }
</style>
