<script lang="ts">
  /*
   * The Storage page (#39), in the modal as VS Code's Profiles editor is (userDataProfilesEditor.ts / .css, measured
   * live): the libraries on the left under the "Add a Game..." split button (its arrow: the other ways to add), the
   * selected library on the right: its folder as the title (VS Code's profile title, 26 px semibold, the italic label
   * after it: the drive or "Own folder"), then rows (a 600 label, a description) for its drive (a usage bar) and its
   * games (a table as the profile's Folders & Workspaces one: 30 px header, 24 px rows). Sizes come per game after
   * the page shows (`sizes`; undefined: still counting). Everything acted on also has its right-click menu.
   */
  import { drag, takesDrops, type DropPlace } from '#lib/drag.svelte.ts';
  import { hover } from '#lib/hover.ts';
  import { keepsFocus, takesFocus } from '#lib/focus.ts';
  import { contextMenu, contextmenu } from '#lib/contextmenu.svelte.ts';
  import { reveal } from '#lib/dom.ts';
  import { bytes, fullTime, shortTime } from '#lib/format.ts';
  import { ListState } from '#lib/list.svelte.ts';
  import LoadState from './LoadState.svelte';
  import type { Loaded } from '#lib/loaded.ts';
  import Sash from '#lib/components/Sash.svelte';
  import SplitButton from '#lib/components/SplitButton.svelte';
  import { pressOf } from '#lib/keybindings.ts';
  import { untrack } from 'svelte';
  import type { BackupView, GameSizes, LibraryView, MenuEntry, StorageGame } from '#lib/types.ts';

  let {
    read,
    libraries,
    sizes,
    onaddgame,
    addMenu,
    libraryMenu,
    gameMenu,
    running,
    onremove,
    onbackup,
    onmove,
    refuses,
    onopen,
    backups,
    backupMenu,
    onrevealbackups,
    onforgetbackups,
  }: {
    /** How the reading of the libraries stands. */
    read: Loaded<unknown>;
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
    /** The ids of the games running now. */
    running: string[];
    /** "Remove Game from Stroma..." for the game selected. */
    onremove: (game: StorageGame) => void;
    /** "Back Up..." for the games selected. */
    onbackup: (games: StorageGame[]) => void;
    /** "Move to Library..." for the game selected, from this library; `dropped`: it was dragged onto that one. */
    onmove: (game: StorageGame, from: LibraryView, dropped?: LibraryView) => void;
    /** Why a game can't go to another library, if there is a reason. */
    refuses: (game: StorageGame, from: LibraryView, to: LibraryView) => string | undefined;
    /** Enter or a double click on a game: open it. */
    onopen: (game: StorageGame) => void;
    /** The backups made on this PC, the newest first. */
    backups: BackupView[];
    /** The right-click menu of the backups selected. */
    backupMenu: (picked: BackupView[]) => MenuEntry[];
    /** Enter or a double click on a backup: show it in File Explorer. */
    onrevealbackups: (backups: BackupView[]) => void;
    /** Delete on the backups selected: off the list. */
    onforgetbackups: (picked: BackupView[]) => void;
  } = $props();

  let librariesList = $state<HTMLElement>();
  let table = $state<HTMLElement>();
  /** The libraries: the selected one shows on the right, so moving selects (userDataProfilesEditor.ts). */
  const dirs = new ListState({
    keys: () => libraries.map((l) => l.id),
    labels: () => libraries.map((l) => l.dir),
    selectsOnMove: true,
    reveal: (index) => reveal(librariesList, `[data-index="${index}"]`),
  });
  const library = $derived(libraries.find((l) => l.id === dirs.focused) ?? libraries[0]);
  // (the first one shows from the start, so it is the active one)
  $effect(() => {
    const first = libraries[0]?.id;
    if (first !== undefined && dirs.focused === null) untrack(() => dirs.focus(first));
  });

  const gameOf = (id: string | null | undefined) => library?.games.find((g) => g.id === id);
  const open = (id: string) => {
    const game = gameOf(id);
    if (game) onopen(game);
  };
  /** The selected library's games. */
  const games = new ListState({
    keys: () => library?.games.map((g) => g.id) ?? [],
    labels: () => library?.games.map((g) => g.name) ?? [],
    multiple: () => true,
    reveal: (index) => reveal(table, `[data-index="${index}"]`),
    onopen: open,
  });
  const pickedGames = $derived(library?.games.filter((g) => games.selection.has(g.id)) ?? []);
  /** The game selected can be moved or removed: it isn't running. */
  const NONE_PICKED = 'Select a game first';
  /** Why the game selected can't be moved or removed now. */
  const fixed = $derived(
    !pickedGames.length
      ? NONE_PICKED
      : pickedGames.length > 1
        ? 'Select one game only'
        : running.includes(pickedGames[0].id)
          ? `${pickedGames[0].name} is running`
          : '',
  );

  /** The backups of the selected library's games; those of a library that is gone show in every one. */
  const shownBackups = $derived(
    backups.filter((b) => b.library === library?.id || !libraries.some((l) => l.id === b.library)),
  );
  let backupTable = $state<HTMLElement>();
  const kept = new ListState({
    keys: () => shownBackups.map((b) => b.file),
    labels: () => shownBackups.map((b) => b.game),
    multiple: () => true,
    reveal: (index) => reveal(backupTable, `[data-index="${index}"]`),
    onopen: (file) => openBackup(file),
  });
  const pickedBackups = (file: string) => {
    const files = kept.picked(file);
    return shownBackups.filter((b) => files.includes(b.file));
  };
  function openBackup(file: string) {
    const backup = shownBackups.find((b) => b.file === file);
    if (backup && backup.size !== null) onrevealbackups([backup]);
  }
  function backupKeydown(e: KeyboardEvent) {
    if (kept.focused !== null && pressOf(e) === 'delete') {
      e.preventDefault();
      onforgetbackups(pickedBackups(kept.focused));
    } else kept.keydown(e);
  }
  function backupTarget(target: Element, keyboard: boolean): MenuEntry[] | null {
    const file =
      keyboard && target === backupTable ? kept.focused : target.closest<HTMLElement>('[data-backup]')?.dataset.backup;
    if (!file) return null;
    kept.aim(file);
    return backupMenu(pickedBackups(file));
  }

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

  function tableKeydown(e: KeyboardEvent) {
    const game = gameOf(games.focused);
    if (game && pressOf(e) === 'delete') {
      e.preventDefault();
      const [one, more] = games.picked(game.id);
      if (!more && !running.includes(one)) onremove(game);
    } else games.keydown(e);
  }

  /** A game dragged onto another library moves there. */
  function pressGame(e: PointerEvent, game: StorageGame) {
    const from = library;
    if (!from) return;
    drag.press(e, () => ({
      dragged: {
        kind: 'game',
        library: from.id,
        move: (to) => onmove(game, from, to),
        refuses: (to) => (running.includes(game.id) ? `${game.name} is running` : refuses(game, from, to)),
      },
      label: game.name,
    }));
  }
  let droppedOn = $state.raw<LibraryView | null>(null);
  const drops: DropPlace = {
    scrolls: 'y',
    leave: () => (droppedOn = null),
    over(dragged, { element }) {
      droppedOn = null;
      const id = element.closest<HTMLElement>('[data-library]')?.dataset.library;
      const to = libraries.find((l) => l.id === id);
      if (dragged.kind !== 'game' || !to || to.id === dragged.library) return null;
      const says = dragged.refuses(to);
      if (says) return { accept: false, says };
      droppedOn = to;
      return { accept: true, says: `to ${to.dir}` };
    },
    drop: (dragged) => dragged.kind === 'game' && droppedOn && dragged.move(droppedOn),
  };

  function gameTarget(target: Element, keyboard: boolean): MenuEntry[] | null {
    const id = keyboard && target === table ? games.focused : target.closest<HTMLElement>('[data-game]')?.dataset.game;
    if (!id || !library) return null;
    games.aim(id);
    return [
      { label: 'Open', keybinding: 'Enter', disabled: pickedGames.length > 1, run: () => open(id) },
      'separator',
      ...gameMenu(library, pickedGames),
    ];
  }
  function libraryTarget(target: Element, keyboard: boolean): MenuEntry[] | null {
    const id =
      keyboard && target === librariesList
        ? dirs.focused
        : target.closest<HTMLElement>('[data-library]')?.dataset.library;
    const l = libraries.find((x) => x.id === id);
    if (!l) return null;
    dirs.focus(l.id);
    return libraryMenu(l);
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
    <LoadState of={read} what="the libraries" />
    <div class="new-profile-button">
      <SplitButton
        label="Add a Game..."
        wide
        onclick={onaddgame}
        onmore={(button, keyboard) => {
          const r = button.getBoundingClientRect();
          contextMenu.show(addMenu(), r.left, r.bottom, keyboard);
        }}
      />
    </div>
    <div
      class="profiles-list"
      role="listbox"
      aria-label="Libraries"
      tabindex="0"
      aria-activedescendant={dirs.focused === null ? undefined : `library-${dirs.focused}`}
      bind:this={librariesList}
      onkeydown={(e) => dirs.keydown(e)}
      {@attach takesDrops(drops)}
      {@attach takesFocus()}
      {@attach keepsFocus()}
      {@attach contextmenu(libraryTarget)}
    >
      {#each libraries as l, i (l.id)}
        <!-- svelte-ignore a11y_click_events_have_key_events (the list takes the keys) -->
        <div
          id="library-{l.id}"
          class={[
            'monaco-list-row profile-list-item',
            { selected: l.id === library?.id, 'drop-target': droppedOn?.id === l.id },
          ]}
          role="option"
          tabindex="-1"
          aria-label="{l.dir}, {l.connected ? gameCount(l.games.length) : 'not connected'}"
          aria-selected={l.id === library?.id}
          data-library={l.id}
          data-index={i}
          onclick={() => dirs.focus(l.id)}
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
              <div
                class={['storage-table list-rows', { 'element-focused': games.focused !== null }]}
                role="grid"
                aria-label="Games"
                aria-multiselectable="true"
                aria-activedescendant={games.focused === null ? undefined : `storage-game-${games.focused}`}
                tabindex="0"
                bind:this={table}
                onkeydown={tableKeydown}
                {@attach keepsFocus()}
                {@attach contextmenu(gameTarget)}
              >
                <div class="th-row" role="row">
                  <span role="columnheader">Game</span><span role="columnheader">Mods</span><span role="columnheader">
                    Downloads
                  </span><span role="columnheader">Profiles</span><span role="columnheader">Total</span>
                </div>
                {#each library.games as g, i (g.id)}
                  {const s = $derived(sizes[g.id])}
                  <!-- svelte-ignore a11y_click_events_have_key_events (the table takes the keys) -->
                  <div
                    id="storage-game-{g.id}"
                    class={[
                      'td-row list-row',
                      { selected: games.selection.has(g.id), focused: g.id === games.focused },
                    ]}
                    role="row"
                    tabindex="-1"
                    aria-selected={games.selection.has(g.id)}
                    data-game={g.id}
                    data-index={i}
                    onpointerdown={(e) => pressGame(e, g)}
                    onclick={(e) => games.click(e, g.id)}
                    ondblclick={() => onopen(g)}
                  >
                    <span role="gridcell">
                      {g.name}<span class="row-description">{g.mods} {g.mods === 1 ? 'mod' : 'mods'}</span>
                    </span>
                    <span
                      role="gridcell"
                      {@attach hover({
                        text: s?.shared
                          ? `${bytes(s.shared)} of it are the same files as another mod manager's (Try Out): deleting them here frees nothing`
                          : '',
                      })}
                    >
                      {s ? bytes(s.mods) : '…'}{s?.shared ? ' (shared)' : ''}
                    </span>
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
                  disabled={!pickedGames.length}
                  {@attach hover({ text: pickedGames.length ? '' : NONE_PICKED })}
                  onclick={() => onbackup(pickedGames)}
                >
                  Back Up...
                </button>
                <button
                  class="monaco-button secondary"
                  disabled={!!fixed}
                  {@attach hover({ text: fixed })}
                  onclick={() => onmove(pickedGames[0], library)}
                >
                  Move to Library...
                </button>
                <button
                  class="monaco-button secondary"
                  disabled={!!fixed}
                  {@attach hover({ text: fixed })}
                  onclick={() => onremove(pickedGames[0])}
                >
                  Remove Game from Stroma...
                </button>
              </div>
            {:else}
              <div class="profile-description-element empty">No games in this library yet.</div>
            {/if}
          </div>
        {/if}
        {#if shownBackups.length}
          <div class="profile-row-container">
            <div class="profile-label-element">Backups</div>
            <div class="profile-description-element">
              The .zip files made with Back Up... on this PC. Import brings a game back from one.
            </div>
            <div
              class={['storage-table backups list-rows', { 'element-focused': kept.focused !== null }]}
              role="grid"
              aria-label="Backups"
              aria-multiselectable="true"
              aria-activedescendant={kept.focused === null
                ? undefined
                : `backup-${shownBackups.findIndex((b) => b.file === kept.focused)}`}
              tabindex="0"
              bind:this={backupTable}
              onkeydown={backupKeydown}
              {@attach keepsFocus()}
              {@attach contextmenu(backupTarget)}
            >
              <div class="th-row" role="row">
                <span role="columnheader">Game</span><span role="columnheader">Made</span><span role="columnheader">
                  Size
                </span>
              </div>
              {#each shownBackups as b, i (b.file)}
                <!-- svelte-ignore a11y_click_events_have_key_events (the table takes the keys) -->
                <div
                  id="backup-{i}"
                  class={[
                    'td-row list-row',
                    { selected: kept.selection.has(b.file), focused: b.file === kept.focused },
                  ]}
                  role="row"
                  tabindex="-1"
                  aria-selected={kept.selection.has(b.file)}
                  data-backup={b.file}
                  data-index={i}
                  onclick={(e) => kept.click(e, b.file)}
                  ondblclick={() => openBackup(b.file)}
                >
                  <span role="gridcell" {@attach hover({ text: b.file })}>
                    {b.game}<span class="row-description">{b.file}</span>
                  </span>
                  <span role="gridcell" {@attach hover({ text: fullTime(b.made) })}>{shortTime(b.made)}</span>
                  <span role="gridcell">{b.size === null ? 'Not found' : bytes(b.size)}</span>
                </div>
              {/each}
            </div>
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
  .backups .th-row,
  .backups .td-row {
    grid-template-columns: minmax(0, 1fr) 140px 100px;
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
