<script lang="ts">
  /*
   * A mod's window (#54): over the workbench as the Settings are (Modal.svelte), laid out as VS Code's extension page
   * (ModPage.svelte has the same header and tabs in the side bar; their shared look is app.css's `.mod-page`). Files:
   * the mod's files as a tree, with an eye on each that hides it from the game. Text Files: those in VS Code's editor
   * (TextFiles.svelte). Conflicts: the files it shares with
   * other enabled mods. Nexus Mods: its page there (NexusTab.svelte). Notes: the user's own.
   * In the Mod view beside the tabs (`card`, #101) it is narrow, its header as ModPage's, with the mod's place in the list;
   * its conflicts are by mod, and a text file opens in an editor tab.
   * Game Output (no `mod`) has the same window without notes: its files can become a mod, go into one or be deleted.
   */
  import LoadState from './LoadState.svelte';
  import { takesDrops, type DropPlace } from '#lib/drag.svelte.ts';
  import { valueOf, type Loaded } from '#lib/loaded.ts';
  import NotesEditor from './NotesEditor.svelte';
  import TextFiles from './TextFiles.svelte';
  import PageTabs from './PageTabs.svelte';
  import { tick, untrack, type Snippet } from 'svelte';
  import Tree from './Tree.svelte';
  import { fadeIn } from '#lib/dom.ts';
  import { hover } from '#lib/hover.ts';
  import { scrollbar } from '#lib/scrollbar.ts';
  import RenameBox from './RenameBox.svelte';
  import { contextmenu, isBlank } from '#lib/contextmenu.svelte.ts';
  import { nameProblem, type NameProblem } from '#lib/format.ts';
  import type { Made, Naming } from '#lib/workbench/modwindow.svelte.ts';
  import { isTextFile } from '#lib/textfiles.ts';
  import {
    baseName,
    fileRows,
    folderOf,
    ownConflictRows,
    pathIn,
    shownPath,
    type ConflictRow,
    type FileRow,
    type TreeLanding,
  } from '#lib/tree.ts';
  import type { Entry, FileView, MenuEntry, ModConflicts, ModWindowTab, NexusPage, TextView } from '#lib/types.ts';

  let {
    mod,
    page,
    pageUrl,
    files: read,
    conflicts,
    conflictsRead,
    running,
    tab = $bindable(),
    textFile = $bindable(),
    unsaved = $bindable(),
    readText,
    readTextAgain,
    writeText,
    actions,
    manage,
    onlink,
    onhide,
    onnotes,
    fileMenu,
    fileKey,
    canMove,
    onmovefiles,
    onaddfiles,
    blankMenu,
    naming,
    typed = $bindable(),
    nameWrong,
    onnamed,
    isCut,
    movedTo,
    conflictMenu,
    onreveal,
    nexus,
    card,
    taken = [],
    onrename,
    ontext,
  }: {
    /** The mod; null: Game Output. */
    mod: Entry | null;
    page?: NexusPage;
    /** Its page's address, if it has one. */
    pageUrl: string | null;
    /** Its files. */
    files: Loaded<FileView[]>;
    /** Its conflicts, if it has any. */
    conflicts?: ModConflicts;
    /** How the reading of the conflicts stands: until they are there, none isn't said. */
    conflictsRead: Loaded<unknown>;
    /** The game runs: nothing about the files can change. */
    running: boolean;
    tab: ModWindowTab;
    /** The Nexus Mods tab (NexusTab.svelte), for a mod that has a page there. */
    nexus?: Snippet;
    /** It is the Mod view: what stands under the header's buttons, and what the Conflicts tab shows when there are any. */
    card?: { place: Snippet; conflicts: Snippet };
    /** Its new name, typed in the title (`renameTitle`), and the names it can't have. */
    onrename?: (name: string) => void;
    taken?: string[];
    /** Opens a text file. */
    ontext: (path: string) => void;
    /** The text file open in the editor, by its path in the mod. */
    textFile: string | null;
    /** The text files with changes that aren't saved. */
    unsaved: string[];
    readText: (path: string) => Promise<TextView>;
    /** Reads one once more, for Revert File; null: it couldn't be (the user knows why). */
    readTextAgain: (path: string) => Promise<TextView | null>;
    writeText: (path: string, text: string, view: TextView) => Promise<string | null>;
    /** The header's buttons (`prominent`: the one in the button colours). */
    actions: { label: string; prominent?: boolean; disabled?: boolean; why?: string; run: () => void }[];
    /** The Manage gear was clicked (its menu opens under it, right-aligned). */
    manage?: (at: { x: number; y: number; keyboard: boolean }) => void;
    /** A web address: the mod's page, or a link in the notes. */
    onlink: (url: string) => void;
    /** A file or folder's eye. */
    onhide: (file: FileView) => void;
    /** The notes changed (a moment after the last key, or on leaving them). */
    onnotes: (notes: string) => Promise<boolean>;
    /** The menu and the keys of a file, and the menu of the space around them; `show`: where what it made is. */
    fileMenu: (row: FileRow, selected: FileRow[], show?: (made: Made | null) => void) => MenuEntry[];
    fileKey: (e: KeyboardEvent, row: FileRow, selected: FileRow[], show: (made: Made | null) => void) => boolean;
    /** Whether dragged files can go into a folder ('': the top), and the move; the path to show then. */
    canMove: (files: FileView[], into: string) => boolean;
    onmovefiles: (files: FileView[], into: string) => Promise<Made | null>;
    /** Files dropped from Windows into a folder; the path to show then. */
    onaddfiles: (paths: string[], into: string) => Promise<Made | null>;
    blankMenu: (show: (made: Made | null) => void) => MenuEntry[];
    /** The name being typed among the files, what is typed, what is wrong with it, and its end (the path to show). */
    naming: Naming | null;
    typed: string;
    nameWrong: NameProblem;
    onnamed: (keep: boolean) => Promise<string | null>;
    /** Whether a file is cut. */
    isCut: (path: string) => boolean;
    /** Where a file that isn't there any more is now (null: deleted). */
    movedTo: (path: string) => string | null;
    conflictMenu: (row: ConflictRow) => MenuEntry[] | null;
    /** Shift+Alt+R on a file, or Enter or a double click on one that isn't text: in File Explorer. */
    onreveal: (row: FileRow | ConflictRow) => void;
  } = $props();

  const files = $derived(valueOf(read));

  let foldedFiles = $state<Record<string, boolean>>({});
  let foldedConflicts = $state<Record<string, boolean>>({});
  let pictureFailed = $state(false);
  let textFiles = $state<{ saveAll: () => Promise<boolean> }>();
  /** The text editor was opened: it stays, with what was typed, while another tab shows. */
  let edits = $state(false);
  let notesEditor = $state<{ save: () => Promise<boolean>; drop: () => void }>();
  /** The same for the notes. */
  let noted = $state(false);
  /** The user picked a tab (as a mod comes into the Mod view, the keyboard stays where it is). */
  let picked = $state(untrack(() => !card));
  $effect(() => {
    if (tab === 'text') edits = true;
    if (tab === 'notes') noted = true;
  });
  /** Saves every changed text file; whether all are. */
  export const saveAll = async (): Promise<boolean> => (await textFiles?.saveAll()) ?? true;
  /** Saves the notes; whether they are. */
  export const saveNotes = async (): Promise<boolean> => (await notesEditor?.save()) ?? true;
  export const dropNotes = () => notesEditor?.drop();

  const over = $derived(
    new Map(mod ? [] : conflicts?.wins.filter((c) => !c.inside).map((c) => [c.path.toLowerCase(), c.mods])),
  );
  /** The row of a name being typed for what isn't there yet. */
  const NEW = '\u0000';
  const tree = $derived.by(() => {
    if (!files) return files;
    const rows = fileRows(files, foldedFiles, !!mod && !running, over).map((r) =>
      isCut(r.file.path) ? { ...r, dim: true } : r,
    );
    if (!naming || naming.path !== null) return rows;
    const { parent, kind } = naming;
    const at = rows.findIndex((r) => r.file.path === parent);
    const file: FileView = { path: pathIn(parent, NEW), dir: kind === 'folder', hidden: false, size: 0 };
    const depth = at < 0 ? 0 : rows[at].depth + 1;
    // (where the Explorer sorts one without a name yet: a folder first, a file after the folders)
    const end = rows.findIndex((r, i) => i > at && (r.depth < depth || (r.depth === depth && !r.file.dir)));
    const place = kind === 'folder' ? at + 1 : end < 0 ? rows.length : end;
    const icon = kind === 'file' ? 'file' : undefined;
    return rows.toSpliced(place, 0, { key: NEW, depth, label: '', icon, foldable: false, file });
  });
  const named = $derived(naming && (naming.path === null ? NEW : tree?.find((r) => r.file.path === naming.path)?.key));
  $effect(() => {
    // (a folder something new is typed in is open)
    const parent = naming && shownPath(naming.parent);
    if (parent && untrack(() => foldedFiles[parent])) foldedFiles = { ...foldedFiles, [parent]: false };
  });
  let fileTree = $state<{ focus: (key?: string) => void }>();
  /** What was made, renamed or pasted: selected once the files are read again. */
  let landing = $state.raw<Made | null>(null);
  function show(made: Made | null) {
    fileTree?.focus();
    landing = made;
  }
  $effect(() => {
    if (landing === null || !files) return;
    const now = files.map((f) => shownPath(f.path));
    const looked = typeof landing === 'string' ? landing.toLowerCase() : null;
    const made = typeof landing === 'string' ? now.find((p) => p.toLowerCase() === looked) : landing(now);
    const path = made?.toLowerCase();
    if (!made) return;
    untrack(() => {
      const open = { ...foldedFiles };
      for (let at = folderOf(made); at; at = folderOf(at)) open[at] = false;
      foldedFiles = open;
      landing = null;
    });
    void tick().then(() => {
      const row = tree?.find((r) => r.key.toLowerCase() === path);
      if (row) fileTree?.focus(row.key);
    });
  });
  /** The folder a drag with the pointer over a row goes into: that folder, or the one the file is in; beside the rows,
   *  the top (explorerViewer.ts, TreeDragOverBubble.Up). */
  const folderAt = (over: FileRow | null) => (!over ? '' : over.file.dir ? over.file.path : folderOf(over.file.path));
  const rowAt = (path: string) => tree?.find((r) => r.file.path === path)?.key ?? '';
  function land(_: FileRow, over: FileRow | null, __: boolean, all: FileRow[]): TreeLanding | null {
    const into = folderAt(over);
    if (!canMove(filesOf(all), into)) return null;
    return { key: rowAt(into), edge: 'into' };
  }
  async function put(_: FileRow, { key }: TreeLanding, all: FileRow[]) {
    const into = tree?.find((r) => r.key === key)?.file.path ?? '';
    show(await onmovefiles(filesOf(all), into));
  }
  const saysInto = (into: string) => `Copy into '${into ? baseName(shownPath(into)) : mod?.name}'`;
  const dropFiles = {
    into: (over: FileRow | null) => ({ key: rowAt(folderAt(over)), says: saysInto(folderAt(over)) }),
    put: (paths: string[], key: string) => add(paths, tree?.find((r) => r.key === key)?.file.path ?? ''),
  };
  const add = (paths: string[], into: string) => void onaddfiles(paths, into).then(show);
  /** Around the files (and where there are none yet): files from Windows go to the top. */
  const takesFiles: DropPlace = {
    over(dragged) {
      if (!mod || tab !== 'files' || !files || dragged.kind !== 'mods' || !dragged.files) return null;
      return running ? { accept: false, says: 'The game is running' } : { accept: true, says: saysInto('') };
    },
    drop: (dragged) => dragged.kind === 'mods' && dragged.files && add(dragged.files, ''),
  };
  const filesOf = (all: FileRow[]) => all.map((r) => r.file);

  const count = $derived(files?.filter((f) => !f.dir).length ?? 0);
  const shared = $derived(conflicts ? ownConflictRows(conflicts, foldedConflicts) : []);
  const FILES: [ModWindowTab, string] = ['files', 'Files'];
  const CONFLICTS: [ModWindowTab, string] = ['conflicts', 'Conflicts'];
  const tabs: [ModWindowTab, string][] = $derived([
    FILES,
    ...(mod && !card ? [['text', 'Text Files'] as [ModWindowTab, string]] : []),
    CONFLICTS,
    ...(nexus ? [['nexus', 'Nexus Mods'] as [ModWindowTab, string]] : []),
    ...(mod ? [['notes', 'Notes'] as [ModWindowTab, string]] : []),
  ]);
  /** The next tab, or the one before, going round (Ctrl+PageDown, Ctrl+PageUp). */
  export function openNext(by: -1 | 1) {
    const at = tabs.findIndex(([id]) => id === tab);
    tab = tabs[(at + by + tabs.length) % tabs.length][0];
  }
  const revealKey = (e: KeyboardEvent, row: FileRow | ConflictRow) => {
    if (!(e.shiftKey && e.altKey && !e.ctrlKey && e.key.toLowerCase() === 'r')) return false;
    onreveal(row);
    return true;
  };

  // --- The mod's name typed in the title
  let titled = $state<string | null>(null);
  let gear = $state<HTMLElement>();
  const titleWrong = $derived(titled === null ? null : nameProblem('mod', titled, taken));
  export function renameTitle() {
    titled = mod?.name ?? null;
  }
  function endTitle(keep: boolean, old: string) {
    const name = titled?.trim();
    const good = keep && !!name && !titleWrong && name !== old;
    titled = null;
    // (the keyboard stays in the view, unless it went elsewhere: it is drawn anew for another name)
    void tick().then(() => document.activeElement === document.body && gear?.focus());
    if (good) onrename?.(name);
  }

  const rowKey = (e: KeyboardEvent, row: FileRow, selected: FileRow[]) => {
    return fileKey(e, row, selected, show) || revealKey(e, row);
  };
</script>

{#snippet titleBox(name: string)}
  <div class="title-place">
    <RenameBox
      bind:value={titled!}
      label="Type the new name."
      problem={titleWrong}
      onend={(keep) => endTitle(keep, name)}
    />
  </div>
{/snippet}

{#snippet nameBox()}
  <RenameBox
    bind:value={typed}
    label={naming?.kind === 'rename' ? 'Type the new name.' : `Type ${naming?.kind} name.`}
    problem={nameWrong}
    file={naming?.kind === 'rename' && !files?.find((f) => f.path === naming.path)?.dir}
    onend={(keep) => void onnamed(keep).then(show)}
  />
{/snippet}

<div class={['mod-page window', { card }]}>
  <header>
    {#if page?.pictureUrl && !pictureFailed}
      <img
        class="picture"
        src={page.pictureUrl}
        alt=""
        {@attach fadeIn(page.pictureUrl)}
        onerror={() => (pictureFailed = true)}
      />
    {/if}
    <div class="about">
      {#if titled !== null && mod}
        {@render titleBox(mod.name)}
      {:else}
        <h1>{mod?.name ?? 'Game Output'}</h1>
      {/if}
      <div class="subtitle">
        {#if mod}
          {#if mod.author ?? page?.author}<span class="subtitle-entry">{mod.author ?? page?.author}</span>{/if}
          {#if page?.endorsements != null}
            <span class="subtitle-entry" {@attach hover({ text: 'Endorsements' })}>
              <span class="codicon codicon-thumbsup"></span>{page.endorsements.toLocaleString()}
            </span>
          {/if}
          {#if pageUrl}
            <button class="subtitle-entry link" onclick={() => pageUrl && onlink(pageUrl)}>Nexus Mods</button>
          {/if}
          {#if mod.version}<span class="subtitle-entry">Version {mod.version}</span>{/if}
        {:else}
          <span class="subtitle-entry">What the game and its mods wrote while playing</span>
          {#if files}<span class="subtitle-entry">{count} {count === 1 ? 'file' : 'files'}</span>{/if}
        {/if}
      </div>
      <div class="actions">
        <!-- (by place, not by label: Disable turning into Enable keeps the focus) -->
        {#each actions as a}
          <button
            class={['label', { prominent: a.prominent }]}
            disabled={a.disabled}
            {@attach hover({ text: a.why ?? '' })}
            onclick={a.run}
          >
            {a.label}
          </button>
        {/each}
        {#if manage}
          <button
            class="icon-button"
            bind:this={gear}
            aria-label="Manage"
            {@attach hover({ text: 'Manage' })}
            onclick={(e) => {
              const r = e.currentTarget.getBoundingClientRect();
              manage({ x: r.right, y: r.bottom, keyboard: e.detail === 0 });
            }}
          >
            <span class="codicon codicon-gear"></span>
          </button>
        {/if}
      </div>
      {@render card?.place()}
    </div>
  </header>
  <PageTabs {tabs} bind:value={() => tab, (to) => ((picked = true), (tab = to))} label={mod ? 'Mod' : 'Game Output'} />
  {#if edits && files}
    <TextFiles
      bind:this={textFiles}
      {files}
      bind:file={textFile}
      bind:unsaved
      active={tab === 'text'}
      {running}
      read={readText}
      readAgain={readTextAgain}
      write={writeText}
      {onlink}
      {movedTo}
      {fileMenu}
    />
  {/if}
  {#if tab === 'nexus'}{@render nexus?.()}{/if}
  <div
    class={['content', { notes: tab === 'notes' }]}
    hidden={tab === 'text' || tab === 'nexus'}
    {@attach scrollbar()}
    {@attach takesDrops(takesFiles)}
    {@attach contextmenu((target) => (tab === 'files' && isBlank(target) ? blankMenu(show) : null))}
  >
    {#if noted && mod}
      <div class="kept" hidden={tab !== 'notes'}>
        <NotesEditor
          bind:this={notesEditor}
          notes={mod.notes ?? ''}
          active={tab === 'notes'}
          focuses={picked}
          leaves={!!card}
          onsave={onnotes}
          {onlink}
        />
      </div>
    {/if}
    {#if tab === 'notes'}
      <!-- (kept, above) -->
    {:else if tab === 'conflicts'}
      {#if mod?.enabled !== false}
        <LoadState of={conflictsRead} what="the conflicts" />
      {/if}
      {#if card && conflicts}
        {@render card.conflicts()}
      {:else if shared.length}
        <Tree
          rows={shared}
          folded={foldedConflicts}
          onfold={(next) => (foldedConflicts = next)}
          label="Conflicts"
          menu={(row) => conflictMenu(row)}
          onopen={(row) => row.path && onreveal(row)}
          onkey={revealKey}
        />
      {:else if conflictsRead.state !== 'there' && mod?.enabled !== false}
        <!-- (said above) -->
      {:else}
        <p class="message">
          {mod && !mod.enabled
            ? 'This mod is off in this profile: turn it on to see which files it shares with other mods.'
            : mod
              ? conflictsRead.state === 'there' && conflictsRead.missing
                ? 'No other enabled mod has any of its other files.'
                : 'No other enabled mod has any of its files.'
              : 'No enabled mod has any of these files.'}
        </p>
      {/if}
    {:else if !tree}
      <LoadState of={read} what="the files" />
    {:else if tree.length}
      <Tree
        bind:this={fileTree}
        rows={tree}
        folded={foldedFiles}
        onfold={(next) => (foldedFiles = next)}
        label="Files"
        first={!card}
        multiple
        menu={(row, selected) => (row.key === NEW ? null : fileMenu(row, selected, show))}
        onopen={(row) => {
          if (row.foldable) return;
          if (mod && isTextFile(shownPath(row.file.path))) ontext(row.file.path);
          else onreveal(row);
        }}
        onkey={rowKey}
        drop={mod && !running ? { moves: (row) => row.key !== NEW, land, put } : undefined}
        dropFiles={mod && !running ? dropFiles : undefined}
        edit={named ? { key: named, box: nameBox } : null}
        onaction={(row) => onhide(row.file)}
      />
    {:else}
      <p class="message">
        {mod
          ? 'This mod is empty. Drop files here, or let a tool write into it: Choose Output Mod... in the Tools view.'
          : 'Game Output is empty.'}
      </p>
    {/if}
  </div>
</div>

<style>
  .window {
    height: 100%;
    display: flex;
    flex-direction: column;
  }
  header {
    flex-shrink: 0;
    display: flex;
    gap: 20px;
    padding: 20px 20px 14px;
    font-size: 14px;
  }
  .picture {
    flex-shrink: 0;
    width: 176px;
    height: 99px;
    object-fit: cover;
    border-radius: var(--radius-s);
  }
  .about {
    min-width: 0;
    user-select: text;
  }
  .content {
    flex: 1;
    min-height: 0;
    display: flex;
    flex-direction: column;
    padding: 8px 12px 0;
  }
  .kept {
    display: contents;
  }
  .kept[hidden],
  .content[hidden] {
    display: none;
  }
  .content.notes {
    padding: 12px 20px 20px;
  }
  /* (the Mod view, narrow: the picture across the top, as ModPage's; in a low window all of it scrolls) */
  .card {
    overflow: hidden auto;
  }
  .card header {
    flex-direction: column;
    gap: 12px;
    padding: 12px 20px;
  }
  .card .picture {
    width: 100%;
    max-width: 480px;
    height: 104px;
  }
  .card .about {
    width: 100%;
  }
  .card h1 {
    font-size: 20px;
    line-height: 26px;
    white-space: normal;
    overflow-wrap: anywhere;
  }
  /* (typed where the title stands, in its size) */
  .title-place {
    display: flex;
  }
  .title-place > :global(.rename > input) {
    height: 26px;
    padding: 0 4px;
    font-size: 16px;
  }
  .title-place > :global(.rename > .rename-message) {
    top: 26px;
  }
  .card .content {
    flex-basis: auto;
    min-height: 200px;
    height: 0;
  }
  .message {
    margin: 4px 8px;
    color: var(--fg-description);
  }
</style>
