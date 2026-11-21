import {
  titleDetail,
  toCatalogueTitle,
  type CatalogueTitle,
} from "../api";
import { catalogue } from "../data/catalogue.svelte";
import {
  episodeKey,
  resumeSeeds,
  titleById,
  upNextSeeds,
} from "../data/demo";
import type { PlaybackProgress, ProviderId, Title } from "../types";
import { app } from "./app.svelte";

export interface ResumeView {
  title: CatalogueTitle;
  progress: PlaybackProgress;
  providerId?: ProviderId;
  season?: number;
  episode?: number;
}

export interface UpNextView {
  id: string;
  title: CatalogueTitle;
  providerId?: ProviderId;
  season: number;
  number: number;
  episodeTitle: string;
  airDate: string;
  stillPath: string;
  flag: "next" | "new" | null;
  watched: boolean;
}

function catalogueTitle(title: Title, inLibrary: boolean): CatalogueTitle {
  return toCatalogueTitle({
    ...title,
    inLibrary,
    progress: undefined,
  });
}

function providerFor(title: CatalogueTitle): ProviderId | undefined {
  return (
    title.availability.find((item) => item.type === "stream")?.providerId ??
    title.providers[0]
  );
}

class HomeStore {
  status = $state<"idle" | "loading" | "ready">("idle");
  resume = $state<ResumeView[]>([]);
  upNext = $state<UpNextView[]>([]);
  private seq = 0;

  async load(): Promise<void> {
    const seq = ++this.seq;
    this.status = "loading";
    await app.initRuntime();
    await catalogue.load(true);
    if (seq !== this.seq) return;

    if (catalogue.demo) {
      this.resume = this.demoResume();
      this.upNext = this.demoUpNext();
      this.status = "ready";
      return;
    }

    await app.refreshLibrary(true);
    if (seq !== this.seq) return;

    this.resume = this.liveResume();
    this.upNext = await this.liveUpNext();
    if (seq !== this.seq) return;
    this.status = "ready";
  }

  reset(): void {
    this.seq += 1;
    this.status = "idle";
    this.resume = [];
    this.upNext = [];
  }

  private demoResume(): ResumeView[] {
    const items: ResumeView[] = [];
    for (const seed of resumeSeeds) {
      const title = titleById(seed.titleId);
      const progress = app.getProgress(seed.titleId);
      if (!title || !progress) continue;
      if (progress.positionMin <= 0 || progress.positionMin >= progress.totalMin) {
        continue;
      }
      items.push({
        title: catalogueTitle(title, app.isInMyList(title.id)),
        progress,
        providerId: seed.providerId,
        season: seed.season,
        episode: seed.episode,
      });
    }
    return items;
  }

  private demoUpNext(): UpNextView[] {
    return upNextSeeds
      .filter((item) => app.isInMyList(item.titleId))
      .flatMap((item) => {
        const title = titleById(item.titleId);
        if (!title) return [];
        return [
          {
            id: item.id,
            title: catalogueTitle(title, true),
            providerId: item.providerId,
            season: item.season,
            number: item.number,
            episodeTitle: item.episodeTitle,
            airDate: item.airDate,
            stillPath: item.stillPath,
            flag: item.flag,
            watched: app.watchedEpisodes.includes(
              episodeKey(item.titleId, item.season, item.number),
            ),
          },
        ];
      });
  }

  private liveResume(): ResumeView[] {
    const seen = new Set<string>();
    const items: ResumeView[] = [];
    const entries = [...app.libraryEntries].sort(
      (left, right) =>
        (right.lastActivityAt ?? right.updatedAt) -
        (left.lastActivityAt ?? left.updatedAt),
    );

    for (const entry of entries) {
      const title = entry.title;
      if (!title || seen.has(entry.titleId)) continue;
      const summary = entry.progress ?? title.progress;
      if (!summary || summary.durationSec <= 0) continue;
      const overlay = app.getProgress(entry.titleId);
      const progress: PlaybackProgress = overlay ?? {
        positionMin: Math.round(summary.positionSec / 60),
        totalMin: Math.round(summary.durationSec / 60),
      };
      if (progress.positionMin <= 0 || progress.positionMin >= progress.totalMin) {
        continue;
      }
      seen.add(entry.titleId);
      items.push({
        title,
        progress,
        providerId: providerFor(title),
        season: summary.season ?? undefined,
        episode: summary.episode ?? undefined,
      });
    }
    return items;
  }

  private async liveUpNext(): Promise<UpNextView[]> {
    const candidates = app.libraryEntries
      .filter((entry) => entry.title && entry.title.kind === "series")
      .slice(0, 8);
    if (candidates.length === 0) return [];

    const results = await Promise.allSettled(
      candidates.map((entry) => titleDetail({ id: entry.titleId })),
    );
    const seen = new Set<string>();
    const items: UpNextView[] = [];

    for (const result of results) {
      if (result.status !== "fulfilled") continue;
      const detail = result.value;
      if (!detail.nextUp || seen.has(detail.id)) continue;
      seen.add(detail.id);
      const title = toCatalogueTitle(detail);
      items.push({
        id: detail.nextUp.episodeId,
        title,
        providerId: providerFor(title),
        season: detail.nextUp.season,
        number: detail.nextUp.episode,
        episodeTitle: detail.nextUp.name,
        airDate: detail.nextUp.airDate ?? "",
        stillPath: detail.nextUp.stillPath ?? title.backdropPath,
        flag: "next",
        watched: false,
      });
    }

    return items;
  }
}

export const home = new HomeStore();
