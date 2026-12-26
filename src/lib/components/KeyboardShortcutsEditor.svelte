<script lang="ts">
  /*
   * VS Code's Keyboard Shortcuts page (contrib/preferences/browser/keybindingsEditor.ts, keybindingsEditor.css,
   * keybindingsEditorModel.ts; measured live in 1.150's modal, 2026-12-12), in the Modal as VS Code shows it.
   *
   * The header: 11 px down, 27 px in, 10 px short of the right; the search box 30 px ("Type to search in
   * keybindings", text 10 px in, 90 px clear of the buttons), with Record Keys (Alt+K: presses become the search, as
   * a quoted key, with VS Code's "Recording Keys" badge; Escape stops), Sort by Precedence (Alt+P) and Clear (Escape
   * with text typed) 4 px down, 14 px from its right end. Then the table: a 30 px header row in
   * keybindingTable.headerBackground, rows 24 px, every other one in keybindingTable.rowsBackground; columns as VS
   * Code's weights (an actions column of 40 px, then Command .3, Keybinding .2, Source .15; its When column has
   * nothing to show in Stroma, which has no when-contexts). The pencil (Change Keybinding, or Add Keybinding for a
   * command without one) shows on the hovered and the selected row.
   *
   * Rows: every shortcut in force, then every command without one (lib/keybindings.ts). The list's keys: Up / Down /
   * Home / End / PageUp / PageDown move, Enter or a double-click changes the key (DefineKeybinding), Delete removes
   * it, Ctrl+C copies the entry as Keybindings.toml writes it, Shift+F10 or a right-click opens the menu (VS Code's,
   * without Change When Expression). Ctrl+K Ctrl+A (Add Keybinding) is a window command (`addToSelected`). Changes go
   * through `onedit` as Keybindings.toml edits, as VS Code's keybinding editing makes them.
   */
  import { isMenuKey } from '#lib/contextmenu.svelte.ts';
  import { finds } from '#lib/finds.ts';
  import { keepsFocus } from '#lib/focus.ts';
  import DefineKeybinding from './DefineKeybinding.svelte';
  import Keybinding from './Keybinding.svelte';
  import Menu from './Menu.svelte';
  import { copyText, reveal } from '#lib/dom.ts';
  import { pieces } from '#lib/find.ts';
  import { hover } from '#lib/hover.ts';
  import {
    addKeybinding,
    changeKeybinding,
    keyLabel,
    pressOf,
    removeKeybinding,
    resetKeybinding,
    searchRows,
    shortcutRows,
    type Binding,
    type KeybindingEdit,
    type ShortcutRow,
    type UserKeybinding,
  } from '#lib/keybindings.ts';
  import { ListState } from '#lib/list.svelte.ts';
  import { scrollbar } from '#lib/scrollbar.ts';
  import type { MenuEntry } from '#lib/types.ts';
  import { onMount, tick } from 'svelte';

  let {
    labels,
    bindings,
    user,
    addKey,
    onedit,
  }: {
    /** Every command: id -> its name (the command palette's). */
    labels: Map<string, string>;
    /** The shortcuts in force. */
    bindings: Binding[];
    /** Keybindings.toml's entries (Reset Keybinding takes a command's "-" entries out). */
    user: UserKeybinding[];
    /** Add Keybinding's shortcut, shown in the menu. */
    addKey?: string;
    /** A change to Keybindings.toml; resolves once it is written (the rows then show it). */
    onedit: (edit: KeybindingEdit) => Promise<void>;
  } = $props();

  let query = $state('');
  let recording = $state(false);
  let byPrecedence = $state(false);
  let searchBox = $state<HTMLInputElement>();
  let table = $state<HTMLDivElement>();
  let body = $state<HTMLDivElement>();
  let editor = $state<HTMLDivElement>();
  /** The presses recorded (Record Keys): one, or a chord's two. */
  let recorded: string[] = [];

  const found = $derived(searchRows(shortcutRows(bindings, labels, byPrecedence), query));
  /** What a row is (it stays active and selected while the rows change around it); a shortcut set twice is two rows. */
  const rowId = (command: string, key: string, source: string) => `${command}|${key}|${source}`;
  const ids = $derived.by(() => {
    const seen = new Map<string, number>();
    return found.map(({ row }) => {
      const id = rowId(row.command, row.key, row.source);
      const n = seen.get(id) ?? 0;
      seen.set(id, n + 1);
      return n ? `${id}|${n}` : id;
    });
  });
  const list = new ListState({
    keys: () => ids,
    labels: () => found.map((f) => f.row.label),
    page: () => Math.max(1, Math.floor((body?.clientHeight ?? 240) / 24) - 1),
    reveal: (index) => reveal(body, `[data-index="${index}"]`),
    onopen: (id) => {
      const f = found[ids.indexOf(id)];
      if (f) define(f.row, !f.row.key);
    },
  });
  /** The active row. */
  const active = $derived(list.focused === null ? -1 : ids.indexOf(list.focused));
  let tableFocused = $state(false);

  onMount(() => searchBox?.focus());

  // --- Search
  function searchKeydown(e: KeyboardEvent) {
    if (e.altKey && !e.ctrlKey && !e.shiftKey && (e.code === 'KeyK' || e.code === 'KeyP')) {
      e.preventDefault();
      if (e.code === 'KeyK') toggleRecording();
      else byPrecedence = !byPrecedence;
      return;
    }
    if (recording) {
      e.preventDefault();
      e.stopPropagation();
      if (e.key === 'Escape') recording = false;
      else if (e.key !== 'Enter') {
        const press = pressOf(e);
        if (!press) return;
        recorded = recorded.length === 1 ? [recorded[0], press] : [press];
        query = `"${recorded.join(' ')}"`;
      }
      return;
    }
    if (e.key === 'Escape' && query) {
      e.preventDefault(); // (the text goes; with none, Escape closes the modal)
      query = '';
    } else if (e.key === 'ArrowDown' && found.length) {
      e.preventDefault();
      table?.focus();
    }
  }

  function toggleRecording() {
    recording = !recording;
    recorded = [];
    searchBox?.focus();
  }

  // --- The table
  function tableKeydown(e: KeyboardEvent) {
    if (e.target !== table) return;
    const row = found[active]?.row;
    const press = pressOf(e);
    if (row && press === 'delete') void remove(row);
    else if (row && press === 'ctrl+c') void copyText(asToml(row));
    else if (row && isMenuKey(e)) openMenu(row, null);
    else if (press === 'up' && active <= 0) searchBox?.focus();
    else return void list.keydown(e);
    e.preventDefault();
  }

  // --- Changes
  let defining = $state<{ row: ShortcutRow; add: boolean; left: number; top: number } | null>(null);

  /** Opens the key box for the row: Change Keybinding, or Add Keybinding (also for a command without a key). Placed
   *  as VS Code's: centred on the page by its 400 x 110 size (keybindingWidgets.ts layout). */
  function define(row: ShortcutRow, add: boolean) {
    const r = editor?.getBoundingClientRect();
    if (!r) return;
    defining = { row, add, left: Math.round((r.width - 400) / 2), top: Math.round((r.height - 110) / 2) };
  }

  async function accept(key: string) {
    const was = defining;
    defining = null;
    table?.focus();
    if (!was || (!was.add && key === was.row.key)) return;
    await onedit(was.add ? addKeybinding(was.row, key) : changeKeybinding(was.row, key));
    await tick();
    list.focus(rowId(was.row.command, key, 'User'), 'alone');
  }

  const remove = (row: ShortcutRow) => row.key && onedit(removeKeybinding(row));
  const reset = (row: ShortcutRow) => row.source === 'User' && onedit(resetKeybinding(row, user));

  /** The other shortcuts on a key (the key box's "existing commands"). */
  const existing = (key: string) =>
    bindings.filter(
      (b) =>
        b.key === key &&
        !(defining && !defining.add && b.command === defining.row.command && b.key === defining.row.key),
    ).length;

  /** Show Same Keybindings: the search for exactly this key. */
  function showSame(key: string) {
    defining = null;
    recording = false;
    query = `"${key}"`;
    searchBox?.focus();
  }

  /** The row as a Keybindings.toml entry (VS Code's Copy gives the keybindings.json entry). */
  const asToml = (row: ShortcutRow) =>
    `[[keybinding]]\nkey = ${JSON.stringify(row.key)}\ncommand = ${JSON.stringify(row.command)}`;

  // --- The menu
  let menu = $state<{ row: ShortcutRow; x: number; y: number; atPointer: boolean } | null>(null);

  function menuEntries(row: ShortcutRow): MenuEntry[] {
    return [
      { label: 'Copy', keybinding: 'Ctrl+C', run: () => copyText(asToml(row)) },
      { label: 'Copy Command ID', run: () => copyText(row.command) },
      { label: 'Copy Command Title', run: () => copyText(row.label) },
      'separator',
      {
        label: row.key ? 'Change Keybinding...' : 'Add Keybinding...',
        keybinding: 'Enter',
        run: () => define(row, !row.key),
      },
      // (without a key, the entry above adds one)
      ...(row.key ? [{ label: 'Add Keybinding...', keybinding: addKey, run: () => define(row, true) }] : []),
      'separator',
      { label: 'Remove Keybinding', keybinding: 'Del', disabled: !row.key, run: () => remove(row) },
      { label: 'Reset Keybinding', disabled: row.source !== 'User', run: () => reset(row) },
      'separator',
      { label: 'Show Same Keybindings', disabled: !row.key, run: () => showSame(row.key) },
    ];
  }

  /** At the pointer (a right-click), or under the active row's start (Shift+F10). */
  function openMenu(row: ShortcutRow, e: MouseEvent | null) {
    if (e) {
      menu = { row, x: e.clientX, y: e.clientY, atPointer: true };
      return;
    }
    const r = body?.querySelector(`[data-index="${active}"]`)?.getBoundingClientRect();
    if (r) menu = { row, x: r.left, y: r.bottom, atPointer: false };
  }

  /** Add Keybinding (Ctrl+K Ctrl+A, a window command): whether it can run now, and running it. */
  export const canAdd = () => tableFocused && !!found[active]?.row.key;
  export const search = (text: string) => (query = text);
  export function addToSelected() {
    const row = found[active]?.row;
    if (row) define(row, true);
  }
</script>

<div
  class="keybindings-editor"
  bind:this={editor}
  {@attach finds(() => {
    searchBox?.focus();
    searchBox?.select();
  })}
>
  <div class="keybindings-header">
    <div class="search-container monaco-inputbox">
      <input
        bind:this={searchBox}
        bind:value={query}
        placeholder={recording ? 'Recording Keys. Press Escape to exit' : 'Type to search in keybindings'}
        aria-label={recording ? 'Recording Keys. Press Escape to exit' : 'Type to search in keybindings'}
        spellcheck="false"
        onkeydown={searchKeydown}
      />
      <div class="keybindings-search-actions-container">
        {#if recording}<span class="recording-badge">Recording Keys</span>{/if}
        <button
          class={['icon-button codicon codicon-record-keys', { checked: recording }]}
          aria-label="Record Keys (Alt+K)"
          aria-pressed={recording}
          {@attach hover({ text: 'Record Keys (Alt+K)' })}
          onpointerdown={(e) => e.preventDefault()}
          onclick={toggleRecording}
        ></button>
        <button
          class={['icon-button codicon codicon-sort-precedence', { checked: byPrecedence }]}
          aria-label="Sort by Precedence (Highest first) (Alt+P)"
          aria-pressed={byPrecedence}
          {@attach hover({ text: 'Sort by Precedence (Highest first) (Alt+P)' })}
          onpointerdown={(e) => e.preventDefault()}
          onclick={() => (byPrecedence = !byPrecedence)}
        ></button>
        <button
          class="icon-button codicon codicon-clear-all"
          aria-label="Clear Keybindings Search Input (Escape)"
          disabled={!query}
          {@attach hover({ text: 'Clear Keybindings Search Input (Escape)' })}
          onpointerdown={(e) => e.preventDefault()}
          onclick={() => {
            query = '';
            recorded = [];
            searchBox?.focus();
          }}
        ></button>
      </div>
    </div>
  </div>

  <div class="keybindings-body">
    <div class="columns" role="table" aria-label="Columns">
      <div class="monaco-table-tr header" role="row">
        <div class="monaco-table-th" role="columnheader"></div>
        <div class="monaco-table-th" role="columnheader">Command</div>
        <div class="monaco-table-th" role="columnheader">Keybinding</div>
        <div class="monaco-table-th" role="columnheader">Source</div>
      </div>
    </div>
    <div
      class={['rows list-rows', { 'element-focused': active >= 0 }]}
      role="grid"
      tabindex="0"
      aria-label="Keybindings"
      aria-rowcount={found.length}
      aria-activedescendant={active >= 0 ? `keybinding-row-${active}` : undefined}
      bind:this={table}
      onfocus={() => {
        tableFocused = true;
        if (active < 0 && ids.length) list.focus(ids[0]);
      }}
      onblur={() => (tableFocused = false)}
      onkeydown={tableKeydown}
      {@attach keepsFocus()}
    >
      <div class="scroller" bind:this={body} {@attach scrollbar()}>
        {#each found as f, i (i)}
          <!-- svelte-ignore a11y_click_events_have_key_events (the table takes the keys) -->
          <div
            id="keybinding-row-{i}"
            class={[
              'monaco-list-row list-row',
              { odd: i % 2 === 1, selected: list.selection.has(ids[i]), focused: i === active },
            ]}
            role="row"
            tabindex="-1"
            aria-selected={list.selection.has(ids[i])}
            aria-label="{f.row.label}, {f.row.key ? keyLabel(f.row.key) : 'no keybinding'}, {f.row.source}"
            data-index={i}
            onclick={(e) => list.click(e, ids[i])}
            ondblclick={() => define(f.row, !f.row.key)}
            oncontextmenu={(e) => {
              e.preventDefault();
              list.aim(ids[i]);
              openMenu(f.row, e);
            }}
          >
            <div class="monaco-table-td actions" role="gridcell">
              <button
                class="icon-button small codicon codicon-edit"
                tabindex="-1"
                aria-label={f.row.key ? 'Change Keybinding (Enter)' : 'Add Keybinding (Enter)'}
                {@attach hover({ text: f.row.key ? 'Change Keybinding (Enter)' : 'Add Keybinding (Enter)' })}
                onclick={() => define(f.row, !f.row.key)}
              ></button>
            </div>
            <div class="monaco-table-td command" role="gridcell">
              <span class="label">
                {#each pieces(f.row.label, f.label) as p, k (k)}<span class={{ highlight: p.match }}>
                    {p.text}
                  </span>{/each}
              </span>{#if f.command.length && !f.label.length}<span class="command-id code">
                  {#each pieces(f.row.command, f.command) as p, k (k)}<span class={{ highlight: p.match }}>
                      {p.text}
                    </span>{/each}
                </span>{/if}
            </div>
            <div class="monaco-table-td keybinding" role="gridcell">
              {#if f.row.key}<Keybinding keys={keyLabel(f.row.key)} highlight={f.key} />{/if}
            </div>
            <div class="monaco-table-td source" role="gridcell">{f.row.source}</div>
          </div>
        {/each}
      </div>
    </div>
  </div>

  {#if defining}
    <div style:position="absolute" style:left="{defining.left}px" style:top="{defining.top}px">
      <DefineKeybinding
        {existing}
        onaccept={accept}
        oncancel={() => {
          defining = null;
          table?.focus();
        }}
        onshowsame={showSame}
      />
    </div>
  {/if}
</div>

{#if menu}
  <Menu
    entries={menuEntries(menu.row)}
    x={menu.x}
    y={menu.y}
    atPointer={menu.atPointer}
    selectFirst={!menu.atPointer}
    passEscape
    onclose={() => {
      menu = null;
      table?.focus();
    }}
  />
{/if}

<style>
  .keybindings-editor {
    position: relative;
    height: 100%;
    display: flex;
    flex-direction: column;
    padding: 11px 0 0 27px;
    box-sizing: border-box;
  }
  .keybindings-header {
    flex: none;
    padding: 0 10px 11px 0;
  }
  /* The search box (keybindingsEditor.css, settings-header-widget): 30 px, 1 px border, the text 10 px in and 90 px
     clear of the buttons; the buttons 4 px down, 14 px from the right end, 4 px apart. */
  .search-container {
    position: relative;
    height: 30px;
  }
  .search-container input {
    padding: 4px 90px 4px 10px;
    font-size: 14px;
    line-height: 18.2px;
  }
  .keybindings-search-actions-container {
    position: absolute;
    top: 4px;
    right: 14px;
    display: flex;
    align-items: center;
    gap: 4px;
  }
  .keybindings-search-actions-container .icon-button {
    color: var(--fg-icon);
  }
  .keybindings-search-actions-container .icon-button.checked {
    color: var(--toggle-on-fg);
    background: var(--toggle-on-bg);
    box-shadow: inset 0 0 0 1px var(--toggle-on-border);
  }
  /* (.monaco-count-badge.long, with the page's 4 px padding and 8 px before the buttons; 4 px apart already) */
  .recording-badge {
    margin-right: 4px;
    padding: 4px;
    font-size: 11px;
    border-radius: 2px;
    color: var(--badge-fg);
    background: var(--badge-bg);
    border: 1px solid var(--contrast-border, transparent);
  }

  .keybindings-body {
    flex: 1;
    min-height: 0;
    display: flex;
    flex-direction: column;
  }
  /* VS Code's column weights: a 40 px actions column, then .3 / .2 / .15 (When's .35 left out). */
  .columns {
    display: contents;
  }
  .monaco-table-tr {
    display: grid;
    grid-template-columns: 40px 30fr 20fr 15fr;
  }
  .header {
    flex: none;
    height: 30px;
    line-height: 30px;
    font-weight: bold;
    background: var(--keybinding-table-header-bg);
    margin-bottom: 1px; /* (the table header's transparent bottom border: the rows start 1 px lower, measured) */
  }
  .monaco-table-th,
  .monaco-table-td {
    padding-left: 10px;
    min-width: 0;
    overflow: hidden;
    white-space: nowrap;
    text-overflow: ellipsis;
  }
  .monaco-table-th:first-child,
  .monaco-table-td:first-child {
    padding-left: 20px;
  }
  .rows {
    position: relative;
    flex: 1;
    min-height: 0;
    outline: none;
  }
  .scroller {
    position: absolute;
    inset: 0;
    overflow-y: auto;
  }
  .monaco-list-row {
    display: grid;
    grid-template-columns: 40px 30fr 20fr 15fr;
    height: 24px;
    align-items: center;
    cursor: default;
    outline-offset: -1px;
  }
  .monaco-list-row.odd:not(.selected):not(:hover) {
    background: var(--keybinding-table-rows-bg);
  }
  .monaco-table-td {
    display: flex;
    align-items: center;
  }
  /* The pencil: on the hovered, the active and the selected row only (keybindingsEditor.css). */
  .actions .icon-button {
    visibility: hidden;
    color: inherit;
  }
  .monaco-list-row:hover .actions .icon-button,
  .monaco-list-row.focused .actions .icon-button,
  .monaco-list-row.selected .actions .icon-button {
    visibility: visible;
  }
  .command .label {
    overflow: hidden;
    text-overflow: ellipsis;
  }
  .command .command-id {
    margin-left: 6px;
    opacity: 0.8;
  }
  .code {
    font-family: var(--font-editor);
    font-size: 90%;
  }
  .highlight {
    font-weight: bold;
    color: var(--list-highlight);
  }
  .rows:focus .monaco-list-row.selected .highlight {
    color: inherit;
  }
  .rows:focus .monaco-list-row.selected :global(.monaco-keybinding-key) {
    color: var(--list-selected-fg);
    border-color: var(--widget-shadow);
  }
</style>
