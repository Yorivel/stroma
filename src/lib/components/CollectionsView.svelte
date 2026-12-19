<script lang="ts">
  /*
   * The Collections view (#64): the game's Nexus Mods collections, most endorsed first, as VS Code's Extensions view
   * lists the Marketplace (extensionsViewlet.ts): the search box under the title, then the list (ExtensionList), more
   * read as it is scrolled to its end. A row opens the collection's page in the editor.
   */
  import ExtensionList from './ExtensionList.svelte';
  import { contextmenu } from '$lib/contextmenu.svelte';
  import { bytes, plural } from '$lib/format';
  import { scrollbar } from '$lib/scrollbar';
  import type { CollectionCard, CollectionsFound, MenuEntry } from '$lib/types';

  let {
    game,
    browse,
    onopen,
    menu,
  }: {
    /** The game whose collections show (a new one reads them again). */
    game: string;
    /** Reads a page of them (core: `collections`); null when Nexus can't say. */
    browse: (search: string | null, offset: number) => Promise<CollectionsFound | null>;
    onopen: (card: CollectionCard) => void;
    /** A row's right-click menu. */
    menu: (card: CollectionCard) => MenuEntry[];
  } = $props();

  let query = $state('');
  let cards = $state<CollectionCard[]>([]);
  let total = $state(0);
  /** A read is under way (the first page: skeleton rows). */
  let reading = $state(false);
  /** Nexus couldn't say (the game isn't known there, or it couldn't be asked). */
  let message = $state<string | null>(null);
  let selected = $state<string | null>(null);
  let input = $state<HTMLInputElement>();
  /** Each new search counts up: an older answer coming late is dropped. */
  let asked = 0;

  async function read(from: number) {
    const ask = from ? asked : ++asked;
    reading = true;
    const found = await browse(query || null, from);
    if (ask !== asked) return;
    reading = false;
    if (!found) return void (message = "Nexus Mods doesn't list collections for this game, or couldn't be asked.");
    message = null;
    total = found.total;
    cards = from ? [...cards, ...found.cards.filter((c) => !cards.some((k) => k.slug === c.slug))] : found.cards;
  }

  // (the game, then each search after a pause in typing: VS Code's Extensions view waits too)
  let timer = 0;
  $effect(() => {
    void game;
    const search = query;
    clearTimeout(timer);
    timer = window.setTimeout(
      () => {
        cards = [];
        void read(0);
      },
      search ? 300 : 0,
    );
    return () => clearTimeout(timer);
  });

  /** Skeleton rows while the first page is read. */
  const SKELETONS = 6;
  const rows = $derived<(CollectionCard | number)[]>(
    reading && !cards.length ? Array.from({ length: SKELETONS }, (_, i) => i) : cards,
  );
  const look = (r: CollectionCard | number) =>
    typeof r === 'number'
      ? { name: '' }
      : {
          name: r.name,
          version: plural(r.mods, 'mod'),
          summary: r.summary,
          publisher: [r.author, bytes(r.size), r.adult ? 'Adult content' : ''].filter(Boolean).join(' · '),
          picture: r.picture,
          icon: 'extensions',
        };

  export function focus() {
    input?.focus();
  }
</script>

<div class="collections">
  <div class="view-search">
    <div class="monaco-inputbox">
      <input
        bind:this={input}
        placeholder="Search Collections"
        aria-label="Search Collections"
        spellcheck="false"
        bind:value={query}
      />
    </div>
  </div>
  <div
    class="list-scroll"
    use:scrollbar={{ smooth: 125 }}
    use:contextmenu={(target) => {
      const slug = target.closest<HTMLElement>('[data-row]')?.dataset.row;
      const card = cards.find((c) => c.slug === slug);
      if (!card) return null;
      selected = card.slug;
      return menu(card);
    }}
  >
    {#if message}
      <p class="view-message">{message}</p>
    {:else if !reading && !cards.length}
      <p class="view-message">No collections found.</p>
    {/if}
    <ExtensionList
      label="Collections"
      {rows}
      key={(r) => (typeof r === 'number' ? `skeleton-${r}` : r.slug)}
      {look}
      waiting={(r) => typeof r === 'number'}
      bind:selected
      onopen={(r) => typeof r !== 'number' && onopen(r)}
      onend={() => !reading && cards.length < total && void read(cards.length)}
    />
  </div>
</div>

<style>
  .collections {
    height: 100%;
    display: flex;
    flex-direction: column;
    min-height: 0;
  }
  .list-scroll {
    flex: 1;
    min-height: 0;
    overflow: hidden auto;
  }
</style>
