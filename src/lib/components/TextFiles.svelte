<script lang="ts">
  /*
   * The mod window's Text Files tab (#54): a mod's text files on the left, VS Code's editor (editor/monaco.ts) with the
   * open one on the right, where it is above it. What was typed stays with its file until it is saved (Ctrl+S) or the
   * window closes, which asks (Workbench). While the editor's find box searches, the list counts each file's matches.
   * The editor opens the copy the game uses: Game Output's when there is one, and says so.
   */
  import { onDestroy, onMount, untrack } from 'svelte';
  import { SvelteMap } from 'svelte/reactivity';
  import type { editor } from 'monaco-editor/editor/editor.api.js';
  import Breadcrumbs from './Breadcrumbs.svelte';
  import Tree from './Tree.svelte';
  import { contextmenu } from '$lib/contextmenu.svelte';
  import { ranges, type Matcher } from '$lib/find';
  import { isTextFile } from '$lib/textfiles';
  import { shownPath, type FileRow } from '$lib/tree';
  import type { FileView, MenuEntry, TextView } from '$lib/types';

  let {
    files,
    file = $bindable(),
    unsaved = $bindable(),
    active,
    running,
    read,
    write,
    onlink,
    fileMenu,
  }: {
    /** The mod's files. */
    files: FileView[];
    /** The open one's path. */
    file: string | null;
    /** The files with changes that aren't saved. */
    unsaved: string[];
    /** The tab shows. */
    active: boolean;
    /** The game runs: the files can only be read. */
    running: boolean;
    /** Reads a file; fails with the reason to show. */
    read: (path: string) => Promise<TextView>;
    /** Saves a file: its new stamp; null when it wasn't saved (the user knows why). */
    write: (path: string, text: string, view: TextView) => Promise<string | null>;
    onlink: (url: string) => void;
    fileMenu: (row: FileRow, selected: FileRow[]) => MenuEntry[];
  } = $props();

  /** A file opened in the editor. */
  class Doc {
    view: TextView = $state.raw()!;
    dirty = $state(false);
    /** Where its cursor and scrolling were. */
    place: editor.ICodeEditorViewState | null = null;
    readonly model: editor.ITextModel;
    private saved: number;
    constructor(model: editor.ITextModel, view: TextView) {
      this.model = model;
      this.view = view;
      this.saved = model.getAlternativeVersionId();
      // (undoing back to what was saved makes it unchanged again)
      model.onDidChangeContent(() => (this.dirty = model.getAlternativeVersionId() !== this.saved));
    }
    /** The file on the disk is `view`, the text as it was at `version`. */
    keep(view: TextView, version = this.model.getAlternativeVersionId()) {
      this.view = view;
      this.saved = version;
      this.dirty = this.model.getAlternativeVersionId() !== version;
    }
  }

  let lib: typeof import('$lib/editor/monaco') | undefined;
  let editorBox: HTMLDivElement;
  let tree = $state<{ show: (key: string) => void }>();
  let ed = $state.raw<editor.IStandaloneCodeEditor>();
  const docs = new SvelteMap<string, Doc>();
  let shown: Doc | undefined;
  let failed = $state('');
  let opened = 0;
  let gone = false;
  const cleanup: (() => void)[] = [];

  const texts = $derived(files.filter((f) => !f.dir && isTextFile(shownPath(f.path))));
  const open = $derived(file === null ? undefined : docs.get(file));
  const crumbs = $derived(
    file === null
      ? []
      : shownPath(file)
          .split('\\')
          .map((label) => ({ label })),
  );

  // --- The editor
  onMount(async () => {
    try {
      lib = await import('$lib/editor/monaco');
    } catch (e) {
      failed = `The editor couldn't be loaded: ${e}`;
      return;
    }
    if (gone) return;
    const made = lib.monaco.editor.create(editorBox, {
      model: null,
      automaticLayout: true,
      contextmenu: false, // (Stroma's own menu)
      fixedOverflowWidgets: true,
      fontFamily: getComputedStyle(document.documentElement).getPropertyValue('--font-editor'),
      fontSize: 14,
      minimap: { enabled: false },
      readOnlyMessage: { value: 'The file can be changed again once the game is closed.' },
      unicodeHighlight: { ambiguousCharacters: false }, // (mods in other scripts)
      unusualLineTerminators: 'off',
    });
    const opener = lib.monaco.editor.registerLinkOpener({
      open: (uri) => {
        onlink(uri.toString(true));
        return true;
      },
    });
    cleanup.push(
      lib.followTheme(),
      () => opener.dispose(),
      () => made.dispose(),
    );
    lib.onFind(made, (next) => (query = next));
    // (a right-click puts the cursor there, but on selected text: contextmenu.ts)
    made.onContextMenu(({ target }) => {
      made.focus();
      const { position } = target;
      if (position && !made.getSelections()?.some((s) => s.containsPosition(position))) made.setPosition(position);
    });
    ed = made;
  });
  onDestroy(() => {
    gone = true;
    for (const stop of cleanup) stop();
    for (const doc of docs.values()) doc.model.dispose();
  });

  $effect(() => ed?.updateOptions({ readOnly: running }));
  $effect(() => {
    if (active) ed?.focus();
  });
  $effect(() => {
    if (!file && texts.length) file = texts[0].path;
  });
  $effect(() => {
    const path = file;
    if (ed && path) untrack(() => void show(path));
  });
  $effect(() => {
    unsaved = [...docs].filter(([, doc]) => doc.dirty).map(([path]) => path);
  });

  /** Shows a file in the editor, as it was left when it was open before. */
  async function show(path: string) {
    failed = '';
    tree?.show(path);
    let doc = docs.get(path);
    if (!doc) {
      let view: TextView;
      try {
        view = await read(path);
      } catch (e) {
        if (gone || file !== path) return;
        leave();
        ed?.setModel(null);
        failed = String(e);
        return;
      }
      if (gone) return;
      doc = docs.get(path) ?? make(path, view);
    }
    if (file !== path || shown === doc) return;
    leave();
    shown = doc;
    ed?.setModel(doc.model);
    ed?.restoreViewState(doc.place);
  }
  function make(path: string, view: TextView): Doc {
    const { editor, Uri } = lib!.monaco;
    // (its language comes from its name; the number keeps two of one name apart)
    const uri = Uri.from({ scheme: 'mod', path: `/${opened++}/${shownPath(path).replaceAll('\\', '/')}` });
    const doc = new Doc(editor.createModel(view.text, undefined, uri), view);
    doc.model.onDidChangeContent(() => {
      const at = [...docs].find(([, d]) => d === doc)?.[0];
      if (at && query.kind === 'ok') counts = new Map(counts).set(at, matches(doc.model.getValue(), query.regex));
    });
    docs.set(path, doc);
    return doc;
  }
  /** Another file is about to show: where this one was is kept. */
  function leave() {
    if (shown) shown.place = ed?.saveViewState() ?? null;
    shown = undefined;
  }

  // The mod's files changed: a file hidden or shown has another name, one that changed on the disk is read again (what
  // was typed stays; saving it asks).
  $effect(() => {
    const now = files;
    untrack(() => void follow(now));
  });
  async function follow(now: FileView[]) {
    const there = new Set(now.map((f) => f.path));
    for (const [path, doc] of [...docs]) {
      if (there.has(path)) continue;
      const to = now.find((f) => !f.dir && shownPath(f.path) === shownPath(path))?.path;
      if (!to && doc.dirty) continue;
      docs.delete(path);
      if (file === path) file = to ?? null;
      if (to) docs.set(to, doc);
      else {
        if (shown === doc) {
          shown = undefined;
          ed?.setModel(null);
        }
        doc.model.dispose();
      }
    }
    if (file && !there.has(file) && !docs.has(file)) file = null;
    others.clear();
    void count(query);
    for (const [path, doc] of [...docs]) {
      if (!doc.dirty) await reread(path, doc);
      if (gone || files !== now) return;
    }
  }
  /** Reads an open file again, unless something was typed meanwhile (`always`: what was typed is given up). */
  async function reread(path: string, doc: Doc, always = false) {
    const view = await read(path).catch(() => null);
    if (gone || !view || (doc.dirty && !always) || docs.get(path) !== doc) return;
    if (view.stamp !== doc.view.stamp || always) doc.model.setValue(view.text);
    doc.keep(view);
  }

  // --- Saving
  async function save(path: string): Promise<boolean> {
    const doc = docs.get(path);
    if (!doc?.dirty) return true;
    const version = doc.model.getAlternativeVersionId();
    const stamp = await write(path, doc.model.getValue(), doc.view);
    if (stamp === null) return false;
    if (!gone) doc.keep({ ...doc.view, stamp }, version);
    return true;
  }
  /** Saves every changed file; whether all are. */
  export async function saveAll(): Promise<boolean> {
    for (const path of unsaved) if (!(await save(path))) return false;
    return true;
  }
  const saveEntries = (path: string): MenuEntry[] => {
    const doc = docs.get(path);
    return [
      { label: 'Save', keybinding: 'Ctrl+S', disabled: !doc?.dirty || running, run: () => void save(path) },
      { label: 'Revert File', disabled: !doc?.dirty, run: () => doc && void reread(path, doc, true) },
    ];
  };

  // --- Searching: how often each file has what the find box searches for
  let query = $state.raw<Matcher>({ kind: 'empty' });
  let counts = $state.raw(new Map<string, number>());
  /** The texts of the files not open in the editor, read at the first search. */
  const others = new Map<string, string>();
  let counting = 0;
  /** (^ and $ are a line's start and end, as in the editor) */
  const matches = (text: string, regex: RegExp) => ranges(text, new RegExp(regex.source, `${regex.flags}m`)).length;
  /** Lets what is waiting (typing, drawing) go first. */
  const breathe = () => (globalThis as unknown as { scheduler: { yield(): Promise<void> } }).scheduler.yield();

  $effect(() => {
    const now = query;
    untrack(() => void count(now));
  });
  async function count(query: Matcher) {
    const mine = ++counting;
    const found = new Map<string, number>();
    if (query.kind === 'ok')
      for (const { path } of texts) {
        let text = docs.get(path)?.model.getValue() ?? others.get(path);
        if (text === undefined) {
          text = (await read(path).catch(() => null))?.text ?? '';
          if (gone || mine !== counting) return;
          others.set(path, text);
        }
        found.set(path, matches(text, query.regex));
        await breathe();
        if (gone || mine !== counting) return;
      }
    counts = found;
  }

  // --- The list
  const rows: FileRow[] = $derived(
    texts.map((f) => {
      const path = shownPath(f.path);
      const name = path.lastIndexOf('\\') + 1;
      return {
        key: f.path,
        depth: 0,
        label: path.slice(name),
        description: path.slice(0, Math.max(0, name - 1)),
        icon: 'file',
        badge: counts.get(f.path) || undefined,
        aside: docs.get(f.path)?.dirty ? '●' : undefined,
        title: path,
        dim: f.hidden,
        foldable: false,
        file: f,
      };
    }),
  );

  // --- The right-click menu and the shortcuts
  /** One of the editor's own commands. */
  const command = (label: string, keybinding: string, id: string, changes = false): MenuEntry => ({
    label,
    keybinding,
    disabled: changes && running,
    run: () => {
      ed?.focus();
      ed?.trigger('menu', id, null);
    },
  });
  const editorMenu = (): MenuEntry[] | null =>
    file === null || !open
      ? null
      : [
          command('Cut', 'Ctrl+X', 'editor.action.clipboardCutAction', true),
          command('Copy', 'Ctrl+C', 'editor.action.clipboardCopyAction'),
          command('Paste', 'Ctrl+V', 'editor.action.clipboardPasteAction', true),
          'separator',
          command('Find', 'Ctrl+F', 'actions.find'),
          command('Replace', 'Ctrl+H', 'editor.action.startFindReplaceAction', true),
          command('Change All Occurrences', 'Ctrl+F2', 'editor.action.changeAll', true),
          'separator',
          ...saveEntries(file),
        ];

  function onkeydown(e: KeyboardEvent) {
    if (e.defaultPrevented || !e.ctrlKey || e.altKey || e.shiftKey) return;
    const key = e.key.toLowerCase();
    if (key === 's') {
      if (file) void save(file);
    } else if (key === 'f') {
      ed?.focus();
      ed?.trigger('keyboard', 'actions.find', null);
    } else return;
    e.preventDefault();
  }
</script>

<!-- svelte-ignore a11y_no_static_element_interactions (the tab's shortcuts) -->
<div class="text-files" hidden={!active} {onkeydown}>
  {#if rows.length}
    <div class="list">
      <Tree
        bind:this={tree}
        {rows}
        folded={{}}
        onfold={() => {}}
        label="Text Files"
        menu={(row) => [...saveEntries(row.key), 'separator', ...fileMenu(row, [row])]}
        onpick={(row) => (file = row.key)}
        onopen={(row) => {
          file = row.key;
          ed?.focus();
        }}
      />
    </div>
  {:else}
    <p class="message">This mod has no text files.</p>
  {/if}
  <div class="editor-side" class:empty={!rows.length}>
    <div class="path">
      <Breadcrumbs items={crumbs} />
      {#if open?.dirty}<span class="note">● not saved, Ctrl+S saves</span>{/if}
    </div>
    {#if open?.view.output || running}
      <p class="note line">
        <span class="codicon codicon-info"></span>
        {running
          ? 'The game is running: the file can only be read.'
          : "The game changed this file, so this is its own copy, in Game Output. The mod's stays as it is."}
      </p>
    {/if}
    {#if failed}<p class="message">{failed}</p>{/if}
    <div class="monaco-box" hidden={!!failed} bind:this={editorBox} use:contextmenu={editorMenu}></div>
  </div>
</div>

<style>
  .text-files {
    flex: 1;
    min-height: 0;
    display: flex;
  }
  .list {
    flex: 0 0 220px;
    min-width: 0;
    display: flex;
    flex-direction: column;
    border-right: 1px solid var(--surface-border);
  }
  .editor-side {
    flex: 1;
    min-width: 0;
    display: flex;
    flex-direction: column;
  }
  .path {
    flex-shrink: 0;
    display: flex;
    align-items: center;
    min-height: 22px;
  }
  .note {
    color: var(--fg-description);
    white-space: nowrap;
  }
  .note.line {
    flex-shrink: 0;
    display: flex;
    align-items: center;
    gap: 6px;
    margin: 0;
    padding: 2px 16px 6px;
    white-space: normal;
  }
  .monaco-box {
    flex: 1;
    min-height: 0;
  }
  .message {
    margin: 12px 20px;
    color: var(--fg-description);
  }
  .text-files[hidden],
  .editor-side.empty,
  .monaco-box[hidden] {
    display: none;
  }
</style>
