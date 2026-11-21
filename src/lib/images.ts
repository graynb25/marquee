import { convertFileSrc, invoke } from "@tauri-apps/api/core";

import { isTauri } from "./ipc";

const TMDB_IMAGE_PREFIX = "https://image.tmdb.org/t/p/";

export interface ImageCacheResolution {
  path: string;
  bytes: number;
  cached: boolean;
}

export interface ImageCacheStats {
  entryCount: number;
  bytesUsed: number;
  byteLimit: number;
  oldestEntryAt: number | null;
}

const resolved = new Map<string, string>();
const inFlight = new Map<string, Promise<string>>();

/**
 * Resolve a TMDB image through the desktop disk cache.
 *
 * The browser preview, built-in artwork and Jellyfin proxy URLs pass through
 * untouched. A cache failure also falls back to the original URL so a broken
 * cache never becomes a broken image.
 */
export function resolveImageUrl(source: string, width?: number): Promise<string> {
  if (!source || !isTauri() || !source.startsWith(TMDB_IMAGE_PREFIX)) {
    return Promise.resolve(source);
  }

  const key = `${width ?? 0}|${source}`;
  const cached = resolved.get(key);
  if (cached) return Promise.resolve(cached);

  const pending = inFlight.get(key);
  if (pending) return pending;

  const request = invoke<ImageCacheResolution>("image_cache_resolve", {
    source,
    width: width ?? null,
  })
    .then((result) => {
      const url = convertFileSrc(result.path);
      resolved.set(key, url);
      return url;
    })
    .catch(() => source)
    .finally(() => {
      inFlight.delete(key);
    });

  inFlight.set(key, request);
  return request;
}

export async function imageCacheStats(): Promise<ImageCacheStats> {
  if (!isTauri()) {
    return {
      entryCount: 0,
      bytesUsed: 0,
      byteLimit: 512 * 1024 * 1024,
      oldestEntryAt: null,
    };
  }
  return invoke<ImageCacheStats>("image_cache_stats");
}
