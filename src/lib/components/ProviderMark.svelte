<script lang="ts">
  import { resolveImageUrl } from "../images";
  import type { Provider } from "../types";

  let {
    provider,
    height = 22,
    showLocalName = true,
  }: {
    provider: Provider;
    height?: number;
    showLocalName?: boolean;
  } = $props();

  let displayLogo = $state("");
  let failed = $state(false);

  $effect(() => {
    const source = provider.logo;
    displayLogo = "";
    failed = false;
    if (!source) return;

    let active = true;
    void resolveImageUrl(source, 184).then((resolved) => {
      if (active) displayLogo = resolved;
    });
    return () => {
      active = false;
    };
  });
</script>

<span class="provider-mark" class:local={provider.local}>
  {#if displayLogo && !failed}
    <img
      src={displayLogo}
      alt=""
      style:height="{height}px"
      loading="lazy"
      decoding="async"
      onerror={() => {
        failed = true;
      }}
    />
  {:else if failed}
    <span class="logo-fallback">{provider.name}</span>
  {/if}
  {#if provider.local && showLocalName}
    <span class="local-name">{provider.name}</span>
  {/if}
</span>

<style>
  .provider-mark {
    display: inline-flex;
    align-items: center;
    gap: 8px;
    min-width: 0;
  }

  img {
    width: auto;
    max-width: var(--provider-max-width, 92px);
    object-fit: contain;
    filter: var(--provider-filter, brightness(0) invert(1));
    opacity: var(--provider-opacity, 0.82);
    transition:
      filter 150ms ease-out,
      opacity 150ms ease-out;
  }

  .local img {
    max-width: 22px;
  }

  .local-name {
    font-size: 13px;
    font-weight: 600;
    color: var(--provider-label, var(--muted));
    transition: color 150ms ease-out;
    white-space: nowrap;
  }

  .logo-fallback {
    max-width: var(--provider-max-width, 92px);
    overflow: hidden;
    color: var(--provider-label, var(--muted));
    font-size: 11px;
    font-weight: 600;
    text-overflow: ellipsis;
    white-space: nowrap;
  }
</style>
