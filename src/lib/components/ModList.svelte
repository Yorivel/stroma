<script lang="ts">
  /*
   * The mod list of a game's active profile, as a VS Code tree (base/browser/ui/list/listWidget.ts, listView.ts,
   * tree/abstractTree.ts, workbench/browser/actions/listCommands.ts, list.css, tree.css, dnd.css): separators are
   * collapsible rows with their mods under them (lib/tree.ts builds the rows). Changes go to the core through
   * `ontoggle` / `onmove`; the list shows what the core answers, so it always matches what is saved.
   *
   * Focus and selection are VS Code's: the list itself holds the keyboard focus; one row is focused (outlined while the
   * list has focus) and any number are selected (blue while the list has focus, grey otherwise). Click selects; Ctrl+
   * click adds or removes a row; Shift+click selects from the anchor. Keys move the focus only, as in VS Code's
   * Explorer (no `selectionNavigation`): Up / Down, PageUp / PageDown, Home / End, Left / Right fold / unfold or go to
   * the separator or its first mod, typing jumps to the next row starting with the letters typed. Shift+Up / Down adds
   * the row it reaches (or drops the one it leaves, going back over the selection), Enter selects, Ctrl+Shift+Enter
   * adds or removes the focused row, Space ticks a mod or folds a separator, Ctrl+Left folds all, Ctrl+A selects all,
   * Escape clears the selection (and the focus, unless several were selected). Checked live against the Explorer.
   *
   * Dragging (press and move more than 4 px): a 1 px line shows where it lands, by which quarter of the row the
   * pointer is over (lib/tree.ts dropTarget); over a separator's middle the separator lights up and the mod goes to
   * the top of its group. Escape cancels.
   *
   * Find (Ctrl+F, a command of the window: `openFind`) highlights matching mods and can show only them.
   *
   * Virtual, as VS Code's listView (#31): only the rows in view (and a few either side) are in the page, between two
   * spacers as tall as the rows left out, so the cost of anything that touches rows doesn't grow with the list.
   * Everything that works on all rows (selection, focus, type to jump, find, drag targets) works on `rows`, never on
   * the page; a row is scrolled into view from its index. Rendered rows carry `aria-setsize` / `aria-posinset`, and the
   * list's active descendant is the focused row while it is rendered (focusing a row scrolls it into view first).
   *
   * A mod with parts (#5: a DMM pack's modules, or variants) is a collapsible item, closed at first, as a folder is:
   * its modules (checkboxes, a required one locked on) or variants (radios) are rows under it, chosen per profile
   * through `onparts`; the row shows how many modules are on or which variant is used, and on hover a ⚙ that opens
   * the install dialog again (`onconfigure`). Part rows can't be dragged or selected.
   *
   * Right-click (or Shift+F10 / the Menu key) opens the row's menu, which `menu` makes (#42), as the Explorer's: a row
   * outside the selection becomes the selection first; one in it keeps the selection and takes the focus; the empty
   * area clears both. F2 renames in place (the Explorer's input box over the name, its validation message under it;
   * Enter or leaving it keeps the name, Escape drops it), Delete deletes the selection, Shift+Alt+R reveals the focused
   * mod in File Explorer.
   */
  import { scrollbar } from '$lib/scrollbar';
  import { tick, untrack } from 'svelte';
  import FindWidget from './FindWidget.svelte';
  import { matcher, pieces, ranges, type FindOptions, type Matcher } from '$lib/find';
  import type { Match } from '$lib/filters';
  import { navigate } from '$lib/keys';
  import { trackPointer } from '$lib/pointer';
  import { buildRows, dropTarget, groupOf, keyOf, movesAnything, type DropTarget, type Row } from '$lib/tree';
  import type { Choice, Entry, MenuEntry, Part } from '$lib/types';
  import { hover } from '$lib/hover';
  import { contextmenu } from '$lib/contextmenu.svelte';
  import { BAD_NAME } from '$lib/format';

  let {
    entries,
    ontoggle,
    onmove,
    onparts,
    onconfigure,
    menu,
    onrename,
    ondelete,
    onreveal,
  }: {
    entries: Entry[];
    ontoggle: (name: string, enabled: boolean) => void;
    /** Move the entry at `from` so it lands at `to` (positions in `entries`; `to` may be its length). */
    onmove: (from: number, to: number) => void;
    /** A mod's parts chosen anew in this profile. */
    onparts: (name: string, choice: Choice) => void;
    /** The ⚙ of a mod with parts: the install dialog again. */
    onconfigure: (entry: Entry) => void;
    /** The right-click menu: for the row `at` (null: the empty area) with the rows selected (`at` among them). */
    menu: (at: Entry | null, selected: Entry[]) => MenuEntry[] | null;
    /** A mod or separator renamed in place (the name checked here first, and changed). */
    onrename: (entry: Entry, name: string) => void;
    /** Delete on the selection (or the focused row). */
    ondelete: (entries: Entry[]) => void;
    /** Shift+Alt+R on a mod. */
    onreveal: (entry: Entry) => void;
  } = $props();

  /** A row's height (list.css), for paging. */
  const ROW_HEIGHT = 22;
  /** Letters typed within this long make one prefix to jump to (TypeNavigationController: listWidget.ts:517). */
  const TYPE_AHEAD_MS = 800;
  /** How far the pointer moves before a press becomes a drag (listView.ts). */
  const DRAG_THRESHOLD = 4;
  /** Each tree level's indent, after the first level's own 8 px (abstractTree.ts:349, 444: workbench.tree.indent 8). */
  const INDENT = 8;
  /** Where the drag image sits from the pointer. */
  const DRAG_IMAGE_OFFSET = { x: 12, y: 8 };
  /** Rows rendered beyond each edge of the view, so a short scroll shows rows already there. */
  const OVERSCAN = 10;

  let collapsed = $state<Record<string, boolean>>({});
  /** Mods with parts that are open (closed at first). */
  let openParts = $state<Record<string, boolean>>({});
  let focused = $state<string | null>(null);
  let selection = $state<Set<string>>(new Set());
  let anchor: string | null = null;
  /** The list is scrolled down: VS Code's shadow shows under the breadcrumbs. */
  let scrolled = $state(false);
  let tree = $state<HTMLDivElement>();
  let scroller = $state<HTMLDivElement>();
  let areaWidth = $state(0);
  let viewHeight = $state(0);
  let scrollTop = $state(0);

  // --- Find
  let findOpen = $state(false);
  let query = $state('');
  let options = $state<FindOptions>({ matchCase: false, wholeWord: false, regex: false });
  let onlyMatches = $state(false);
  /** Index into `hitNames` of the current match, or -1. */
  let current = $state(-1);
  let finder = $state<FindWidget>();

  const search: Matcher = $derived(findOpen ? matcher(query, options) : { kind: 'empty' });
  /** Matching mods (by name, in list order) and where their names match. */
  const hits = $derived.by(() => {
    const out = new Map<string, Match[]>();
    if (search.kind !== 'ok') return out;
    for (const e of entries) {
      if (e.isSeparator) continue;
      const found = ranges(e.name, search.regex);
      if (found.length) out.set(e.name, found);
    }
    return out;
  });
  const hitNames = $derived([...hits.keys()]);
  // A string, so toggling a mod (which rebuilds `hits`) doesn't count as a new search.
  const hitKey = $derived(hitNames.join('\n'));

  // A new search jumps to its first match, as VS Code does while typing.
  $effect(() => {
    const empty = hitKey === '';
    untrack(() => {
      if (empty) current = -1;
      else go(0);
    });
  });

  /** Makes match `index` current (wrapping around), selects its mod and scrolls it into view. */
  async function go(index: number) {
    const n = hitNames.length;
    if (n === 0) return;
    current = ((index % n) + n) % n;
    const name = hitNames[current];
    const group = groupOf(entries, name);
    if (group && collapsed[group]) collapsed[group] = false;
    await tick();
    setFocus('m:' + name, true);
  }

  /** Opens the find box and puts the focus in it (Ctrl+F, Edit > Find). */
  export async function openFind() {
    findOpen = true;
    await tick();
    finder?.focus();
  }

  function closeFind() {
    findOpen = false;
    tree?.focus(); // (back to the list, as VS Code returns the focus to the editor)
  }

  // --- Rows
  const rows = $derived(
    buildRows(entries, collapsed, onlyMatches && search.kind === 'ok' ? (n) => hits.has(n) : null, openParts),
  );

  // Selection and the anchor forget entries that are gone, but keep the ones a folded group or a filter hides (they
  // show again with it, as in VS Code's trees). The focus must be a shown row (the screen reader's active row): a
  // hidden mod passes it to its separator.
  $effect(() => {
    const shown = new Set(rows.map((r) => r.key));
    const keys = new Set(entries.map(keyOf));
    untrack(() => {
      if (focused && !shown.has(focused)) {
        // (a hidden part passes the focus to its mod, a hidden mod to its separator)
        const mod = focused.startsWith('p:') ? rows.find((r) => r.part && r.key === focused)?.entry.name : undefined;
        const name = mod ?? (keys.has(focused) && focused.startsWith('m:') ? focused.slice(2) : null);
        const group = name ? groupOf(entries, name) : null;
        focused = name && shown.has('m:' + name) ? 'm:' + name : group && shown.has('s:' + group) ? 's:' + group : null;
      }
      if (anchor && !keys.has(anchor)) anchor = null;
      if ([...selection].some((k) => !keys.has(k))) selection = new Set([...selection].filter((k) => keys.has(k)));
    });
  });

  /** The rows in the page: those in view, and OVERSCAN either side (`first` .. `last`, `last` not included). */
  const shownRange = $derived.by(() => {
    const first = Math.max(0, Math.floor(scrollTop / ROW_HEIGHT) - OVERSCAN);
    const last = Math.min(rows.length, Math.ceil((scrollTop + viewHeight) / ROW_HEIGHT) + OVERSCAN);
    return { first, last: Math.max(first, last) };
  });
  const shownRows = $derived(rows.slice(shownRange.first, shownRange.last));

  /** Scrolls row `index` into view, as little as needed (listView.ts reveal). */
  function revealRow(index: number) {
    if (!scroller || index < 0) return;
    const top = index * ROW_HEIGHT;
    let to = scroller.scrollTop;
    if (top < to) to = top;
    else if (top + ROW_HEIGHT > to + scroller.clientHeight) to = top + ROW_HEIGHT - scroller.clientHeight;
    if (to !== scroller.scrollTop) scroller.scrollTop = to;
    // (the window follows at once, so the row is in the page before the next tick)
    scrollTop = scroller.scrollTop;
  }

  /** Focuses a row, scrolling it into view: `select` makes it the only selected row (and the anchor), `extend` selects
   *  from the anchor to it. */
  function setFocus(key: string, select: boolean, extend = false) {
    focused = key;
    if (extend && anchor) {
      const a = rows.findIndex((r) => r.key === anchor);
      const b = rows.findIndex((r) => r.key === key);
      const [lo, hi] = a < b ? [a, b] : [b, a];
      selection = new Set(rows.slice(lo, hi + 1).map((r) => r.key));
    } else if (select) {
      selection = new Set([key]);
      anchor = key;
    }
    revealRow(rows.findIndex((r) => r.key === key));
  }

  function toggleEntry(entry: Entry) {
    ontoggle(entry.name, !entry.enabled);
  }

  /** The entries selected, in list order. */
  const selectedEntries = () => entries.filter((e) => selection.has(keyOf(e)));
  /** The row the focus is on, as an entry (a part: its mod). */
  const focusedEntry = () => rows.find((r) => r.key === focused)?.entry ?? null;

  /** The right-click menu: the row under the pointer (or the focused one, from the keyboard) and the selection, as
   *  VS Code's Explorer makes them (explorerView.ts onContextMenu, checked live). */
  function rowMenu(target: Element): MenuEntry[] | null {
    if (renaming) return null;
    const key = target === tree ? focused : target.closest<HTMLElement>('[data-key]')?.dataset.key;
    const row = key ? rows.find((r) => r.key === key) : undefined;
    if (!row) {
      selection = new Set();
      focused = null;
      return menu(null, []);
    }
    const own = row.part ? rows.find((r) => !r.part && r.entry === row.entry) : row;
    if (!own) return null;
    if (!selection.has(own.key)) setFocus(own.key, true);
    else focused = own.key;
    return menu(own.entry, selectedEntries());
  }

  // --- Rename in place (explorerView.ts / explorerViewer.ts renderInputBox)
  /** The row being renamed (its key), its text and the problem with it. */
  let renaming = $state<string | null>(null);
  let newName = $state('');
  let renameInput = $state<HTMLInputElement>();
  const renamed = $derived(renaming ? rows.find((r) => r.key === renaming)?.entry : undefined);
  /** VS Code's messages (explorerViewer.ts validateFileName), for a mod or a separator: the name is bold. */
  const renameProblem = $derived.by((): [string, string, string] | null => {
    if (!renamed) return null;
    const kind = renamed.isSeparator ? 'separator' : 'mod';
    const name = newName.trim();
    if (!name) return [`A ${kind} name must be provided.`, '', ''];
    if (!renamed.isSeparator && (BAD_NAME.test(name) || name.endsWith('.')))
      return ['The name ', name, ` is not valid as a ${kind} name. Please choose a different name.`];
    const taken = entries.some(
      (e) => e !== renamed && e.isSeparator === renamed.isSeparator && e.name.toLowerCase() === name.toLowerCase(),
    );
    return taken ? [`A ${kind} `, name, ' already exists. Please choose a different name.'] : null;
  });

  /** Starts renaming an entry in place (F2, the menu's Rename...): its whole name selected. */
  export async function rename(entry: Entry) {
    const key = keyOf(entry);
    const group = entry.isSeparator ? null : groupOf(entries, entry.name);
    if (group && collapsed[group]) collapsed[group] = false;
    setFocus(key, !selection.has(key));
    newName = entry.name;
    renaming = key;
    await tick();
    renameInput?.focus();
    renameInput?.select();
  }

  /** Ends renaming: `keep` keeps a good new name (Enter, leaving the box); a bad one is dropped, as VS Code does. */
  function endRename(keep: boolean) {
    const entry = renamed;
    const name = newName.trim();
    renaming = null;
    tree?.focus();
    if (!keep || !entry || renameProblem || name === entry.name) return;
    // (the row keeps the focus and the selection under its new name, as the Explorer's does)
    const key = keyOf({ ...entry, name });
    focused = key;
    selection = new Set([key]);
    anchor = key;
    onrename(entry, name);
  }

  function fold(entry: Entry, open?: boolean) {
    if (!entry.isSeparator) openParts[entry.name] = open === undefined ? !openParts[entry.name] : open;
    else collapsed[entry.name] = open === undefined ? !collapsed[entry.name] : !open;
  }

  /** Whether a row can fold (a separator, a mod with parts) and is folded. */
  const foldable = (row: Row) => !row.part && (row.entry.isSeparator || !!row.entry.parts);
  const folded = (row: Row) => (row.entry.isSeparator ? !!collapsed[row.entry.name] : !openParts[row.entry.name]);

  /** Whether a part is used in this profile. */
  function isChosen(entry: Entry, part: Part): boolean {
    const c = entry.parts?.choice;
    return !!c && ('modules' in c ? c.modules.includes(part.folder) : c.variant === part.folder);
  }

  /** Ticks a module on or off, or uses a variant (a required module stays on). */
  function choosePart(entry: Entry, part: Part) {
    const parts = entry.parts;
    if (!parts || part.required) return;
    if (parts.kind === 'variants') {
      if (!isChosen(entry, part)) onparts(entry.name, { variant: part.folder });
      return;
    }
    const on = 'modules' in parts.choice ? parts.choice.modules : [];
    onparts(entry.name, {
      modules: on.includes(part.folder) ? on.filter((f) => f !== part.folder) : [...on, part.folder],
    });
  }

  /** What a mod with parts shows after its name: "3/6" modules on, or the variant used. */
  function partsLabel(entry: Entry): string {
    const c = entry.parts?.choice;
    if (!c || !entry.parts) return '';
    return 'modules' in c ? `${c.modules.length}/${entry.parts.list.length}` : c.variant;
  }

  /** Mouse selection (listWidget.ts MouseController): click, Ctrl+click, Shift+click. */
  function rowClick(e: MouseEvent, row: Row) {
    if (justDragged) return;
    tree?.focus();
    if (row.part) {
      focused = row.key;
      return;
    }
    if (e.shiftKey && anchor) {
      setFocus(row.key, false, true);
    } else if (e.ctrlKey) {
      const next = new Set(selection);
      if (next.has(row.key)) next.delete(row.key);
      else next.add(row.key);
      selection = next;
      focused = row.key;
      anchor = row.key;
    } else {
      setFocus(row.key, true);
      // (a separator or a mod with parts folds with a single click, as folders do with workbench.tree.expandMode
      // "singleClick")
      if (foldable(row)) fold(row.entry);
    }
  }

  // Type to jump (TypeNavigationController): letters typed within a second make a prefix.
  let typed = '';
  let typedAt = 0;

  function typeAhead(letter: string, at: number) {
    const now = performance.now();
    typed = now - typedAt < TYPE_AHEAD_MS ? typed + letter.toLowerCase() : letter.toLowerCase();
    typedAt = now;
    const n = rows.length;
    for (let k = 0; k < n; k++) {
      const r = rows[(Math.max(at, 0) + (typed.length === 1 ? 1 : 0) + k) % n];
      if (r.entry.name.toLowerCase().startsWith(typed)) return setFocus(r.key, false);
    }
  }

  /** Keys while the list has focus (listCommands.ts). */
  function treeKeydown(e: KeyboardEvent) {
    if (e.target !== tree) return;
    const at = rows.findIndex((r) => r.key === focused);
    const row = rows[at];
    const page = Math.max(1, Math.floor(viewHeight / ROW_HEIGHT) - 1);
    const move = (to: number) => {
      const r = rows[Math.max(0, Math.min(rows.length - 1, to))];
      if (r) setFocus(r.key, false);
    };
    const step = navigate(e.key, at, rows.length, { orientation: 'vertical', wrap: false, start: 'first' });
    const own = row?.part ? null : row?.entry;
    if (e.key === 'F2' && own && !e.shiftKey && !e.ctrlKey && !e.altKey) void rename(own);
    else if (e.key === 'Delete' && !e.shiftKey && !e.ctrlKey && !e.altKey && (selection.size || own))
      ondelete(selection.size ? selectedEntries() : [own!]);
    else if (e.key.toLowerCase() === 'r' && e.shiftKey && e.altKey && !e.ctrlKey && own && !own.isSeparator)
      onreveal(own);
    else if (e.shiftKey && !e.ctrlKey && (e.key === 'ArrowUp' || e.key === 'ArrowDown') && step !== null) {
      // (list.expandSelectionUp / Down: listCommands.ts:221-257)
      const from = focused;
      move(step);
      if (from !== focused && focused) {
        const next = new Set(selection);
        if (next.has(focused)) next.delete(from ?? '');
        else next.add(focused);
        selection = next;
      }
    } else if (e.shiftKey && !(e.ctrlKey && e.key === 'Enter')) return;
    else if (step !== null) move(step);
    else if (e.key === 'PageDown') move(at + page);
    else if (e.key === 'PageUp') move(at - page);
    else if (e.key === 'ArrowLeft' && e.ctrlKey) {
      for (const r of rows) if (r.entry.isSeparator) fold(r.entry, false);
      if (row && row.depth > 0) setFocus(rows.slice(0, at).findLast((r) => r.entry.isSeparator)!.key, false);
    } else if (e.key === 'ArrowLeft' && row) {
      if (foldable(row) && !folded(row)) fold(row.entry, false);
      else if (row.depth > 0) {
        const parent = rows.slice(0, at).findLast((r) => r.depth < row.depth);
        if (parent) setFocus(parent.key, false);
      }
    } else if (e.key === 'ArrowRight' && row) {
      if (foldable(row) && folded(row)) fold(row.entry, true);
      else if (foldable(row) && rows[at + 1]?.depth === row.depth + 1) setFocus(rows[at + 1].key, false);
    } else if (e.key === 'Enter' && e.ctrlKey && e.shiftKey && row) {
      const next = new Set(selection);
      if (next.has(row.key)) next.delete(row.key);
      else next.add(row.key);
      selection = next;
    } else if (e.key === 'Enter' && row) setFocus(row.key, true);
    else if (e.key === ' ' && row) {
      if (row.part) choosePart(row.entry, row.part);
      else if (row.entry.isSeparator) fold(row.entry);
      else toggleEntry(row.entry);
    } else if (e.key === 'a' && e.ctrlKey) {
      selection = new Set(rows.map((r) => r.key));
    } else if (e.key === 'Escape') {
      // (list.clear: listCommands.ts:793-818)
      if (selection.size <= 1) focused = null;
      selection = new Set();
    } else if (e.key.length === 1 && !e.ctrlKey && !e.altKey && e.key !== ' ') {
      typeAhead(e.key, at);
      return;
    } else return;
    e.preventDefault();
  }

  // --- Drag to reorder
  interface Drag extends DropTarget {
    from: number;
    label: string;
    startX: number;
    startY: number;
    x: number;
    y: number;
    moving: boolean;
  }
  let drag = $state<Drag | null>(null);
  /** Stops following the pointer (Escape, or the list going away mid-drag). */
  let stopDrag: (() => void) | null = null;
  /** A drag just ended: the click that follows it mustn't select or fold. */
  let justDragged = false;

  function pointerDown(e: PointerEvent, row: Row) {
    if (row.part || e.button !== 0 || (e.target instanceof Element && e.target.closest('.checkbox, .actions'))) return;
    drag = {
      from: row.index,
      label: row.entry.name,
      startX: e.clientX,
      startY: e.clientY,
      x: e.clientX,
      y: e.clientY,
      moving: false,
      to: -1,
      into: null,
    };
    stopDrag = trackPointer(e, { move: pointerMove, end: (_, released) => endDrag(released) });
  }

  function pointerMove(e: PointerEvent) {
    if (!drag) return;
    drag.x = e.clientX;
    drag.y = e.clientY;
    if (!drag.moving && Math.hypot(e.clientX - drag.startX, e.clientY - drag.startY) > DRAG_THRESHOLD) {
      drag.moving = true;
    }
    if (!drag.moving) return;
    const over = document.elementFromPoint(e.clientX, e.clientY)?.closest<HTMLElement>('[data-index]');
    if (!over || !tree?.contains(over)) {
      drag.to = -1;
      drag.into = null;
      return;
    }
    const r = over.getBoundingClientRect();
    const target = dropTarget(
      {
        index: Number(over.dataset.index),
        separator: over.dataset.separator === 'true',
        name: over.dataset.name ?? '',
      },
      (e.clientY - r.top) / r.height,
    );
    drag.to = target.to;
    drag.into = target.into;
  }

  function endDrag(drop: boolean) {
    stopDrag?.();
    stopDrag = null;
    if (drag?.moving) {
      justDragged = true;
      setTimeout(() => (justDragged = false));
      if (drop && movesAnything(drag.from, drag.to)) onmove(drag.from, drag.to);
    }
    drag = null;
  }

  // A drag in progress ends with the list.
  $effect(() => () => stopDrag?.());

  /** The landing line: an "after" on one row is drawn as a "before" on the next (listView.ts:1478-1485). */
  function dropEdge(row: Row, i: number): 'before' | 'after' | null {
    if (!drag?.moving || drag.to < 0 || drag.into) return null;
    if (drag.to === row.index) return 'before';
    if (drag.to === row.index + 1 && rows[i + 1]?.index !== drag.to) return 'after';
    return null;
  }
</script>

<svelte:window onkeydown={(e) => drag && e.key === 'Escape' && endDrag(false)} />

<div class="area" bind:clientWidth={areaWidth}>
  <FindWidget
    bind:this={finder}
    open={findOpen}
    bind:query
    bind:options
    bind:filter={onlyMatches}
    total={hitNames.length}
    {current}
    invalid={search.kind === 'invalid'}
    {areaWidth}
    onnext={() => go(current + 1)}
    onprevious={() => go(current - 1)}
    onclose={closeFind}
  />

  {#if entries.length === 0}
    <div class="empty" use:contextmenu={() => menu(null, [])}>
      <p>No mods in this profile yet.</p>
      <p class="muted">Install one from its archive (drop it here), or put mod folders into this game's Mods folder.</p>
    </div>
  {:else}
    <div
      class="scroll"
      class:scrolled
      bind:this={scroller}
      bind:clientHeight={viewHeight}
      onscroll={(e) => {
        scrollTop = e.currentTarget.scrollTop;
        scrolled = scrollTop > 0;
      }}
      use:scrollbar
    >
      <!-- svelte-ignore a11y_click_events_have_key_events -->
      <div
        class="monaco-list"
        class:dragging={drag?.moving}
        role="tree"
        aria-label="Mod list"
        aria-multiselectable="true"
        aria-activedescendant={focused && shownRows.some((r) => r.key === focused) ? `row-${focused}` : undefined}
        tabindex="0"
        bind:this={tree}
        onkeydown={treeKeydown}
        use:contextmenu={rowMenu}
        onclick={(e) => e.target === tree && !justDragged && ((selection = new Set()), (focused = null))}
      >
        <div class="spacer-rows" style:height="{shownRange.first * ROW_HEIGHT}px"></div>
        {#each shownRows as row, n (row.key)}
          {@const i = shownRange.first + n}
          {@const entry = row.entry}
          {@const edge = dropEdge(row, i)}
          {@const part = row.part}
          {@const found = entry.isSeparator || part ? undefined : hits.get(entry.name)}
          <div
            id="row-{row.key}"
            class="monaco-list-row"
            class:selected={selection.has(row.key)}
            class:focused={focused === row.key}
            class:off={part ? !isChosen(entry, part) : !entry.isSeparator && !entry.enabled}
            class:part={!!part}
            class:drop-target={drag?.into === entry.name && entry.isSeparator}
            class:drop-target-before={edge === 'before'}
            class:drop-target-after={edge === 'after'}
            role="treeitem"
            tabindex="-1"
            aria-selected={part ? undefined : selection.has(row.key)}
            aria-expanded={foldable(row) ? !folded(row) : undefined}
            aria-level={row.depth + 1}
            aria-setsize={rows.length}
            aria-posinset={i + 1}
            data-key={row.key}
            data-index={part ? undefined : row.index}
            data-name={part ? undefined : entry.name}
            data-separator={entry.isSeparator}
            onpointerdown={(e) => pointerDown(e, row)}
            onclick={(e) => rowClick(e, row)}
          >
            <span class="indent" class:guide={row.depth > 0} style:width="{row.depth * INDENT}px"></span>
            <span
              style:padding-left="{INDENT + row.depth * INDENT}px"
              class="twistie"
              class:collapsible={foldable(row)}
              class:collapsed={foldable(row) && folded(row)}
            >
              {#if foldable(row)}<span class="codicon codicon-chevron-down"></span>{/if}
            </span>
            {#if part}
              {@const chosen = isChosen(entry, part)}
              {@const radio = entry.parts?.kind === 'variants'}
              <button
                class="checkbox monaco-checkbox"
                class:radio
                class:checked={chosen}
                class:locked={part.required}
                tabindex="-1"
                role={radio ? 'radio' : 'checkbox'}
                aria-checked={chosen}
                aria-disabled={part.required}
                aria-label="{part.folder}{part.required ? ' (always on)' : ''}"
                onclick={(e) => {
                  e.stopPropagation();
                  choosePart(entry, part);
                }}
              >
                {#if chosen && !radio}<span class="codicon codicon-check"></span>{/if}
              </button>
            {:else if !entry.isSeparator}
              <button
                class="checkbox monaco-checkbox"
                tabindex="-1"
                role="checkbox"
                aria-checked={entry.enabled}
                aria-label="{entry.enabled ? 'Disable' : 'Enable'} {entry.name}"
                onclick={(e) => {
                  e.stopPropagation();
                  toggleEntry(entry);
                }}
              >
                {#if entry.enabled}<span class="codicon codicon-check"></span>{/if}
              </button>
            {/if}
            {#if renaming === row.key}
              <!-- (the Explorer's box: from the name to the row's end, its message under it) -->
              <div class="monaco-inputbox rename" class:invalid={renameProblem}>
                <input
                  bind:this={renameInput}
                  bind:value={newName}
                  aria-label="Type the new name and press Enter to confirm or Escape to cancel."
                  spellcheck="false"
                  onkeydown={(e) => {
                    e.stopPropagation();
                    if (e.key === 'Enter' || e.key === 'Escape') {
                      e.preventDefault();
                      endRename(e.key === 'Enter');
                    }
                  }}
                  onblur={() => renaming === row.key && endRename(true)}
                  onclick={(e) => e.stopPropagation()}
                  onpointerdown={(e) => e.stopPropagation()}
                />
                {#if renameProblem}
                  <div class="rename-message">
                    {renameProblem[0]}{#if renameProblem[1]}<b>{renameProblem[1]}</b>{/if}{renameProblem[2]}
                  </div>
                {/if}
              </div>
            {:else}
              <span class="name">
                {#if part}
                  {part.folder}
                {:else if found}
                  {@const isCurrent = hitNames[current] === entry.name}
                  {#each pieces(entry.name, found) as piece}
                    {#if piece.match}<mark class:current={isCurrent}>{piece.text}</mark>{:else}{piece.text}{/if}
                  {/each}
                {:else}
                  {entry.name}
                {/if}
              </span>
              {#if entry.isSeparator}<span class="label-description">{row.groupSize}</span>{/if}
              {#if entry.version && !part}<span class="label-description">{entry.version}</span>{/if}
              {#if entry.parts && !part}<span class="label-description">{partsLabel(entry)}</span>{/if}
              {#if part?.required}<span class="label-description">always on</span>{/if}
              <span class="spacer"></span>
              {#if entry.parts && !part}
                <span class="actions">
                  <button
                    class="icon-button"
                    tabindex="-1"
                    aria-label="Configure..."
                    use:hover={{ text: 'Configure...' }}
                    onclick={(e) => {
                      e.stopPropagation();
                      onconfigure(entry);
                    }}
                  >
                    <span class="codicon codicon-gear"></span>
                  </button>
                </span>
              {/if}
              {#if entry.missing}
                <span class="note warn"><span class="codicon codicon-warning"></span>folder missing</span>
              {/if}
              {#if !entry.isSeparator && !part}<span class="prio">{entry.priority}</span>{/if}
            {/if}
          </div>
        {/each}
        <div class="spacer-rows" style:height="{(rows.length - shownRange.last) * ROW_HEIGHT}px"></div>
      </div>
    </div>
  {/if}
</div>

{#if drag?.moving}
  <!-- The drag image: VS Code's label pill (base/browser/ui/dnd/dnd.css). -->
  <div
    class="monaco-drag-image"
    style:left="{drag.x + DRAG_IMAGE_OFFSET.x}px"
    style:top="{drag.y + DRAG_IMAGE_OFFSET.y}px"
  >
    {drag.label}
  </div>
{/if}

<style>
  /* Clips the find box while it slides in from above. */
  .area {
    position: relative;
    flex: 1;
    min-height: 0;
    display: flex;
    flex-direction: column;
    overflow: hidden;
  }
  .scroll {
    flex: 1;
    overflow: auto;
  }
  .scroll.scrolled {
    box-shadow: var(--scrollbar-shadow) 0 6px 6px -6px inset;
  }
  .monaco-list {
    display: flex;
    flex-direction: column;
    min-height: 100%;
    padding-bottom: 12px;
  }
  .spacer-rows {
    flex-shrink: 0;
  }
  .monaco-list:focus,
  .monaco-list:focus-visible {
    outline: none;
  }
  .empty {
    padding: 24px 32px;
    display: flex;
    flex-direction: column;
    gap: 6px;
  }
  .empty p {
    margin: 0;
  }
  .muted {
    color: var(--fg-description);
  }
  /* A row (list.css:34-39, roundedCorners.css:48-50, padding.css:42-47): 22 px, 4 px corners, 4 px in. */
  .monaco-list-row {
    position: relative;
    height: 22px;
    flex-shrink: 0;
    display: flex;
    align-items: center;
    margin: 0 4px;
    padding-right: 10px;
    border-radius: var(--radius-s);
    cursor: pointer;
    white-space: nowrap;
  }
  /* Colours (listWidget.ts:919-1050). */
  .monaco-list:not(.dragging) .monaco-list-row:hover:not(.selected):not(.focused) {
    background: var(--list-hover);
  }
  .monaco-list-row.selected {
    background: var(--list-selected-inactive);
  }
  .monaco-list:focus .monaco-list-row.selected {
    background: var(--list-selected);
    color: var(--list-selected-fg);
  }
  /* High Contrast (no fills there): VS Code's outlines in contrastActiveBorder, inset 1 px - selected dotted, active
     solid, hovered dashed (measured live 2026-11-21, Dark High Contrast). */
  :global(:root[data-theme$='-hc']) .monaco-list:not(.dragging) .monaco-list-row:hover:not(.selected):not(.focused) {
    outline: 1px dashed var(--contrast-active-border);
    outline-offset: -1px;
  }
  :global(:root[data-theme$='-hc']) .monaco-list-row.selected {
    outline: 1px dotted var(--contrast-active-border);
    outline-offset: -1px;
  }
  .monaco-list:focus .monaco-list-row.focused {
    outline: 1px solid var(--focus);
    outline-offset: -1px;
  }
  /* Dropping (listWidget.ts:1030-1050): onto a separator, or between rows. */
  .monaco-list-row.drop-target {
    background: var(--list-drop) !important;
  }
  .monaco-list-row.drop-target-before::before,
  .monaco-list-row.drop-target-after::after {
    content: '';
    position: absolute;
    left: 0;
    width: 100%;
    height: 1px;
    background: var(--list-drop-between);
  }
  .monaco-list-row.drop-target-before::before {
    top: 0;
  }
  .monaco-list-row.drop-target-after::after {
    bottom: 0;
  }
  .monaco-drag-image {
    position: fixed;
    z-index: 1000;
    max-width: 120px;
    padding: 1px 7px;
    border-radius: 10px;
    font-size: 12px;
    background: var(--list-selected);
    color: var(--list-selected-fg);
    outline: 1px solid var(--focus);
    outline-offset: -1px;
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
    pointer-events: none;
  }
  /* The twistie (tree.css:127-150): 16 px, the chevron turned to the right when folded. */
  /* Indent guides: a layer 16 px into the row, a line at the start of each level (tree.css:16-38, abstractTree.ts:493,
     550), shown while the pointer is over the list (workbench.tree.renderIndentGuides "onHover", 3083). */
  .indent {
    position: absolute;
    top: 0;
    bottom: 0;
    left: 16px;
    pointer-events: none;
  }
  .indent.guide {
    border-left: 1px solid transparent;
    transition: border-color 0.1s linear;
  }
  .monaco-list:hover .indent.guide {
    border-color: var(--tree-indent-guide);
  }
  .twistie {
    width: 16px;
    flex-shrink: 0;
    padding-right: 6px;
    box-sizing: content-box;
    transform: translateX(3px);
    display: flex;
    align-items: center;
    justify-content: center;
    color: var(--fg-icon);
  }
  .twistie .codicon {
    font-size: 16px;
  }
  /* A row without children has no twistie, only its indent (views.css:8-15): its checkbox sits where a chevron would. */
  .twistie:not(.collapsible) {
    width: 0;
    padding-right: 0;
  }
  .twistie.collapsed .codicon::before {
    display: inline-block;
    transform: rotate(-90deg);
  }
  .monaco-list:focus .monaco-list-row.selected .twistie {
    color: var(--list-selected-fg);
  }
  /* The checkbox (toggle.css:54-64, views.css:168-182, checkbox.ts: size 15), at the top of its margin, not centred.
     A selected row doesn't change it: views.css:164's select colours lose to the widget's inline ones (checked live). */
  .checkbox {
    --checkbox-size: 15px;
    --checkbox-tick: 13px; /* (on a 15 px line from the top of the box's inside, views.css:184-187) */
    align-self: flex-start;
    margin: 3px 6px 3px 0;
  }
  .checkbox .codicon {
    line-height: 15px;
  }
  .name {
    overflow: hidden;
    text-overflow: ellipsis;
  }
  /* Renaming (explorerViewer.ts renderInputBox, measured live): the box runs from the name to the row's end, 22 px
     with the input 20 px inside; a problem turns its border red and shows under it, 1 px over its edge. */
  .rename {
    position: relative;
    flex: 1;
    align-self: stretch;
    margin-right: -10px;
    border: 1px solid transparent;
    box-shadow: none;
    cursor: text;
  }
  .rename > input {
    height: 20px;
    padding: 0;
  }
  .rename.invalid {
    outline: none;
    border-color: var(--validation-error-border);
  }
  .rename-message {
    position: absolute;
    z-index: 10;
    top: 20px; /* (21 px from the box's outer edge) */
    left: -1px;
    right: -1px;
    padding: 0.4em;
    font-size: 12px;
    line-height: 17px;
    overflow-wrap: break-word;
    white-space: normal;
    border: 1px solid var(--validation-error-border);
    background: var(--validation-error-bg);
    color: var(--fg);
  }
  .monaco-list-row.off .name {
    color: var(--fg-deemphasized);
  }
  .monaco-list:focus .monaco-list-row.selected .name {
    color: inherit;
  }
  mark {
    background: var(--match-bg);
    color: inherit;
    border-radius: 2px;
  }
  mark.current {
    background: var(--match-current-bg);
  }
  .spacer {
    flex: 1;
  }
  .note {
    display: flex;
    align-items: center;
    gap: 4px;
    margin-right: 12px;
  }
  .note .codicon {
    font-size: 14px;
  }
  .note.warn {
    color: var(--warning);
  }
  /* A mod with parts: its ⚙ shows on hover, or while the row is selected or focused (VS Code's tree item actions). */
  .actions {
    display: none;
    margin-right: 4px;
  }
  .monaco-list-row:is(:hover, .selected, .focused) .actions {
    display: flex;
  }
  .actions .icon-button {
    color: inherit;
  }
  .prio {
    width: 28px;
    text-align: right;
    color: var(--fg-deemphasized);
    font-variant-numeric: tabular-nums;
  }
</style>
