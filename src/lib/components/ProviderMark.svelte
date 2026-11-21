<script lang="ts">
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
</script>

<span class="provider-mark" class:local={provider.local}>
  <img src={provider.logo} alt="" style:height="{height}px" loading="lazy" decoding="async" />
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
</style>
