<script lang="ts">
  /*
   * A mod's description on its page in the Secondary Side Bar, before it is installed (VS Code's extension page opens on
   * the README, extensionEditor.ts openDetails): its start, and "Read More" for the rest, so that the files stay near.
   * Reached inside by Tab or the page's find, it opens by itself.
   */
  import Description from './Description.svelte';
  import LoadState from './LoadState.svelte';
  import type { Loaded } from '#lib/loaded.ts';

  let { description, onlink }: { description: Loaded<string>; onlink: (url: string) => void } = $props();

  let whole = $state(false);
  let height = $state(0);
  let room = $state(0);
  const cut = $derived(!whole && height > room);
  const id = $props.id();
</script>

{#if description.state !== 'there'}
  <div class="page-description"><LoadState of={description} what="the description" /></div>
{:else if description.value.trim()}
  <div class="page-description">
    <div {id} class={['start', { cut, whole }]} bind:clientHeight={room} onscroll={() => (whole = true)}>
      <div bind:clientHeight={height}><Description source={description.value} {onlink} /></div>
    </div>
    {#if cut || whole}
      <button class="link" aria-expanded={whole} aria-controls={id} onclick={() => (whole = !whole)}>
        {whole ? 'Show Less' : 'Read More'}
      </button>
    {/if}
  </div>
{/if}

<style>
  .page-description {
    margin-bottom: 20px;
  }
  .start:not(.whole) {
    max-height: 200px;
    overflow: hidden;
  }
  .cut {
    mask-image: linear-gradient(#000 calc(100% - 48px), transparent);
  }
  button {
    margin-top: 8px;
  }
</style>
