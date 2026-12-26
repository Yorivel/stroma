<script lang="ts">
  /*
   * A mod's conflicts in the Mod view (#101): by the other mod, those it loses to first, each with its files. The rows and
   * their menu are the Conflicts tab's (lib/conflicttab.ts).
   */
  import Tree from './Tree.svelte';
  import { modPairs, type ConflictPageRow, type Pair } from '#lib/conflicttab.ts';
  import type { MenuEntry } from '#lib/types.ts';

  let {
    pairs,
    name,
    menu,
    onopen,
    onkey,
  }: {
    /** Every two mods that share files. */
    pairs: Pair[];
    name: string;
    menu: (row: ConflictPageRow, picked: ConflictPageRow[]) => MenuEntry[] | null;
    /** Enter or a double click: the other mod, or a file. */
    onopen: (row: ConflictPageRow) => void;
    onkey: (e: KeyboardEvent, row: ConflictPageRow, picked: ConflictPageRow[]) => boolean;
  } = $props();

  let folded = $state.raw<Record<string, boolean>>({});
</script>

<Tree
  rows={modPairs(pairs, name, folded)}
  {folded}
  onfold={(next) => (folded = next)}
  label="Conflicts"
  multiple
  {menu}
  {onopen}
  {onkey}
/>
