<script lang="ts">
  /*
   * The Explorer's Found Files pane (lib/workbench/found.svelte.ts): the clean-ups of the open game's folder and the
   * files each took out, with Put Back on each row and the rest in its menu.
   */
  import { Folds } from '#lib/list.svelte.ts';
  import type { Game } from '#lib/types.ts';
  import { foundRows, type Found, type FoundRow } from '#lib/workbench/found.svelte.ts';
  import LoadState from './LoadState.svelte';
  import Tree from './Tree.svelte';

  let { found, game, place }: { found: Found; game: Game; place: string } = $props();

  const folds = new Folds(() => place);
  const rows = $derived(foundRows(found.folders, folds.now));
  let tree = $state<Tree<FoundRow>>();

  /** Focuses the tree, at the newest clean-up. */
  export function focus() {
    tree?.focus(rows[0]?.key);
  }
</script>

{#if found.read.state !== 'there'}
  <LoadState of={found.read} what="the found files" />
{:else}
  <Tree
    bind:this={tree}
    {rows}
    folded={folds.now}
    onfold={(next) => (folds.now = next)}
    label="Found Files"
    multiple
    {place}
    menu={(row, picked) => found.menu(game, row, picked)}
    onopen={(row) => row.path !== undefined && found.reveal(game, row)}
    onkey={(e, row, picked) => found.key(game, e, row, picked)}
    onaction={(_, picked) => void found.putBack(game, picked)}
  />
{/if}
