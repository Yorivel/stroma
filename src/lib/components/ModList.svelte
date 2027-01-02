<script lang="ts">
  /*
   * The mod list of a game's active profile: VS Code's table (ModListHeader.svelte; its rows 24 px, square, full
   * width) with VS Code's tree in it (base/browser/ui/list/listWidget.ts, listView.ts, tree/abstractTree.ts,
   * workbench/browser/actions/listCommands.ts, list.css, tree.css, dnd.css): separators are collapsible rows with
   * their mods under them (lib/tree.ts builds the rows). Changes go to the core through `ontoggle` / `onmove`; the
   * list shows what the core answers, so it always matches what is saved.
   *
   * Columns (#53, lib/modcolumns.ts): On and Name, then those the user picked. Sorting by another than the load order
   * sorts inside each separator's group; then a mod can only be dropped on a separator (it goes to the end of its
   * group). The separator whose mods are at the top of the view stays there (the Explorer's sticky scroll, one
   * level). A folded one sums up its mods' updates and checks.
   *
   * How it looks is the user's (#157, the View button): `cards`, each separator with its mods on a card, or only some room
   * between them; `headers`, the titles over the columns, or none and the version behind the name. Where each row stands
   * comes from `layout` (lib/tree.ts layOut) alone; the cards are drawn behind the rows.
   *
   * Focus and selection are VS Code's: the list itself holds the keyboard focus; one row is focused (outlined while the
   * list has focus) and any number are selected (blue while the list has focus, grey otherwise). Click selects; Ctrl+
   * click adds or removes a row; Shift+click selects from the anchor. Keys move the focus only, as in VS Code's
   * Explorer (no `selectionNavigation`): Up / Down, PageUp / PageDown, Home / End, Left / Right fold / unfold or go to
   * the separator or its first mod, typing jumps to the next row starting with the letters typed. Shift+Up / Down adds
   * the row it reaches (or drops the one it leaves, going back over the selection), Enter selects (and opens a mod), Ctrl+Shift+Enter
   * adds or removes the focused row, Space ticks a mod or folds a separator, Ctrl+Left folds all, Ctrl+A selects all,
   * Escape clears the selection (and the focus, unless several were selected). Checked live against the Explorer.
   *
   * Dragging (press and move more than 4 px): a 1 px line shows where it lands, by which quarter of the row the
   * pointer is over (lib/tree.ts dropTarget); over a separator's middle the separator lights up and the mod goes to
   * the top of its group. Near the list's top or bottom the list scrolls, as VS Code's. Escape cancels.
   *
   * Find (Ctrl+F, a command of the window: `openFind`) highlights matching mods and can show only them; its funnel
   * filters the list (modcolumns.ts FILTERS). While the list is filtered every group is open and those without a
   * match are left out; closing the box clears the filters. The rows make room for the box above them, as the editor
   * does (findWidget.ts' view zone). "Tracked, Not Installed" shows `available` instead of the list's mods, each with
   * a button to get it.
   *
   * Virtual, as VS Code's listView (#31): only the rows in view (and a few either side) are in the page, between two
   * spacers as tall as the rows left out, so the cost of anything that touches rows doesn't grow with the list.
   * Everything that works on all rows (selection, focus, type to jump, find, drag targets) works on `rows`, never on
   * the page; a row is scrolled into view from its index. Rendered rows carry `aria-setsize` / `aria-posinset`, and the
   * list's active descendant is the focused row while it is rendered (focusing a row scrolls it into view first).
   *
   * A double-click on a mod, or Enter, opens its window (#54). On the Notes cell it types its note in place (the one
   * note the window's Notes tab shows too); a note of several lines opens there instead, as the cell holds one. Game Output, the files the
   * game and its mods wrote, is the last row whatever the sorting (while it has files and nothing filters the list): the
   * game gets them over every mod's, so it has a conflicts flag too, but no checkbox, place or group.
   *
   * The mods in the game's own folder (#114, `there`) are a group above all others, whatever the sorting: every mod of the
   * list wins over them. They are the game's, or were put there by hand, so they have a sign for where they are from, a locked
   * checkbox and no place, name or note to change; dragged into the list, or by their menu, they become Stroma's.
   *
   * A mod with parts (#5: a DMM pack's modules, or variants) is a collapsible item, closed at first, as a folder is:
   * its modules (checkboxes, a required one locked on) or variants (radios) are rows under it, chosen per profile
   * through `onparts`; the row shows how many modules are on or which variant is used, and on hover a ⚙ that opens
   * the install dialog again (`onconfigure`). Part rows can't be dragged or selected.
   *
   * The files of one Nexus Mods page that lie next to each other are a group (#146, lib/pagegroups.ts): a row with the page's
   * name, open at first, that stands for all of them: selected, dragged, turned off, moved and deleted, it is they who are.
   * Only in the load order, either way round; sorted by something else each file is a row of its own.
   *
   * Right-click (or Shift+F10 / the Menu key) opens the row's menu, which `menu` makes (#42), as the Explorer's: a row
   * outside the selection becomes the selection first; one in it keeps the selection and takes the focus; the empty
   * area clears both. F2 renames in place (the Explorer's input box over the name, its validation message under it;
   * Enter or leaving it keeps the name, Escape drops it), Delete deletes the selection, Shift+Alt+R reveals the focused
   * mod in File Explorer.
   */
  import ModPicture from './ModPicture.svelte';
  import type { ModPictureOf } from '#lib/modpictures.ts';
  import { say } from '#lib/aria.ts';
  import { copyText } from '#lib/dom.ts';
  import { finds } from '#lib/finds.ts';
  import { keepsFocus, takesFocus } from '#lib/focus.ts';
  import { scrollbar } from '#lib/scrollbar.ts';
  import { tick, untrack, type Snippet } from 'svelte';
  import FindWidget from './FindWidget.svelte';
  import WorkButton from './WorkButton.svelte';
  import type { Subject, Work } from '#lib/workbench/operations.svelte.ts';
  import Menu from './Menu.svelte';
  import ModListHeader from './ModListHeader.svelte';
  import { matcher, pieces, ranges, type FindOptions, type Matcher } from '#lib/find.ts';
  import type { Match } from '#lib/filters.ts';
  import {
    compareMods,
    filterLabels,
    FILTERS,
    gridOf,
    inLoadOrder,
    passes,
    sortBy,
    standing,
    STANDING_ICONS,
    standings,
    toggleFilter,
    warns,
    type ColumnId,
    type FilterId,
    type Flags,
    type Sort,
    type Standing,
    fittingColumns,
    tileColumns,
    reorderColumns,
  } from '#lib/modcolumns.ts';
  import { pressOf } from '#lib/keybindings.ts';
  import { ListState } from '#lib/list.svelte.ts';
  import { findOf, keepFind, keepsScroll } from '#lib/place.ts';
  import {
    pageChange,
    pageFold,
    pageGroups,
    priorities,
    samePage,
    withPages,
    type PageGroup,
    type PageNames,
  } from '#lib/pagegroups.ts';
  import { drag, takesDrops, type DropPlace } from '#lib/drag.svelte.ts';
  import {
    buildRows,
    groupEnd,
    groupOf,
    IN_GAME,
    IN_GAME_FOLD,
    IN_GAME_KEY,
    keyOf,
    landingAt,
    landingEdge,
    NO_ENTRY,
    placeAt,
    thereRows,
    withArriving,
    movedTogether,
    blockAt,
    blockStarts,
    layOut,
    revealIn,
    rowAt as rowAtY,
    shownIn,
    layOutTiles,
    lineStep,
    pageStep,
    PICTURE_ROW_HEIGHT,
    tileAt,
    type TileLayout,
    TABLE_ROW_HEIGHT as ROW_HEIGHT,
    type Landing,
    type Row,
  } from '#lib/tree.ts';
  import type {
    Arriving,
    Choice,
    Entry,
    GameMod,
    ListPlace,
    MenuEntry,
    ModConflicts,
    ModListView,
    ModWindowTab,
    Part,
    UpdateNote,
  } from '#lib/types.ts';
  import { askText, isOutside, openAsks, unmet, unmetText } from '#lib/types.ts';
  import { outdatedText } from '#lib/workbench/outdated.ts';
  import { hover } from '#lib/hover.ts';
  import { POSSIBLE, updateLabel } from '#lib/updates.ts';
  import { contextmenu } from '#lib/contextmenu.svelte.ts';
  import { bytes, nameLines, nameProblem, plural } from '#lib/format.ts';
  import { partNote, ticked } from '#lib/modules.ts';
  import RenameBox from './RenameBox.svelte';
  import { readDoubleClickTime, slowClick } from '#lib/slowclick.ts';

  let {
    entries,
    there,
    onopenthere,
    onrevealthere,
    onmovein,
    thereMenu,
    ontoggle,
    pageNames,
    ontogglefiles,
    onturn,
    filesMenu,
    onupdatefiles,
    onmove,
    mayedit = () => true,
    locked,
    onnudge,
    onundo,
    place,
    onparts,
    onconfigure,
    menu,
    empty,
    under,
    onrename,
    onnotes,
    onnewmod,
    onnewseparator,
    ondelete,
    onreveal,
    onconflicts,
    onrules,
    onupdate,
    onopen,
    onlarge,
    onactive,
    output,
    outputMenu,
    ondeleteoutput,
    flags,
    conflicts,
    looked,
    onfocus,
    columns: chosen,
    widths,
    oncolumns,
    onwidths,
    columnsMenu,
    view,
    pictureOf,
    cards,
    headers,
    sort,
    onsort,
    collapsed,
    oncollapsed,
    hideoff,
    onhideoff,
    sizes,
    available,
    availableMenu,
    getLabel,
    doing,
    onget,
    game,
    arriving,
  }: {
    entries: Entry[];
    /** The mods in the game's own folder, the one that wins last. */
    there: Entry[];
    /** Enter or a double click on one of them, and Shift+Alt+R. */
    onopenthere: (mod: Entry) => void;
    onrevealthere: (mods: Entry[]) => void;
    /** Some of them dropped at a place in the list. */
    onmovein: (mods: Entry[], place: ListPlace) => void;
    /** The right-click menu of those selected, or of their heading (`all`). */
    thereMenu: (mods: Entry[], all: boolean) => MenuEntry[];
    ontoggle: (name: string, enabled: boolean) => void;
    /** What the Nexus Mods pages are called. */
    pageNames: PageNames;
    /** The checkbox of a page's group, its right-click menu, and a click on its update flag. */
    ontogglefiles: (files: Entry[]) => void;
    /** Several rows turned on, or off when all of them are on. */
    onturn: (entries: Entry[]) => void;
    filesMenu: (group: PageGroup) => MenuEntry[];
    onupdatefiles: (files: Entry[]) => void;
    /** Move entries one row up (-1) or down (1). */
    /** Ctrl+Z, or with `redo` Ctrl+Y. */
    onundo: (redo: boolean) => void;
    onnudge: (entries: Entry[], by: -1 | 1) => void;
    /** The name the list's place is kept under (lib/place.ts). */
    place: string;
    /** Move entries together above another (null: to the end). */
    onmove: (entries: Entry[], above: Entry | null) => void;
    /** Why the order can't be changed now. */
    locked?: string;
    /** Whether a name may be typed in the list: says why when it may not (the list is locked). */
    mayedit?: () => boolean;
    /** A mod's parts chosen anew in this profile. */
    onparts: (name: string, choice: Choice) => void;
    /** The ⚙ of a mod with parts: the install dialog again. */
    onconfigure: (entry: Entry) => void;
    /** The right-click menu: for the row `at` (null: the empty area) with the rows selected (`at` among them). */
    menu: (at: Entry | null, selected: Entry[]) => MenuEntry[] | null;
    /** What shows in place of a list with nothing in it. */
    empty: Snippet;
    /** What stands under the rows while the whole list shows. */
    under?: Snippet;
    /** A mod or separator renamed in place (the name checked here first, and changed). */
    onrename: (entry: Entry, name: string) => void;
    /** A mod's note typed in its cell. */
    onnotes: (entry: Entry, notes: string) => void;
    /** A separator named in its new row (New Separator...), to go in above `above` (null: at the end). */
    onnewmod: (name: string, above: Entry | null) => void;
    onnewseparator: (name: string, above: Entry | null) => void;
    /** Delete on the active row, or on the selection it is in. */
    ondelete: (entries: Entry[]) => void;
    /** Shift+Alt+R on a mod. */
    onreveal: (mods: Entry[]) => void;
    /** A click on a mod's conflicts flag: the mod in the Conflicts view. */
    onconflicts: (entry: Entry) => void;
    /** A click on a mod's rules flag: its conflict rules in the Conflicts tab. */
    onrules: (entry: Entry) => void;
    /** A click on a mod's update flag: the mod is updated. */
    onupdate: (entry: Entry) => void;
    /** A mod's page beside the list (null: Game Output's window), at a tab when one was meant. */
    onopen: (mod: Entry | null, tab?: ModWindowTab) => void;
    /** Ctrl+Enter: a mod's page in place of the list. */
    onlarge: (mod: Entry) => void;
    /** The user went to a mod. */
    onactive: (mod: Entry | null) => void;
    /** How many files Game Output holds (none: no row), and its row's menu. */
    output: number;
    outputMenu: () => MenuEntry[];
    ondeleteoutput: () => void;
    /** What each mod's flags say, by name (Game Output's under its own). */
    flags: Record<string, Flags>;
    /** The files two or more mods have, by mod. */
    conflicts: ModConflicts[];
    /** The mods of the conflict that is looked at in another view, by name. */
    looked?: Record<string, Standing>;
    /** The keyboard, or a click, came to the list. */
    onfocus: () => void;
    /** The columns after On and Name, in order, and the widths the user gave them. */
    columns: ColumnId[];
    widths: Record<string, number>;
    oncolumns: (columns: ColumnId[]) => void;
    onwidths: (widths: Record<string, number>) => void;
    /** The header's right-click menu: which columns show. */
    columnsMenu: () => MenuEntry[];
    /** Rows, rows with the mods' pictures in front of their names, or tiles. */
    view: ModListView;
    /** A mod's picture (null: it has none, or none that may show). */
    pictureOf: (mod: Entry) => ModPictureOf | null;
    /** Each separator with its mods on a card. */
    cards: boolean;
    /** The titles over the columns. */
    headers: boolean;
    sort: Sort;
    onsort: (sort: Sort) => void;
    /** The folded separators of this profile, by name. */
    collapsed: Record<string, boolean>;
    oncollapsed: (collapsed: Record<string, boolean>) => void;
    /** Whether the mods that are off are hidden (#167). */
    hideoff: boolean;
    onhideoff: (hides: boolean) => void;
    /** The mods' sizes in bytes, by name (read while the Size column shows). */
    sizes: Record<string, number>;
    /** The tracked mods that aren't installed (null: no one is signed in), as entries without a priority. */
    available: Entry[] | null;
    availableMenu: (mod: Entry) => MenuEntry[];
    /** What getting one is called (a free account downloads on Nexus Mods), and doing it. */
    getLabel: string;
    /** What runs on a mod or a file of it now, for its button. */
    doing: (mod: Subject) => Work | undefined;
    onget: (mod: Entry) => void;
    /** The game it is the list of: only its mods can be dropped here. */
    game: string;
    /** The mods on their way to a place in it. */
    arriving: Arriving[];
  } = $props();
  /** Its rows' ids begin with it: two lists can show side by side. */
  const uid = $props.id();

  /** The room the rows leave for the find box while it is open (its 33 px, 4 above and below). */
  const FIND_ROOM = 41;
  /** The room between the separators' groups, and in a card above and below its rows. */
  const ON_CARDS = { pad: 4, gap: 8 };
  const PLAIN = { pad: 0, gap: 10 };
  /** What a folded separator's counts say of the mods that conflict with the selected ones. */
  const STANDINGS: [Standing, string][] = [
    ['wins', 'Win over the selected mods'],
    ['loses', 'Lose to the selected mods'],
    ['both', 'Win some files of the selected mods and lose others'],
  ];
  const NO_FLAGS: Flags = { broken: false, check: false, tracked: false, endorsed: false };
  const flagsOf = (e: Entry): Flags => flags[e.name] ?? NO_FLAGS;

  /** Mods with parts that are open (closed at first). */
  let openParts = $state<Record<string, boolean>>({});
  let tree = $state<HTMLDivElement>();
  let scroller = $state<HTMLDivElement>();
  let areaWidth = $state(0);
  const grid = $derived(view === 'grid');
  const pictures = $derived(view !== 'list');
  const fitting = $derived(fittingColumns(chosen, areaWidth));
  /** Without titles the version stands behind the name, not in a column. */
  const columns = $derived(grid ? tileColumns(chosen) : headers ? fitting : fitting.filter((id) => id !== 'version'));
  /** How far the rows stand in from the list's edges: less in a narrow one. */
  const inset = $derived(cards ? (areaWidth > 0 && areaWidth < 500 ? 6 : 14) : headers ? 0 : 8);
  const versionBehind = $derived(!grid && !headers && fitting.includes('version'));
  let viewHeight = $state(0);
  let scrollTop = $state(0);

  // --- Find (as it was left when the list was last shown: a CodeEditorWidget keeps its find box with its tab)
  interface Find {
    open: boolean;
    query: string;
    options: FindOptions;
    onlyMatches: boolean;
    filters: FilterId[];
  }
  const NO_OPTIONS: FindOptions = { matchCase: false, wholeWord: false, regex: false };
  const left = untrack(() => findOf<Find>(place));
  let findOpen = $state(left?.open ?? false);
  let query = $state(left?.query ?? '');
  let options = $state<FindOptions>(left?.options ?? NO_OPTIONS);
  let onlyMatches = $state(left?.onlyMatches ?? false);
  /** Index into `hitNames` of the current match, or -1. */
  let current = $state(-1);
  /** The match last gone to: the box may be closed since. */
  let lastMatch = -1;
  let finder = $state<FindWidget>();

  /** The filters ticked in the find box's funnel, and its menu while open. */
  let filters = $state<FilterId[]>(left?.filters ?? []);
  $effect(() => keepFind(place, $state.snapshot({ open: findOpen, query, options, onlyMatches, filters })));
  let filterMenu = $state<{ x: number; y: number; keyboard: boolean } | null>(null);
  const filterEntries = $derived<MenuEntry[]>([
    // (how the list looks, not a search: Clear Filters leaves it)
    { label: 'Hide Mods That Are Off', checked: hideoff, run: () => onhideoff(!hideoff) },
    'separator',
    ...FILTERS.map((f) =>
      f
        ? { label: f.label, checked: filters.includes(f.id), run: () => (filters = toggleFilter(filters, f.id)) }
        : ('separator' as const),
    ),
    ...(filters.length ? ['separator' as const, { label: 'Clear Filters', run: () => (filters = []) }] : []),
  ]);
  /** "Tracked, Not Installed": other mods than the list's show. */
  const showsAvailable = $derived(filters.includes('not-installed'));

  // --- Mods that are off, hidden (#167)
  /** Those that stay though they are off: turned off or new since the list opened, or gone to. */
  let staying = $state.raw<ReadonlySet<string>>(new Set());
  /** The one a search is at. */
  let visited = $state.raw<string | null>(null);
  /** The mods as they were, to tell what was turned off or is new since. */
  let known: { of: string; on: Map<string, boolean> } | null = null;
  $effect.pre(() => {
    const on = new Map([...there, ...entries].filter((e) => !e.isSeparator).map((e) => [e.name, e.enabled]));
    const of = `${hideoff}|${place}`; // (hidden anew: all of them)
    const was = known?.of === of ? known.on : null;
    known = { of, on };
    if (!was) return void (staying = new Set());
    const went = [...on].filter(([name, enabled]) => !enabled && was.get(name) !== false).map(([name]) => name);
    if (went.length) untrack(() => stay(went));
  });
  const stay = (names: string[]) => (staying = new Set([...staying, ...names]));
  /** Filters that ask for mods that are off, and a search of which only the matches show, show them all the same. */
  const hides = $derived(
    hideoff && !showsAvailable && !filters.includes('disabled') && !(onlyMatches && findOpen && !!query),
  );
  export const isHidden = (e: Entry): boolean =>
    hides && !e.isSeparator && !e.enabled && !staying.has(e.name) && e.name !== visited;
  /** How many mods the list hides as they are off. */
  export const hiddenCount = (): number => (hides ? [...there, ...entries].filter(isHidden).length : 0);

  const listed = $derived(showsAvailable ? (available ?? []) : [...there, ...entries]);
  const passing = $derived(
    new Set(listed.filter((e) => !e.isSeparator && (showsAvailable || passes(e, flagsOf(e), filters)))),
  );
  /** What an empty list says. */
  const noneText = $derived(
    !filters.length && hiddenCount()
      ? `${hiddenCount() === 1 ? 'The only mod is' : `All ${hiddenCount()} mods are`} off, and hidden.`
      : !showsAvailable || available?.length
        ? 'No mods match.'
        : available
          ? 'Every mod you track is installed.'
          : 'Connect your Nexus Mods account to see the mods you track.',
  );

  const search: Matcher = $derived(findOpen ? matcher(query, options) : { kind: 'empty' });
  /** Matching mods (by name, in list order) and where their names match. */
  const hits = $derived.by(() => {
    const out = new Map<string, Match[]>();
    if (search.kind !== 'ok') return out;
    for (const e of passing) {
      const found = ranges(e.name, search.regex);
      if (found.length) out.set(e.name, found);
    }
    return out;
  });
  const hitNames = $derived([...hits.keys()]);
  // A string, so toggling a mod (which rebuilds `hits`) doesn't count as a new search.
  const hitKey = $derived(hitNames.join('\n'));

  // A new search jumps to its first match, as VS Code does while typing (one that is back leaves the row as it was).
  let isBack = !!left?.open;
  $effect(() => {
    const empty = hitKey === '';
    untrack(() => {
      if (isBack) return void (isBack = false);
      if (empty) [current, visited] = [-1, null];
      else go(0);
    });
  });

  /** Makes match `index` current (wrapping around), selects its mod and scrolls it into view. */
  async function go(index: number) {
    const n = hitNames.length;
    if (n === 0) return;
    current = ((index % n) + n) % n;
    lastMatch = current;
    visited = hitNames[current];
    await show(hitNames[current], false);
  }

  /** Selects mod `name`, its group unfolded, and scrolls it into view; `focus`: the list takes the focus. */
  async function show(name: string, focus: boolean) {
    unfoldGroup(name);
    await tick();
    const row = rowOf('m:' + name);
    if (row) list.focus(row.key, 'alone');
    if (focus) tree?.focus({ preventScroll: true });
  }
  /** The Conflicts view's Show in Mod List: the mod shows whatever was filtered. */
  export async function reveal(name: string) {
    stay([name]);
    if (!rows.some((r) => r.key === 'm:' + name)) {
      filters = [];
      onlyMatches = false;
    }
    await show(name, true);
  }
  /** Mods that were installed: selected, the first that shows active and in view; the keyboard stays where it is. */
  export async function showNew(names: string[]) {
    stay(names);
    for (const name of names) unfoldGroup(name);
    await tick();
    const keys = names.map((name) => 'm:' + name).filter((key) => rowOf(key));
    if (!keys.length) return;
    list.focus(keys[0], 'alone');
    list.select(keys);
  }
  /** The profile's mods as the list shows them: in its order, without those a filter or a folded separator hides. */
  export const shownMods = (): Entry[] =>
    showsAvailable ? [] : rows.flatMap((r) => (r.part || r.entry.isSeparator || !isListed(r) ? [] : [r.entry]));
  /** Makes mod `name` the active row; the keyboard stays where it is. */
  export const activate = (name: string) => (stay([name]), show(name, false));
  /** The active row's mod. */
  export const activeMod = (): Entry | undefined => {
    const row = rowOf(list.focused);
    if (row?.page) return row.page.files[0];
    return row && isListed(row) && !row.entry.isSeparator && row.entry !== OUTPUT ? row.entry : undefined;
  };
  /** Whether separator `name` is folded. */
  export const isFolded = (name: string) => !filtering && !!collapsed[name];
  /** Entries that were moved: selected, the first that shows active and in view (fileActions.ts:1274). `said`: what a
   *  screen reader is told happened to them. */
  export async function showMoved(moved: Entry[], said = '') {
    stay(moved.filter((e) => !e.isSeparator).map((e) => e.name));
    await tick();
    const keys = moved.map(keyOf);
    // (a page's group moved whole, or folded: its row)
    const group = pages.find(({ id, files }) => {
      const its = files.filter((e) => keys.includes(keyOf(e))).length;
      return its === files.length ? moved.length === its : its && isPageFolded(id);
    });
    const first = group?.key ?? keys.find((k) => rowOf(k));
    if (first) list.focus(first, 'alone');
    list.select(group && moved.length === group.files.length ? [group.key] : keys);
    if (said) return say(`${said}: ${moved.length > 1 ? plural(moved.length, 'row') : moved[0].name}`);
    const at = entries.filter((e) => !e.isSeparator).findIndex((e) => keyOf(e) === keys[0]) + 1;
    say(moved.length > 1 ? `${moved.length} moved` : at ? `${moved[0].name} moved to ${at}` : `${moved[0].name} moved`);
  }
  function unfoldGroup(name: string) {
    if (there.some((e) => e.name === name))
      return void (collapsed[IN_GAME_FOLD] && oncollapsed({ ...collapsed, [IN_GAME_FOLD]: false }));
    const group = groupOf(entries, name);
    const page = pages.find((g) => g.files.some((e) => e.name === name));
    const folds = [group, page && pageFold(page.id)].filter((one) => one && collapsed[one]);
    if (folds.length) oncollapsed({ ...collapsed, ...Object.fromEntries(folds.map((one) => [one, false])) });
  }

  /** Opens the find box and puts the focus in it (Ctrl+F, Edit > Find). */
  export async function openFind() {
    findOpen = true;
    await tick();
    finder?.focus();
  }

  /** Where a search goes on from: `match`, or the active row (`active`) once that is another. */
  function searchFrom(match: number, active: string | undefined, by: -1 | 1): number {
    if (active === undefined || active === hitNames[match]) return match;
    const at = listed.findIndex((e) => e.name === active);
    const before = listed.slice(0, at).filter((e) => hits.has(e.name)).length;
    return hits.has(active) || by === -1 ? before : before - 1;
  }

  /** F3 in the list: the next match, or the one before, from the active row; a closed box opens with its text as
   *  it was (findController.ts NextMatchFindAction). */
  async function findNext(by: -1 | 1) {
    if (!query) return openFind();
    const [match, active] = [lastMatch, focusedEntry()?.name]; // (a box that opens goes to its first match)
    if (!findOpen) {
      findOpen = true;
      await tick();
    }
    void go(searchFrom(match, active, by) + by);
  }

  /** Filter Mods...: the find box with its filters open. */
  export async function openFilters() {
    await openFind();
    const funnel = finder?.funnel()?.getBoundingClientRect();
    if (funnel && !filterMenu) openFilterMenu(funnel, true);
  }
  function openFilterMenu(at: DOMRect, keyboard: boolean) {
    filterMenu = filterMenu ? null : { x: at.right, y: at.bottom, keyboard };
  }

  function closeFind() {
    if (visited !== null) stay([visited]);
    visited = null;
    findOpen = false;
    filters = [];
    tree?.focus(); // (back to the list, as VS Code returns the focus to the editor)
  }

  // --- Rows
  /** New Mod... and New Separator...: where the new row (`row`) goes while its name is typed (under a separator the mods
   *  below it already show). */
  let adding = $state.raw<{ row: Entry; above: Entry | null } | null>(null);
  /** An entry's place in the list as it is now (none, or gone: the end). */
  function placeOf(entry: Entry | null): number {
    const at = entry ? entries.findIndex((e) => keyOf(e) === keyOf(entry)) : -1;
    return at < 0 ? entries.length : at;
  }
  const addingAt = $derived(placeOf(adding?.above ?? null));
  const NEW_SEPARATOR: Entry = { ...NO_ENTRY, isSeparator: true };
  const NEW_MOD: Entry = { ...NO_ENTRY };
  /** Game Output's row. */
  const OUTPUT: Entry = { ...NO_ENTRY, name: 'Game Output' };
  const OUTPUT_KEY = 'o:';
  const shownEntries = $derived(
    adding ? [...entries.slice(0, addingAt), adding.row, ...entries.slice(addingAt)] : entries,
  );
  const searching = $derived(onlyMatches && search.kind === 'ok');
  /** Only some of the mods show: every group is open. */
  const filtering = $derived(filters.length > 0 || searching);
  const ordered = $derived(inLoadOrder(sort));
  /** The files of one page next to each other, as a group. */
  const pages = $derived.by(() => {
    if (sort.by !== 'priority' || showsAvailable) return [];
    // (one that is left alone of a page's files needs no heading)
    const groups = pageGroups(shownEntries, pageNames).map((g) => ({
      ...g,
      files: g.files.filter((e) => !isHidden(e)),
    }));
    return groups.filter((g) => g.files.length > 1);
  });
  const isPageFolded = (id: number) => !filtering && !!collapsed[pageFold(id)];
  const rows = $derived.by(() => {
    const matches = (e: Entry) => passing.has(e) && (!searching || hits.has(e.name));
    const compare = ordered ? null : compareMods(sort, flagsOf, sizes);
    if (showsAvailable) {
      // (by name until another sort is picked; two pages can share a name, so a row goes by its page)
      const mods = listed
        .filter(matches)
        .sort(compare ?? compareMods({ by: 'name', descending: false }, flagsOf, sizes));
      return mods.map((entry): Row => ({ entry, key: `t:${entry.nexusId}`, index: -1, depth: 0, group: [] }));
    }
    const built = withPages(
      buildRows(
        shownEntries,
        filtering ? {} : collapsed,
        filtering ? matches : null,
        grid ? {} : openParts,
        compare,
        isHidden,
      ),
      pages,
      isPageFolded,
    );
    const list = ordered && !filtering && !adding ? withArriving(built, entries, collapsed, arriving) : built;
    if (output && !filtering) list.push({ entry: OUTPUT, key: OUTPUT_KEY, index: -1, depth: 0, group: [] });
    const isFolded = !filtering && !!collapsed[IN_GAME_FOLD];
    return [...thereRows(there, isFolded, filtering ? matches : null, compare, isHidden), ...list];
  });

  /** Which row is active, which are selected (lib/list.svelte.ts). Those a folded group or a filter hides stay selected
   *  (they show again with it, as in VS Code's trees); the active row must be one that shows. */
  const list = new ListState({
    keys: () => rows.map((r) => r.key),
    labels: () => rows.map((r) => r.label ?? r.entry.name),
    hidden: () =>
      showsAvailable
        ? []
        : [
            ...[...there, ...entries].filter((e) => !isHidden(e)).map(keyOf),
            ...pages.map((g) => g.key),
            ...(output ? [OUTPUT_KEY] : []),
          ],
    // (a hidden part passes the focus to its mod, a hidden file to its page's group, a hidden mod to its separator)
    heir(gone) {
      const mod = gone.startsWith('p:') ? entries.find((e) => gone.startsWith(`p:${e.name}/`))?.name : undefined;
      if (mod !== undefined && rows.some((r) => r.key === `m:${mod}`)) return `m:${mod}`;
      const ofPage = pages.find((g) => g.key === gone)?.files[0].name;
      const name = mod ?? ofPage ?? (gone.startsWith('m:') ? gone.slice(2) : undefined);
      if (collapsed[IN_GAME_FOLD] && there.some((e) => e.name === name)) return IN_GAME_KEY;
      const group = name === undefined ? null : groupOf(entries, name);
      const isOff = !!name && entries.some((e) => e.name === name && isHidden(e));
      if (group && (collapsed[group] || isOff)) return `s:${group}`;
      return pages.find((g) => isPageFolded(g.id) && g.files.some((e) => e.name === name))?.key ?? null;
    },
    multiple: () => true,
    step: tileKey,
    page: () => Math.max(1, Math.floor(viewHeight / (pictures ? PICTURE_ROW_HEIGHT : ROW_HEIGHT)) - 1),
    reveal: revealRow,
    onopen: (key) => open(rowOf(key)!),
    onmoved(key) {
      const row = rowOf(key);
      if (row?.entry === OUTPUT) onactive(null);
      else if (row?.page) onactive(row.page.files[0]);
      else if (row && isListed(row) && !row.entry.isSeparator) onactive(row.entry);
    },
    place: () => place,
  });
  /** The height in the window's width that Up and Down keep to, also over a separator or a short line. */
  let kept: { key: string; x: number } | null = null;
  /** The arrow keys, Page Up and Page Down among tiles. */
  function tileKey(key: string, at: number): number | null {
    if (!tiles) return null;
    if (key === 'ArrowLeft') return Math.max(0, at - 1);
    if (key === 'ArrowRight') return Math.min(rows.length - 1, at + 1);
    const by = key === 'ArrowUp' || key === 'PageUp' ? -1 : key === 'ArrowDown' || key === 'PageDown' ? 1 : 0;
    if (!by) return null;
    const x = kept?.key === rows[at].key ? kept.x : tiles.lefts[at] + (rows[at].entry.isSeparator ? 0 : 1);
    const to = key.startsWith('Page')
      ? pageStep(tiles, at, by, x, viewHeight - stickyHeight)
      : lineStep(tiles, at, by, x);
    kept = { key: rows[to].key, x };
    return to;
  }
  const rowOf = (key: string | null | undefined) => rows.find((r) => r.key === key);

  /** A row has a picture, or the sign in its place: not a separator, nor (but as a tile) what stands under a mod or a
   *  page's name. */
  const hasPicture = (row: Row) => pictures && !row.entry.isSeparator && !row.part && (grid || row.label === undefined);
  const heightOf = (row: Row) => (hasPicture(row) ? PICTURE_ROW_HEIGHT : ROW_HEIGHT);
  /** Where the rows stand: a separator with its mods is a block. */
  const starts = $derived(blockStarts(rows, OUTPUT_KEY));
  const tiles = $derived.by((): TileLayout | null => {
    if (!grid || !areaWidth) return null;
    const at = { left: inset, width: areaWidth - 2 * inset, ...(cards ? ON_CARDS : PLAIN) };
    return layOutTiles(
      starts,
      rows.map((r) => !r.entry.isSeparator),
      at,
    );
  });
  const layout = $derived(tiles ?? layOut(starts, rows.map(heightOf), cards ? ON_CARDS : PLAIN));
  /** The rows in the page (virtual: tree.ts shownIn). */
  const room = $derived(findOpen ? FIND_ROOM : 0);
  const shownRange = $derived(shownIn(layout, scrollTop - room, viewHeight, tiles ? 2 * tiles.columns : undefined));
  const shownRows = $derived(rows.slice(shownRange.first, shownRange.last));
  /** The cards in the page. */
  const shownBlocks = $derived(
    cards ? layout.blocks.filter((b) => b.first < shownRange.last && b.last > shownRange.first) : [],
  );
  const bottomOf = (i: number) => layout.tops[i] + layout.heights[i];
  /** The room above row `i`, after the one before it. */
  const roomAbove = (i: number) => layout.tops[i] - bottomOf(i - 1);
  const spaceAbove = $derived(room + (layout.tops[shownRange.first] ?? 0));
  const spaceBelow = $derived(shownRange.last ? layout.height - bottomOf(shownRange.last - 1) : layout.height);
  // (scrolled, the rows stay where they are while the find box makes its room or gives it back)
  let roomMade = 0;
  $effect(() => {
    const by = room - roomMade;
    roomMade = room;
    if (by && untrack(() => scrollTop) > 0) scroller?.scrollBy(0, by);
  });
  const stickyHeight = $derived(layout.pad + ROW_HEIGHT);
  /** The separator that stays at the top over its mods, and how far the next one pushes it up. */
  const sticky = $derived.by(() => {
    const top = scrollTop - room;
    const block = top > 0 ? blockAt(layout, top) : undefined;
    if (!block || block.top === top || !rows[block.first].entry.isSeparator) return null;
    return { row: rows[block.first], i: block.first, up: Math.min(0, block.bottom - top - stickyHeight) };
  });

  /** The mods that win over the selected ones or lose to them, by name: their rows are tinted (#57); or those of the
   *  conflict that is looked at in another view (#130). */
  const marks = $derived.by((): Record<string, Standing> => {
    if (looked) return looked;
    const names = [...selectedThere(), ...selectedEntries()].filter((e) => !e.isSeparator).map((e) => e.name);
    if (list.selection.has(OUTPUT_KEY)) names.push(OUTPUT.name);
    return standings(conflicts, new Set(names));
  });
  /** How many of a separator's mods stand so to the selected ones. */
  const markedIn = (group: Entry[], as: Standing) => group.filter((e) => marks[e.name] === as).length;
  /** How a row stands to the selected ones: a folded one for the mods in it. */
  function markOf(row: Row): Standing | undefined {
    const inside = folded(row) ? (row.page?.files ?? row.group) : [];
    const own = row.page || row.entry.isSeparator ? [] : [row.entry];
    const all = new Set([...own, ...inside].flatMap((e) => marks[e.name] ?? []));
    return all.size > 1 ? 'both' : [...all][0];
  }
  /** The marks beside the scrollbar, by row (the editor's overview ruler); a folded separator stands for its mods. */
  const ruler = $derived(
    rows.flatMap((row, i) => {
      const as = row.part ? undefined : markOf(row);
      return as ? [{ i, as }] : [];
    }),
  );

  /** Brings mods in sight, unless one of them is; a folded separator stands for its mods. */
  export function bring(names: string[]) {
    if (!scroller?.clientHeight) return;
    const at = names
      .map((name) =>
        rows.findIndex((row) =>
          row.page || row.entry.isSeparator
            ? folded(row) && (row.page?.files ?? row.group).some((e) => e.name === name)
            : !row.part && row.entry.name === name,
        ),
      )
      .filter((i) => i >= 0);
    const top = scroller.scrollTop - room;
    const inSight = (i: number) => layout.tops[i] >= top + stickyHeight && bottomOf(i) <= top + viewHeight;
    if (!at.length || at.some(inSight)) return;
    revealRow(Math.max(...at));
    revealRow(Math.min(...at));
  }

  /** The active row changed while the list was hidden. */
  let revealLater = false;
  $effect(() => {
    if (viewHeight === 0 || !revealLater) return;
    revealLater = false;
    untrack(() => revealRow(rows.findIndex((r) => r.key === list.focused)));
  });

  /** Scrolls row `index` into view, as little as needed (listView.ts reveal). */
  function revealRow(index: number) {
    if (!scroller || index < 0) return;
    // (behind a page that has its place, the list has no height and can't scroll: as it shows again)
    if (!scroller.clientHeight) return void (revealLater = true);
    // (a mod isn't left under its separator's sticky row)
    const block = blockAt(layout, layout.tops[index]);
    const covered = block && index > block.first && rows[block.first].entry.isSeparator ? stickyHeight : 0;
    const to = revealIn(layout, index, scroller.scrollTop - room, scroller.clientHeight, covered) + room;
    if (to !== scroller.scrollTop) scroller.scrollTop = to;
    // (the window follows at once, so the row is in the page before the next tick)
    scrollTop = scroller.scrollTop;
  }

  function toggleEntry(entry: Entry) {
    ontoggle(entry.name, !entry.enabled);
  }

  /** The entries selected, in list order. */
  function selectedEntries(): Entry[] {
    const ofPages = new Set(pages.flatMap((g) => (list.selection.has(g.key) ? g.files.map(keyOf) : [])));
    return entries.filter((e) => list.selection.has(keyOf(e)) || ofPages.has(keyOf(e)));
  }
  /** Those of the game's folder. */
  const selectedThere = () => there.filter((e) => list.selection.has(keyOf(e)));
  /** The row the focus is on, as an entry (a part: its mod). */
  const focusedEntry = () => {
    const row = rowOf(list.focused);
    return row?.page?.files[0] ?? row?.entry ?? null;
  };

  /** The right-click menu: the row under the pointer (or the focused one, from the keyboard) and the selection, as
   *  VS Code's Explorer makes them (explorerView.ts onContextMenu, checked live). */
  function rowMenu(target: Element, keyboard: boolean): MenuEntry[] | null {
    if (renaming || noting) return null;
    const key = keyboard && target === tree ? list.focused : target.closest<HTMLElement>('[data-key]')?.dataset.key;
    const row = key ? rows.find((r) => r.key === key) : undefined;
    if (!row) {
      list.clear();
      return menu(null, []);
    }
    const own = row.part ? rows.find((r) => !r.part && r.entry === row.entry) : row;
    if (!own) return null;
    if (showsAvailable) {
      list.focus(own.key, 'alone');
      return availableMenu(own.entry);
    }
    if (own.arriving) {
      list.focus(own.key, 'alone');
      return arrivingMenu(own.arriving);
    }
    if (own.entry === OUTPUT) {
      list.focus(own.key, 'alone');
      return outputMenu();
    }
    if (own.entry === IN_GAME) {
      list.focus(own.key, 'alone');
      return thereMenu(there, true);
    }
    list.aim(own.key);
    if (own.entry.there) return thereMenu(selectedThere(), false);
    if (own.page) {
      if (list.selection.size > 1) return menu(own.page.files[0], selectedEntries());
      const shows = {
        label: folded(own) ? 'Show Its Files' : 'Hide Its Files',
        disabled: filtering,
        run: () => fold(own),
      };
      return [shows, 'separator', ...filesMenu(own.page)];
    }
    return menu(own.entry, selectedEntries());
  }

  function arrivingMenu({ cancel, resume, failed, retry }: Arriving): MenuEntry[] {
    if (failed)
      return [
        ...(retry ? [{ label: 'Retry', run: retry }] : []),
        { label: 'Remove', keybinding: 'Del', run: () => cancel?.() },
      ];
    return [
      ...(resume ? [{ label: 'Resume', run: resume }] : []),
      { label: 'Cancel', keybinding: 'Del', disabled: !cancel, run: () => cancel?.() },
    ];
  }

  // --- Rename in place (explorerView.ts / explorerViewer.ts renderInputBox)
  /** The row being renamed (its key), its text and the problem with it. */
  let renaming = $state<string | null>(null);
  let newName = $state('');
  const renamed = $derived(renaming ? rows.find((r) => r.key === renaming)?.entry : undefined);
  const renameProblem = $derived(
    renamed
      ? nameProblem(
          renamed.isSeparator ? 'separator' : 'mod',
          newName,
          entries.filter((e) => e !== renamed && e.isSeparator === renamed.isSeparator).map((e) => e.name),
          !renamed.isSeparator,
        )
      : null,
  );

  /** Starts renaming an entry in place (F2, the menu's Rename...): its whole name selected. */
  export function rename(entry: Entry) {
    if (!mayedit()) return;
    const key = keyOf(entry);
    if (!entry.isSeparator) unfoldGroup(entry.name);
    list.aim(key);
    newName = entry.name;
    renaming = key;
  }

  /** The new row's key until it comes back from the core: then it takes the focus and the selection. */
  let made: string | null = null;
  $effect(() => {
    const row = rows.find((r) => r.key === made); // (rows read first: the effect follows them)
    if (row) untrack(() => ((made = null), list.focus(row.key, 'alone')));
  });

  /** New Mod... and New Separator...: a new row above `above` (null: at the end), its name typed in place as VS Code's
   *  New Folder does (explorerView.ts setEditable, checked live). */
  export async function newRow(kind: 'mod' | 'separator', above: Entry | null) {
    if (!mayedit()) return;
    filters = []; // (a filter would leave it out)
    onlyMatches = false;
    const row = kind === 'mod' ? NEW_MOD : NEW_SEPARATOR;
    const group = entries.slice(0, placeOf(above)).findLast((e) => e.isSeparator)?.name;
    if (kind === 'mod' && group && collapsed[group]) oncollapsed({ ...collapsed, [group]: false });
    adding = { row, above };
    newName = '';
    renaming = keyOf(row);
    await tick();
    revealRow(rows.findIndex((r) => r.key === renaming));
  }

  /** Ends renaming: `keep` keeps a good new name (Enter, leaving the box); a bad one is dropped, as VS Code does. */
  function endRename(keep: boolean) {
    const entry = renamed;
    const name = newName.trim();
    const place = adding;
    const valid = keep && !!entry && !renameProblem && !!name;
    renaming = null;
    adding = null;
    tree?.focus();
    if (place) {
      // (the new row takes the focus and the selection, as a new folder does)
      if (!valid) return;
      made = keyOf({ ...place.row, name });
      const above = place.above && (entries[placeOf(place.above)] ?? null);
      if (place.row === NEW_MOD) onnewmod(name, above);
      else onnewseparator(name, above);
      return;
    }
    if (!keep || !entry || renameProblem || name === entry.name) return;
    // (the row keeps the focus and the selection under its new name, as the Explorer's does)
    const key = keyOf({ ...entry, name });
    list.focus(key, 'alone');
    if (entry.isSeparator && collapsed[entry.name]) oncollapsed({ ...collapsed, [name]: true });
    onrename(entry, name);
  }

  /** What a separator is called among the folded ones. */
  const foldName = (entry: Entry) => (entry === IN_GAME ? IN_GAME_FOLD : entry.name);
  function fold({ entry, page }: Row, open?: boolean) {
    if (!entry.isSeparator && !page) openParts[entry.name] = open === undefined ? !openParts[entry.name] : open;
    else if (!filtering) {
      const name = page ? pageFold(page.id) : foldName(entry);
      oncollapsed({ ...collapsed, [name]: open === undefined ? !collapsed[name] : !open });
    }
  }

  /** The row stands for an entry of the load order. */
  const isListed = (row: Row) =>
    !row.page && row.entry !== OUTPUT && row.entry !== IN_GAME && !row.entry.there && !row.arriving && !showsAvailable;
  /** Whether a row can fold (a separator, a mod with parts) and is folded. */
  const foldable = (row: Row) => !row.part && (row.entry.isSeparator || !!row.page || (!!row.entry.parts && !grid));
  const folded = (row: Row) =>
    row.page
      ? row.page.folded
      : row.entry.isSeparator
        ? !filtering && !!collapsed[foldName(row.entry)]
        : !openParts[row.entry.name];

  /** Whether a part is used in this profile. */
  function isChosen(entry: Entry, part: Part): boolean {
    const c = entry.parts?.choice;
    return !!c && ('modules' in c ? c.modules.includes(part.folder) : c.variant === part.folder);
  }

  /** Ticks a module on or off, or uses a variant (a required module stays on: lib/modules.ts). */
  function choosePart(entry: Entry, part: Part) {
    const parts = entry.parts;
    if (!parts || part.required) return;
    if (parts.kind === 'variants') {
      if (!isChosen(entry, part)) onparts(entry.name, { variant: part.folder });
      return;
    }
    const on = 'modules' in parts.choice ? parts.choice.modules : [];
    onparts(entry.name, { modules: ticked(parts.list, on, part) });
  }

  /** What a mod with parts shows after its name: "3/6" modules on, or the variant used. */
  function partsLabel(entry: Entry): string {
    const c = entry.parts?.choice;
    if (!c || !entry.parts) return '';
    return 'modules' in c ? `${c.modules.length}/${entry.parts.list.length}` : c.variant;
  }

  /** The press was on the only selected row, the list focused: a click on its name renames it (lib/slowclick.ts), but
   *  for rows a click folds. */
  let pressedAgain = false;
  readDoubleClickTime();

  /** Mouse selection (listWidget.ts MouseController): click, Ctrl+click, Shift+click. */
  function rowClick(e: MouseEvent, row: Row) {
    if (foldable(row) && (e.target as Element).closest('.twistie')) {
      // (the chevron only folds, the selection stays: abstractTree.ts TreeNodeListMouseController.onViewPointer)
      fold(row);
      return;
    }
    const renames = !foldable(row) && isListed(row);
    if (pressedAgain && e.detail === 1 && renames && (e.target as Element).closest('.name'))
      slowClick(() => rename(row.entry));
    if (row.part) list.focus(row.key);
    // (a separator or a mod with parts folds with a single click, as folders do with workbench.tree.expandMode
    // "singleClick")
    else if (list.click(e, row.key) && foldable(row)) fold(row);
  }

  /** Opens a mod's page, or Game Output's window. */
  function open(row: Row, tab?: ModWindowTab) {
    if (row.entry === OUTPUT) onopen(null, tab);
    else if (row.page) onopen(row.page.files[0], tab);
    else if (row.entry.there) onopenthere(row.entry);
    else if (!row.entry.isSeparator && !row.part && isListed(row)) onopen(row.entry, tab);
  }
  function rowDoubleClick(e: MouseEvent, row: Row) {
    const at = e.target as Element;
    if (e.ctrlKey || e.shiftKey || at.closest('button, input, .twistie')) return;
    const note = at.closest('.notes') !== null;
    if (note && !row.entry.isSeparator && !row.part && isListed(row)) {
      if (!(row.entry.notes ?? '').includes('\n')) return startNote(row);
    }
    open(row, note ? 'notes' : undefined);
  }

  // --- A mod's note typed in its Notes cell, as a name is (RenameBox)
  let noting = $state<string | null>(null);
  let newNote = $state('');
  function startNote(row: Row) {
    list.aim(row.key);
    newNote = row.entry.notes ?? '';
    noting = row.key;
  }
  /** Ends it: `keep` (Enter, leaving the box) keeps a changed note; an empty one clears it. */
  function endNote(keep: boolean) {
    const entry = rows.find((r) => r.key === noting)?.entry;
    noting = null;
    tree?.focus();
    const notes = newNote.trim();
    if (keep && entry && notes !== (entry.notes ?? '').trim()) onnotes(entry, notes);
  }

  /** The conflicts note's hover. */
  function conflictTip(shared: { wins: number; loses: number; overridden?: boolean }): string {
    const files = (n: number) => plural(n, 'file');
    if (shared.overridden)
      return 'Every file of it comes from other mods: the game gets nothing from it. Click to see them in Conflicts.';
    const parts = [
      shared.wins && `the game gets ${files(shared.wins)} from it that other mods have too`,
      shared.loses && `${files(shared.loses)} of it come from other mods`,
    ].filter(Boolean);
    return `${parts.join('; ')}. Click to see them in Conflicts.`.replace(/^./, (c) => c.toUpperCase());
  }

  /** The rules that name a mod, the first few. */
  const ruleTip = (rules: string[]) => `${nameLines(rules, 'rule')}\nClick to see them in the Conflicts tab.`;

  /** A row's name for a screen reader: what it is and what its flags say, not all its cells. */
  function spoken(row: Row): string {
    const { entry, part } = row;
    if (part) return part.folder;
    if (row.arriving) return `${entry.name}, ${row.arriving.detail}`;
    if (entry === OUTPUT) return entry.name;
    if (entry.isSeparator) return `${entry.name} ${groupCount(row)}`;
    if (row.page) return `${row.page.name}, ${filesCount(row.page.files)}`;
    const f = flagsOf(entry);
    const says = [
      entry.there && signText(entry.there),
      f.update !== undefined && (entry.there ? thereUpdate(entry.there) : updateText(f.update)),
      f.possible && 'possible update',
      f.retired && 'no longer on its page',
      warns(f) && checkText(entry),
      f.conflicts && `conflicts: ${plural(f.conflicts.wins, 'file')} won, ${f.conflicts.loses} lost`,
      f.rules && plural(f.rules.length, 'conflict rule'),
      entry.changes && 'changed by you',
    ];
    return [entry.name, entry.version, ...says].filter(Boolean).join(', ');
  }

  /** The update note's hover (#11): the update and the files, a few named. */
  function updateTip(note: UpdateNote): string {
    const files = [...note.changed, ...note.gone.map((f) => `${f} (removed)`)];
    const shown = files.slice(0, 8).map((f) => `  ${f}`);
    if (files.length > shown.length) shown.push(`  and ${files.length - shown.length} more`);
    return [
      `The game's update (build ${note.from} to ${note.to}) changed files this mod replaces:`,
      ...shown,
      'Update the mod, or check that it still works. The note goes when its files change.',
    ].join('\n');
  }

  /** The update flag's hover. */
  const updateText = updateLabel;
  const POSSIBLE_TEXT = 'A newer file could be its update: click to say whether it is';
  const RETIRED_TEXT = 'Its page no longer offers this file, and names no newer one. It keeps working as it is.';
  /** The locked checkbox of a mod in the game's folder. */
  const thereOn = ({ from, enabled }: GameMod) =>
    from
      ? `${enabled ? 'On' : 'Off'} in the game: its own mod browser says so`
      : 'The game takes it from its folder in every profile. Moved to Stroma, it can be turned off.';
  /** What the sign of a mod in the game's folder says, and its update flag. */
  const signText = ({ from }: GameMod) =>
    from ? `Installed by the game from ${from}` : "Put into the game's folder by hand";
  const thereUpdate = ({ from }: GameMod) => `${from} has a newer version: the game updates it in its own mod browser`;
  /** The warning flag's hover: every reason it shows, one after the other. */
  const checkText = (entry: Entry) =>
    [
      entry.brokenRecord && `${entry.brokenRecord}.\nOpen Mod.toml in its menu opens it.`,
      entry.trouble &&
        `${entry.trouble.why}\nLaunches leave it out.${isOutside(entry.trouble) ? '' : ' Files > Choose Where Its Files Go... in its menu sorts them.'}${entry.trouble.kind === 'to-restore' ? ' Files > Get Its Files... in its menu shows what is needed.' : ''}`,
      entry.missing && "Its folder is gone from the game's Mods folder",
      entry.updateNote && !entry.missing && updateTip(entry.updateNote),
      flagsOf(entry).unfit?.join('\n'),
      flagsOf(entry).outdated && outdatedText(flagsOf(entry).outdated!),
      ...unmet(entry).map(unmetText),
      ...openAsks(entry).map(askText),
    ]
      .filter(Boolean)
      .join('\n\n');
  /** A column's text, for those that show one. */
  function cellText(entry: Entry, id: ColumnId): string {
    switch (id) {
      case 'nexus-id':
        return `${entry.nexusId ?? ''}`;
      case 'installed':
        return entry.installed ? new Date(entry.installed).toLocaleDateString() : '';
      case 'size':
        return sizes[entry.name] === undefined ? '' : bytes(sizes[entry.name]);
      case 'flags':
        return '';
      case 'notes':
        return entry.notes?.trimStart().split('\n')[0] ?? '';
      default:
        return `${entry[id] ?? ''}`;
    }
  }
  /** A separator's count: its mods, and how many of them are on when some aren't. */
  function groupCount({ group, hidden = 0 }: Row): string {
    const on = group.filter((e) => e.enabled).length;
    const all = group.length + hidden;
    return on === all ? `${on}` : `${on} of ${all} on`;
  }

  /** A page's group's: "3 files", "2 of 3 files on". */
  function filesCount(files: Entry[]): string {
    const on = files.filter((e) => e.enabled).length;
    return on === files.length ? plural(on, 'file') : `${on} of ${plural(files.length, 'file')} on`;
  }
  /** What a group's cell says: what all its files have in common, their priorities, and their size together. */
  function filesText(files: Entry[], id: ColumnId): string {
    if (id === 'priority') return priorities(files);
    if (id === 'size') return files.some((e) => sizes[e.name] === undefined) ? '' : bytes(sumOf(files));
    const texts = new Set(files.map((e) => cellText(e, id)));
    return texts.size === 1 ? [...texts][0] : '';
  }
  const sumOf = (files: Entry[]) => files.reduce((sum, e) => sum + sizes[e.name], 0);
  /** A folded group's conflicts, as if it were one mod. */
  const filesConflicts = (files: Entry[]) =>
    files.reduce(
      ({ wins, loses }, { name }) => ({
        wins: wins + (flags[name]?.conflicts?.wins ?? 0),
        loses: loses + (flags[name]?.conflicts?.loses ?? 0),
      }),
      { wins: 0, loses: 0 },
    );

  /** Keys while the list has the focus: a mod's own, the tree's folding, then every list's (lib/list.svelte.ts). */
  function treeKeydown(e: KeyboardEvent) {
    if (e.target !== tree) return;
    const at = rows.findIndex((r) => r.key === list.focused);
    const row = rows[at];
    const press = pressOf(e);
    if (press === 'ctrl+z' || press === 'ctrl+y' || press === 'ctrl+shift+z') {
      e.preventDefault();
      onundo(press !== 'ctrl+z');
    } else if ((row && modKey(e, row)) || foldKey(e, row, at)) e.preventDefault();
    else list.keydown(e);
  }

  /** The keys that act on the row's mod, or on those selected. */
  function modKey(e: KeyboardEvent, row: Row): boolean {
    const press = pressOf(e);
    const isOutput = row.entry === OUTPUT;
    const own = row.part || !isListed(row) ? null : row.entry;
    const its = row.page?.files ?? (own && [own]);
    // (the selection when the row is in it, else the row alone: files.ts getContext. What is selected out of sight isn't
    // deleted by a key pressed on another row)
    const picked = its && (list.selection.has(row.key) ? selectedEntries() : its);
    if (press === 'f2' && own) void rename(own);
    else if (press === 'delete' && picked) ondelete(picked);
    // (whole names, also of a page's files, and all of a group's)
    else if (press === 'ctrl+c' && picked) void copyText(picked.map((e) => e.name).join('\r\n'));
    else if (press === 'delete' && isOutput) ondeleteoutput();
    else if (press === 'shift+alt+r' && row.entry.there)
      onrevealthere(list.selection.has(row.key) ? selectedThere() : [row.entry]);
    else if (press === 'space' && picked && list.selection.has(row.key) && list.selection.size > 1) onturn(picked);
    else if (press === 'space' && row.entry === IN_GAME) fold(row);
    else if (press === 'space' && row.page) ontogglefiles(row.page.files);
    else if (press === 'ctrl+enter' && row.page) onlarge(row.page.files[0]);
    else if (press === 'delete' && row.arriving) row.arriving.cancel?.();
    else if (press === 'ctrl+enter' && own && !own.isSeparator && !isOutput) onlarge(own);
    else if (press === 'shift+alt+r' && picked) onreveal(picked);
    else if ((press === 'alt+up' || press === 'alt+down') && picked) {
      if (ordered && !filtering) onnudge(picked, press === 'alt+up' ? -1 : 1);
    } else if (press === 'space' && isListed(row)) {
      if (row.part) choosePart(row.entry, row.part);
      else if (row.entry.isSeparator) fold(row);
      else toggleEntry(row.entry);
    } else return false;
    return true;
  }

  /** Left and Right fold and go between a group and its rows; with Ctrl, Left folds every separator. */
  function foldKey(e: KeyboardEvent, row: Row | undefined, at: number): boolean {
    const press = pressOf(e);
    if (press === 'ctrl+left') {
      const all = [...entries.filter((s) => s.isSeparator).map((s) => s.name), ...pages.map((g) => pageFold(g.id))];
      if (!filtering)
        oncollapsed(Object.fromEntries([...(there.length ? [IN_GAME_FOLD] : []), ...all].map((name) => [name, true])));
      const over = row && row.depth > 0 && rows.slice(0, at).findLast((r) => r.depth === 0);
      if (over) list.focus(over.key);
      return true;
    }
    if (!row || (press !== 'left' && press !== 'right')) return false;
    // (among tiles they go to the next one; a separator still folds, before they go on)
    if (grid) {
      const folds = row.entry.isSeparator && !filtering && folded(row) === (press === 'right');
      if (folds) fold(row, press === 'right');
      return folds;
    }
    if (press === 'left') {
      if (foldable(row) && !folded(row)) fold(row, false);
      else {
        const parent = rows.slice(0, at).findLast((r) => r.depth < row.depth);
        if (parent) list.focus(parent.key);
      }
    } else if (foldable(row)) {
      if (folded(row)) fold(row, true);
      else if (rows[at + 1]?.depth === row.depth + 1) list.focus(rows[at + 1].key);
    }
    return true;
  }

  function pointerDown(e: PointerEvent, row: Row) {
    pressedAgain =
      !row.part &&
      !(e.ctrlKey || e.shiftKey || e.altKey) &&
      document.activeElement === tree &&
      list.selection.size === 1 &&
      list.selection.has(row.key);
    if (
      adding ||
      !(isListed(row) || row.entry.there || row.page) ||
      row.part ||
      e.button !== 0 ||
      (e.target instanceof Element && e.target.closest('.checkbox, .actions'))
    )
      return;
    drag.press(e, () => {
      if (row.entry.there) {
        const mods = list.selection.has(row.key) ? selectedThere() : [row.entry];
        const label = mods.length === 1 ? row.entry.name : plural(mods.length, 'mod');
        return { dragged: { kind: 'mods', game, put: (at) => onmovein(mods, at) }, label };
      }
      const its = row.page?.files ?? [row.entry];
      const dragged = list.selection.has(row.key) ? selectedEntries() : its;
      const mods = dragged.every((d) => !d.isSeparator);
      const count = mods ? plural(dragged.length, 'mod') : `${dragged.length} selected`;
      return {
        dragged: { kind: 'entries', of: list, entries: dragged },
        label: dragged.length === its.length ? row.entry.name : count,
      };
    });
  }

  /** The row the pointer is over, and how far down in it (across, in a tile). */
  function overRow(element: HTMLElement, x: number, y: number): { i: number; fraction: number } {
    const box = element.getBoundingClientRect();
    const i = rows.findIndex((r) => r.key === element.dataset.key);
    const across = grid && !rows[i]?.entry.isSeparator;
    return { i, fraction: across ? (x - box.left) / box.width : (y - box.top) / box.height };
  }
  /** The same between two groups or beside the rows: the row at that height, or the end of the one above; below all of
   *  them none (-1), which is the list's end. */
  function besideRows(x: number, y: number): { i: number; fraction: number } {
    const box = tree?.getBoundingClientRect();
    const at = y - (box?.top ?? 0) - room;
    if (at >= layout.height) return { i: -1, fraction: 1 };
    if (tiles) {
      const across = x - (box?.left ?? 0);
      const i = Math.max(0, tileAt(tiles, across, at));
      if (!rows[i].entry.isSeparator)
        return { i, fraction: Math.min(1, Math.max(0, (across - tiles.lefts[i]) / tiles.widths[i])) };
    }
    const i = Math.max(0, rowAtY(layout, at));
    return { i, fraction: Math.min(1, Math.max(0, (at - layout.tops[i]) / layout.heights[i])) };
  }

  /** Where the drag over the list would land. */
  let landing = $state<Landing | null>(null);
  /** The row it is over. */
  let landingOver = $state(-1);
  const drops: DropPlace = {
    scrolls: 'y',
    leave: () => (landing = null),
    over(dragged, { x, y, element }) {
      landing = null;
      if ((dragged.kind !== 'entries' && dragged.kind !== 'mods') || showsAvailable || adding) return null;
      // (taking a mod over from another profile is the comparison's: #166)
      if (dragged.kind === 'entries' && dragged.of !== list) return { accept: false };
      // (files are installed while the game runs too, at the end)
      if (locked) return dragged.kind === 'mods' && dragged.files ? null : { accept: false, says: locked };
      // (files without an archive among them are of no game: the window says why they can't be installed)
      if (dragged.kind === 'mods' && dragged.game !== game)
        return dragged.files ? null : { accept: false, says: 'From another game' };
      const over = element.closest<HTMLElement>('[data-key]');
      const { i, fraction } = over ? overRow(over, x, y) : besideRows(x, y);
      landingOver = i;
      const row = rows[i];
      const moving = dragged.kind === 'entries' ? dragged.entries : [];
      const groups = moving.some((e) => e.isSeparator);
      const open =
        row && (row.entry.isSeparator || row.page) && folded(row)
          ? { key: row.key, run: () => folded(row) && fold(row, true) }
          : undefined;
      if (ordered) {
        const joins = moving.length ? samePage(moving) : null;
        const lands = landingAt(entries, rows, i, fraction, { folded: filtering ? {} : collapsed, groups, joins });
        const moved = moving.length ? movedTogether(entries, moving, lands.to) : null;
        if (moving.length && !moved) return { accept: false, open };
        landing = lands;
        // (what a filter hides isn't seen to be below the line; what is new has no place yet)
        const change = moved && pageChange(entries, moved, moving, pageNames);
        return { accept: true, open, says: change ?? (filtering || !moving.length ? lands.says : undefined) };
      }
      // (the rows aren't in the load order: between two of them means nothing, a separator means its group's end)
      const name = row?.entry.name;
      if (!row?.entry.isSeparator && dragged.kind === 'mods') {
        landing = { to: entries.length, into: null, says: 'at the end' };
        return { accept: true, says: landing.says };
      }
      if (!row?.entry.isSeparator || groups)
        return { accept: false, open, says: 'Sort by Priority to put it in order' };
      const to = groupEnd(entries, name);
      if (moving.length && !movedTogether(entries, moving, to)) return { accept: false, open };
      landing = { to, into: row.key, says: `into ${name}` };
      return { accept: true, open, says: landing.says };
    },
    drop(dragged) {
      if (!landing) return;
      if (dragged.kind === 'entries') onmove(dragged.entries, entries[landing.to] ?? null);
      else if (dragged.kind === 'mods') dragged.put(placeAt(entries, landing.to));
    },
  };

  /** The list with nothing in it yet takes what is new. */
  const emptyDrops: DropPlace = {
    over: (dragged) =>
      dragged.kind === 'mods' && dragged.game === game && !dragged.files
        ? { accept: true, says: 'into the profile' }
        : null,
    drop: (dragged) => dragged.kind === 'mods' && dragged.put(placeAt(entries, 0)),
  };

  // The rows changed under a drag (an install finished, Steam updated the game): it is aimed again; without what it drags
  // it ends.
  $effect(() => {
    void rows;
    untrack(() => {
      const { dragged } = drag;
      if (dragged?.kind !== 'entries' || dragged.of !== list) return void drag.again();
      const there = new Set(entries.map(keyOf));
      if (dragged.entries.every((e) => there.has(keyOf(e)))) void tick().then(() => drag.again());
      else drag.end(false);
    });
  });
  // (a drag of its rows ends with the list)
  $effect(() => () => drag.dragged?.kind === 'entries' && drag.dragged.of === list && drag.end(false));

  /** The landing line at row `i` ({@link landingEdge}); none while the drag goes into a group. */
  function dropEdge(i: number): 'before' | 'after' | null {
    if (!landing || landing.into) return null;
    const edge = landingEdge(rows, i, landing.to);
    if (!tiles) return edge;
    // (between the last tile of a line and the first of the next: at the one the pointer is over)
    const turns = (at: number) =>
      at >= 0 && at + 1 < rows.length && tiles.tops[at] !== tiles.tops[at + 1] && !rows[at].entry.isSeparator;
    if (edge === 'before' && landingOver === i - 1 && turns(i - 1)) return null;
    if (landingOver === i && turns(i) && landingEdge(rows, i + 1, landing.to) === 'before') return 'after';
    return edge;
  }
</script>

<!-- `short`: what a page's file is called under its group; a match in what that leaves out shows the whole name. -->
{#snippet label(entry: Entry, found: Match[] | undefined, short = entry.name)}
  {const about = $derived(entry.there?.about)}
  {const cut = $derived(entry.name.length - short.length)}
  {const whole = $derived(cut > 0 && !!found?.some((m) => m.start < cut))}
  <span
    class="name"
    {@attach hover({ text: about ? `${entry.name}\n${about}` : entry.name, whenCut: !about && (!cut || whole) })}
  >
    {#if found && cut && !whole}
      {const isCurrent = $derived(hitNames[current] === entry.name)}
      {#each pieces( short, found.map(({ start, end }) => ({ start: start - cut, end: end - cut })) ) as piece}
        {#if piece.match}<mark class={{ current: isCurrent }}>{piece.text}</mark>{:else}{piece.text}{/if}
      {/each}
    {:else if found}
      {const isCurrent = $derived(hitNames[current] === entry.name)}
      {#each pieces(entry.name, found) as piece}
        {#if piece.match}<mark class={{ current: isCurrent }}>{piece.text}</mark>{:else}{piece.text}{/if}
      {/each}
    {:else}
      {short}
    {/if}
  </span>
{/snippet}

{#snippet renameBox(entry: Entry)}
  <div class="rename-place">
    <RenameBox
      bind:value={newName}
      label={entry === NEW_MOD
        ? 'Type the name of the new, empty mod.'
        : entry === NEW_SEPARATOR
          ? 'Type the separator name.'
          : 'Type the new name.'}
      placeholder={entry === NEW_MOD ? 'Name of the new, empty mod' : undefined}
      problem={renameProblem}
      onend={endRename}
    />
  </div>
{/snippet}

{#snippet flag(icon: string, kind: string, text: string)}
  <span class="codicon codicon-{icon} {kind}" role="img" aria-label={text} {@attach hover({ text })}></span>
{/snippet}

<!-- A flag that does something about what it says. -->
{#snippet flagButton(icon: string, kind: string, label: string, text: string, run: () => void)}
  <button
    class="codicon codicon-{icon} {kind}"
    tabindex="-1"
    aria-label={label}
    {@attach hover({ text })}
    onclick={(e) => {
      e.stopPropagation();
      run();
    }}
    ondblclick={(e) => e.stopPropagation()}
  ></button>
{/snippet}

{#snippet conflictsFlag(entry: Entry, conflicts: { wins: number; loses: number })}
  {const as = $derived(standing(conflicts))}
  {@render flagButton(STANDING_ICONS[as], as, 'Conflicts', conflictTip(conflicts), () => onconflicts(entry))}
{/snippet}

{#snippet twistie(row: Row)}
  <span class={['twistie', { collapsible: foldable(row), collapsed: foldable(row) && folded(row) }]}>
    {#if foldable(row)}<span class="codicon codicon-chevron-down"></span>{/if}
  </span>
{/snippet}

<!-- A separator: across the columns, its count after its name (typed in its own row, not in the `pinned` one). -->
{#snippet separatorRow(row: Row, pinned: boolean)}
  {@render twistie(row)}
  {#if renaming === row.key && !pinned}
    {@render renameBox(row.entry)}
  {:else}
    {@render label(row.entry, undefined)}
    <span class="label-description">{groupCount(row)}</span>
    <span class="spacer"></span>
    {#if folded(row)}
      {#each STANDINGS as [as, text] (as)}
        {const n = $derived(markedIn(row.group, as))}
        {#if n}<span class="sum">{@render flag(STANDING_ICONS[as], as, text)}{n}</span>{/if}
      {/each}
      {const updates = $derived(row.group.filter((e) => flagsOf(e).update !== undefined).length)}
      {const checks = $derived(
        row.group.filter((e) => flagsOf(e).check || flagsOf(e).broken || flagsOf(e).needs?.length).length,
      )}
      {#if updates}
        <span class="sum">{@render flag('cloud-download', 'update', 'Updates available')}{updates}</span>
      {/if}
      {#if checks}<span class="sum">{@render flag('warning', 'check', 'Mods to check')}{checks}</span>{/if}
    {/if}
  {/if}
{/snippet}

<!-- A mod's module or variant: its tick and name in the Name column. -->
{#snippet partRow(entry: Entry, part: Part)}
  {const chosen = $derived(isChosen(entry, part))}
  {const radio = $derived(entry.parts?.kind === 'variants')}
  <div class="cell on"><span class="indent guide"></span></div>
  <div class="cell">
    <button
      class={['checkbox monaco-checkbox', { radio, checked: chosen, locked: part.required }]}
      tabindex="-1"
      role={radio ? 'radio' : 'checkbox'}
      aria-checked={chosen}
      aria-disabled={part.required}
      aria-label="{part.folder}{partNote(part) && ` (${partNote(part)})`}"
      onclick={(e) => {
        e.stopPropagation();
        choosePart(entry, part);
      }}
    >
      {#if chosen && !radio}<span class="codicon codicon-check"></span>{/if}
    </button>
    <span class="name" {@attach hover({ text: part.folder, whenCut: true })}>{part.folder}</span>
    {#if partNote(part)}<span class="label-description">{partNote(part)}</span>{/if}
  </div>
{/snippet}

{#snippet modRow(row: Row)}
  {const entry = $derived(row.entry)}
  <div class="cell on">
    {#if !showsAvailable}
      {#if row.depth > 0}<span class="indent guide"></span>{/if}
      {#if row.label !== undefined && row.depth > 1}<span class="indent guide second"></span>{/if}
      {@render twistie(row)}
      <button
        class={['checkbox monaco-checkbox', { locked: entry.there }]}
        tabindex="-1"
        role="checkbox"
        aria-checked={entry.enabled}
        aria-disabled={!!entry.there}
        aria-label={entry.name}
        {@attach hover({ text: entry.there ? thereOn(entry.there) : '' })}
        onclick={(e) => {
          if (entry.there || entry === NEW_MOD) return;
          e.stopPropagation();
          toggleEntry(entry);
        }}
      >
        {#if entry.enabled}<span class="codicon codicon-check"></span>{/if}
      </button>
    {/if}
  </div>
  <div class="cell">
    {#if hasPicture(row)}<ModPicture of={pictureOf(entry)} />{/if}
    {#if renaming === row.key}
      {@render renameBox(entry)}
    {:else}
      {@render label(entry, hits.get(entry.name), row.label)}
      {#if versionBehind && entry.version}<span class="label-description version">{entry.version}</span>{/if}
      {#if entry.there}
        {const text = $derived(signText(entry.there))}
        <span
          class={['sign codicon', entry.there.from === 'CurseForge' ? 'curseforge' : 'codicon-folder']}
          role="img"
          aria-label={text}
          {@attach hover({ text })}
        ></span>
      {/if}
      {#if entry.tool}
        <span
          class="label-description"
          {@attach hover({
            text:
              entry.tool === 'own'
                ? 'A tool: it runs from its own folder, and the game gets none of its files.'
                : "A tool: its files go into the game's folder, as any mod's.",
          })}
        >
          Tool
        </span>
      {/if}
      {#if entry.parts}
        <span class="label-description">{partsLabel(entry)}</span>
        <span class="spacer"></span>
        <span class="actions">
          <button
            class="icon-button"
            tabindex="-1"
            aria-label="Choose Parts..."
            {@attach hover({ text: 'Choose Parts...' })}
            onclick={(e) => {
              e.stopPropagation();
              onconfigure(entry);
            }}
          >
            <span class="codicon codicon-gear"></span>
          </button>
        </span>
      {:else if showsAvailable}
        <span class="spacer"></span>
        <WorkButton
          work={doing({ modId: entry.nexusId })}
          class="monaco-button primary get"
          tabindex={-1}
          onclick={(e) => {
            e.stopPropagation();
            onget(entry);
          }}
        >
          {getLabel}
        </WorkButton>
      {/if}
    {/if}
  </div>
  {#each columns as id (id)}
    {#if id === 'flags'}
      {const f = $derived(flagsOf(entry))}
      <!-- (each flag keeps its own place, so they line up down the list) -->
      <div class="cell flags">
        {#if f.update !== undefined && entry.there}
          {@render flag('cloud-download', 'update', thereUpdate(entry.there))}
        {:else if f.update !== undefined}
          {const text = $derived(updateText(f.update))}
          {@render flagButton('cloud-download', 'update', text, text, () => onupdate(entry))}
        {:else if f.possible}
          {@render flagButton('question', '', POSSIBLE, POSSIBLE_TEXT, () => onupdate(entry))}
        {:else if f.retired}
          {@render flag('history', '', RETIRED_TEXT)}
        {/if}
        {#if warns(f)}{@render flag('warning', 'check', checkText(entry))}{/if}
        {#if f.conflicts}{@render conflictsFlag(entry, f.conflicts)}{/if}
        {#if f.rules}{@render flagButton('law', '', 'Conflict Rules', ruleTip(f.rules), () => onrules(entry))}{/if}
        {#if entry.changes}{@render flag(
            'edit',
            '',
            `Its files were changed by you (${entry.changes} ${entry.changes === 1 ? 'change' : 'changes'})`,
          )}{/if}
        {#if f.tracked}{@render flag('eye', '', 'Tracked on Nexus Mods')}{/if}
        {#if f.endorsed}{@render flag('thumbsup', '', 'Endorsed on Nexus Mods')}{/if}
      </div>
    {:else if id === 'notes' && noting === row.key}
      <div class="cell notes">
        <div class="rename-place">
          <RenameBox bind:value={newNote} label="Type the note." problem={null} onend={endNote} />
        </div>
      </div>
    {:else if id === 'notes'}
      <div class="cell text notes" {@attach hover({ text: entry.notes ?? '' })}>{cellText(entry, id)}</div>
    {:else}
      <div class={['cell text', id]}>{cellText(entry, id)}</div>
    {/if}
  {/each}
{/snippet}

<!-- A page's files next to each other: folded, it says what their flags do. -->
{#snippet pageRow(row: Row, { files, folded: closed }: PageGroup & { folded: boolean })}
  {const on = $derived(files.filter((e) => e.enabled).length)}
  <div class="cell on">
    {#if row.depth > 0}<span class="indent guide"></span>{/if}
    {@render twistie(row)}
    <button
      class="checkbox monaco-checkbox"
      tabindex="-1"
      role="checkbox"
      aria-checked={on === files.length ? 'true' : on ? 'mixed' : 'false'}
      aria-label={row.entry.name}
      {@attach hover({ text: on ? 'Turn all its files off' : 'Turn its files on again' })}
      onclick={(e) => {
        e.stopPropagation();
        ontogglefiles(files);
      }}
    >
      {#if on}<span class="codicon codicon-{on === files.length ? 'check' : 'dash'}"></span>{/if}
    </button>
  </div>
  <div class="cell">
    {#if pictures}<ModPicture of={files.map(pictureOf).find((p) => p) ?? null} />{/if}
    {@render label(row.entry, undefined)}
    {#if !grid}<span class="label-description">{filesCount(files)}</span>{/if}
  </div>
  {#if grid}<div class="cell text version">{filesCount(files)}</div>{/if}
  {#each columns as id (id)}
    {#if id === 'flags'}
      <div class="cell flags">
        {#if closed}
          {const updates = $derived(files.filter((e) => flagsOf(e).update !== undefined))}
          {const asks = $derived(files.filter((e) => flagsOf(e).possible))}
          {const checks = $derived(files.filter((e) => warns(flagsOf(e))))}
          {const conflicts = $derived(filesConflicts(files))}
          {const have = (list: Entry[], what: string) =>
            `${what}:\n${nameLines(
              list.map(({ name }) => name),
              'file',
            )}`}
          {#if updates.length}
            {@render flagButton('cloud-download', 'update', 'Update', have(updates, 'Updates available'), () =>
              onupdatefiles(updates),
            )}
          {:else if asks.length}
            {@render flag('question', '', have(asks, 'Possible updates'))}
          {/if}
          {#if checks.length}{@render flag('warning', 'check', have(checks, 'To check'))}{/if}
          {#if conflicts.wins || conflicts.loses}
            {const as = $derived(standing(conflicts))}
            {@render flag(
              STANDING_ICONS[as],
              as,
              `Its files win over other mods ${conflicts.wins} times and lose ${conflicts.loses} times`,
            )}
          {/if}
        {/if}
      </div>
    {:else}
      {#if !grid || id !== 'version'}<div class={['cell text', id]}>{filesText(files, id)}</div>{/if}
    {/if}
  {/each}
{/snippet}

<!-- Game Output: its own icon where a mod has its checkbox. -->
{#snippet outputRow()}
  {const conflicts = $derived(flagsOf(OUTPUT).conflicts)}
  <div class="cell on">
    {#if !pictures}<span class="codicon codicon-output output-icon"></span>{/if}
  </div>
  <div class="cell">
    {#if pictures}<ModPicture icon="output" />{/if}
    {@render label(OUTPUT, undefined)}
    {#if !grid}<span class="label-description">{plural(output, 'file')}</span>{/if}
  </div>
  {#if grid}<div class="cell text version">{plural(output, 'file')}</div>{/if}
  {#each columns as id (id)}
    <div class={['cell', { flags: id === 'flags' }]}>
      {#if id === 'flags' && conflicts}{@render conflictsFlag(OUTPUT, conflicts)}{/if}
    </div>
  {/each}
{/snippet}

<!-- A mod on its way to this place: what it waits for, how far it is, or why it failed. -->
{#snippet arrivingRow({ name, detail, cancel, resume, failed, retry }: Arriving)}
  {const icon = $derived(failed ? 'error' : 'cloud-download')}
  <div class="cell on">
    {#if !pictures}<span class="codicon output-icon codicon-{icon}"></span>{/if}
  </div>
  <div class="cell">
    {#if pictures}<ModPicture {icon} />{/if}
    <span class="name" {@attach hover({ text: name, whenCut: true })}>{name}</span>
    <span class="label-description" {@attach hover({ text: detail, whenCut: true })}>{detail}</span>
    <span class="spacer"></span>
    <div class="actions">
      {#if failed && retry}
        <button class="icon-button" tabindex="-1" aria-label="Retry" {@attach hover({ text: 'Retry' })} onclick={retry}>
          <span class="codicon codicon-refresh"></span>
        </button>
      {/if}
      {#if resume}
        <button
          class="icon-button"
          tabindex="-1"
          aria-label="Resume"
          {@attach hover({ text: 'Resume' })}
          onclick={resume}
        >
          <span class="codicon codicon-play"></span>
        </button>
      {/if}
      {#if cancel}
        <button
          class="icon-button"
          tabindex="-1"
          aria-label={failed ? 'Remove' : 'Cancel'}
          {@attach hover({ text: failed ? 'Remove' : 'Cancel' })}
          onclick={cancel}
        >
          <span class="codicon codicon-close"></span>
        </button>
      {/if}
    </div>
  </div>
  {#each columns as id (id)}<div class="cell"></div>{/each}
{/snippet}

<!-- `pinned`: the sticky separator (its own row may be in the page too). -->
{#snippet rowAt(row: Row, i: number, pinned: boolean, above = 0)}
  {const entry = $derived(row.entry)}
  {const placed = $derived(pinned ? null : tiles)}
  {const edge = $derived(pinned ? null : dropEdge(i))}
  {const part = $derived(row.part)}
  {const mark = $derived(part || entry.isSeparator ? undefined : markOf(row))}
  {const files = $derived(row.page?.files)}
  <!-- svelte-ignore a11y_click_events_have_key_events -->
  <div
    id={pinned ? undefined : `${uid}-row-${row.key}`}
    class={[
      'monaco-list-row',
      {
        separator: entry.isSeparator,
        tile: grid && !entry.isSeparator,
        output: entry === OUTPUT,
        selected: list.selection.has(row.key),
        focused: list.focused === row.key,
        arriving: row.arriving,
        'of-page': row.label !== undefined,
        unfolded: row.page && !row.page.folded,
        'of-mod': part,
        'wins-over': mark === 'wins',
        'loses-to': mark === 'loses',
        'wins-and-loses': mark === 'both',
        off: part
          ? !isChosen(entry, part)
          : files
            ? !files.some((e) => e.enabled)
            : !entry.isSeparator &&
              (isListed(row) || entry.there) &&
              (!entry.enabled || entry.missing || !!entry.trouble || !!flagsOf(entry).conflicts?.overridden),
        'drop-target': landing?.into === row.key,
        'drop-target-before': edge === 'before',
        'drop-target-after': edge === 'after',
      },
    ]}
    style:margin-top={above ? `${above}px` : undefined}
    style:--row-height="{tiles ? ROW_HEIGHT : heightOf(row)}px"
    style:top={placed ? `${room + placed.tops[i]}px` : undefined}
    style:left={placed ? `${placed.lefts[i]}px` : undefined}
    style:width={placed ? `${placed.widths[i]}px` : undefined}
    style:height={placed ? `${placed.heights[i]}px` : undefined}
    role="treeitem"
    tabindex="-1"
    aria-hidden={pinned || undefined}
    aria-label={spoken(row)}
    aria-checked={files
      ? files.every((e) => e.enabled) || (files.some((e) => e.enabled) && 'mixed')
      : part || entry.isSeparator || !(isListed(row) || entry.there)
        ? undefined
        : entry.enabled}
    aria-selected={part ? undefined : list.selection.has(row.key)}
    aria-expanded={foldable(row) ? !folded(row) : undefined}
    aria-level={row.depth + 1}
    aria-setsize={rows.length}
    aria-posinset={i + 1}
    data-key={row.key}
    data-index={part || files || row.index < 0 ? undefined : row.index}
    data-name={part || files ? undefined : entry.name}
    data-page={row.page?.id}
    data-separator={entry.isSeparator}
    onpointerdown={(e) => pointerDown(e, row)}
    onclick={(e) => rowClick(e, row)}
    ondblclick={(e) => rowDoubleClick(e, row)}
  >
    {#if entry.isSeparator}
      {@render separatorRow(row, pinned)}
    {:else if part}
      {@render partRow(entry, part)}
    {:else if row.page}
      {@render pageRow(row, row.page)}
    {:else if entry === OUTPUT}
      {@render outputRow()}
    {:else if row.arriving}
      {@render arrivingRow(row.arriving)}
    {:else}
      {@render modRow(row)}
    {/if}
  </div>
{/snippet}

<div
  class={[
    'mod-table',
    { cards, grid, pictures: pictures && !grid, narrow: !grid && areaWidth > 0 && areaWidth < 500, inset: inset > 0 },
  ]}
  style:--columns={gridOf(columns, widths, 2 * inset)}
  style:--row-inset="{inset}px"
  bind:clientWidth={areaWidth}
>
  {#if shownEntries.length === 0 && !there.length && !output && !arriving.length}
    <div class="empty" {@attach takesDrops(emptyDrops)} {@attach contextmenu(() => menu(null, []))}>
      {@render empty()}
    </div>
  {:else}
    {#if headers}
      <ModListHeader
        {columns}
        {widths}
        {sort}
        onsort={(by) => onsort(sortBy(sort, by))}
        onmove={(order) => oncolumns(reorderColumns(chosen, order))}
        onresize={onwidths}
        menu={columnsMenu}
      />
    {/if}
    <div class="body list-frame" {@attach finds({ open: openFind, next: findNext })}>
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
        filters={{
          on: filterLabels(filters),
          shown: passing.size,
          of: listed.filter((e) => !e.isSeparator).length,
          open: !!filterMenu,
          onopen: openFilterMenu,
        }}
        onnext={() => go(current + 1)}
        onprevious={() => go(current - 1)}
        onclose={closeFind}
      />
      <div
        class="scroll"
        bind:this={scroller}
        bind:clientHeight={viewHeight}
        onscroll={(e) => (scrollTop = e.currentTarget.scrollTop)}
        {@attach scrollbar()}
        {@attach keepsScroll(place)}
        {@attach takesDrops(drops)}
      >
        <!-- svelte-ignore a11y_click_events_have_key_events -->
        <div
          class={['monaco-list tree-list', { dragging: drag.dragged, 'element-focused': list.focused !== null }]}
          role="tree"
          onfocusin={onfocus}
          aria-label="Mod list"
          aria-multiselectable="true"
          aria-activedescendant={shownRows.some((r) => r.key === list.focused)
            ? `${uid}-row-${list.focused}`
            : undefined}
          tabindex="0"
          bind:this={tree}
          onkeydown={treeKeydown}
          {@attach takesFocus()}
          {@attach keepsFocus()}
          {@attach contextmenu(rowMenu)}
          onclick={(e) => e.target === tree && list.clear()}
        >
          {#if sticky}
            <div class="sticky">
              <div class={['pinned', { leaving: sticky.up < 0 }]} style:transform="translateY({sticky.up}px)">
                {@render rowAt(sticky.row, sticky.i, true)}
              </div>
            </div>
          {/if}
          {#each shownBlocks as { first, top, bottom } (rows[first].key)}
            <div class="card" aria-hidden="true" style:top="{room + top}px" style:height="{bottom - top}px"></div>
          {/each}
          <div class="spacer-rows" style:height="{tiles ? room + layout.height : spaceAbove}px"></div>
          {#each shownRows as row, n (row.key)}
            {@render rowAt(row, shownRange.first + n, false, n && !tiles ? roomAbove(shownRange.first + n) : 0)}
          {/each}
          {#if !tiles}<div class="spacer-rows" style:height="{spaceBelow}px"></div>{/if}
          {#if !rows.length}
            <p class="none">{noneText}</p>
          {/if}
        </div>
        {#if under && !filtering && !showsAvailable}
          <div class="under" {@attach contextmenu(() => menu(null, []))}>{@render under()}</div>
        {/if}
      </div>
      {#if ruler.length}
        {const length = $derived(room + layout.height)}
        <div class="ruler" aria-hidden="true" style:height="{Math.min(viewHeight, length)}px">
          {#each ruler as { i, as } (i)}
            <span class={as} style:top="{((room + layout.tops[i] + layout.heights[i] / 2) / length) * 100}%"></span>
          {/each}
        </div>
      {/if}
    </div>
  {/if}
</div>

{#if filterMenu}
  <Menu
    entries={filterEntries}
    x={filterMenu.x}
    y={filterMenu.y}
    alignRight
    selectFirst={filterMenu.keyboard}
    onclose={() => (filterMenu = null)}
  />
{/if}

<style>
  .mod-table {
    position: relative;
    flex: 1;
    min-height: 0;
    display: flex;
    flex-direction: column;
  }
  /* Clips the find box while it slides in from above. */
  .body {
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
    overflow-anchor: none; /* (the find box's room moves the scroll itself) */
  }
  /* (the rows as tall as they are, and what stands under them) */
  .scroll:has(> .under) {
    display: flex;
    flex-direction: column;
  }
  .scroll:has(> .under) > :global(.tree-list) {
    flex: none;
    height: auto;
    min-height: 0;
  }
  .under {
    flex: 1 0 auto;
  }
  .empty {
    flex: 1;
    min-height: 0;
    overflow: auto;
  }
  .muted {
    color: var(--fg-description);
  }
  /* The rows: a table's (24 px, square, to the edges), the columns on the header's grid. */
  .mod-table .monaco-list-row {
    height: var(--row-height);
    margin: 0;
    padding: 0;
    border-radius: 0;
    display: grid;
    grid-template-columns: var(--columns);
  }
  /* Tiles (#157): the cells of a row, the picture over the name and a line of the rest. */
  .mod-table.grid.inset .monaco-list-row {
    position: absolute;
    margin: 0;
  }
  .mod-table.grid.inset .pinned .monaco-list-row {
    position: relative;
    margin: 0 var(--row-inset);
  }
  .mod-table.grid .tile {
    grid-template: 1fr 20px / auto 1fr auto;
    padding-bottom: 6px;
    border-radius: 6px;
    outline-offset: 0 !important; /* (around the picture too, which would lie over it) */
  }
  .mod-table.grid .tile:not(.selected, :hover) {
    background: color-mix(in srgb, var(--editor-fg) 5%, transparent);
  }
  .grid .tile > .cell {
    height: auto;
    padding: 0 8px;
  }
  .grid .tile > .cell.on {
    display: contents;
  }
  .grid .cell.on .checkbox {
    position: absolute;
    z-index: 1;
    top: 6px;
    left: 6px;
    margin: 0;
  }
  .grid .tile .cell.on .twistie {
    left: auto;
    z-index: 1;
    top: 5px;
    right: 6px;
    width: 18px;
    height: 18px;
    display: grid;
    place-items: center;
    padding: 0;
    transform: none;
    border-radius: var(--radius-s);
    background: var(--checkbox-bg);
    color: var(--checkbox-fg) !important; /* (on its own ground, also in a selected tile) */
  }
  .grid .tile .cell.on .twistie:not(.collapsible),
  .grid .tile .indent {
    display: none;
  }
  .grid .tile > .cell.on + .cell {
    grid-area: 1 / 1 / 2 / -1;
    flex-wrap: wrap;
    align-content: flex-start;
    padding: 0;
  }
  .grid .tile :global(.mod-picture) {
    width: 100%;
    height: auto;
    aspect-ratio: 16 / 9;
    margin: 0;
    border-radius: 6px 6px 0 0;
    font-size: 28px;
  }
  .grid .tile .name {
    flex: 1;
    padding-left: 8px;
    line-height: 26px;
    white-space: nowrap;
  }
  .grid .tile .rename-place {
    flex: 1;
    height: 24px;
    padding: 0 4px;
  }
  .grid .tile > .cell.text {
    grid-row: 2;
    line-height: 20px;
    white-space: nowrap;
    font-size: 12px;
  }
  .grid .tile > .cell.version {
    grid-column: 1;
  }
  .grid .tile > .cell.flags {
    grid-area: 2 / 2;
    display: flex;
    justify-content: flex-end;
    gap: 4px;
    padding: 0;
  }
  /* (no room for all six: these two say nothing of how the setup stands) */
  .grid .tile .flags :is(.codicon-eye, .codicon-thumbsup) {
    display: none;
  }
  .grid .tile > .cell.priority {
    grid-column: 3;
  }
  /* (a page's files, beside the tile they fold out of) */
  .grid .tile:is(.of-page, .unfolded) {
    box-shadow: 0 0 0 1px var(--tree-indent-guide);
  }
  /* What is dragged lands between two tiles: a line in the room between them. */
  .mod-table.grid .tile.drop-target-before::before,
  .mod-table.grid .tile.drop-target-after::after {
    top: 0;
    bottom: 0;
    left: -5px;
    width: 2px;
    height: auto;
  }
  .mod-table.grid .tile.drop-target-after::after {
    left: auto;
    right: -5px;
  }
  /* On cards, and without titles, the rows stand in from the edges with round corners, as a tree's. */
  .mod-table {
    --card-bg: color-mix(in srgb, var(--editor-fg) 4%, var(--editor-bg));
  }
  .cards {
    --card-inset: calc(var(--row-inset) - 4px);
  }
  .mod-table.inset .monaco-list-row {
    margin: 0 var(--row-inset);
    border-radius: var(--radius-s);
  }
  .tree-list {
    position: relative;
  }
  .card {
    position: absolute;
    left: var(--card-inset);
    right: var(--card-inset);
    border: 1px solid var(--contrast-border);
    border-radius: 8px;
    background: var(--card-bg);
    pointer-events: none;
  }
  .separator > .name {
    font-weight: 600;
  }
  /* A separator runs across the columns, over their lines (ModListHeader.svelte's are at 2). */
  .mod-table .monaco-list-row.separator {
    z-index: 3;
    display: flex;
    padding: 0 16px 0 8px;
  }
  /* (dragging, rows have no hover colour: a separator under the pointer keeps its own, over the column lines) */
  .separator:not(.selected):not(:hover),
  .dragging .separator:not(.selected) {
    background: var(--editor-bg);
  }
  /* (the column lines not through the room above it either) */
  .mod-table:not(.cards) .separator {
    box-shadow: 0 -10px var(--editor-bg);
  }
  .cards .separator:not(.selected):not(:hover),
  .cards .dragging .separator:not(.selected) {
    background: var(--card-bg);
  }
  .sticky {
    position: sticky;
    top: 0;
    z-index: 4;
    height: 0;
    flex-shrink: 0;
  }
  .pinned {
    background: var(--editor-bg);
  }
  /* (the top of its card, over the mods that scroll under it) */
  .cards .pinned {
    position: relative;
    padding-top: 4px;
  }
  .cards .pinned::before {
    content: '';
    position: absolute;
    inset: 0 var(--card-inset);
    border: 1px solid var(--contrast-border);
    border-bottom-color: transparent;
    border-radius: 8px 8px 0 0;
    background: var(--card-bg);
  }
  .cards .pinned.leaving::before {
    border-bottom-color: var(--contrast-border);
    border-radius: 8px;
  }
  .cell {
    position: relative;
    height: var(--row-height);
    min-width: 0;
    padding-left: 10px;
    display: flex;
    align-items: center;
    overflow: hidden;
  }
  .cell.text {
    display: block;
    line-height: var(--row-height);
    text-overflow: ellipsis;
    color: var(--fg-description);
    font-variant-numeric: tabular-nums;
  }
  /* The checkbox 30 px in, under a separator's name; a mod with parts has its chevron before it. */
  .cell.on {
    padding-left: 30px;
  }
  .cell.on .twistie {
    position: absolute;
    left: 10px;
  }
  /* (a page's file one level further in, its name with its checkbox) */
  .of-page .cell.on {
    padding-left: 40px;
  }
  .indent.second {
    left: 26px;
  }
  .of-page .cell.on .twistie {
    left: 20px;
  }
  .of-page .cell.on + .cell {
    padding-left: 20px;
  }
  /* (little room for names: a square of the picture, and what stands under them where it did) */
  .narrow :global(.mod-picture) {
    width: 22px;
    margin-right: 6px;
  }
  /* (with pictures, what stands under a mod or a page's name begins where that name does) */
  .pictures:not(.narrow) :is(.of-page, .of-mod) .cell.on + .cell {
    padding-left: 60px;
  }
  .flags {
    display: grid;
    grid-template-columns: repeat(6, 20px);
    color: var(--fg-description);
  }
  .flags > * {
    font-size: 16px;
  }
  .flags .codicon-warning {
    grid-column: 2;
  }
  .flags :is(.wins, .loses, .both) {
    grid-column: 3;
  }
  .flags button {
    justify-self: start;
    padding: 0;
    border: none;
    background: none;
    color: inherit;
    cursor: pointer;
  }
  .flags .codicon-law {
    grid-column: 4;
  }
  .flags .codicon-eye {
    grid-column: 5;
  }
  .flags .codicon-thumbsup {
    grid-column: 6;
  }
  /* Conflicts (#57): a mod that wins in the Explorer's green, one that loses in red, both in yellow. */
  .codicon.wins {
    color: var(--git-added);
  }
  .codicon.loses {
    color: var(--error);
  }
  .codicon.both {
    color: var(--warning);
  }
  /* The mods that conflict with the selected ones: the diff editor's added and removed lines. */
  /* (a selected mod too: it has a mark only from a conflict looked at in another view) */
  .monaco-list-row:is(.wins-over, .loses-to, .wins-and-loses) {
    background: var(--tint) !important; /* (also under the pointer) */
  }
  :global(:root[data-theme$='-hc']) :is(.wins-over, .loses-to):not(.selected, .focused) {
    outline: 1px dashed var(--tint-border);
    outline-offset: -1px;
  }
  .wins-over {
    --tint: var(--diff-added);
    --tint-border: var(--diff-added-border);
  }
  .loses-to {
    --tint: var(--diff-removed);
    --tint-border: var(--diff-removed-border);
  }
  .wins-and-loses {
    --tint: color-mix(in srgb, var(--warning) 20%, transparent);
  }
  /* Where they are in the whole list: the editor's overview ruler, under the scrollbar. */
  .ruler {
    position: absolute;
    top: 0;
    right: 0;
    width: 5px;
    z-index: 10;
    pointer-events: none;
  }
  .ruler span {
    position: absolute;
    width: 100%;
    height: 3px;
    margin-top: -1.5px;
    background: var(--git-added);
  }
  .ruler .loses {
    background: var(--error);
  }
  .ruler .both {
    background: var(--warning);
  }
  .codicon.update {
    color: var(--charts-blue);
  }
  /* (blue on the selection's blue can't be seen) */
  .monaco-list:focus .selected .codicon.update {
    color: inherit;
  }
  .codicon.check {
    color: var(--warning);
  }
  .off .flags {
    opacity: 0.55;
  }
  .output .name {
    font-style: italic;
  }
  /* (where a checkbox is) */
  .output-icon {
    font-size: 16px;
    color: var(--fg-icon);
  }
  .monaco-list:focus .output.selected .output-icon {
    color: inherit;
  }
  /* A folded separator's sums, at its end. */
  .sum {
    display: flex;
    align-items: center;
    gap: 4px;
    margin-left: 12px;
    font-size: 12px;
    color: var(--fg-description);
  }
  .sum .codicon {
    font-size: 14px;
  }
  :global(.monaco-button.get) {
    flex: none;
    width: auto;
    height: 18px;
    margin-right: 8px;
    padding: 0 7px;
    font-size: 11px;
    line-height: 16px;
  }
  .arriving .codicon-error {
    color: var(--error);
  }
  .arriving .label-description {
    flex: 0 1000 auto; /* (its name stays whole for longer) */
    min-width: 80px;
    overflow: hidden;
    text-overflow: ellipsis;
  }
  .monaco-list-row.arriving:not(.selected) .name {
    color: var(--fg-description);
  }
  .none {
    margin: 0;
    padding: 24px 32px;
    color: var(--fg-description);
  }
  /* The checkbox (toggle.css:54-64, views.css:168-182, checkbox.ts: size 15), at the top of its margin, not centred.
     A selected row doesn't change it: views.css:164's select colours lose to the widget's inline ones (checked live). */
  .checkbox {
    --checkbox-size: 15px;
    --checkbox-tick: 13px; /* (on a 15 px line from the top of the box's inside, views.css:184-187) */
    align-self: flex-start;
    margin: calc((var(--row-height) - 16px) / 2) 6px 3px 0;
  }
  .checkbox .codicon {
    line-height: 15px;
  }
  .name {
    overflow: hidden;
    text-overflow: ellipsis;
  }
  .version {
    flex: none;
    font-variant-numeric: tabular-nums;
  }
  /* Where a mod in the game's folder is from: CurseForge's sign (simple-icons), or a folder. */
  .sign {
    flex: none;
    margin-left: 6px;
    font-size: 14px;
    color: var(--fg-description);
  }
  .sign.curseforge {
    width: 14px;
    height: 14px;
    background: currentColor;
    mask: url('data:image/svg+xml,<svg viewBox="0 0 24 24" xmlns="http://www.w3.org/2000/svg"><path d="M18.326 9.2145S23.2261 8.4418 24 6.1882h-7.5066V4.4H0l2.0318 2.3576V9.173s5.1267-.2665 7.1098 1.2372c2.7146 2.516-3.053 5.917-3.053 5.917L5.0995 19.6c1.5465-1.4726 4.494-3.3775 9.8983-3.2857-2.0565.65-4.1245 1.6651-5.7344 3.2857h10.9248l-1.0288-3.2726s-7.918-4.6688-.8336-7.1127z"/></svg>')
      center / contain no-repeat;
  }
  .monaco-list:focus .monaco-list-row.selected .sign {
    color: inherit;
  }
  .rename-place {
    flex: 1;
    height: min(100%, 24px);
    display: flex;
  }
  .monaco-list-row.off :global(.mod-picture) {
    opacity: 0.5;
  }
  .monaco-list-row.off :is(.name, .text) {
    color: var(--fg-deemphasized);
  }
  .monaco-list:focus .monaco-list-row.selected :is(.name, .text, .flags) {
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
</style>
