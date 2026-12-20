<script lang="ts">
  /**
   * The Explorer view's tree (#78): the open profile's game folder as the game sees it (lib/workbench/gamefolder.svelte.ts
   * reads it and has its menus), laid out as VS Code's Explorer.
   */
  import Tree from '#lib/components/Tree.svelte';
  import type { FolderRow, GameFolder } from '#lib/workbench/gamefolder.svelte.ts';

  let { folder, onopen }: { folder: GameFolder; onopen: (row: FolderRow) => void } = $props();

  let tree = $state<Tree<FolderRow>>();

  /** Focuses the tree, at row `key` (a path in the game's folder, showing) or where it was. */
  export function focus(key?: string) {
    tree?.focus(key);
  }
</script>

{#if !folder.listed['']}
  <p class="message">Open a game to see its folder as the game sees it, with the mods in it.</p>
{:else}
  <Tree
    bind:this={tree}
    rows={folder.rows}
    folded={folder.folded}
    onfold={folder.fold}
    label="Explorer"
    menu={folder.menu}
    {onopen}
    onkey={folder.key}
  />
{/if}

<style>
  /* (as the side bar's own messages) */
  .message {
    margin: 0;
    padding: 5px 9px 5px 20px;
    overflow-wrap: anywhere;
  }
</style>
