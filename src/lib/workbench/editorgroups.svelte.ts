/*
 * The editor's groups of tabs (#165), as VS Code's (workbench/browser/parts/editor/editorPart.ts): each has its tabs and
 * the one it shows, and one group is the active one. What its tab is of is what the whole window shows. How they lie is
 * in lib/grouplayout.ts.
 */
import {
  ARRANGEMENTS,
  evened,
  filled,
  groupsOf,
  neighbour,
  splitAt,
  turned,
  without,
  type Arrangement,
  type Layout,
  type Side,
  readLayout,
} from '#lib/grouplayout.ts';
import { leavePlaces } from '#lib/place.ts';
import type { Tab, TabGroupsState } from '#lib/types.ts';
import type { ShownList } from './shownlist.svelte.ts';

function parsed(json: string): unknown {
  try {
    return JSON.parse(json);
  } catch {
    return null;
  }
}

export class EditorGroup {
  tabs = $state<Tab[]>([]);
  /** The tab it shows ('': none, Home shows). */
  shown = $state('');
  /** Its tabs as they were shown, the last one first. */
  used = $state<string[]>([]);
  /** What is opened goes to another group, unless this one has it already. */
  locked = $state(false);
  /** What it shows of a profile's mod list. */
  readonly list: ShownList;

  constructor(
    readonly id: number,
    makeList: (group: EditorGroup) => ShownList,
  ) {
    this.list = makeList(this);
  }

  has(tab: string): boolean {
    return this.tabs.some((t) => t.id === tab);
  }

  /** Takes a tab in (at place `at`, else right of the one shown: workbench.editor.openPositioning) and shows it. A
   *  `preview` takes the place of the preview tab there is; opened as no preview, one that is open is kept. */
  open(tab: Tab, preview = false, at?: number) {
    if (this.has(tab.id)) {
      if (!preview) this.keep(tab.id);
      if (at !== undefined) this.#place(tab.id, at);
    } else {
      const next = this.tabs.toSpliced(at ?? this.tabs.findIndex((t) => t.id === this.shown) + 1, 0, {
        ...tab,
        preview,
      });
      this.tabs = preview ? next.filter((t) => !t.preview || t.id === tab.id) : next;
    }
    this.shown = tab.id;
  }
  #place(tab: string, at: number) {
    const from = this.tabs.findIndex((t) => t.id === tab);
    this.tabs = this.tabs.toSpliced(from, 1).toSpliced(from < at ? at - 1 : at, 0, this.tabs[from]);
  }

  /** A preview stays: the next one doesn't take its place any more. */
  keep(tab: string) {
    if (this.tabs.some((t) => t.id === tab && t.preview))
      this.tabs = this.tabs.map((t) => (t.id === tab ? { ...t, preview: false } : t));
  }

  /** Takes tabs out; with the one shown gone, the one shown before it shows. */
  drop(tabs: string[]) {
    this.tabs = this.tabs.filter((t) => !tabs.includes(t.id));
    this.used = this.used.filter((id) => this.has(id));
    if (!this.has(this.shown)) this.shown = this.used[0] ?? this.tabs.at(-1)?.id ?? '';
  }
}

export class EditorGroups {
  #makeList: (group: EditorGroup) => ShownList;
  #groups = $state.raw<EditorGroup[]>([]);
  #layout = $state.raw<Layout>(1);
  /** The number of the last group made: none is used twice, as places are kept by it (lib/place.ts). */
  #made = 1;
  /** The groups' ids, the one active last first. */
  #recent = $state.raw([1]);
  #maximized = $state<number | null>(null);

  /** `makeList`: called for each group as it is made. */
  constructor(makeList: (group: EditorGroup) => ShownList) {
    this.#makeList = makeList;
    this.#groups = [new EditorGroup(1, makeList)];
  }

  /** In the order they lie, left to right and top to bottom. */
  readonly all: EditorGroup[] = $derived.by(() => groupsOf(this.#layout).map((id) => this.#byId(id)));
  readonly active: EditorGroup = $derived.by(() => this.#byId(this.#recent[0]));
  /** The others, the one active last first. */
  readonly others: EditorGroup[] = $derived.by(() => this.#recent.slice(1).map((id) => this.#byId(id)));
  #byId(id: number): EditorGroup {
    return this.#groups.find((g) => g.id === id)!;
  }
  find(id: number | undefined): EditorGroup | undefined {
    return this.#groups.find((g) => g.id === id);
  }
  get several(): boolean {
    return this.all.length > 1;
  }

  get layout(): Layout {
    return this.#layout;
  }
  /** The same groups, lying otherwise. */
  set layout(layout: Layout) {
    this.#layout = layout;
  }
  /** The group that fills the whole room, the others out of sight behind it. */
  get maximized(): EditorGroup | null {
    return this.find(this.#maximized ?? undefined) ?? null;
  }
  set maximized(group: EditorGroup | null) {
    if (group) this.activate(group);
    this.#maximized = group && this.several ? group.id : null;
  }

  /** Makes a group the active one; another one maximized ends that. */
  activate(group: EditorGroup) {
    if (group.id !== this.#recent[0]) this.#recent = [group.id, ...this.#recent.filter((id) => id !== group.id)];
    if (this.#maximized !== group.id) this.#maximized = null;
  }

  // --- How they were left

  /** What is kept of them for the next start (`idOf`: a tab's id there); undefined: one group, and nothing to say of it. */
  saved(idOf: (tab: string) => string): TabGroupsState | undefined {
    if (!this.several && !this.active.locked) return undefined;
    return {
      layout: JSON.stringify(this.#layout),
      maximized: !!this.maximized,
      open: [this.active, ...this.others].map(({ id, tabs, shown, locked }) => ({
        id,
        tabs: [...new Set(tabs.map((t) => idOf(t.id)))],
        shown: idOf(shown),
        locked,
      })),
    };
  }
  /** The groups as they were left, with the tabs `tabsOf` still finds: one that lost all of its tabs is left out, one that had
   *  none stays. Whether it worked: with nothing to go by, all stays as it is. */
  restore(saved: TabGroupsState, tabsOf: (ids: string[]) => Tab[]): boolean {
    const found = saved.open.flatMap(({ id, tabs, shown, locked }) => {
      const group = new EditorGroup(id, this.#makeList);
      group.tabs = tabsOf(tabs);
      group.shown = group.has(shown) ? shown : (group.tabs[0]?.id ?? '');
      group.locked = locked;
      return tabs.length && !group.tabs.length ? [] : [group];
    });
    const ids = found.map((g) => g.id);
    const layout = readLayout(parsed(saved.layout), new Set(ids));
    if (layout === null) return false;
    this.#groups = found;
    this.#recent = ids;
    this.#layout = layout;
    this.#made = Math.max(...ids);
    this.#maximized = null;
    if (saved.maximized && ids[0] === saved.open[0].id) this.maximized = this.active;
    return true;
  }

  // --- Their tabs

  /** The tabs of every group. */
  get tabs(): Tab[] {
    return this.all.flatMap((g) => g.tabs);
  }
  isOpen(tab: string): boolean {
    return this.all.some((g) => g.has(tab));
  }

  /** Changes the tabs themselves (a title, a dot) in every group; `to` answers the same array when nothing changes. */
  change(to: (tabs: Tab[]) => Tab[]) {
    for (const group of this.all) {
      const next = to(group.tabs);
      if (next !== group.tabs) group.tabs = next;
    }
  }
  /** A preview stays, wherever it is open. */
  keep(tab: string) {
    for (const group of this.all) group.keep(tab);
  }

  /** Opens a tab in the active group. Locked without that tab, it leaves it to the one active before it that isn't, or to
   *  a new one at its right (editorGroupFinder.ts). */
  open(tab: Tab, preview = false) {
    const { active } = this;
    const takes = (g: EditorGroup) => !g.locked || g.has(tab.id);
    const group = takes(active) ? active : (this.others.find((g) => !g.locked) ?? this.add('right'));
    group.open(tab, preview);
    this.activate(group);
  }
  /** Shows a tab that is open: in the active group, else where it was last. */
  show(tab: string, first?: EditorGroup) {
    const group = [first, this.active, ...this.others].find((g) => g?.has(tab));
    if (!group) return;
    group.shown = tab;
    this.activate(group);
  }

  /** Closes a tab wherever it is open; a group left with none goes. */
  close(tab: string) {
    for (const group of this.all.filter((g) => g.has(tab))) {
      group.drop([tab]);
      this.emptied(group);
    }
  }
  /** A group's last tab may have closed: then it goes, unless it is the only one. */
  emptied(group: EditorGroup) {
    if (!group.tabs.length) this.remove(group);
  }

  /** Tab `old` goes by another id now; in a group that has that one too, `old` goes. */
  becomes(old: string, id: string) {
    for (const group of this.all) {
      if (!group.has(old) && group.shown !== old) continue;
      group.tabs = group.has(id)
        ? group.tabs.filter((t) => t.id !== old)
        : group.tabs.map((t) => (t.id === old ? { ...t, id } : t));
      if (group.shown === old) group.shown = id;
    }
  }

  /** Tabs go by other ids now (`to`: a tab's new one, or its own); `describe`: what else changes with one. In a group that
   *  has the new one too, the old one goes, as in {@link becomes}. */
  rename(to: (id: string) => string, describe?: (id: string) => Partial<Tab>) {
    for (const group of this.all) {
      const there = new Set(group.tabs.map((t) => t.id).filter((id) => to(id) === id));
      group.tabs = group.tabs.flatMap((t) => {
        const id = to(t.id);
        if (id === t.id) return [t];
        if (there.has(id)) return [];
        there.add(id);
        return [{ ...t, id, ...describe?.(id) }];
      });
      group.shown = to(group.shown);
    }
  }

  /** The tab beside the one shown, going on into the next group and round (editorActions.ts OpenNextEditor). */
  step(by: -1 | 1) {
    const { active, all } = this;
    const own = active.tabs[active.tabs.findIndex((t) => t.id === active.shown) + by];
    if (own) return void (active.shown = own.id);
    const at = all.indexOf(active);
    for (let i = 1; i <= all.length; i++) {
      const group = all[(at + by * i + all.length * i) % all.length];
      const tab = group.tabs.at(by > 0 ? 0 : -1);
      if (tab) return this.show(tab.id, group);
    }
  }

  // --- The groups themselves

  /** A new, empty group at a side of `of`. It isn't the active one yet. */
  add(side: Side, of: EditorGroup = this.active): EditorGroup {
    const group = new EditorGroup(++this.#made, this.#makeList);
    this.#groups = [...this.#groups, group];
    this.#recent = [...this.#recent, group.id];
    this.#layout = splitAt(this.#layout, of.id, side, group.id);
    this.#maximized = null;
    return group;
  }

  /** A group goes, its tabs with it. The only one stays, empty. */
  remove(group: EditorGroup) {
    const layout = without(this.#layout, group.id);
    if (layout === null) return group.drop(group.tabs.map((t) => t.id));
    this.#layout = layout;
    this.#recent = this.#recent.filter((id) => id !== group.id);
    this.#groups = this.#groups.filter((g) => g !== group);
    this.#maximized = null;
  }

  /** Puts a tab of `from` into `to` as well (`copy`), or there instead; it is kept there (editorGroupView.ts
   *  doMoveOrCopyEditorAcrossGroups), and `to` is the active group. */
  put(tab: string, from: EditorGroup, to: EditorGroup, { copy = false, at }: { copy?: boolean; at?: number } = {}) {
    const its = from.tabs.find((t) => t.id === tab);
    leavePlaces(from.id);
    if (its) to.open(its, false, at);
    this.activate(to);
    if (!its || copy || from === to) return;
    from.drop([tab]);
    this.emptied(from);
  }

  /** Split Editor: a new group at that side with a copy of the tab shown (`move`: with the tab itself). */
  split(side: Side, { tab, of = this.active, move = false }: { tab?: string; of?: EditorGroup; move?: boolean } = {}) {
    this.put(tab ?? of.shown, of, this.add(side, of), { copy: !move });
  }

  /** The group at that side of `of`. */
  beside(side: Side, of = this.active): EditorGroup | undefined {
    return this.find(neighbour(this.#layout, of.id, side) ?? undefined);
  }
  /** The next group, or the one before (`round`: after the last comes the first). */
  next(by: -1 | 1, round = true): EditorGroup | undefined {
    const at = this.all.indexOf(this.active) + by;
    return round ? this.all[(at + this.all.length) % this.all.length] : this.all[at];
  }
  /** Goes to the `n`th group (0: the first); the one after the last is made (editorActions.ts: Ctrl+1 to Ctrl+8). */
  goTo(n: number) {
    const { all } = this;
    const group = n === all.length ? this.add('right', all.at(-1)) : all[n];
    if (group) this.activate(group);
  }

  /** All tabs of `from` go to `to` (`copy`: there as well), to place `at` or the end; `to` shows what the active one of the
   *  two did. Those it has already go there with the others (editorGroupView.ts, EditorParts.mergeGroup; measured live). */
  join(
    from: EditorGroup,
    to: EditorGroup,
    { at = to.tabs.length, copy = false }: { at?: number; copy?: boolean } = {},
  ) {
    if (from === to) return;
    const goes = this.active === from;
    leavePlaces(from.id);
    const shown = (goes && from.shown) || to.shown || from.shown;
    const stays = (t: Tab) => !from.has(t.id);
    to.tabs = [
      ...to.tabs.slice(0, at).filter(stays),
      ...from.tabs.map((t) => ({ ...t, preview: false })),
      ...to.tabs.slice(at).filter(stays),
    ];
    to.shown = shown;
    if (!copy) this.remove(from);
    if (goes) this.activate(to);
  }
  joinAll() {
    for (const group of this.others) this.join(group, this.active);
  }

  /** The active group changes places: to that side of the group there; with none there, of one that lies the other way
   *  (editorActions.ts AbstractMoveCopyGroupAction). */
  move(side: Side) {
    const { active } = this;
    const aside: Side[] = side === 'left' || side === 'right' ? ['up', 'down'] : ['left', 'right'];
    const target = [side, ...aside].map((s) => this.beside(s)).find((g) => g);
    if (target) this.place(active, target, side);
  }
  /** Puts a group at that side of `of`. */
  place(group: EditorGroup, of: EditorGroup, side: Side) {
    const rest = group === of ? null : without(this.#layout, group.id);
    if (rest === null) return;
    this.#layout = splitAt(rest, of.id, side, group.id);
    this.activate(group);
    this.#maximized = null;
  }

  /** A group a second time, at that side of `of`. */
  duplicate(side: Side, group: EditorGroup = this.active, of: EditorGroup = group) {
    const copy = this.add(side, of);
    leavePlaces(group.id);
    copy.tabs = group.tabs.map((t) => ({ ...t, preview: false }));
    copy.shown = group.shown;
    this.activate(copy);
  }

  /** What is dragged from one group over another: a tab, or the whole group (`tab`: null). Whether dropping it there
   *  would do anything: a group stays itself, and so does a tab alone in it. */
  takes(from: EditorGroup, to: EditorGroup, tab: string | null, copy: boolean): boolean {
    return from !== to || (tab !== null && (copy || to.tabs.length > 1));
  }
  /** Drops it there: at a `side` into a new group, else in the group, at place `at`. */
  dropped(
    from: EditorGroup,
    to: EditorGroup,
    tab: string | null,
    { side = null, at, copy = false }: { side?: Side | null; at?: number; copy?: boolean } = {},
  ) {
    if (!this.takes(from, to, tab, copy)) return;
    this.activate(from); // (what it shows is what shows in the end)
    if (tab === null) {
      if (!side) this.join(from, to, { at, copy });
      else if (copy) this.duplicate(side, from, to);
      else this.place(from, to, side);
      if (!side) this.activate(to);
    } else if (side) this.put(tab, from, this.add(side, to), { copy });
    else if (from !== to || at !== undefined) this.put(tab, from, to, { copy, at });
  }

  /** `open` opens tabs in a group, or in a new one at a `side` of it, from place `at` on; also in a locked one, as the user
   *  chose it. */
  openedIn(to: EditorGroup, open: () => void, { side = null, at }: { side?: Side | null; at?: number } = {}) {
    const group = side ? this.add(side, to) : to;
    const had = new Set(group.tabs);
    this.activate(group);
    const { locked } = group;
    group.locked = false;
    open();
    group.locked = locked;
    if (at !== undefined) {
      const came = group.tabs.filter((t) => !had.has(t));
      const were = (t: Tab) => !came.includes(t);
      group.tabs = [...group.tabs.filter(were).toSpliced(at, 0, ...came)];
    }
    this.emptied(group); // (nothing opened in a new one)
  }

  /** A ready-made layout: groups it has no place for join the last one, missing ones are made, empty. */
  arrange(how: Arrangement) {
    const layout = ARRANGEMENTS[how];
    const places = groupsOf(layout).length;
    const was = this.active;
    const last = this.all[places - 1];
    for (const group of this.all.slice(places)) this.join(group, last);
    while (this.all.length < places) this.add('right', this.all.at(-1));
    this.#layout = filled(
      layout,
      this.all.map((g) => g.id),
    );
    this.activate(this.find(was.id) ?? last);
  }
  /** Every group of a branch the same size again. */
  even() {
    this.#layout = evened(this.#layout);
    this.#maximized = null;
  }
  /** Beside each other becomes below each other. */
  turn() {
    this.#layout = turned(this.#layout);
    this.#maximized = null;
  }
}
