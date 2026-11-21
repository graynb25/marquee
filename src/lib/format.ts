import type { MediaKind } from "./types";

export function formatRuntime(totalMin: number): string {
  if (totalMin < 60) return `${totalMin} min`;
  const hours = Math.floor(totalMin / 60);
  const minutes = totalMin % 60;
  return minutes === 0 ? `${hours}h` : `${hours}h ${minutes}m`;
}

export function formatRemaining(totalMin: number): string {
  if (totalMin <= 0) return "Finished";
  if (totalMin >= 100) {
    const hours = Math.floor(totalMin / 60);
    const minutes = totalMin % 60;
    return minutes === 0 ? `${hours}h left` : `${hours}h ${minutes}m left`;
  }
  return `${totalMin} min left`;
}

export function formatYearRange(year: number, endYear?: number): string {
  return endYear ? `${year} to ${endYear}` : String(year);
}

export function formatEpisodeCode(season: number, number: number): string {
  return `S${season} E${number}`;
}

export function formatCount(value: number): string {
  if (value >= 1000) {
    return `${(value / 1000).toFixed(value >= 10000 ? 0 : 1)}k`;
  }
  return String(value);
}

export function clampPercent(value: number): number {
  return Math.min(100, Math.max(0, value));
}

export function positionPercent(positionMin: number, totalMin: number): number {
  if (totalMin <= 0) return 0;
  return clampPercent((positionMin / totalMin) * 100);
}

export function kindLabel(kind: MediaKind): string {
  switch (kind) {
    case "film":
      return "Film";
    case "series":
      return "Series";
    case "anime":
      return "Anime";
    default:
      return "Title";
  }
}

export function pluralize(value: number, singular: string, plural: string): string {
  return value === 1 ? singular : plural;
}

export function formatHistoryWhen(seconds: number): string {
  if (!Number.isFinite(seconds) || seconds <= 0) return "Unknown time";
  const date = new Date(seconds * 1000);
  const now = new Date();
  const startOfToday = new Date(now.getFullYear(), now.getMonth(), now.getDate());
  const startOfDate = new Date(date.getFullYear(), date.getMonth(), date.getDate());
  const dayDiff = Math.round(
    (startOfToday.getTime() - startOfDate.getTime()) / 86_400_000,
  );
  const time = new Intl.DateTimeFormat("en-US", {
    hour: "numeric",
    minute: "2-digit",
  }).format(date);
  if (dayDiff === 0) return `Today, ${time}`;
  if (dayDiff === 1) return "Yesterday";
  return new Intl.DateTimeFormat("en-US", {
    month: "short",
    day: "numeric",
  }).format(date);
}

export function formatHistoryDetail(
  episode: { season: number; number: number; name: string } | null,
  completed: boolean,
  positionSec: number,
  durationSec: number,
): string {
  if (episode) {
    const code = formatEpisodeCode(episode.season, episode.number);
    return `${code} ${episode.name} ${completed ? "watched" : "paused"}`;
  }
  if (completed) return "Watched";
  if (durationSec > 0) {
    const position = Math.round(positionSec / 60);
    const total = Math.round(durationSec / 60);
    return `Paused at ${position} of ${total} min`;
  }
  return "Viewed";
}
