<script lang="ts">
  import type HlsType from "hls.js";
  import { onMount, tick } from "svelte";
  import {
    ApiCallError,
    apiErrorCode,
    describeApiError,
    extensionPlan,
    extensionProgressSet,
    mediaPlaybackOpen,
    mediaProgressSet,
    mediaTranscodeStop,
    peekPendingPstreamSelection,
    peekPendingStremioSelection,
    playerSource,
    progressSet,
    stremioAddonPlan,
    stremioAddonProgressSet,
    takePendingPstreamSelection,
    takePendingStremioSelection,
    titleDetail,
    type MediaPlaybackPlanOptions,
    type PlaybackPlan,
    type PlaybackSubtitle,
  } from "../api";
  import { formatRuntime } from "../format";
  import { parseJellyfinItemId } from "../jellyfin";
  import { parsePlexItemId } from "../plex";
  import { isBuiltinPlayableTitle } from "../player/sources";
  import {
    readPlaybackProgress,
    savePlaybackProgress,
  } from "../player/progress";
  import { router } from "../router.svelte";
  import { app } from "../state/app.svelte";
  import Icon from "./Icon.svelte";
  import WindowControls from "./WindowControls.svelte";

  let { id }: { id: string } = $props();

  let status = $state<"loading" | "ready" | "error">("loading");
  let plan = $state<PlaybackPlan | null>(null);
  let planError = $state("");
  let planErrorCode = $state("");
  let planExternalUrl = $state("");
  let mediaError = $state("");

  let rootEl = $state<HTMLDivElement>();
  let videoEl = $state<HTMLVideoElement>();
  let qualityMenuEl = $state<HTMLDivElement>();
  let qualityButtonEl = $state<HTMLButtonElement>();
  let playing = $state(false);
  let buffering = $state(true);
  let ended = $state(false);
  let current = $state(0);
  let duration = $state(0);
  let volume = $state(1);
  let muted = $state(false);
  let controlsVisible = $state(true);
  let fullscreen = $state(false);
  let pipSupported = $state(false);
  let inPip = $state(false);
  let subtitleMenuOpen = $state(false);
  let subtitleId = $state("off");
  let subtitleTracks = $state<PlaybackSubtitle[]>([]);
  let subtitleUrls: string[] = [];
  let subtitleGeneration = 0;
  let qualityMenuOpen = $state(false);
  let activeVariantId = $state("");
  let qualityNote = $state("");
  let resumeNote = $state("");

  let cancelled = false;
  let idleTimer: number | null = null;
  let resumeTimer: number | null = null;
  let qualityTimer: number | null = null;
  let pendingResumeSec: number | null = null;
  let lastSaved = 0;
  let hasStarted = false;
  let autoPlayPending = true;
  let resumePlayPending = false;
  let serverStopped = false;
  let hlsInstance: HlsType | null = null;
  let hlsModule: typeof import("hls.js").default | null = null;
  let hlsToken = 0;
  let hlsStartTimer: number | null = null;
  let transcodeStopSent = false;
  let planToken = 0;

  const isMediaServerPlan = $derived(
    Boolean(plan?.serverId && plan?.itemId),
  );
  const isPstreamPlan = $derived(
    Boolean(
      plan &&
        !plan.serverId &&
        plan.itemId &&
        plan.itemId.startsWith("pstream:") &&
        plan.sourceName,
    ),
  );
  const isStremioPlan = $derived(
    Boolean(
      plan && !plan.serverId && plan.itemId && plan.sourceName && !isPstreamPlan,
    ),
  );
  const isPlexTitle = $derived(parsePlexItemId(id) !== null);
  const mediaServerTitle = $derived(
    parseJellyfinItemId(id) !== null || isPlexTitle,
  );
  const transcodeLabel = $derived(
    planErrorCode === "PLEX_TRANSCODE_REQUIRED" ||
      planErrorCode === "PLEX_TRANSCODE_FAILED"
      ? "Plex"
      : "Jellyfin",
  );

  const progressPercent = $derived(
    duration > 0 ? Math.min(100, Math.max(0, (current / duration) * 100)) : 0,
  );
  const totalTime = $derived(duration > 0 ? duration : (plan?.durationSec ?? 0));
  const hasSubtitles = $derived(subtitleTracks.length > 0);
  const variants = $derived(plan?.variants ?? []);
  const activeVariant = $derived(
    variants.find((variant) => variant.id === activeVariantId) ??
      variants[0] ??
      null,
  );
  const activeVariantUrl = $derived(activeVariant?.url ?? plan?.url ?? "");
  const qualityBadge = $derived(
    activeVariant?.height
      ? activeVariant.height >= 2160
        ? "4K"
        : `${activeVariant.height}p`
      : plan?.kind === "hls"
        ? "HLS"
        : "Q",
  );
  const qualityLabel = $derived(activeVariant?.label ?? "Auto");
  const volumeIcon = $derived(
    muted || volume === 0 ? "volume-muted" : "volume",
  );

  function formatTime(value: number): string {
    if (!Number.isFinite(value) || value < 0) value = 0;
    const total = Math.floor(value);
    const hours = Math.floor(total / 3600);
    const minutes = Math.floor((total % 3600) / 60);
    const seconds = total % 60;
    const pad = (part: number) => String(part).padStart(2, "0");
    return hours > 0
      ? `${hours}:${pad(minutes)}:${pad(seconds)}`
      : `${minutes}:${pad(seconds)}`;
  }

  function readStoredVolume(): void {
    try {
      const raw = localStorage.getItem("marquee.player.volume");
      if (!raw) return;
      const value = Number(raw);
      if (Number.isFinite(value) && value >= 0 && value <= 1) {
        volume = value;
        muted = value === 0;
      }
    } catch {
      // Volume keeps its defaults when storage is unavailable.
    }
  }

  function storeVolume(): void {
    try {
      localStorage.setItem("marquee.player.volume", String(volume));
    } catch {
      // A blocked store only loses the preference.
    }
  }

  async function loadHls(): Promise<typeof import("hls.js").default | null> {
    if (hlsModule) return hlsModule;
    try {
      const module = await import("hls.js");
      hlsModule = module.default;
      return hlsModule;
    } catch {
      return null;
    }
  }

  function destroyHls(): void {
    hlsToken += 1;
    if (hlsStartTimer !== null) {
      window.clearTimeout(hlsStartTimer);
      hlsStartTimer = null;
    }
    if (hlsInstance) {
      hlsInstance.destroy();
      hlsInstance = null;
    }
  }

  async function stopTranscodeFor(
    activePlan: PlaybackPlan | null,
  ): Promise<void> {
    if (
      !activePlan ||
      activePlan.kind !== "hls" ||
      !activePlan.serverId ||
      !activePlan.playSessionId
    ) {
      return;
    }
    try {
      await mediaTranscodeStop(activePlan.serverId, activePlan.playSessionId);
    } catch {
      // An abandoned Plex transcode ends on its own; the player still stops.
    }
  }

  async function stopTranscode(
    activePlan: PlaybackPlan | null = plan,
  ): Promise<void> {
    if (!activePlan || activePlan.kind !== "hls" || transcodeStopSent) {
      return;
    }
    transcodeStopSent = true;
    await stopTranscodeFor(activePlan);
  }

  function showTranscodeFallback(
    activePlan: PlaybackPlan | null,
    message: string,
  ): void {
    if (activePlan) plan = activePlan;
    planError = message;
    planErrorCode = "PLEX_TRANSCODE_FAILED";
    planExternalUrl = activePlan?.sourcePage ?? "";
    mediaError = "";
    buffering = false;
    status = "error";
    destroyHls();
    void stopTranscode(activePlan);
  }

  async function probeHls(url: string): Promise<boolean> {
    if (!url) return false;
    const controller = new AbortController();
    const timeout = window.setTimeout(() => controller.abort(), 15000);
    try {
      const response = await fetch(url, {
        headers: { Accept: "application/vnd.apple.mpegurl, */*" },
        signal: controller.signal,
      });
      if (!response.ok) return false;
      const body = await response.text();
      return body.trimStart().startsWith("#EXTM3U");
    } catch {
      return false;
    } finally {
      window.clearTimeout(timeout);
    }
  }

  async function attachHls(
    video: HTMLVideoElement,
    url: string,
    activePlan: PlaybackPlan,
  ): Promise<void> {
    destroyHls();
    const token = hlsToken;
    const Hls = await loadHls();
    if (token !== hlsToken) return;
    if (!Hls || !Hls.isSupported()) {
      showTranscodeFallback(
        activePlan,
        "This build cannot decode HLS. Open the item in Plex instead.",
      );
      return;
    }
    const instance = new Hls({
      enableWorker: true,
      lowLatencyMode: false,
      backBufferLength: 90,
    });
    hlsInstance = instance;
    let networkRecovered = false;
    let mediaRecovered = false;
    instance.on(Hls.Events.MANIFEST_PARSED, () => {
      buffering = false;
    });
    instance.on(Hls.Events.ERROR, (_event, data) => {
      if (!data.fatal) return;
      if (data.type === Hls.ErrorTypes.NETWORK_ERROR && !networkRecovered) {
        networkRecovered = true;
        instance.startLoad();
        return;
      }
      if (data.type === Hls.ErrorTypes.MEDIA_ERROR && !mediaRecovered) {
        mediaRecovered = true;
        instance.recoverMediaError();
        return;
      }
      showTranscodeFallback(
        activePlan,
        "The Plex transcode stopped before playback could start. Open the item in Plex instead.",
      );
    });
    instance.loadSource(url);
    instance.attachMedia(video);
    hlsStartTimer = window.setTimeout(() => {
      hlsStartTimer = null;
      if (video.currentTime > 0.5 || video.readyState >= 3) return;
      showTranscodeFallback(
        activePlan,
        "The Plex transcode did not start. Open the item in Plex instead.",
      );
    }, 30000);
  }

  interface PlanLoadOptions {
    startPositionSec?: number | null;
    burnInStreamId?: string | null;
    subtitleId?: string;
  }

  async function loadPlan(options: PlanLoadOptions = {}): Promise<void> {
    const token = planToken + 1;
    planToken = token;
    const requestedSubtitleId = options.subtitleId ?? "off";
    status = "loading";
    clearSubtitleTracks();
    planError = "";
    planErrorCode = "";
    planExternalUrl = "";
    mediaError = "";
    serverStopped = false;
    transcodeStopSent = false;
    const request: MediaPlaybackPlanOptions = {
      subtitleStreamId: options.burnInStreamId ?? null,
      startPositionSec: options.startPositionSec ?? null,
    };
    try {
      const pendingStremio = peekPendingStremioSelection();
      const stremioForThisTitle = pendingStremio !== null && pendingStremio.titleId === id;
      if (stremioForThisTitle) {
        takePendingStremioSelection();
      }
      const pendingPstream = peekPendingPstreamSelection();
      const pstreamForThisTitle = pendingPstream !== null && pendingPstream.titleId === id;
      if (pstreamForThisTitle) {
        takePendingPstreamSelection();
      }
      let fetched: PlaybackPlan;
      if (stremioForThisTitle && pendingStremio !== null) {
        fetched = await stremioAddonPlan({
          addonId: pendingStremio.addonId,
          videoId: pendingStremio.videoId,
          streamIndex: pendingStremio.streamIndex,
          startPositionSec: options.startPositionSec ?? null,
        });
      } else if (pstreamForThisTitle && pendingPstream !== null) {
        fetched = await extensionPlan({
          extensionId: pendingPstream.extensionId,
          tmdbId: pendingPstream.tmdbId,
          type: pendingPstream.type,
          season: pendingPstream.season,
          episode: pendingPstream.episode,
          streamIndex: pendingPstream.streamIndex,
          embedIndex: pendingPstream.embedIndex,
          startPositionSec: options.startPositionSec ?? null,
        });
      } else {
        fetched = await playerSource(id, request);
      }
      if (cancelled || token !== planToken) {
        void stopTranscodeFor(fetched);
        return;
      }
      if (fetched.headers.length > 0) {
        plan = fetched;
        applyInitialVariant(fetched);
        planError =
          "This source needs request headers that the HTML5 player cannot send yet.";
        status = "error";
        return;
      }
      if (fetched.kind === "hls") {
        const Hls = await loadHls();
        if (cancelled || token !== planToken) {
          void stopTranscodeFor(fetched);
          return;
        }
        if (!Hls || !Hls.isSupported()) {
          plan = fetched;
          applyInitialVariant(fetched);
          duration = fetched.durationSec;
          showTranscodeFallback(
            fetched,
            "This build cannot decode HLS. Open the item in Plex instead.",
          );
          return;
        }
      }
      plan = fetched;
      applyInitialVariant(fetched);
      duration = fetched.durationSec;
      if (fetched.kind === "hls") {
        const variant =
          fetched.variants.find((entry) => entry.id === activeVariantId) ??
          fetched.variants[0];
        if (!(await probeHls(variant?.url ?? fetched.url))) {
          if (cancelled || token !== planToken) {
            void stopTranscodeFor(fetched);
            return;
          }
          showTranscodeFallback(
            fetched,
            "Plex did not return a playable HLS playlist for this file. Open it in Plex instead.",
          );
          return;
        }
      }
      if (cancelled || token !== planToken) {
        void stopTranscodeFor(fetched);
        return;
      }
      await loadSubtitleTracks(fetched.subtitles);
      await applyResume(fetched);
      status = "ready";
      await tick();
      applySubtitleSelection(requestedSubtitleId);
      if (videoEl) {
        videoEl.volume = volume;
        videoEl.muted = muted;
      }
    } catch (caught) {
      if (cancelled || token !== planToken) return;
      planError = describeApiError(caught);
      planErrorCode = apiErrorCode(caught) ?? "";
      planExternalUrl =
        caught instanceof ApiCallError ? (caught.externalUrl ?? "") : "";
      status = "error";
    }
  }

  function applyInitialVariant(fetched: PlaybackPlan): void {
    activeVariantId =
      fetched.variants.find(
        (variant) => variant.id === fetched.defaultVariantId,
      )?.id ??
      fetched.variants[0]?.id ??
      "";
  }

  function showQualityNote(message: string): void {
    qualityNote = message;
    if (qualityTimer !== null) window.clearTimeout(qualityTimer);
    qualityTimer = window.setTimeout(() => {
      qualityNote = "";
      qualityTimer = null;
    }, 3000);
  }

  async function toggleQualityMenu(): Promise<void> {
    qualityMenuOpen = !qualityMenuOpen;
    if (qualityMenuOpen) {
      subtitleMenuOpen = false;
      wake();
      await tick();
      qualityMenuEl
        ?.querySelector<HTMLButtonElement>("[aria-checked='true']")
        ?.focus();
      return;
    }
    wake();
    qualityButtonEl?.focus();
  }

  async function selectVariant(id: string): Promise<void> {
    const wasMenuOpen = qualityMenuOpen;
    qualityMenuOpen = false;
    if (wasMenuOpen) qualityButtonEl?.focus();
    if (!plan || !videoEl) {
      wake();
      return;
    }
    if (id === activeVariantId) {
      wake();
      return;
    }
    const target = variants.find((variant) => variant.id === id);
    if (!target) {
      wake();
      return;
    }

    const position = videoEl.currentTime;
    const wasPlaying = !videoEl.paused && !videoEl.ended;
    if (position > 0) void persist(false);

    mediaError = "";
    ended = false;
    buffering = true;
    pendingResumeSec = position > 1 ? position : null;
    resumePlayPending = wasPlaying;
    autoPlayPending = false;
    activeVariantId = id;
    showQualityNote(`Switched to ${target.label}`);
    wake();

    await tick();
    if (plan.kind !== "hls" && videoEl) videoEl.load();
  }

  function cycleVariant(): void {
    if (!plan || variants.length < 2) return;
    const index = variants.findIndex(
      (variant) => variant.id === activeVariantId,
    );
    const next = variants[(index + 1) % variants.length];
    if (next) void selectVariant(next.id);
  }

  async function applyResume(fetched: PlaybackPlan): Promise<void> {
    if (fetched.serverId || (fetched.itemId && !fetched.serverId && fetched.sourceName)) {
      const positionSec = fetched.resumePositionSec ?? 0;
      const expected = fetched.durationSec;
      if (
        positionSec < 5 ||
        (expected > 0 && positionSec >= expected * 0.95)
      ) {
        return;
      }
      pendingResumeSec = positionSec;
      resumeNote = `Resumed from ${formatTime(positionSec)}`;
      if (resumeTimer !== null) window.clearTimeout(resumeTimer);
      resumeTimer = window.setTimeout(() => {
        resumeNote = "";
        resumeTimer = null;
      }, 5000);
      return;
    }

    const local = readPlaybackProgress(fetched.titleId);
    let positionSec: number | null = null;
    let completed = false;

    if (local) {
      positionSec = local.positionSec;
      completed = local.completed;
    } else if (!app.demo && !isBuiltinPlayableTitle(fetched.titleId)) {
      // Live titles resume from playback_state through the title payload.
      try {
        const detail = await titleDetail({ id: fetched.titleId });
        const summary = detail.progress ?? detail.library?.progress ?? null;
        if (summary && summary.durationSec > 0) {
          positionSec = summary.positionSec;
          completed = summary.percent >= 90;
        }
      } catch {
        // A missing resume point never blocks playback.
      }
    }

    if (positionSec === null || positionSec < 5 || completed) return;
    const expected = local?.durationSec ?? fetched.durationSec;
    if (expected > 0 && positionSec >= expected * 0.95) return;
    pendingResumeSec = positionSec;
    resumeNote = `Resumed from ${formatTime(positionSec)}`;
    if (resumeTimer !== null) window.clearTimeout(resumeTimer);
    resumeTimer = window.setTimeout(() => {
      resumeNote = "";
      resumeTimer = null;
    }, 5000);
  }

  function parsePstreamItemId(itemId: string): {
    tmdbId: number;
    type: "movie" | "series";
    season: number | null;
    episode: number | null;
  } | null {
    const parts = itemId.split(":");
    if (parts.length !== 6 || parts[0] !== "pstream") return null;
    const tmdbId = Number.parseInt(parts[1] ?? "", 10);
    const type = parts[2];
    if (!Number.isFinite(tmdbId) || tmdbId <= 0) return null;
    if (type !== "movie" && type !== "series") return null;
    const season = Number.parseInt(parts[3] ?? "", 10);
    const episode = Number.parseInt(parts[4] ?? "", 10);
    if (!Number.isFinite(season) || !Number.isFinite(episode)) return null;
    return {
      tmdbId,
      type,
      season: type === "series" ? season : null,
      episode: type === "series" ? episode : null,
    };
  }

  async function persist(
    completed = false,
    event: "progress" | "stopped" = "progress",
  ): Promise<void> {
    if (!plan || !videoEl) return;
    const total =
      plan.kind === "hls" && plan.durationSec > 0
        ? plan.durationSec
        : Number.isFinite(videoEl.duration) && videoEl.duration > 0
          ? videoEl.duration
          : plan.durationSec;
    if (total <= 0) return;
    const position = Math.min(Math.max(0, videoEl.currentTime), total);
    if (position < 1 && !completed) return;

    if (isMediaServerPlan && plan.serverId && plan.itemId) {
      if (event === "stopped" && serverStopped) return;
      if (event === "stopped") serverStopped = true;
      app.recordPlayerProgress(plan.titleId, position, total);
      lastSaved = position;
      try {
        await mediaProgressSet({
          serverId: plan.serverId,
          itemId: plan.itemId,
          playSessionId: plan.playSessionId,
          event,
          positionSec: Math.round(position),
          durationSec: Math.round(total),
          paused: event === "progress" && !playing,
          played: completed || position / total >= 0.9,
          mediaSourceId: activeVariantId || null,
        });
      } catch (error) {
        if (event === "stopped") {
          app.announce(
            `Could not report playback to the media server. ${describeApiError(error)}`,
          );
        }
      }
      return;
    }

    if (isStremioPlan && plan.itemId && plan.sourceName) {
      if (event === "stopped" && serverStopped) return;
      if (event === "stopped") serverStopped = true;
      app.recordPlayerProgress(plan.titleId, position, total);
      lastSaved = position;
      try {
        await stremioAddonProgressSet({
          titleId: plan.titleId,
          videoId: plan.itemId,
          addonId: plan.sourceName,
          event,
          positionSec: Math.round(position),
          durationSec: Math.round(total),
          paused: event === "progress" && !playing,
        });
      } catch (error) {
        if (event === "stopped") {
          app.announce(`Could not save addon progress. ${describeApiError(error)}`);
        }
      }
      return;
    }

    if (isPstreamPlan && plan.itemId && plan.sourceName) {
      const parsed = parsePstreamItemId(plan.itemId);
      if (parsed) {
        if (event === "stopped" && serverStopped) return;
        if (event === "stopped") serverStopped = true;
        app.recordPlayerProgress(plan.titleId, position, total);
        lastSaved = position;
        try {
          await extensionProgressSet({
            extensionId: plan.sourceName,
            tmdbId: parsed.tmdbId,
            type: parsed.type,
            season: parsed.season,
            episode: parsed.episode,
            event,
            positionSec: Math.round(position),
            durationSec: Math.round(total),
            paused: event === "progress" && !playing,
          });
        } catch (error) {
          if (event === "stopped") {
            app.announce(`Could not save extension progress. ${describeApiError(error)}`);
          }
        }
        return;
      }
    }

    const local = app.demo || isBuiltinPlayableTitle(plan.titleId);
    if (local) {
      savePlaybackProgress({
        titleId: plan.titleId,
        positionSec: position,
        durationSec: total,
        completed: completed || position / total >= 0.9,
        updatedAt: Math.floor(Date.now() / 1000),
      });
    }
    app.recordPlayerProgress(plan.titleId, position, total);
    lastSaved = position;

    if (!local) {
      try {
        await progressSet({
          titleId: plan.titleId,
          positionSec: Math.round(position),
          durationSec: Math.round(total),
          completed: completed || position / total >= 0.9,
        });
      } catch (error) {
        app.announce(`Could not save progress. ${describeApiError(error)}`);
      }
    }
  }

  async function reportPlaying(): Promise<void> {
    if (!plan) return;
    if (isMediaServerPlan && plan.serverId && plan.itemId) {
      const total =
        plan.kind === "hls" && plan.durationSec > 0
          ? plan.durationSec
          : Number.isFinite(videoEl?.duration) && (videoEl?.duration ?? 0) > 0
            ? (videoEl?.duration ?? 0)
            : plan.durationSec;
      try {
        await mediaProgressSet({
          serverId: plan.serverId,
          itemId: plan.itemId,
          playSessionId: plan.playSessionId,
          event: "playing",
          positionSec: Math.round(videoEl?.currentTime ?? 0),
          durationSec: Math.round(total),
          paused: false,
          mediaSourceId: activeVariantId || null,
        });
      } catch {
        // A missed start report is retried by the 10 second progress cadence.
      }
      return;
    }
    if (isStremioPlan && plan.itemId && plan.sourceName) {
      const total =
        plan.kind === "hls" && plan.durationSec > 0
          ? plan.durationSec
          : Number.isFinite(videoEl?.duration) && (videoEl?.duration ?? 0) > 0
            ? (videoEl?.duration ?? 0)
            : plan.durationSec;
      try {
        await stremioAddonProgressSet({
          titleId: plan.titleId,
          videoId: plan.itemId,
          addonId: plan.sourceName,
          event: "playing",
          positionSec: Math.round(videoEl?.currentTime ?? 0),
          durationSec: Math.round(total),
          paused: false,
        });
      } catch {
        // A missed start report is retried by the 10 second progress cadence.
      }
      return;
    }
    if (isPstreamPlan && plan.itemId && plan.sourceName) {
      const parsed = parsePstreamItemId(plan.itemId);
      if (parsed) {
        const total =
          plan.kind === "hls" && plan.durationSec > 0
            ? plan.durationSec
            : Number.isFinite(videoEl?.duration) && (videoEl?.duration ?? 0) > 0
              ? (videoEl?.duration ?? 0)
              : plan.durationSec;
        try {
          await extensionProgressSet({
            extensionId: plan.sourceName,
            tmdbId: parsed.tmdbId,
            type: parsed.type,
            season: parsed.season,
            episode: parsed.episode,
            event: "playing",
            positionSec: Math.round(videoEl?.currentTime ?? 0),
            durationSec: Math.round(total),
            paused: false,
          });
        } catch {
          // A missed start report is retried by the 10 second progress cadence.
        }
        return;
      }
    }
  }

  async function openInMediaServer(): Promise<void> {
    const jellyfin = parseJellyfinItemId(id);
    const plex = parsePlexItemId(id);
    const parsed = jellyfin ?? plex;
    if (parsed) {
      try {
        await mediaPlaybackOpen(parsed.serverId, parsed.itemId);
      } catch (error) {
        app.announce(describeApiError(error));
      }
      return;
    }
    if (planExternalUrl) {
      window.open(planExternalUrl, "_blank", "noopener,noreferrer");
    }
  }

  async function attemptPlay(): Promise<void> {
    if (!videoEl) return;
    try {
      await videoEl.play();
    } catch {
      playing = false;
      showControls();
    }
  }

  async function togglePlay(): Promise<void> {
    if (!videoEl) return;
    if (ended) {
      ended = false;
      videoEl.currentTime = 0;
      current = 0;
    }
    if (videoEl.paused) {
      await attemptPlay();
    } else {
      videoEl.pause();
    }
    wake();
  }

  function replay(): void {
    if (!videoEl) return;
    ended = false;
    mediaError = "";
    if (plan?.kind === "hls") {
      const selected = subtitleTracks.find((track) => track.id === subtitleId);
      const streamId = selected?.burnIn ? burnInStreamId(selected) : null;
      transcodeStopSent = false;
      pendingResumeSec = null;
      current = 0;
      autoPlayPending = true;
      void loadPlan({
        startPositionSec: 0,
        burnInStreamId: streamId,
        subtitleId: selected ? subtitleId : "off",
      });
      return;
    }
    videoEl.currentTime = 0;
    current = 0;
    void attemptPlay();
  }

  function seekBy(delta: number): void {
    if (!videoEl) return;
    const total =
      Number.isFinite(videoEl.duration) && videoEl.duration > 0
        ? videoEl.duration
        : (plan?.durationSec ?? 0);
    if (total <= 0) return;
    const next = Math.min(
      Math.max(0, videoEl.currentTime + delta),
      Math.max(0, total - 0.25),
    );
    videoEl.currentTime = next;
    current = next;
    if (next < total - 0.5) ended = false;
    wake();
  }

  function onScrub(event: Event): void {
    const input = event.currentTarget;
    if (!(input instanceof HTMLInputElement) || !videoEl) return;
    const next = Number(input.value);
    if (!Number.isFinite(next)) return;
    videoEl.currentTime = next;
    current = next;
    if (next < totalTime - 0.5) ended = false;
  }

  function onVolumeInput(event: Event): void {
    const input = event.currentTarget;
    if (!(input instanceof HTMLInputElement) || !videoEl) return;
    const next = Math.min(1, Math.max(0, Number(input.value)));
    videoEl.volume = next;
    videoEl.muted = next === 0;
    volume = next;
    muted = next === 0;
    storeVolume();
  }

  function toggleMute(): void {
    if (!videoEl) return;
    if (videoEl.muted || videoEl.volume === 0) {
      videoEl.muted = false;
      if (videoEl.volume === 0) videoEl.volume = 1;
      volume = videoEl.volume;
      muted = false;
      storeVolume();
    } else {
      videoEl.muted = true;
      muted = true;
    }
    wake();
  }

  async function toggleFullscreen(): Promise<void> {
    if (!rootEl) return;
    try {
      if (document.fullscreenElement) {
        await document.exitFullscreen();
      } else {
        await rootEl.requestFullscreen();
      }
    } catch {
      app.announce("Fullscreen is not available in this window.");
    }
    wake();
  }

  async function togglePip(): Promise<void> {
    if (!videoEl || !pipSupported) return;
    try {
      if (document.pictureInPictureElement) {
        await document.exitPictureInPicture();
      } else {
        await videoEl.requestPictureInPicture();
      }
    } catch {
      app.announce("Picture in picture is not available for this video.");
    }
    wake();
  }

  function clearSubtitleTracks(): void {
    subtitleGeneration += 1;
    for (const url of subtitleUrls) URL.revokeObjectURL(url);
    subtitleUrls = [];
    subtitleTracks = [];
    subtitleId = "off";
  }

  function revokeSubtitleUrls(items: PlaybackSubtitle[]): void {
    for (const item of items) {
      if (item.url) URL.revokeObjectURL(item.url);
    }
  }

  async function loadSubtitleTracks(
    subtitles: PlaybackSubtitle[],
  ): Promise<void> {
    clearSubtitleTracks();
    if (subtitles.length === 0) return;
    const generation = subtitleGeneration;
    const loaded: PlaybackSubtitle[] = [];
    for (const subtitle of subtitles) {
      if (generation !== subtitleGeneration) {
        revokeSubtitleUrls(loaded);
        return;
      }
      if (subtitle.burnIn) {
        // The server renders image subtitles into the transcode. There is no
        // URL to fetch and no <track> to attach.
        loaded.push(subtitle);
        continue;
      }
      if (!subtitle.url) continue;
      try {
        const response = await fetch(subtitle.url, {
          headers: { Accept: "text/vtt, */*" },
        });
        if (!response.ok) continue;
        const text = await response.text();
        if (generation !== subtitleGeneration) {
          revokeSubtitleUrls(loaded);
          return;
        }
        const url = URL.createObjectURL(
          new Blob([text], { type: "text/vtt;charset=utf-8" }),
        );
        loaded.push({ ...subtitle, url });
      } catch {
        // A missing subtitle never blocks playback.
      }
    }
    if (generation !== subtitleGeneration) {
      revokeSubtitleUrls(loaded);
      return;
    }
    subtitleUrls = loaded
      .filter((item) => !item.burnIn && item.url)
      .map((item) => item.url);
    subtitleTracks = loaded;
  }

  function applySubtitleSelection(id: string): void {
    const exists =
      id === "off" || subtitleTracks.some((track) => track.id === id);
    subtitleId = exists ? id : "off";
    if (!videoEl) return;
    const textTracks = subtitleTracks.filter((track) => !track.burnIn);
    const selected =
      subtitleId === "off"
        ? -1
        : textTracks.findIndex((item) => item.id === subtitleId);
    const tracks = videoEl.textTracks;
    for (let index = 0; index < tracks.length; index += 1) {
      const track = tracks[index];
      if (!track) continue;
      track.mode = index === selected ? "showing" : "disabled";
    }
  }

  function selectedSubtitleTrack(): PlaybackSubtitle | null {
    return subtitleTracks.find((track) => track.id === subtitleId) ?? null;
  }

  function burnInIsActive(): boolean {
    return Boolean(selectedSubtitleTrack()?.burnIn && plan?.kind === "hls");
  }

  function burnInStreamId(track: PlaybackSubtitle): string | null {
    const match = /^plex-(\d{1,10})$/.exec(track.id);
    return match?.[1] ?? null;
  }

  async function replanAtCurrentPosition(
    nextSubtitleId: string,
    streamId: string | null,
  ): Promise<void> {
    if (!plan) return;
    const previous = plan;
    const position = videoEl?.currentTime ?? current;
    const wasPlaying =
      Boolean(videoEl && !videoEl.paused && !videoEl.ended) && !ended;
    if (videoEl && position > 0) void persist(false);
    if (previous.kind === "hls") {
      transcodeStopSent = true;
      await stopTranscodeFor(previous);
    }
    destroyHls();
    mediaError = "";
    ended = false;
    buffering = true;
    pendingResumeSec = position > 0.5 ? position : null;
    resumePlayPending = wasPlaying;
    autoPlayPending = false;
    await loadPlan({
      startPositionSec: position,
      burnInStreamId: streamId,
      subtitleId: nextSubtitleId,
    });
  }

  function setSubtitle(id: string): void {
    subtitleMenuOpen = false;
    qualityMenuOpen = false;
    if (!plan) {
      wake();
      return;
    }
    const target = subtitleTracks.find((track) => track.id === id) ?? null;
    if (id !== "off" && target?.burnIn) {
      const streamId = burnInStreamId(target);
      if (!streamId) {
        app.announce("That Plex subtitle track cannot be burned in.");
        wake();
        return;
      }
      if (plan.kind === "hls" && subtitleId === id) {
        applySubtitleSelection(id);
        wake();
        return;
      }
      void replanAtCurrentPosition(id, streamId);
      wake();
      return;
    }
    if (burnInIsActive()) {
      void replanAtCurrentPosition(id, null);
      wake();
      return;
    }
    applySubtitleSelection(id);
    wake();
  }

  function showControls(): void {
    controlsVisible = true;
    if (idleTimer !== null) {
      window.clearTimeout(idleTimer);
      idleTimer = null;
    }
  }

  function scheduleHide(): void {
    if (idleTimer !== null) window.clearTimeout(idleTimer);
    idleTimer = null;
    if (
      !playing ||
      subtitleMenuOpen ||
      qualityMenuOpen ||
      mediaError ||
      ended
    )
      return;
    idleTimer = window.setTimeout(() => {
      if (playing && !subtitleMenuOpen && !qualityMenuOpen) {
        controlsVisible = false;
      }
      idleTimer = null;
    }, 3000);
  }

  function wake(): void {
    controlsVisible = true;
    scheduleHide();
  }

  function onLoadedMetadata(): void {
    if (!videoEl) return;
    duration =
      plan?.kind === "hls" && plan.durationSec > 0
        ? plan.durationSec
        : Number.isFinite(videoEl.duration) && videoEl.duration > 0
          ? videoEl.duration
          : (plan?.durationSec ?? 0);
    if (pendingResumeSec !== null && duration > 0) {
      const target = Math.min(pendingResumeSec, Math.max(0, duration - 1));
      // Plex with copyts keeps the saved position in the transcode timeline.
      // When the offset is honored, do not seek a second time.
      const alreadyThere =
        plan?.kind === "hls" &&
        Math.abs(videoEl.currentTime - target) <= 3;
      if (alreadyThere) {
        current = videoEl.currentTime;
      } else {
        try {
          videoEl.currentTime = target;
          current = target;
        } catch {
          // Metadata can arrive without a seekable range; start from the top.
        }
      }
      pendingResumeSec = null;
    }
    buffering = false;
    if (resumePlayPending) {
      resumePlayPending = false;
      void attemptPlay();
    } else if (autoPlayPending) {
      autoPlayPending = false;
      void attemptPlay();
    }
  }

  function onTimeUpdate(): void {
    if (!videoEl) return;
    current = videoEl.currentTime;
    if (playing && Math.abs(current - lastSaved) >= 10) {
      void persist(false);
    }
  }

  function onPlay(): void {
    playing = true;
    ended = false;
    hasStarted = true;
    serverStopped = false;
    buffering = false;
    void reportPlaying();
    scheduleHide();
  }

  function onPause(): void {
    playing = false;
    showControls();
    if (hasStarted && !ended) void persist(false);
  }

  function onEnded(): void {
    playing = false;
    ended = true;
    buffering = false;
    showControls();
    void persist(true, "stopped");
    void stopTranscode();
  }

  function onWaiting(): void {
    buffering = true;
  }

  function onPlaying(): void {
    if (hlsStartTimer !== null) {
      window.clearTimeout(hlsStartTimer);
      hlsStartTimer = null;
    }
    buffering = false;
    playing = true;
    scheduleHide();
  }

  function onCanPlay(): void {
    buffering = false;
  }

  function onVolumeChange(): void {
    if (!videoEl) return;
    volume = videoEl.volume;
    muted = videoEl.muted || videoEl.volume === 0;
  }

  function onMediaError(): void {
    buffering = false;
    playing = false;
    const code = videoEl?.error?.code;
    mediaError =
      code === 1
        ? "Playback was interrupted."
        : code === 2
          ? "The video could not load. Check the connection and try again."
          : code === 3
            ? "This video could not be decoded. Advanced formats will use libmpv next."
            : "This source is not supported by the HTML5 player yet.";
    showControls();
  }

  function retryMedia(): void {
    mediaError = "";
    buffering = true;
    if (plan?.kind === "hls") {
      resumePlayPending = true;
      if (videoEl && activeVariantUrl) {
        void attachHls(videoEl, activeVariantUrl, plan);
      } else {
        autoPlayPending = true;
        void loadPlan();
      }
      wake();
      return;
    }
    if (videoEl) {
      if (videoEl.currentTime > 1) pendingResumeSec = videoEl.currentTime;
      resumePlayPending = true;
      videoEl.load();
      void attemptPlay();
    } else {
      autoPlayPending = true;
      void loadPlan();
    }
    wake();
  }

  function goBack(): void {
    if (plan && videoEl && videoEl.currentTime > 0) {
      void persist(false, "stopped");
    }
    destroyHls();
    void stopTranscode();
    const parsed = parseJellyfinItemId(id);
    if (parsed) {
      router.back(
        `/jellyfin/${encodeURIComponent(parsed.serverId)}/${encodeURIComponent(parsed.itemId)}`,
      );
      return;
    }
    const plex = parsePlexItemId(id);
    if (plex) {
      router.back(
        `/plex/${encodeURIComponent(plex.serverId)}/${encodeURIComponent(plex.itemId)}`,
      );
      return;
    }
    router.back(`/detail/${encodeURIComponent(id)}`);
  }

  function onKeydown(event: KeyboardEvent): void {
    if (event.defaultPrevented) return;
    if (event.ctrlKey || event.metaKey || event.altKey) return;
    const key = event.key.toLowerCase();

    if (key === "escape") {
      event.preventDefault();
      if (qualityMenuOpen) {
        qualityMenuOpen = false;
        qualityButtonEl?.focus();
        return;
      }
      if (subtitleMenuOpen) {
        subtitleMenuOpen = false;
        return;
      }
      if (document.fullscreenElement) {
        void document.exitFullscreen().catch(() => undefined);
        return;
      }
      goBack();
      return;
    }

    const target = event.target;
    if (
      target instanceof HTMLElement &&
      target.closest("[role='menu']") !== null
    ) {
      // Menu buttons keep their own activation keys.
      return;
    }

    if (key === " " || key === "k") {
      event.preventDefault();
      void togglePlay();
      return;
    }
    if (key === "j") {
      event.preventDefault();
      seekBy(-10);
      return;
    }
    if (key === "l") {
      event.preventDefault();
      seekBy(10);
      return;
    }
    if (key === "arrowleft" || key === "arrowright") {
      event.preventDefault();
      const step = event.shiftKey ? 60 : 10;
      seekBy(key === "arrowleft" ? -step : step);
      return;
    }
    if (key === "m") {
      event.preventDefault();
      toggleMute();
      return;
    }
    if (key === "q") {
      event.preventDefault();
      if (!event.repeat) cycleVariant();
      return;
    }
    if (key === "f") {
      event.preventDefault();
      void toggleFullscreen();
    }
  }

  function onFullscreenChange(): void {
    fullscreen = document.fullscreenElement === rootEl;
    wake();
  }

  function onVisibilityChange(): void {
    if (document.hidden && plan) void persist(false, "progress");
  }

  $effect(() => {
    const video = videoEl;
    if (!video) return;
    const onEnter = () => {
      inPip = true;
    };
    const onLeave = () => {
      inPip = false;
    };
    video.addEventListener("enterpictureinpicture", onEnter);
    video.addEventListener("leavepictureinpicture", onLeave);
    return () => {
      video.removeEventListener("enterpictureinpicture", onEnter);
      video.removeEventListener("leavepictureinpicture", onLeave);
    };
  });

  $effect(() => {
    const video = videoEl;
    const activePlan = plan;
    const url = activeVariantUrl;
    if (!video || !activePlan || status !== "ready") {
      destroyHls();
      return;
    }
    if (activePlan.kind !== "hls" || !url) {
      destroyHls();
      return;
    }
    void attachHls(video, url, activePlan);
    return () => destroyHls();
  });

  onMount(() => {
    readStoredVolume();
    pipSupported =
      typeof document !== "undefined" &&
      "pictureInPictureEnabled" in document &&
      document.pictureInPictureEnabled;
    void loadPlan();
    window.addEventListener("keydown", onKeydown);
    document.addEventListener("fullscreenchange", onFullscreenChange);
    document.addEventListener("visibilitychange", onVisibilityChange);

    return () => {
      cancelled = true;
      destroyHls();
      clearSubtitleTracks();
      if (plan && videoEl && videoEl.currentTime > 0) {
        void persist(false, "stopped");
      }
      void stopTranscode();
      if (idleTimer !== null) window.clearTimeout(idleTimer);
      if (resumeTimer !== null) window.clearTimeout(resumeTimer);
      if (qualityTimer !== null) window.clearTimeout(qualityTimer);
      window.removeEventListener("keydown", onKeydown);
      document.removeEventListener("fullscreenchange", onFullscreenChange);
      document.removeEventListener("visibilitychange", onVisibilityChange);
    };
  });
</script>

<svelte:head>
  <title>{plan ? `${plan.title} · Marquee` : "Player · Marquee"}</title>
</svelte:head>

<div
  class="watch"
  bind:this={rootEl}
  role="region"
  aria-label={plan ? `Player: ${plan.title}` : "Marquee player"}
  onmousemove={wake}
  onpointerdown={wake}
  onfocusin={wake}
>
  {#if status === "loading"}
    <div class="plan-loading" role="status">
      <span class="spinner" aria-hidden="true"></span>
      <p>Opening the source...</p>
    </div>
    <div class="top visible">
      <button class="back" onclick={goBack} aria-label="Back">
        <Icon name="arrow-left" size={18} />
        <span>Back</span>
      </button>
      <div class="now">
        <p class="eyebrow">Marquee player</p>
      </div>
      <WindowControls />
    </div>
  {:else if status === "error"}
    <div class="plan-error" role="alert">
      <span class="error-mark"><Icon name="alert" size={24} /></span>
      {#if planErrorCode === "JELLYFIN_TRANSCODE_REQUIRED" || planErrorCode === "PLEX_TRANSCODE_REQUIRED" || planErrorCode === "PLEX_TRANSCODE_FAILED"}
        <p class="eyebrow">{transcodeLabel}</p>
        <h1>This file needs transcoding</h1>
        <p class="error-copy">{planError}</p>
        <p class="error-hint">
          {#if planErrorCode === "PLEX_TRANSCODE_FAILED"}
            Plex could not start or keep the HLS transcode for this file. Open
            it in Plex to watch with the server's own player.
          {:else}
            Marquee plays browser-compatible direct streams. {transcodeLabel}
            can transcode this file in its own web player.
          {/if}
        </p>
        <div class="error-actions">
          <button class="button-paper" onclick={() => void openInMediaServer()}>
            <Icon name="external" size={16} />
            <span>Open in {transcodeLabel}</span>
          </button>
          <button class="button-line" onclick={goBack}>Back to item</button>
        </div>
      {:else}
        <p class="eyebrow">Playback unavailable</p>
        <h1>{plan?.title ?? "This title cannot play"}</h1>
        <p class="error-copy">{planError}</p>
        <p class="error-hint">
          {#if mediaServerTitle}
            Check the {isPlexTitle ? "Plex" : "Jellyfin"} connection in Settings,
            then try the item again. {#if isPlexTitle}Marquee plays Plex direct
              streams and server HLS transcodes that the browser can decode.
            {:else}Marquee plays browser-compatible direct streams from your
              server.{/if}
          {:else}
            Marquee plays only verified built-in sources. Paid services stay on
            the browser handoff.
          {/if}
        </p>
        <div class="error-actions">
          <button class="button-paper" onclick={goBack}>
            <Icon name="arrow-left" size={16} />
            <span>Back to title</span>
          </button>
        </div>
      {/if}
    </div>
    <div class="top visible">
      <button class="back" onclick={goBack} aria-label="Back">
        <Icon name="arrow-left" size={18} />
        <span>Back</span>
      </button>
      <WindowControls />
    </div>
  {:else if plan}
    <!-- Caption tracks are added from the plan when the source supplies them. -->
    <!-- svelte-ignore a11y_media_has_caption -->
    <video
      bind:this={videoEl}
      class="video"
      src={plan.kind === "hls" ? undefined : activeVariantUrl}
      poster={plan.poster || undefined}
      preload="metadata"
      playsinline
      onloadedmetadata={onLoadedMetadata}
      ontimeupdate={onTimeUpdate}
      onplay={onPlay}
      onpause={onPause}
      onended={onEnded}
      onwaiting={onWaiting}
      onplaying={onPlaying}
      oncanplay={onCanPlay}
      onvolumechange={onVolumeChange}
      onerror={onMediaError}
    >
      {#each subtitleTracks.filter((subtitle) => !subtitle.burnIn) as subtitle (subtitle.id)}
        <track
          kind="subtitles"
          src={subtitle.url}
          srclang={subtitle.language}
          label={subtitle.label}
        />
      {/each}
    </video>

    <div class="vignette" aria-hidden="true"></div>

    <header class="top" class:visible={controlsVisible}>
      <button class="back" onclick={goBack} aria-label="Back">
        <Icon name="arrow-left" size={18} />
        <span>Back</span>
      </button>
      <div class="now">
        <p class="eyebrow">
          {plan.sourceName}
          {#if plan.year}· {plan.year}{/if}
          · {plan.kind === "hls"
            ? "HLS"
            : plan.kind === "webm"
              ? "WebM"
              : "MP4"}
        </p>
        <h1>{plan.title}</h1>
        <p class="license">{plan.licenseLabel}</p>
      </div>
      <WindowControls />
    </header>

    {#if qualityNote}
      <div class="resume-chip" role="status">{qualityNote}</div>
    {:else if resumeNote}
      <div class="resume-chip" role="status">{resumeNote}</div>
    {/if}

    {#if buffering && !mediaError}
      <div class="buffer" role="status">
        <span class="spinner" aria-hidden="true"></span>
        <span>Buffering</span>
      </div>
    {/if}

    {#if mediaError}
      <div class="media-error" role="alert">
        <span class="error-mark"><Icon name="alert" size={22} /></span>
        <h2>Playback stopped</h2>
        <p>{mediaError}</p>
        <div class="error-actions">
          <button class="button-paper" onclick={retryMedia}>
            <Icon name="refresh" size={16} />
            <span>Try again</span>
          </button>
          <button class="button-line" onclick={goBack}>Back</button>
        </div>
      </div>
    {:else if ended}
      <div class="ended" role="status">
        <p class="eyebrow">Finished</p>
        <h2>{plan.title}</h2>
        <p class="ended-copy">
          Saved as watched at 90 percent. {formatRuntime(Math.round(totalTime / 60))} played.
        </p>
        <div class="error-actions">
          <button class="button-paper" onclick={replay}>
            <Icon name="play" size={16} />
            <span>Replay</span>
          </button>
          <button class="button-line" onclick={goBack}>Back to title</button>
        </div>
      </div>
    {:else if !playing}
      <button
        class="center-play"
        onclick={() => void togglePlay()}
        aria-label={`Play ${plan.title}`}
        title="Play"
      >
        <Icon name="play" size={34} />
      </button>
    {/if}

    <div class="controls" class:visible={controlsVisible}>
      <div class="timeline">
        <input
          class="scrub"
          type="range"
          min="0"
          max={totalTime > 0 ? totalTime : 0}
          step="0.1"
          value={current}
          style:--progress="{progressPercent}%"
          oninput={onScrub}
          aria-label="Seek"
          aria-valuetext={`${formatTime(current)} of ${formatTime(totalTime)}`}
        />
      </div>

      <div class="control-row">
        <button
          class="control"
          onclick={() => void togglePlay()}
          aria-label={playing ? "Pause" : "Play"}
          title={playing ? "Pause (Space or K)" : "Play (Space or K)"}
        >
          <Icon name={playing ? "pause" : "play"} size={20} />
        </button>
        <button
          class="control"
          onclick={() => seekBy(-10)}
          aria-label="Back 10 seconds"
          title="Back 10 seconds (J)"
        >
          <Icon name="rewind-10" size={20} />
        </button>
        <button
          class="control"
          onclick={() => seekBy(10)}
          aria-label="Forward 10 seconds"
          title="Forward 10 seconds (L)"
        >
          <Icon name="forward-10" size={20} />
        </button>

        <div class="volume">
          <button
            class="control"
            onclick={toggleMute}
            aria-label={muted || volume === 0 ? "Unmute" : "Mute"}
            title="Mute (M)"
          >
            <Icon name={volumeIcon} size={20} />
          </button>
          <input
            class="volume-slider"
            type="range"
            min="0"
            max="1"
            step="0.01"
            value={muted ? 0 : volume}
            style:--level={`${(muted ? 0 : volume) * 100}%`}
            oninput={onVolumeInput}
            aria-label="Volume"
          />
        </div>

        <span class="time num" aria-live="off">
          {formatTime(current)} / {formatTime(totalTime)}
        </span>

        <span class="spacer"></span>

        <div class="quality-wrap">
          <button
            class="control quality-control"
            bind:this={qualityButtonEl}
            aria-label={`Quality: ${qualityLabel}`}
            aria-haspopup="menu"
            aria-expanded={qualityMenuOpen}
            title="Quality (Q)"
            onclick={() => void toggleQualityMenu()}
          >
            <span class="quality-mark num">{qualityBadge}</span>
          </button>
          {#if qualityMenuOpen}
            <div
              class="quality-menu"
              bind:this={qualityMenuEl}
              role="menu"
              aria-label="Quality"
            >
              <p class="quality-menu-head">Quality</p>
              {#each variants as variant (variant.id)}
                <button
                  class="quality-option"
                  class:active={variant.id === activeVariantId}
                  role="menuitemradio"
                  aria-checked={variant.id === activeVariantId}
                  onclick={() => void selectVariant(variant.id)}
                >
                  <span class="quality-option-label">{variant.label}</span>
                  {#if variant.id === activeVariantId}
                    <Icon name="check" size={14} />
                  {/if}
                </button>
              {/each}
              {#if variants.length === 1}
                <p class="quality-hint">This source has one quality.</p>
              {/if}
            </div>
          {/if}
        </div>

        {#if hasSubtitles}
          <div class="cc-wrap">
            <button
              class="control"
              aria-label="Subtitles"
              title="Subtitles"
              aria-expanded={subtitleMenuOpen}
              onclick={() => {
                subtitleMenuOpen = !subtitleMenuOpen;
                if (subtitleMenuOpen) qualityMenuOpen = false;
                wake();
              }}
            >
              <Icon name="subtitles" size={20} />
            </button>
            {#if subtitleMenuOpen}
              <div class="cc-menu" role="menu" aria-label="Subtitles">
                <button
                  class="cc-option"
                  class:active={subtitleId === "off"}
                  role="menuitemradio"
                  aria-checked={subtitleId === "off"}
                  onclick={() => setSubtitle("off")}
                >
                  <span>Off</span>
                </button>
                {#each subtitleTracks as subtitle (subtitle.id)}
                  <button
                    class="cc-option"
                    class:active={subtitleId === subtitle.id}
                    role="menuitemradio"
                    aria-checked={subtitleId === subtitle.id}
                    onclick={() => setSubtitle(subtitle.id)}
                  >
                    <span class="cc-option-label">{subtitle.label}</span>
                    {#if subtitle.burnIn}
                      <span class="burn-in-tag">Burn-in</span>
                    {/if}
                  </button>
                {/each}
              </div>
            {/if}
          </div>
        {/if}

        <button
          class="control"
          onclick={() => void togglePip()}
          disabled={!pipSupported}
          aria-label={inPip ? "Exit picture in picture" : "Picture in picture"}
          title={pipSupported
            ? inPip
              ? "Exit picture in picture"
              : "Picture in picture"
            : "Picture in picture is not available in this window"}
        >
          <Icon name="pip" size={20} />
        </button>
        <button
          class="control"
          onclick={() => void toggleFullscreen()}
          aria-label={fullscreen ? "Exit fullscreen" : "Fullscreen"}
          title={fullscreen ? "Exit fullscreen (F)" : "Fullscreen (F)"}
        >
          <Icon name={fullscreen ? "fullscreen-exit" : "fullscreen"} size={20} />
        </button>
      </div>
    </div>
  {/if}
</div>

<style>
  .watch {
    position: relative;
    width: 100%;
    height: 100%;
    overflow: hidden;
    background: #050403;
    color: var(--ink);
  }

  .video {
    position: absolute;
    inset: 0;
    width: 100%;
    height: 100%;
    background: #000;
    object-fit: contain;
  }

  .video::cue {
    background-color: rgb(18 14 10 / 0.86);
    color: #f7efe2;
    font-family: Inter, sans-serif;
    font-size: clamp(1rem, 1.7vw, 1.3rem);
    font-weight: 500;
    text-shadow: 0 1px 2px rgb(0 0 0 / 0.85);
  }

  .vignette {
    position: absolute;
    inset: 0;
    pointer-events: none;
    background:
      linear-gradient(180deg, rgb(5 4 3 / 0.72) 0%, transparent 22%),
      linear-gradient(0deg, rgb(5 4 3 / 0.82) 0%, transparent 28%);
  }

  .top {
    position: absolute;
    inset: 0 0 auto;
    z-index: 12;
    display: flex;
    align-items: flex-start;
    gap: 18px;
    padding: 16px 18px 24px;
    opacity: 0;
    pointer-events: none;
    transition: opacity 200ms ease-out;
  }

  .top.visible {
    opacity: 1;
    pointer-events: auto;
  }

  .back {
    display: inline-flex;
    flex: none;
    align-items: center;
    gap: 8px;
    height: 40px;
    padding: 0 14px;
    border: 1px solid var(--line-strong);
    border-radius: 12px;
    background: rgb(14 11 7 / 0.66);
    color: var(--ink);
    font-size: 13px;
    font-weight: 600;
    backdrop-filter: blur(18px);
  }

  .back:hover {
    border-color: var(--line-bright);
    background: rgb(30 23 16 / 0.8);
  }

  .now {
    min-width: 0;
    padding-top: 2px;
  }

  .now h1 {
    overflow: hidden;
    margin-top: 3px;
    font-family: var(--font-display);
    font-size: 23px;
    font-weight: 600;
    line-height: 1.1;
    text-overflow: ellipsis;
    white-space: nowrap;
  }

  .now .eyebrow {
    color: var(--champagne);
  }

  .license {
    margin-top: 4px;
    color: var(--ink-2);
    font-size: 12px;
  }

  .top :global(.window-controls) {
    margin-left: auto;
  }

  .controls {
    position: absolute;
    right: 24px;
    bottom: 22px;
    left: 24px;
    z-index: 14;
    padding: 10px 14px 12px;
    border: 1px solid var(--line-strong);
    border-radius: var(--radius-overlay);
    background: rgb(14 11 7 / 0.74);
    box-shadow: var(--shadow-panel);
    backdrop-filter: blur(22px) saturate(1.1);
    opacity: 0;
    pointer-events: none;
    transform: translateY(10px);
    transition:
      opacity 200ms ease-out,
      transform 200ms ease-out;
  }

  .controls.visible {
    opacity: 1;
    pointer-events: auto;
    transform: translateY(0);
  }

  .timeline {
    padding: 3px 2px 7px;
  }

  .scrub,
  .volume-slider {
    width: 100%;
    height: 18px;
    margin: 0;
    appearance: none;
    background: transparent;
    cursor: pointer;
  }

  .scrub::-webkit-slider-runnable-track {
    height: 4px;
    border-radius: 2px;
    background: linear-gradient(
      to right,
      var(--ember) 0,
      var(--ember) var(--progress),
      rgb(247 239 227 / 0.22) var(--progress),
      rgb(247 239 227 / 0.22) 100%
    );
  }

  .scrub::-webkit-slider-thumb {
    width: 12px;
    height: 12px;
    margin-top: -4px;
    appearance: none;
    border-radius: 50%;
    background: var(--ember-2);
    box-shadow: 0 0 0 3px rgb(245 165 36 / 0.24);
  }

  .scrub::-moz-range-track {
    height: 4px;
    border-radius: 2px;
    background: rgb(247 239 227 / 0.22);
  }

  .scrub::-moz-range-progress {
    height: 4px;
    border-radius: 2px;
    background: var(--ember);
  }

  .scrub::-moz-range-thumb {
    width: 12px;
    height: 12px;
    border: 0;
    border-radius: 50%;
    background: var(--ember-2);
  }

  .control-row {
    display: flex;
    align-items: center;
    gap: 4px;
  }

  .control {
    display: grid;
    flex: none;
    place-items: center;
    width: 38px;
    height: 38px;
    border-radius: 10px;
    color: var(--ink-2);
    transition:
      background-color 150ms ease-out,
      color 150ms ease-out;
  }

  .control:hover:not(:disabled) {
    background: rgb(247 239 227 / 0.1);
    color: var(--ink);
  }

  .control:disabled {
    opacity: 0.38;
    cursor: default;
  }

  .volume {
    display: flex;
    align-items: center;
    gap: 2px;
    margin-left: 2px;
  }

  .volume-slider {
    width: 84px;
  }

  .volume-slider::-webkit-slider-runnable-track {
    height: 3px;
    border-radius: 2px;
    background: linear-gradient(
      to right,
      var(--ink-2) 0,
      var(--ink-2) var(--level),
      rgb(247 239 227 / 0.2) var(--level),
      rgb(247 239 227 / 0.2) 100%
    );
  }

  .volume-slider::-webkit-slider-thumb {
    width: 9px;
    height: 9px;
    margin-top: -3px;
    appearance: none;
    border-radius: 50%;
    background: var(--ink);
  }

  .volume-slider::-moz-range-track {
    height: 3px;
    border-radius: 2px;
    background: rgb(247 239 227 / 0.2);
  }

  .volume-slider::-moz-range-progress {
    height: 3px;
    background: var(--ink-2);
  }

  .volume-slider::-moz-range-thumb {
    width: 9px;
    height: 9px;
    border: 0;
    background: var(--ink);
  }

  .time {
    margin-left: 10px;
    color: var(--ink-2);
    font-size: 13px;
    font-weight: 500;
    white-space: nowrap;
  }

  .spacer {
    flex: 1;
  }

  .quality-wrap {
    position: relative;
  }

  .quality-control {
    width: 46px;
  }

  .quality-mark {
    color: var(--ink-2);
    font-size: 11px;
    font-weight: 600;
    letter-spacing: 0.02em;
  }

  .quality-wrap .control:hover .quality-mark,
  .quality-wrap .control[aria-expanded="true"] .quality-mark {
    color: var(--ink);
  }

  .quality-menu {
    position: absolute;
    right: 0;
    bottom: 46px;
    width: 208px;
    overflow: hidden;
    border: 1px solid var(--line-strong);
    border-radius: 12px;
    background: rgb(20 16 11 / 0.96);
    box-shadow: var(--shadow-panel);
    backdrop-filter: blur(18px);
  }

  .quality-menu-head {
    padding: 10px 14px 6px;
    color: var(--muted);
    font-size: 10px;
    font-weight: 700;
    letter-spacing: 0.12em;
    text-transform: uppercase;
  }

  .quality-option {
    display: flex;
    align-items: center;
    justify-content: space-between;
    gap: 10px;
    width: 100%;
    padding: 9px 14px;
    color: var(--ink-2);
    font-size: 13px;
    text-align: left;
  }

  .quality-option:hover,
  .quality-option.active {
    background: rgb(247 239 227 / 0.09);
    color: var(--ink);
  }

  .quality-option :global(svg) {
    flex: none;
    color: var(--ember);
  }

  .quality-option-label {
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
  }

  .quality-hint {
    padding: 9px 14px 11px;
    border-top: 1px solid var(--line);
    color: var(--muted);
    font-size: 11px;
    line-height: 1.4;
  }

  .cc-wrap {
    position: relative;
  }

  .cc-menu {
    position: absolute;
    right: 0;
    bottom: 46px;
    width: 224px;
    overflow: hidden;
    border: 1px solid var(--line-strong);
    border-radius: 12px;
    background: rgb(20 16 11 / 0.96);
    box-shadow: var(--shadow-panel);
    backdrop-filter: blur(18px);
  }

  .cc-menu button {
    width: 100%;
    padding: 10px 14px;
    color: var(--ink-2);
    font-size: 13px;
    text-align: left;
  }

  .cc-menu button:hover,
  .cc-menu button.active {
    background: rgb(247 239 227 / 0.09);
    color: var(--ink);
  }

  .cc-option {
    display: flex;
    align-items: center;
    justify-content: space-between;
    gap: 10px;
  }

  .cc-option-label {
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
  }

  .burn-in-tag {
    flex: none;
    padding: 2px 6px;
    border: 1px solid rgb(247 239 227 / 0.18);
    border-radius: 999px;
    color: var(--ember);
    font-size: 10px;
    font-weight: 600;
    letter-spacing: 0.04em;
    text-transform: uppercase;
  }

  .center-play {
    position: absolute;
    top: 50%;
    left: 50%;
    z-index: 10;
    display: grid;
    place-items: center;
    width: 84px;
    height: 84px;
    border: 1px solid var(--line-bright);
    border-radius: 50%;
    background: rgb(14 11 7 / 0.66);
    color: var(--ink);
    backdrop-filter: blur(18px);
    transform: translate(-50%, -50%);
    transition:
      background-color 150ms ease-out,
      transform 150ms ease-out;
  }

  .center-play:hover {
    background: rgb(30 23 16 / 0.86);
    transform: translate(-50%, -50%) scale(1.04);
  }

  .center-play :global(svg) {
    margin-left: 4px;
  }

  .buffer {
    position: absolute;
    top: 50%;
    left: 50%;
    z-index: 10;
    display: flex;
    align-items: center;
    gap: 10px;
    padding: 10px 16px;
    border: 1px solid var(--line-strong);
    border-radius: 999px;
    background: rgb(14 11 7 / 0.72);
    color: var(--ink-2);
    font-size: 13px;
    backdrop-filter: blur(18px);
    transform: translate(-50%, -50%);
  }

  .spinner {
    display: inline-block;
    width: 16px;
    height: 16px;
    border: 2px solid rgb(247 239 227 / 0.24);
    border-top-color: var(--ember);
    border-radius: 50%;
    animation: spin 800ms linear infinite;
  }

  .plan-loading {
    position: absolute;
    top: 50%;
    left: 50%;
    display: flex;
    flex-direction: column;
    align-items: center;
    gap: 14px;
    color: var(--muted);
    font-size: 13px;
    transform: translate(-50%, -50%);
  }

  .resume-chip {
    position: absolute;
    bottom: 112px;
    left: 30px;
    z-index: 11;
    padding: 8px 12px;
    border: 1px solid var(--line-strong);
    border-radius: 999px;
    background: rgb(14 11 7 / 0.72);
    color: var(--ink-2);
    font-size: 12px;
    backdrop-filter: blur(16px);
  }

  .media-error,
  .ended,
  .plan-error {
    position: absolute;
    top: 50%;
    left: 50%;
    z-index: 13;
    width: min(440px, calc(100vw - 48px));
    padding: 26px;
    border: 1px solid var(--line-strong);
    border-radius: var(--radius-panel);
    background: rgb(20 16 11 / 0.92);
    box-shadow: var(--shadow-panel);
    backdrop-filter: blur(22px);
    transform: translate(-50%, -50%);
  }

  .plan-error {
    top: 46%;
  }

  .error-mark {
    display: grid;
    place-items: center;
    width: 46px;
    height: 46px;
    margin-bottom: 14px;
    border: 1px solid var(--line-strong);
    border-radius: 50%;
    color: var(--ember);
  }

  .media-error h2,
  .ended h2,
  .plan-error h1 {
    margin: 4px 0 8px;
    font-family: var(--font-display);
    font-size: 26px;
    font-weight: 600;
    line-height: 1.12;
  }

  .media-error p,
  .ended-copy,
  .error-copy {
    color: var(--ink-2);
    font-size: 14px;
    line-height: 1.55;
  }

  .error-hint {
    margin-top: 10px;
    color: var(--muted);
    font-size: 12px;
    line-height: 1.5;
  }

  .error-actions {
    display: flex;
    flex-wrap: wrap;
    gap: 10px;
    margin-top: 18px;
  }

  .error-actions :global(.button-paper),
  .error-actions :global(.button-glass),
  .error-actions :global(.button-line) {
    min-height: 40px;
    white-space: nowrap;
  }

  @keyframes spin {
    to {
      transform: rotate(360deg);
    }
  }

  @media (max-width: 760px) {
    .volume-slider {
      display: none;
    }

    .now .license {
      display: none;
    }

    .controls {
      right: 12px;
      bottom: 12px;
      left: 12px;
    }

    .resume-chip {
      bottom: 104px;
      left: 16px;
    }
  }

  @media (prefers-reduced-motion: reduce) {
    .controls,
    .top,
    .center-play {
      transition: none;
    }

    .spinner {
      animation-duration: 1600ms;
    }
  }
</style>
