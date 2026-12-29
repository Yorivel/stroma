<script lang="ts">
  /*
   * A mod's conflicts in the Mod view (#101): by the other mod, those it loses to first, each with its files. The rows and
   * their menu are the Conflicts tab's (lib/conflicttab.ts). Above them the conflict that is looked at (#130), or the first:
   * who wins, why, and what can be done. It is always there and as high, so that the rows stay under the mouse.
   */
  import Tree from './Tree.svelte';
  import { modPairs, whyItWins, type ConflictPageRow, type Match, type Pair } from '#lib/conflicttab.ts';
  import type { MenuEntry } from '#lib/types.ts';

  let {
    pairs,
    name,
    looked,
    buttons,
    onactive,
    menu,
    onopen,
    onkey,
  }: {
    /** Every two mods that share files. */
    pairs: Pair[];
    name: string;
    /** The conflict that is looked at, here or in another view. */
    looked: Match | undefined | null;
    buttons: (pair: Pair) => { label: string; title: string; disabled: boolean; run: () => void }[];
    onactive: (row: ConflictPageRow) => void;
    menu: (row: ConflictPageRow, picked: ConflictPageRow[]) => MenuEntry[] | null;
    /** Enter or a double click: the other mod, or a file. */
    onopen: (row: ConflictPageRow) => void;
    onkey: (e: KeyboardEvent, row: ConflictPageRow, picked: ConflictPageRow[]) => boolean;
  } = $props();

  let folded = $state.raw<Record<string, boolean>>({});
  const rows = $derived(modPairs(pairs, name, folded));
  /** The other mod of the conflict looked at last, while the page stays with its mod. */
  let other = $state<string>();
  $effect.pre(() => {
    if (!looked) return;
    const { winner, losers } = looked;
    if (winner === name) [other] = losers;
    else if (losers.includes(name)) other = winner;
  });
  const own = $derived(rows.flatMap((r) => (r.pair && r.depth === 0 ? [r.pair] : [])));
  const shown = $derived.by(() => {
    const about = own.filter((p) => p.winner === other || p.loser === other);
    const at = about.find((p) => p.winner === looked?.winner) ?? about[0] ?? own[0];
    return at && pairs.find((p) => p.winner === at.winner && p.loser === at.loser);
  });
</script>

{#if shown}
  <div class="match" role="group" aria-label="{shown.winner} wins over {shown.loser}">
    <p title={shown.winner}>
      <span class="codicon codicon-arrow-up wins"></span><b>{shown.winner}</b><span>wins</span>
    </p>
    <p title={shown.loser}>
      <span class="codicon codicon-arrow-down loses"></span><b>{shown.loser}</b><span>loses</span>
    </p>
    <p class="why" title={whyItWins(shown.contests)}><b>{whyItWins(shown.contests)}</b></p>
    <div class="buttons">
      {#each buttons(shown) as { label, title, disabled, run }, i (label)}
        <button class={['monaco-button', i ? 'secondary' : 'primary']} {title} {disabled} onclick={run}>{label}</button>
      {/each}
    </div>
  </div>
{/if}

<Tree
  {rows}
  {folded}
  onfold={(next) => (folded = next)}
  label="Conflicts"
  multiple
  {menu}
  {onopen}
  {onactive}
  {onkey}
/>

<style>
  .match {
    flex: none;
    padding: 8px 12px 12px;
  }
  .match p {
    margin: 0;
    line-height: 22px;
    display: flex;
    gap: 6px;
    align-items: center;
  }
  .wins {
    color: var(--git-added);
  }
  .loses {
    color: var(--error);
  }
  .match b {
    min-width: 0;
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
    font-weight: normal;
  }
  .match p:first-child b {
    font-weight: 600;
  }
  .why {
    color: var(--vscode-descriptionForeground);
  }
  .buttons {
    display: flex;
    gap: 6px;
    height: 26px;
    margin-top: 8px;
  }
  .buttons button {
    width: auto;
    min-width: 0;
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
  }
</style>
