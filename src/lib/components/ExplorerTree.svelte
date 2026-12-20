<script lang="ts">
  /**
   * The Explorer view (#48): where everything is, as VS Code's Explorer shows a workspace of several folders: each
   * library a root, its games under it and each game's folders under that, then Stroma's own folders. A game and the
   * folder of its profiles start folded, the open game doesn't.
   */
  import { onMount } from 'svelte';
  import Tree from '#lib/components/Tree.svelte';
  import { locationRows, placeKey, type LocationRow } from '#lib/tree.ts';
  import type { LocatedFolder, MenuEntry, Place } from '#lib/types.ts';

  let {
    locations,
    folded = $bindable(),
    openGame,
    title,
    menu,
    onopen,
    onpick,
    onkey,
    start,
  }: {
    /** The core's answer (core: locations.rs). */
    locations: LocatedFolder[];
    /** What the user folded (true) or unfolded (false), by row. */
    folded: Record<string, boolean>;
    /** The open game's id. */
    openGame: string;
    /** A row's tooltip. */
    title: (location: LocatedFolder) => string;
    menu: (row: LocationRow) => MenuEntry[] | null;
    onopen: (row: LocationRow) => void;
    onpick: (row: LocationRow) => void;
    onkey: (e: KeyboardEvent, row: LocationRow) => boolean;
    /** In a picker: focused as it shows, at this folder, else at the first row. */
    start?: Place | 'first';
  } = $props();

  let tree = $state<Tree<LocationRow>>();
  const shown = $derived(locationRows(locations, folded, openGame, title));

  onMount(() => {
    if (start) tree?.focus(start === 'first' ? undefined : placeKey(start));
  });

  export function focus() {
    tree?.focus();
  }

  /** Folds every row (Collapse Folders in Explorer). */
  export function collapseAll() {
    folded = Object.fromEntries(shown.foldable.map((key) => [key, true]));
  }
</script>

<Tree
  bind:this={tree}
  rows={shown.rows}
  folded={shown.folded}
  onfold={(next) => (folded = next)}
  label="Explorer"
  {menu}
  {onopen}
  {onpick}
  {onkey}
/>
