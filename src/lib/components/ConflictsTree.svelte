<script lang="ts">
  /**
   * The Conflicts view's tree (M4, #9): each enabled mod that shares files with another, its Winning and Losing files
   * (as MO2's Conflicts tab splits them) and, at each file's end, the mods it wins over or loses to. Laid out as VS
   * Code's Search results (a group with its count, the files with their folder after the name).
   */
  import Tree from '#lib/components/Tree.svelte';
  import { conflictRows, type ConflictRow } from '#lib/tree.ts';
  import type { MenuEntry, ModConflicts } from '#lib/types.ts';

  let {
    conflicts,
    menu,
    onopen,
    onkey,
  }: {
    /** The core's answer (core: conflicts.rs). */
    conflicts: ModConflicts[];
    /** The right-click menu of a row. */
    menu: (row: ConflictRow) => MenuEntry[] | null;
    /** Enter or a double click on a mod's or a file's row. */
    onopen: (row: ConflictRow) => void;
    /** Another key on a row: whether it was used. */
    onkey: (e: KeyboardEvent, row: ConflictRow) => boolean;
  } = $props();

  let folded = $state<Record<string, boolean>>({});
  let tree = $state<Tree<ConflictRow>>();
  const rows = $derived(conflictRows(conflicts, folded));

  /** Focuses mod `name`'s row, unfolded (the mod list's Show Conflicts). */
  export function reveal(name: string) {
    const key = `m:${name}`;
    if (folded[key]) folded = { ...folded, [key]: false };
    tree?.focus(key);
  }

  /** Focuses the tree (View: Show Conflicts). */
  export function focus() {
    tree?.focus();
  }

  /** Folds every mod (the view's Collapse All, as the Search view's). */
  export function collapseAll() {
    folded = Object.fromEntries(conflicts.map((m) => [`m:${m.name}`, true]));
  }
</script>

{#if !conflicts.length}
  <p class="message">
    No enabled mods get in each other's way: each file the game gets comes from one mod, or is merged from several.
  </p>
{:else}
  <Tree
    bind:this={tree}
    {rows}
    {folded}
    onfold={(next) => (folded = next)}
    label="Conflicts"
    {menu}
    onopen={(row) => row.depth !== 1 && onopen(row)}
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
