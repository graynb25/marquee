import {
  describeApiError,
  offerOpen,
  type OfferOpenResult,
} from "../api";
import { isTauri } from "../ipc";
import {
  hostOf,
  isAllowedOfferUrl,
  isProviderSearchUrl,
  type OfferTarget,
} from "../offers";
import { app } from "./app.svelte";

/**
 * Hand a paid-service offer to the browser.
 *
 * The browser preview can open an allowed https URL directly. The desktop
 * path goes through `offer_open`, which revalidates the URL in Rust and opens
 * it with the Tauri opener plugin. Neither path embeds or plays the service.
 */
export async function openOfferTarget(
  target: OfferTarget,
  titleId: string,
): Promise<void> {
  if (!isAllowedOfferUrl(target.url)) {
    app.showNotice({
      tone: "warning",
      title: "That link is not allowed",
      body: "Marquee only opens verified https links for streaming services and JustWatch.",
    });
    return;
  }

  if (
    target.kind === "search" &&
    !isProviderSearchUrl(target.provider.id, target.url)
  ) {
    app.showNotice({
      tone: "warning",
      title: "That search link is not allowed",
      body: "The provider search link does not match the service it names.",
    });
    return;
  }

  if (!isTauri()) {
    const opened = window.open(target.url, "_blank");
    if (!opened) {
      app.showNotice({
        tone: "warning",
        title: "The browser blocked the new tab",
        body: "Allow pop-ups for this preview, then choose the link again.",
      });
      return;
    }
    try {
      opened.opener = null;
    } catch {
      // Cross-origin windows may refuse the assignment; the new tab is open.
    }
    announceOpened(target, hostOf(target.url) ?? "the service");
    return;
  }

  let result: OfferOpenResult;
  try {
    result = await offerOpen({
      titleId,
      providerId: target.provider.id,
      offerLink: target.url,
      kind: target.kind,
    });
  } catch (error) {
    app.showNotice({
      tone: "warning",
      title: "The link could not open",
      body: describeApiError(error),
    });
    return;
  }

  announceOpened(target, result.displayHost);
}

function announceOpened(target: OfferTarget, displayHost: string): void {
  app.showNotice({
    tone: "info",
    title: target.label,
    body: `Your browser is opening ${displayHost}. Marquee does not play paid services.`,
  });
}
