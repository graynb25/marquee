<script lang="ts">
  let {
    src,
    alt,
    title,
    accent = "#8a4e1b",
    loading = "lazy",
    className = "",
    objectPosition = "center",
    showFallbackTitle = true,
  }: {
    src: string;
    alt: string;
    title: string;
    accent?: string;
    loading?: "lazy" | "eager";
    className?: string;
    objectPosition?: string;
    showFallbackTitle?: boolean;
  } = $props();

  let failed = $state(false);

  $effect(() => {
    src;
    failed = false;
  });
</script>

<div
  class="artwork {className}"
  style:--accent={accent}
>
  {#if src && !failed}
    <img
      src={src}
      {alt}
      loading={loading}
      decoding="async"
      style:object-position={objectPosition}
      onerror={() => {
        failed = true;
      }}
    />
  {:else}
    <div class="fallback" aria-label="{title} artwork unavailable">
      {#if showFallbackTitle}
        <span class="fallback-title">{title}</span>
      {/if}
    </div>
  {/if}
</div>

<style>
  .artwork {
    position: relative;
    width: 100%;
    height: 100%;
    overflow: hidden;
    background:
      radial-gradient(120% 90% at 20% 0%, color-mix(in srgb, var(--accent) 36%, transparent), transparent 68%),
      linear-gradient(150deg, #2a1a0c 0%, #1e1710 52%, #14100b 100%);
  }

  img {
    width: 100%;
    height: 100%;
    object-fit: cover;
    transform: scale(var(--art-scale, 1));
    transition: transform 320ms ease-out;
  }

  .fallback {
    position: absolute;
    inset: 0;
    display: flex;
    align-items: flex-end;
    padding: clamp(12px, 9%, 22px);
    background:
      radial-gradient(120% 100% at 18% 8%, color-mix(in srgb, var(--accent) 45%, transparent), transparent 72%),
      linear-gradient(155deg, #3a2510 0%, #24170b 46%, #171209 100%);
  }

  .fallback::after {
    content: "";
    position: absolute;
    inset: 0;
    background:
      linear-gradient(0deg, rgb(8 5 2 / 0.5), transparent 55%),
      repeating-linear-gradient(115deg, rgb(247 239 227 / 0.025) 0 1px, transparent 1px 7px);
    pointer-events: none;
  }

  .fallback-title {
    position: relative;
    z-index: 1;
    font-family: var(--font-display);
    font-size: var(--fallback-size);
    font-weight: 600;
    line-height: 1.08;
    color: var(--ink);
    text-wrap: balance;
  }
</style>
