import { invoke } from "@tauri-apps/api/core";

export interface AppInfo {
  name: string;
  version: string;
  platform: string;
  arch: string;
  demo: boolean;
}

interface IpcMap {
  app_info: { args: Record<string, never>; result: AppInfo };
}

export const isTauri = (): boolean =>
  typeof window !== "undefined" && "__TAURI_INTERNALS__" in window;

export async function ipc<K extends keyof IpcMap>(
  command: K,
  args: IpcMap[K]["args"],
): Promise<IpcMap[K]["result"]> {
  return invoke<IpcMap[K]["result"]>(command, args);
}

const previewInfo: AppInfo = {
  name: "Marquee",
  version: __APP_VERSION__,
  platform: "browser preview",
  arch: "web",
  demo: true,
};

export async function getAppInfo(): Promise<AppInfo> {
  if (!isTauri()) return previewInfo;
  return ipc("app_info", {});
}
