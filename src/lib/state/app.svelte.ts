import { demoProfile, episodeKey, resumeSeeds } from "../data/demo";
import type {
  Episode,
  HistoryEntry,
  PlaybackProgress,
  ProviderId,
  ServiceState,
  Title,
} from "../types";

function progressFromSeeds(): Record<string, PlaybackProgress> {
  const result: Record<string, PlaybackProgress> = {};
  for (const seed of resumeSeeds) {
    result[seed.titleId] = {
      positionMin: seed.positionMin,
      totalMin: seed.totalMin,
    };
  }
  return result;
}

class AppStore {
  myList = $state<string[]>([...demoProfile.myList]);
  subscribed = $state<ProviderId[]>([...demoProfile.subscribed]);
  localConnected = $state<ProviderId[]>([...demoProfile.localConnected]);
  activeSource = $state<ProviderId | "all">("all");
  progress = $state<Record<string, PlaybackProgress>>(progressFromSeeds());
  watchedEpisodes = $state<string[]>([...demoProfile.watchedEpisodes]);
  history = $state<HistoryEntry[]>([...demoProfile.history]);
  region = $state("US");
  tmdbKey = $state("");
  sidebarPromoDismissed = $state(false);
  paletteOpen = $state(false);
  announcement = $state("");

  get myListCount(): number {
    return this.myList.length;
  }

  get subscribedCount(): number {
    return this.subscribed.length;
  }

  get localCount(): number {
    return this.localConnected.length;
  }

  get hasSources(): boolean {
    return this.subscribed.length + this.localConnected.length > 0;
  }

  sourceState(id: ProviderId): ServiceState {
    if (this.localConnected.includes(id)) return "local";
    if (this.subscribed.includes(id)) return "subscribed";
    return "none";
  }

  isInMyList(titleId: string): boolean {
    return this.myList.includes(titleId);
  }

  toggleMyList(title: Title): void {
    if (this.isInMyList(title.id)) {
      this.myList = this.myList.filter((id) => id !== title.id);
      this.announce(`${title.title} removed from My List`);
    } else {
      this.myList = [...this.myList, title.id];
      this.announce(`${title.title} added to My List`);
    }
  }

  setSourceFilter(id: ProviderId | "all"): void {
    this.activeSource = id;
  }

  toggleSubscribed(id: ProviderId): void {
    if (this.subscribed.includes(id)) {
      this.subscribed = this.subscribed.filter((value) => value !== id);
    } else {
      this.subscribed = [...this.subscribed, id];
    }
    if (this.activeSource === id && this.sourceState(id) === "none") {
      this.activeSource = "all";
    }
  }

  toggleLocal(id: ProviderId): void {
    if (this.localConnected.includes(id)) {
      this.localConnected = this.localConnected.filter((value) => value !== id);
    } else {
      this.localConnected = [...this.localConnected, id];
    }
    if (this.activeSource === id && this.sourceState(id) === "none") {
      this.activeSource = "all";
    }
  }

  clearSources(): void {
    this.subscribed = [];
    this.localConnected = [];
    this.activeSource = "all";
    this.announce("Sources cleared for the demo");
  }

  restoreDemoSources(): void {
    this.subscribed = [...demoProfile.subscribed];
    this.localConnected = [...demoProfile.localConnected];
    this.activeSource = "all";
    this.announce("Demo sources restored");
  }

  matchesSource(title: Title, source: ProviderId | "all" = this.activeSource): boolean {
    if (source === "all") return true;
    return title.providers.includes(source);
  }

  getProgress(titleId: string): PlaybackProgress | undefined {
    return this.progress[titleId];
  }

  setProgress(titleId: string, positionMin: number, totalMin: number): void {
    this.progress = {
      ...this.progress,
      [titleId]: {
        positionMin: Math.min(totalMin, Math.max(0, positionMin)),
        totalMin,
      },
    };
  }

  markFilmWatched(title: Title): void {
    const total = title.runtimeMin ?? this.getProgress(title.id)?.totalMin ?? 0;
    this.setProgress(title.id, total, total);
    this.announce(`${title.title} marked watched`);
  }

  isEpisodeWatched(titleId: string, season: number, number: number): boolean {
    return this.watchedEpisodes.includes(episodeKey(titleId, season, number));
  }

  toggleEpisode(episode: Episode): void {
    const key = episodeKey(episode.titleId, episode.season, episode.number);
    const watched = this.watchedEpisodes.includes(key);
    if (watched) {
      this.watchedEpisodes = this.watchedEpisodes.filter((value) => value !== key);
    } else {
      this.watchedEpisodes = [...this.watchedEpisodes, key];
    }
    const code = `S${episode.season} E${episode.number}`;
    this.announce(
      watched
        ? `${code} ${episode.title} marked unwatched`
        : `${code} ${episode.title} marked watched`,
    );
  }

  watchedInSeason(titleId: string, season: number, episodes: Episode[]): number {
    return episodes.filter(
      (episode) =>
        episode.season === season &&
        this.isEpisodeWatched(titleId, episode.season, episode.number),
    ).length;
  }

  markedSeasonWatched(titleId: string, season: number, episodes: Episode[]): boolean {
    const seasonEpisodes = episodes.filter((episode) => episode.season === season);
    return (
      seasonEpisodes.length > 0 &&
      seasonEpisodes.every((episode) =>
        this.isEpisodeWatched(titleId, episode.season, episode.number),
      )
    );
  }

  markSeason(titleId: string, season: number, episodes: Episode[], watched: boolean): void {
    const keys = episodes
      .filter((episode) => episode.season === season)
      .map((episode) => episodeKey(titleId, episode.season, episode.number));
    const others = this.watchedEpisodes.filter((key) => !keys.includes(key));
    this.watchedEpisodes = watched ? [...others, ...keys] : others;
    this.announce(watched ? `Season ${season} marked watched` : `Season ${season} marked unwatched`);
  }

  watchedCount(titleId: string): number {
    return this.watchedEpisodes.filter((key) => key.startsWith(`${titleId}-s`)).length;
  }

  clearHistory(): void {
    this.history = [];
    this.announce("History cleared for the demo");
  }

  dismissSidebarPromo(): void {
    this.sidebarPromoDismissed = true;
  }

  resetDemo(): void {
    this.myList = [...demoProfile.myList];
    this.subscribed = [...demoProfile.subscribed];
    this.localConnected = [...demoProfile.localConnected];
    this.activeSource = "all";
    this.progress = progressFromSeeds();
    this.watchedEpisodes = [...demoProfile.watchedEpisodes];
    this.history = [...demoProfile.history];
    this.region = "US";
    this.tmdbKey = "";
    this.sidebarPromoDismissed = false;
    this.announce("Demo data reset");
  }

  announce(message: string): void {
    this.announcement = message;
  }
}

export const app = new AppStore();
