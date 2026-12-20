<script lang="ts">
  /*
   * The Storage page (#39), in the modal as VS Code's Profiles editor is (userDataProfilesEditor.ts / .css, measured
   * live): the libraries on the left under the "Add Game..." split button (its arrow: the other ways to add), the
   * selected library on the right: its folder as the title (VS Code's profile title, 26 px semibold, the italic label
   * after it: the drive or "Own folder"), then rows (a 600 label, a description) for its drive (a usage bar) and its
   * games (a table as the profile's Folders & Workspaces one: 30 px header, 24 px rows). Sizes come per game after
   * the page shows (`sizes`; undefined: still counting). Everything acted on also has its right-click menu.
   */
  import { contextMenu, contextmenu } from '#lib/contextmenu.svelte.ts';
  import { bytes } from '#lib/format.ts';
  import Sash from '#lib/components/Sash.svelte';
  import type { GameSizes, LibraryView, MenuEntry, StorageGame } from '#lib/types.ts';

  let {
    libraries,
    sizes,
    onaddgame,
    addMenu,
    libraryMenu,
    gameMenu,
    onremove,
    onbackup,
    onmove,
  }: {
    libraries: LibraryView[];
    /** Each game's sizes by its id; undefined while counted. */
    sizes: Record<string, GameSizes | undefined>;
    onaddgame: () => void;
    /** The split button's arrow: the other ways to add (a library, finding them). */
    addMenu: () => MenuEntry[];
    /** A library's right-click menu. */
    libraryMenu: (library: LibraryView) => MenuEntry[];
    /** A game's right-click menu (with the games selected with it). */
    gameMenu: (library: LibraryView, games: StorageGame[]) => MenuEntry[];
    /** "Remove from Stroma..." for the game selected. */
    onremove: (game: StorageGame) => void;
    /** "Back Up..." for the game selected. */
    onbackup: (game: StorageGame) => void;
    /** "Move to Library..." for the game selected, from this library. */
    onmove: (game: StorageGame, from: LibraryView) => void;
  } = $props();

  let selectedId = $state('');
  const library = $derived(libraries.find((l) => l.id === selectedId) ?? libraries[0]);
  /** The games selected in the table (their ids). */
  let picked = $state<string[]>([]);
  let anchor = '';
  const pickedGames = $derived(library?.games.filter((g) => picked.includes(g.id)) ?? []);
  $effect(() => {
    void library?.id;
    picked = [];
  });

  const driveName = (l: LibraryView) =>
    l.drive
      ? l.drive.label
        ? `${l.drive.label} (${l.drive.root.slice(0, 2)})`
        : `Drive (${l.drive.root.slice(0, 2)})`
      : '';
  const tag = (l: LibraryView) => (!l.connected ? 'Not connected' : l.own ? 'Own folder' : driveName(l));
  const gameCount = (n: number) => `${n} ${n === 1 ? 'game' : 'games'}`;

  /** The selected library's games' sizes added up, once all are counted. */
  const totals = $derived.by(() => {
    if (!library) return null;
    const all = library.games.map((g) => sizes[g.id]);
    if (all.some((s) => !s)) return null;
    return all.reduce((sum, s) => ({ mods: sum.mods + s!.mods, downloads: sum.downloads + s!.downloads }), {
      mods: 0,
      downloads: 0,
    });
  });
  const share = (n: number) => (library?.drive ? `${(100 * n) / library.drive.total}%` : '0');

  function listKeydown(e: KeyboardEvent) {
    const at = libraries.findIndex((l) => l.id === library?.id);
    const to =
      e.key === 'ArrowDown'
        ? at + 1
        : e.key === 'ArrowUp'
          ? at - 1
          : e.key === 'Home'
            ? 0
            : e.key === 'End'
              ? libraries.length - 1
              : -2;
    if (to === -2 || !libraries[to]) return;
    e.preventDefault();
    selectedId = libraries[to].id;
  }

  /** A click on a game: alone, Ctrl adds or takes it out, Shift the range from the last one clicked. */
  function pick(e: MouseEvent, game: StorageGame) {
    const ids = library.games.map((g) => g.id);
    if (e.shiftKey && anchor) {
      const [a, b] = [ids.indexOf(anchor), ids.indexOf(game.id)].sort((x, y) => x - y);
      picked = ids.slice(a, b + 1);
      return;
    }
    anchor = game.id;
    picked = e.ctrlKey
      ? picked.includes(game.id)
        ? picked.filter((id) => id !== game.id)
        : [...picked, game.id]
      : [game.id];
  }

  /** A right-click on a game not selected selects it alone first, as VS Code's lists do. */
  function gameTarget(target: Element): MenuEntry[] | null {
    const id = target.closest<HTMLElement>('[data-game]')?.dataset.game;
    if (!id || !library) return null;
    if (!picked.includes(id)) picked = [id];
    return gameMenu(
      library,
      library.games.filter((g) => picked.includes(g.id)),
    );
  }

  // The halves' sash (VS Code's SplitView, proportionalLayout, measured live): the libraries start at 300 px (200 to
  // 350). Until it is dragged the width stays; once dragged, it keeps its share of the page's width as the page
  // resizes. Not remembered: the page opens at 300 again.
  const SIDE = { start: 300, min: 200, max: 350 };
  let side = $state(SIDE.start);
  let pageWidth = $state(0);
  let sideShare: number | null = null;
  $effect(() => {
    if (sideShare !== null && pageWidth)
      side = Math.round(Math.max(SIDE.min, Math.min(SIDE.max, sideShare * pageWidth)));
  });
</script>

<div class="profiles-editor storage-editor" bind:clientWidth={pageWidth} style:grid-template-columns="{side}px 1fr">
  <div class="split-sash" style:left="{side - 2}px">
    <Sash
      bind:size={side}
      min={SIDE.min}
      max={SIDE.max}
      label="libraries"
      grip={false}
      onend={(size) => (sideShare = pageWidth ? size / pageWidth : null)}
    />
  </div>
  <div class="sidebar-container">
    <div class="new-profile-button">
      <div class="monaco-button-dropdown">
        <button class="monaco-button primary" onclick={onaddgame}>Add Game...</button>
        <div class="monaco-button-dropdown-separator"><div></div></div>
        <button
          class="monaco-button primary monaco-dropdown-button"
          aria-label="More Actions..."
          onclick={(e) => {
            const r = e.currentTarget.getBoundingClientRect();
            contextMenu.show(addMenu(), r.left, r.bottom, false);
          }}
        >
          <span class="codicon codicon-chevron-down"></span>
        </button>
      </div>
    </div>
    <div
      class="profiles-list"
      role="listbox"
      aria-label="Libraries"
      tabindex="0"
      onkeydown={listKeydown}
      {@attach contextmenu((target) => {
        const id = target.closest<HTMLElement>('[data-library]')?.dataset.library;
        const l = libraries.find((x) => x.id === id);
        if (!l) return null;
        selectedId = l.id;
        return libraryMenu(l);
      })}
    >
      {#each libraries as l (l.id)}
        <!-- svelte-ignore a11y_click_events_have_key_events (the list's own keys move the selection) -->
        <div
          class={['monaco-list-row profile-list-item', { selected: l.id === library?.id }]}
          role="option"
          tabindex="-1"
          aria-selected={l.id === library?.id}
          data-library={l.id}
          onclick={() => (selectedId = l.id)}
        >
          <span class="codicon codicon-{l.connected ? 'library' : 'debug-disconnect'}"></span>
          <span class={['profile-list-item-label', { disconnected: !l.connected }]}>{l.dir}</span>
          <span class="profile-list-item-description">{l.connected ? gameCount(l.games.length) : 'not connected'}</span>
        </div>
      {/each}
    </div>
  </div>
  <div class="contents-container">
    {#if library}
      <div class="profile-header">
        <div class="profile-title-container">
          <div class="profile-title">{library.dir}</div>
          <div class="profile-built-in-label">{tag(library)}</div>
        </div>
      </div>
      <div class="profile-body">
        {#if !library.connected}
          <div class="profile-row-container">
            <div class="profile-label-element">Not Connected</div>
            <div class="profile-description-element">
              The drive this library was last found on isn't there. Connect it and its games come back.
            </div>
          </div>
        {/if}
        {#if library.drive}
          {const d = $derived(library.drive)}
          <div class="profile-row-container">
            <div class="profile-label-element">Drive</div>
            <div class="profile-description-element">
              {driveName(library)} · {bytes(d.total)} · {bytes(d.free)} free
            </div>
            <div class="usage-bar" role="img" aria-label="How the drive is used">
              {#if totals}
                <span class="mods" style:width={share(totals.mods)}></span>
                <span class="downloads" style:width={share(totals.downloads)}></span>
                <span class="other" style:width={share(Math.max(0, d.total - d.free - totals.mods - totals.downloads))}
                ></span>
              {:else}
                <span class="other" style:width={share(d.total - d.free)}></span>
              {/if}
            </div>
            <div class="usage-legend">
              {#if totals}
                <span><i class="mods"></i>Mods {bytes(totals.mods)}</span>
                <span><i class="downloads"></i>Downloads {bytes(totals.downloads)}</span>
                <span>
                  <i class="other"></i>Other {bytes(Math.max(0, d.total - d.free - totals.mods - totals.downloads))}
                </span>
              {:else}
                <span><i class="other"></i>Used {bytes(d.total - d.free)}</span>
              {/if}
              <span><i class="free"></i>Free {bytes(d.free)}</span>
            </div>
          </div>
        {/if}
        {#if library.connected}
          <div class="profile-row-container">
            <div class="profile-label-element">Games</div>
            <div class="profile-description-element">Each game's mods, profiles and downloads in this library.</div>
            {#if library.games.length}
              <div class="storage-table" role="grid" aria-label="Games" {@attach contextmenu(gameTarget)}>
                <div class="th-row" role="row">
                  <span role="columnheader">Game</span><span role="columnheader">Mods</span><span role="columnheader">
                    Downloads
                  </span><span role="columnheader">Profiles</span><span role="columnheader">Total</span>
                </div>
                {#each library.games as g (g.id)}
                  {const s = $derived(sizes[g.id])}
                  <!-- svelte-ignore a11y_click_events_have_key_events (rows are picked with the mouse; keys come with #42) -->
                  <div
                    class={['td-row', { selected: picked.includes(g.id) }]}
                    role="row"
                    tabindex="-1"
                    aria-selected={picked.includes(g.id)}
                    data-game={g.id}
                    onclick={(e) => pick(e, g)}
                  >
                    <span role="gridcell">
                      {g.name}<span class="row-description">{g.mods} {g.mods === 1 ? 'mod' : 'mods'}</span>
                    </span>
                    <span role="gridcell">{s ? bytes(s.mods) : '…'}</span>
                    <span role="gridcell">{s ? bytes(s.downloads) : '…'}</span>
                    <span role="gridcell">{g.profiles}</span>
                    <span role="gridcell">{s ? bytes(s.total) : '…'}</span>
                  </div>
                {/each}
              </div>
              <!-- (VS Code's profile-button-container: the buttons under the table, for the games selected) -->
              <div class="profile-button-container">
                <button
                  class="monaco-button primary"
                  disabled={pickedGames.length !== 1}
                  onclick={() => onbackup(pickedGames[0])}
                >
                  Back Up...
                </button>
                <button
                  class="monaco-button secondary"
                  disabled={pickedGames.length !== 1}
                  onclick={() => onmove(pickedGames[0], library)}
                >
                  Move to Library...
                </button>
                <button
                  class="monaco-button secondary"
                  disabled={pickedGames.length !== 1}
                  onclick={() => onremove(pickedGames[0])}
                >
                  Remove from Stroma...
                </button>
              </div>
            {:else}
              <div class="profile-description-element empty">No games in this library yet.</div>
            {/if}
          </div>
        {/if}
      </div>
    {/if}
  </div>
</div>

<style>
  /* userDataProfilesEditor.css, as measured live in the modal */
  .profiles-editor {
    height: 100%;
    overflow: hidden;
    max-width: 1400px;
    margin: 20px auto 0;
    display: grid;
    position: relative;
  }
  /* (splitview's sash: 4 px, centred on the line, the whole height; above the halves) */
  .split-sash {
    position: absolute;
    top: 0;
    bottom: 0;
    z-index: 1;
    display: flex;
  }
  .sidebar-container {
    padding-left: 20px;
    min-height: 0;
    display: flex;
    flex-direction: column;
  }
  .new-profile-button {
    padding: 0 20px 0 18px;
    display: flex;
    align-items: center;
    height: 40px;
    flex: none;
  }
  .monaco-button-dropdown {
    flex-grow: 1;
    display: flex;
  }
  .monaco-button-dropdown > .monaco-button:first-child {
    flex: 1;
    border-radius: var(--radius-s) 0 0 var(--radius-s);
  }
  .monaco-dropdown-button {
    display: flex;
    align-items: center;
    padding: 0 4px;
    border-radius: 0 var(--radius-s) var(--radius-s) 0;
  }
  /* (button.css: the line between the two halves, 4 px short of each edge, on the button's colour) */
  .monaco-button-dropdown-separator {
    padding: 4px 0;
    background: var(--button-bg);
    cursor: default;
  }
  .monaco-button-dropdown-separator > div {
    height: 100%;
    width: 1px;
    background: var(--button-separator);
  }
  .monaco-dropdown-button .codicon {
    font-size: 16px;
  }
  .profiles-list {
    margin-top: 15px;
    overflow: auto;
    outline: none;
  }
  .monaco-list-row {
    height: 22px;
    border-radius: var(--radius-s);
    cursor: default;
  }
  .monaco-list-row:hover {
    background: var(--list-hover);
  }
  .monaco-list-row.selected {
    background: var(--list-selected-inactive);
  }
  .profiles-list:focus .monaco-list-row.selected {
    background: var(--list-selected);
    color: var(--list-selected-fg);
    outline: 1px solid var(--focus);
    outline-offset: -1px;
  }
  .profile-list-item {
    padding-left: 20px;
    display: flex;
    align-items: center;
  }
  .profile-list-item > * {
    margin-right: 5px;
  }
  .profile-list-item .codicon {
    font-size: 16px;
  }
  .profile-list-item-label {
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
  }
  .profile-list-item-label.disconnected {
    font-style: italic;
  }
  .profile-list-item-description {
    margin-left: 2px;
    display: flex;
    align-items: center;
    font-size: 0.9em;
    opacity: 0.7;
    white-space: nowrap;
  }
  .contents-container {
    min-width: 0;
    overflow: auto;
    position: relative;
  }
  /* (the split view's separator: from 55 px down, splitview's separator-border) */
  .contents-container::before {
    content: '';
    position: absolute;
    top: 55px;
    bottom: 0;
    left: 0;
    width: 1px;
    background: var(--profiles-sash-border);
  }
  .profile-header {
    margin-left: 27px;
    display: flex;
    height: 40px;
    align-items: center;
  }
  .profile-title-container {
    display: flex;
    align-items: baseline;
    min-width: 0;
  }
  .profile-title {
    font-size: 26px;
    font-weight: 600;
    white-space: nowrap;
    overflow: hidden;
    text-overflow: ellipsis;
    /* (a long path ends in an ellipsis; the room below keeps the descenders VS Code's 18.2 px line lets overflow) */
    padding-bottom: 8px;
    margin-bottom: -8px;
  }
  .profile-built-in-label {
    font-size: 16px;
    font-style: italic;
    margin-left: 10px;
    white-space: nowrap;
  }
  .profile-body {
    margin: 15px 0 0 1px;
    padding-left: 30px; /* (VS Code's rows sit in its profile tree, 30 px in) */
  }
  .profile-row-container {
    padding: 12px 0;
  }
  .profile-label-element {
    font-weight: 600;
    padding-bottom: 5px;
  }
  .profile-description-element {
    opacity: 0.9;
  }
  .profile-description-element.empty {
    margin-top: 8px;
  }
  .usage-bar {
    display: flex;
    height: 8px;
    margin-top: 8px;
    border-radius: var(--radius-s);
    overflow: hidden;
    background: var(--input-bg);
    max-width: 627px;
  }
  .usage-legend {
    display: flex;
    gap: 16px;
    margin-top: 6px;
    font-size: 0.9em;
    opacity: 0.7;
  }
  .usage-legend i {
    display: inline-block;
    width: 8px;
    height: 8px;
    border-radius: 2px;
    margin-right: 5px;
  }
  .mods {
    background: var(--charts-blue);
  }
  .downloads {
    background: var(--charts-purple);
  }
  .other {
    background: var(--charts-lines);
  }
  .free {
    background: var(--input-bg);
  }
  /* (the Folders & Workspaces table: monaco-table th 30 px, td 24 px, 0 5 px padding, the header's background) */
  .storage-table {
    margin-top: 5px;
  }
  .th-row,
  .td-row {
    display: grid;
    grid-template-columns: minmax(0, 1fr) 100px 100px 80px 100px;
  }
  .th-row {
    height: 30px;
    line-height: 30px;
    background: var(--keybinding-table-header-bg);
    font-weight: bold; /* (table.css' .monaco-table-th) */
  }
  .td-row {
    height: 24px;
    line-height: 24px;
    border-radius: var(--radius-s);
    cursor: default;
  }
  .td-row:hover:not(.selected) {
    background: var(--list-hover);
  }
  .td-row.selected {
    background: var(--list-selected-inactive);
  }
  .th-row > span,
  .td-row > span {
    padding: 0 5px;
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
  }
  .profile-button-container {
    margin-top: 10px;
    display: flex;
    align-items: center;
  }
  .profile-button-container .monaco-button {
    margin-right: 10px;
  }
  .row-description {
    margin-left: 10px;
    font-size: 0.9em;
    opacity: 0.7;
  }
</style>
