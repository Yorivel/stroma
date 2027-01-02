<script lang="ts">
  /**
   * The Explorer view's tree (#78): the open profile's game folder as the game sees it (lib/workbench/gamefolder.svelte.ts
   * reads it and has its menus), laid out as VS Code's Explorer.
   */
  import LoadState from './LoadState.svelte';
  import Tree from '#lib/components/Tree.svelte';
  import type { FolderRow, GameFolder } from '#lib/workbench/gamefolder.svelte.ts';

  let {
    folder,
    onopen,
    onactive,
    place,
  }: {
    folder: GameFolder;
    onopen: (row: FolderRow) => void;
    /** The selection went to a row. */
    onactive: (row: FolderRow) => void;
    /** The name its place is kept under (lib/place.ts). */
    place: string;
  } = $props();

  let tree = $state<Tree<FolderRow>>();

  /** Focuses the tree, at row `key` (a path in the game's folder, showing) or where it was. */
  export function focus(key?: string) {
    tree?.focus(key);
  }
  /** Selects row `key` and scrolls it into view, the focus staying where it is. */
  export const show = (key: string) => tree?.show(key);
</script>

{#if folder.read && folder.read.state !== 'there'}
  <LoadState of={folder.read} what="the game's folder" />
{:else if !folder.read}
  <p class="view-message">Open a game to see its folder as the game sees it, with the mods in it.</p>
{:else}
  <Tree
    bind:this={tree}
    rows={folder.rows}
    folded={folder.folded}
    onfold={folder.fold}
    label="Explorer"
    first
    multiple
    {place}
    menu={folder.menu}
    opens={folder.opens}
    {onopen}
    {onactive}
    onkey={folder.key}
  />
{/if}
