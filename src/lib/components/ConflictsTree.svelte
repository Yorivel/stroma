<script lang="ts">
  /**
   * The Conflicts view's tree (M4, #9): each enabled mod that shares files with another, its Winning and Losing files
   * (as MO2's Conflicts tab splits them) and, at each file's end, the mods it wins over or loses to. Laid out as VS
   * Code's Search results (a group with its count, the files with their folder after the name).
   */
  import LoadState from './LoadState.svelte';
  import type { Loaded } from '#lib/loaded.ts';
  import Tree from '#lib/components/Tree.svelte';
  import { conflictRows, type ConflictRow } from '#lib/tree.ts';
  import type { MenuEntry, ModConflicts } from '#lib/types.ts';

  let {
    read,
    conflicts,
    ignored,
    menu,
    onopen,
    onkey,
  }: {
    /** How the reading of them stands. */
    read: Loaded<unknown>;
    /** The core's answer (core: conflicts.rs). */
    conflicts: ModConflicts[];
    /** Conflicts the user ignores are left out of them (#84). */
    ignored: boolean;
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

{#if read.state !== 'there'}
  <LoadState of={read} what="the conflicts" />
{:else if !conflicts.length}
  <p class="view-message">
    {#if ignored}
      Every conflict of the enabled mods is ignored. Show Ignored Conflicts, in this view's title, shows them.
    {:else}
      No enabled mods get in each other's way: each file the game gets comes from one mod, or is merged from several.
    {/if}
  </p>
{:else}
  <Tree
    bind:this={tree}
    {rows}
    {folded}
    onfold={(next) => (folded = next)}
    label="Conflicts"
    first
    {menu}
    onopen={(row) => row.depth !== 1 && onopen(row)}
    {onkey}
  />
{/if}
