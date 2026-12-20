<script lang="ts">
  /**
   * The Saves view's tree (#74): the open profile's saves and settings files, its own or the shared ones (core:
   * commands::saves_view), newest first, each with when it was written and its size. Laid out as the Conflicts view (a
   * group with its count); its menus are lib/workbench/own.ts's.
   */
  import Tree from '#lib/components/Tree.svelte';
  import { saveRows, type SaveRow } from '#lib/workbench/own.ts';
  import type { MenuEntry, SavesView } from '#lib/types.ts';

  let {
    view,
    menu,
    onopen,
    onkey,
  }: {
    /** The core's answer; null: the game names no saves or settings folders (or none is open). */
    view: SavesView | null;
    menu: (row: SaveRow) => MenuEntry[] | null;
    /** Enter or a double click on a file's row. */
    onopen: (row: SaveRow) => void;
    /** Another key on a row: whether it was used. */
    onkey: (e: KeyboardEvent, row: SaveRow) => boolean;
  } = $props();

  let folded = $state<Record<string, boolean>>({});
  const rows = $derived(view ? saveRows(view, folded) : []);
  let tree = $state<Tree<SaveRow>>();

  /** Focuses the tree (View: Show Saves & Settings). */
  export function focus() {
    tree?.focus();
  }

  /** Folds every group (the view's Collapse All). */
  export function collapseAll() {
    folded = Object.fromEntries((view?.kinds ?? []).map((k) => [`k:${k.kind}`, true]));
  }
</script>

{#if !view}
  <p class="message">Stroma doesn't know where this game keeps its saves and settings.</p>
{:else}
  <Tree
    bind:this={tree}
    {rows}
    {folded}
    onfold={(next) => (folded = next)}
    label="Saves"
    {menu}
    onopen={(row) => row.item && onopen(row)}
    {onkey}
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
