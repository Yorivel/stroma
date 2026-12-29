<script lang="ts">
  /**
   * The Saves view's tree (#74): the open profile's saves and settings files, its own or the shared ones (core:
   * commands::saves_view), newest first, each with when it was written and its size. Laid out as the Conflicts view (a
   * group with its count); its menus are lib/workbench/own.ts's.
   */
  import LoadState from './LoadState.svelte';
  import { valueOf, type Loaded } from '#lib/loaded.ts';
  import { Folds } from '#lib/list.svelte.ts';
  import Tree from '#lib/components/Tree.svelte';
  import { saveRows, type SaveRow } from '#lib/workbench/own.ts';
  import type { MadeThen, MenuEntry, NeededPlugin, SavesView } from '#lib/types.ts';

  let {
    read,
    needs,
    made,
    menu,
    onopen,
    onkey,
    place,
  }: {
    /** The core's answer; null: the game names no saves or settings folders. */
    read: Loaded<SavesView | null>;
    /** What each save was written with and the game wouldn't load now, by its path. */
    needs: Record<string, NeededPlugin[]>;
    /** What is different now from when each save was made, by its path. */
    made: Record<string, MadeThen>;
    menu: (row: SaveRow, picked: SaveRow[]) => MenuEntry[] | null;
    /** Enter or a double click on a file's row. */
    onopen: (row: SaveRow) => void;
    /** Another key on a row: whether it was used. */
    onkey: (e: KeyboardEvent, row: SaveRow, picked: SaveRow[]) => boolean;
    /** The name its place is kept under (lib/place.ts). */
    place: string;
  } = $props();

  const view = $derived(valueOf(read));
  const folds = new Folds(() => place);
  const rows = $derived(view ? saveRows(view, folds.now, needs, made) : []);
  let tree = $state<Tree<SaveRow>>();

  /** Focuses the tree (View: Show Saves & Settings). */
  export function focus() {
    tree?.focus();
  }

  const groups = $derived((view?.kinds ?? []).map((k) => `k:${k.kind}`));
  export const hasGroups = () => groups.length > 0;
  /** Every group is folded. */
  export const allFolded = () => groups.every((key) => folds.now[key]);
  /** Folds every group, or opens them (the view's Collapse All and Expand All). */
  export function foldAll(fold: boolean) {
    folds.now = fold ? Object.fromEntries(groups.map((key) => [key, true])) : {};
  }
</script>

{#if read.state !== 'there'}
  <LoadState of={read} what="the saves and settings" />
{:else if !view}
  <p class="view-message">Stroma doesn't know where this game keeps its saves and settings.</p>
{:else}
  <Tree
    bind:this={tree}
    {rows}
    folded={folds.now}
    onfold={(next) => (folds.now = next)}
    label="Saves"
    first
    multiple
    {place}
    {menu}
    onopen={(row) => row.item && onopen(row)}
    {onkey}
  />
{/if}
