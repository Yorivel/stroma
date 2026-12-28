<script lang="ts">
  /**
   * The Plugins view: the game's own plugin files (Skyrim's .esp, .esm, .esl; core: plugin_files.rs) in the order it loads
   * them, on the shared tree: a checkbox turns one on or off, rows drag to another place (Alt+Up and Alt+Down too), the
   * later one wins as in the mod list. Each says its mod, its number as the game counts, and what is wrong with it.
   */
  import LoadState from './LoadState.svelte';
  import SearchBox from './SearchBox.svelte';
  import Tree from './Tree.svelte';
  import { finds } from '#lib/finds.ts';
  import { Folds } from '#lib/list.svelte.ts';
  import type { Loaded } from '#lib/loaded.ts';
  import { inShort, type LootAdvice, type LootMessage } from '#lib/loot.ts';
  import { keyOfPlugin, landPlugins, OWN, pluginCount, pluginRows, type PluginRow } from '#lib/plugins.ts';
  import type { MenuEntry, PluginsList } from '#lib/types.ts';

  let {
    game,
    read,
    list,
    locked,
    menu,
    ontoggle,
    onmove,
    onopen,
    onactive,
    onkey,
    place,
    loot,
    said,
    onmessages,
    search = $bindable(''),
  }: {
    /** The game's name. */
    game: string;
    /** How the reading of them stands. */
    read: Loaded<unknown>;
    list: PluginsList | null;
    /** Why nothing can be changed now (the game runs). */
    locked?: string;
    menu: (row: PluginRow, picked: PluginRow[]) => MenuEntry[] | null;
    /** Turn plugins on or off. */
    ontoggle: (names: string[], enabled: boolean) => void;
    /** Move plugins right before `above` (null: to the end). */
    onmove: (names: string[], above: string | null) => void;
    /** Enter or a double click on a plugin. */
    onopen: (row: PluginRow) => void;
    /** The user went to a row. */
    onactive: (row: PluginRow) => void;
    /** Another key on a row: whether it was used. */
    onkey: (e: KeyboardEvent, row: PluginRow, picked: PluginRow[]) => boolean;
    /** The name its place is kept under (lib/place.ts). */
    place: string;
    /** How the reading of LOOT's messages stands; null: LOOT has none for the game. */
    loot: Loaded<LootAdvice | null> | null;
    /** What they say of each plugin, by name. */
    said: Record<string, LootMessage[]>;
    /** Opens LOOT's messages. */
    onmessages: () => void;
    search?: string;
  } = $props();

  let box = $state<SearchBox>();
  let tree = $state<Tree<PluginRow>>();
  const folds = new Folds(() => place);
  // (the game's own are many and nothing can be done to them: folded until the user opens them)
  const folded = $derived({ [OWN]: true, ...folds.now });
  const rows = $derived(list ? pluginRows(list, game, folded, search, said) : []);
  const count = $derived(list && pluginCount(list));
  const messages = $derived(
    loot?.state === 'failed'
      ? "LOOT's messages couldn't be read"
      : loot?.state === 'there' && loot.value && inShort(loot.value),
  );
  const none = $derived(!!list && !list.plugins.some((p) => !p.fixed));
  const names = (picked: PluginRow[]) => picked.flatMap((r) => (r.plugin && !r.plugin.fixed ? [r.plugin.name] : []));

  export function focus() {
    tree?.focus();
  }

  /** Focuses plugin `name`'s row (it shows: no search hides it, the game's own are open). */
  export function reveal(name: string) {
    search = '';
    if (list?.plugins.find((p) => p.name === name)?.fixed) folds.now = { ...folds.now, [OWN]: false };
    queueMicrotask(() => tree?.focus(keyOfPlugin(name)));
  }

  const landing = (row: PluginRow, over: PluginRow | null, lower: boolean, all: PluginRow[]) =>
    list && landPlugins(list, rows, names(all.length ? all : [row]), over, lower);
</script>

{#if read.state !== 'there' || !list}
  <LoadState of={read} what="the plugins" />
{:else}
  <div class="plugins" {@attach finds(() => box?.focus())}>
    <div class="search">
      <SearchBox bind:this={box} bind:value={search} label="Search Plugins" ondown={() => tree?.focus()} />
    </div>
    {#if count}<p class={['count', { over: count.over }]} role={count.over ? 'alert' : undefined}>{count.text}</p>{/if}
    {#if messages}<p class="count"><button class="link" onclick={onmessages}>{messages}</button></p>{/if}
    <Tree
      bind:this={tree}
      {rows}
      {folded}
      onfold={(next) => (folds.now = next)}
      label="Plugins"
      first
      multiple
      {place}
      {menu}
      onopen={(row) => row.plugin && onopen(row)}
      {onactive}
      {onkey}
      oncheck={(row, all) => !locked && row.plugin && !row.plugin.fixed && ontoggle(names(all), !row.plugin.enabled)}
      drop={{
        moves: (row) => !!row.plugin && !row.plugin.fixed,
        land(row, over, lower, all) {
          const at = locked ? null : landing(row, over, lower, all);
          return at && 'landing' in at ? at.landing : null;
        },
        refuses(row, over, lower, all) {
          const at = locked ? { refused: locked } : landing(row, over, lower, all);
          return at && 'refused' in at ? at.refused : undefined;
        },
        put(row, { key, edge }, all) {
          const at = landing(row, rows.find((r) => r.key === key) ?? null, edge === 'after', all);
          if (at && 'landing' in at) onmove(names(all), at.above);
        },
      }}
    />
    {#if none && !search}
      <p class="view-message">None of the mods that are on has a plugin.</p>
    {:else if !rows.length}
      <p class="view-message">No plugins found.</p>
    {/if}
  </div>
{/if}

<style>
  .plugins {
    flex: 1;
    min-height: 0;
    display: flex;
    flex-direction: column;
  }
  .search {
    display: flex;
    flex: none;
    padding: 4px 12px 6px;
  }
  .count {
    flex: none;
    margin: 0;
    padding: 0 12px 6px 14px;
    color: var(--fg-deemphasized);
    font-size: 12px;
  }
  .link {
    color: var(--fg-link);
  }
  .link:hover {
    color: var(--fg-link-active);
    text-decoration: underline;
  }
  .count.over {
    color: var(--list-invalid-fg);
  }
</style>
