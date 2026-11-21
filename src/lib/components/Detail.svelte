<script lang="ts">
  import { titleById } from "../data/demo";
  import DetailView from "./DetailView.svelte";
  import NotFound from "./NotFound.svelte";

  let {
    id,
  }: {
    id: string;
  } = $props();

  const title = $derived(titleById(id));
</script>

{#if title}
  <DetailView {title} />
{:else}
  <NotFound
    message="That title is not on the reel."
    detail="No title in the demo catalogue matches this route. Search the catalogue or head back to Home."
  />
{/if}
