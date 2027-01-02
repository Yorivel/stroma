<script lang="ts">
  /*
   * The Collections view (#64): the game's Nexus Mods collections, most endorsed first, as VS Code's Extensions view
   * lists the Marketplace (extensionsViewlet.ts): the search box under the title, then the list (ExtensionList), more
   * read as it is scrolled to its end. A row opens the collection's page in the editor. While nothing is searched and
   * a profile was installed from a collection, the list is two sections as the Extensions view's Installed and
   * Popular: the profiles' collections (each with its revision, and Update when a newer one is out) above Nexus's.
   */
  import { adultPictures } from '#lib/adult.ts';
  import { contextmenu } from '#lib/contextmenu.svelte.ts';
  import { finds } from '#lib/finds.ts';
  import LoadState from './LoadState.svelte';
  import { load, type Loaded } from '#lib/loaded.ts';
  import ExtensionList from './ExtensionList.svelte';
  import SideSection from './SideSection.svelte';
  import { keepsScroll } from '#lib/place.ts';
  import SearchBox from './SearchBox.svelte';
  import { bytes, plural } from '#lib/format.ts';
  import { scrollbar } from '#lib/scrollbar.ts';
  import { newerRevision } from '#lib/collections.ts';
  import type { AdultContent, CollectionCard, CollectionsFound, InstalledCollection, MenuEntry } from '#lib/types.ts';

  let {
    game,
    adult,
    browse,
    onopen,
    menu,
    installed,
    onopeninstalled,
    onupdate,
    installedMenu,
    query = $bindable(''),
    folded = $bindable({}),
    hidden = $bindable([]),
  }: {
    /** The game whose collections show (a new one reads them again). */
    game: string;
    /** What the account shows of adult content (`browse` leaves the rest out; a change reads them again). */
    adult: AdultContent;
    /** Reads a page of them (core: `collections`); null when Nexus doesn't know the game. */
    browse: (search: string | null, offset: number) => Promise<CollectionsFound | null>;
    onopen: (card: CollectionCard) => void;
    /** A row's right-click menu. */
    menu: (card: CollectionCard) => MenuEntry[];
    /** The collections the game's profiles were installed from. */
    installed: InstalledCollection[];
    onopeninstalled: (c: InstalledCollection) => void;
    /** Its Update: the latest revision's page, to see what it changes and apply it, in its profile. */
    onupdate: (c: InstalledCollection) => void;
    installedMenu: (c: InstalledCollection) => MenuEntry[];
    /** What is searched (kept while the view is away). */
    query?: string;
    /** Its sections open or folded, and those hidden, with the side bar's (State.toml): `collections:<title>`. */
    folded?: Record<string, boolean>;
    hidden?: string[];
  } = $props();

  let cards = $state<CollectionCard[]>([]);
  /** Where the next page starts (null: every one is read). */
  let next = $state<number | null>(null);
  /** A read is under way (the first page: skeleton rows). */
  let reading = $state(false);
  /** Nexus doesn't know the game. */
  let unknown = $state(false);
  /** A page that couldn't be read: asked for again only by its Try Again. */
  let failed = $state.raw<Loaded<unknown> | null>(null);
  let selected = $state<string | null>(null);
  let input = $state<SearchBox>();
  let installedList = $state<{ focus(): void }>();
  let list = $state<{ focus(): void }>();
  /** Down in the search box: the first section that is open. */
  const focusResults = () =>
    (sections && isShown('Installed') && isOpen('Installed') ? installedList : (list ?? installedList))?.focus();
  /** Each new search counts up: an older answer coming late is dropped. */
  let asked = 0;

  async function read(from: number) {
    const ask = from ? asked : ++asked;
    reading = true;
    failed = null;
    const answer = await load(
      'collections',
      () => browse(query || null, from),
      () => void read(from),
    );
    if (ask !== asked) return;
    reading = false;
    if (answer.state !== 'there') return void (failed = answer);
    const found = answer.value;
    unknown = !found;
    if (!found) return;
    next = found.next;
    cards = from ? [...cards, ...found.cards.filter((c) => !cards.some((k) => k.slug === c.slug))] : found.cards;
  }

  // (the game, then each search after a pause in typing: VS Code's Extensions view waits too)
  let timer = 0;
  $effect(() => {
    void [game, adult.shown];
    const search = query;
    clearTimeout(timer);
    timer = window.setTimeout(
      () => {
        cards = [];
        next = null;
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
          picture: r.adult && !adultPictures(adult) ? null : r.picture,
          icon: 'extensions',
        };

  /** An installed row's key: its profile and collection. */
  const installedKey = (c: InstalledCollection) => `${c.profile}|${c.slug}`;
  const standing = ({ installing, latest, ...c }: InstalledCollection) => {
    if (c.copyOf) return 'A copy, without its updates';
    if (installing) return `${installing.mods - installing.waiting.length} of ${installing.mods} mods in`;
    if (newerRevision({ ...c, installing, latest })) return `Revision ${latest} is out`;
    return latest === null ? '' : 'Up to date';
  };
  const installedLook = (c: InstalledCollection) => ({
    name: c.name,
    version: `Revision ${c.installing?.revision ?? c.revision}`,
    summary: `${c.copyOf ? 'Based on it' : 'Profile'}: ${c.profile}`,
    publisher: standing(c),
    icon: 'extensions',
  });
  const sections = $derived(!query && installed.length > 0);
  const TITLES = ['Installed', 'Nexus Mods'];
  const keyOf = (title: string) => `collections:${title}`;
  const isOpen = (title: string) => folded[keyOf(title)] ?? true;
  const isShown = (title: string) => !hidden.includes(keyOf(title));
  const section = (title: string) => ({
    title,
    open: isOpen(title),
    ontoggle: (open: boolean) => (folded = { ...folded, [keyOf(title)]: open }),
  });
  /** A section header's menu: which of them show (the last one stays), as the Downloads view's. */
  function headerMenu(target: Element): MenuEntry[] | null {
    if (!target.closest('.pane-header')) return null;
    return TITLES.map((title) => ({
      label: title,
      checked: isShown(title),
      disabled: isShown(title) && TITLES.filter(isShown).length === 1,
      run: () => {
        const key = keyOf(title);
        hidden = isShown(title) ? [...hidden, key] : hidden.filter((h) => h !== key);
      },
    }));
  }

  export function focus() {
    input?.focus();
  }
</script>

<div class="collections" {@attach finds(() => input?.focus())} {@attach contextmenu(headerMenu)}>
  <div class="view-search">
    <SearchBox label="Search Collections" bind:value={query} bind:this={input} ondown={focusResults} />
  </div>
  <div class="list-scroll" {@attach scrollbar({ smooth: 125 })} {@attach keepsScroll(`collections|${game}`)}>
    {#if sections}
      {#if isShown('Installed')}<SideSection {...section('Installed')} badge={installed.length}>
          <ExtensionList
            bind:this={installedList}
            place={`collections|${game}|installed`}
            menu={installedMenu}
            label="Installed"
            rows={installed}
            key={installedKey}
            look={installedLook}
            bind:selected
            onopen={onopeninstalled}
          >
            {#snippet actions(c, active)}
              {#if newerRevision(c)}
                <button class="extension-action update" tabindex={active ? 0 : -1} onclick={() => onupdate(c)}>
                  Update
                </button>
              {/if}
            {/snippet}
          </ExtensionList>
        </SideSection>{/if}
      {#if isShown('Nexus Mods')}<SideSection {...section('Nexus Mods')}>
          {@render all()}
        </SideSection>{/if}
    {:else}
      {@render all()}
    {/if}
  </div>
</div>

{#snippet all()}
  {#if unknown}
    <p class="view-message">Nexus Mods doesn't list collections for this game.</p>
  {:else if !reading && !failed && !cards.length}
    <p class="view-message">
      No collections found.{#if !adult.shown}
        Adult ones are hidden, as on your Nexus Mods account.{/if}
    </p>
  {/if}
  <ExtensionList
    bind:this={list}
    place={`collections|${game}|all`}
    menu={(r) => (typeof r === 'number' ? null : menu(r))}
    label="Collections"
    {rows}
    key={(r) => (typeof r === 'number' ? `skeleton-${r}` : r.slug)}
    {look}
    waiting={(r) => typeof r === 'number'}
    bind:selected
    onopen={(r) => typeof r !== 'number' && onopen(r)}
    onend={() => !reading && !failed && next !== null && void read(next)}
  />
  {#if failed}<LoadState of={failed} what={cards.length ? 'more collections' : 'the collections'} />{/if}
{/snippet}

<style>
  .collections {
    height: 100%;
    display: flex;
    flex-direction: column;
    min-height: 0;
  }
  /* (as the Downloads list's Install: 6 px after the author, 2 px down) */
  .update {
    margin: 2px 0 0 6px;
  }
  .list-scroll {
    flex: 1;
    min-height: 0;
    overflow: hidden auto;
  }
</style>
