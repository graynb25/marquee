import { titles } from "../data/demo";
import type { Title } from "../types";

export type CatalogueStatus = "idle" | "loading" | "ready";

class CatalogueStore {
  status = $state<CatalogueStatus>("idle");
  titles = $state<Title[]>([]);
  private timer: ReturnType<typeof setTimeout> | null = null;

  load(): void {
    if (this.status === "loading" || this.status === "ready") return;
    this.status = "loading";
    this.timer = setTimeout(() => {
      this.titles = titles;
      this.status = "ready";
      this.timer = null;
    }, 380);
  }

  reset(): void {
    if (this.timer !== null) {
      clearTimeout(this.timer);
      this.timer = null;
    }
    this.status = "idle";
    this.titles = [];
  }
}

export const catalogue = new CatalogueStore();
