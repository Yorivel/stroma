/*
 * The editor's groups of tabs (#165), as VS Code's (workbench/browser/parts/editor/editorPart.ts): each has its tabs and
 * the one it shows, and one group is the active one. What its tab is of is what the whole window shows. There is one
 * group so far.
 */
import type { Tab } from '#lib/types.ts';

export class EditorGroup {
  tabs = $state<Tab[]>([]);
  /** The tab it shows ('': none, Home shows). */
  shown = $state('');

  constructor(readonly id: number) {}

  has(tab: string): boolean {
    return this.tabs.some((t) => t.id === tab);
  }
}

export class EditorGroups {
  /** In the order they lie. */
  all = $state.raw<EditorGroup[]>([new EditorGroup(1)]);
  #active = $state(1);

  readonly active: EditorGroup = $derived.by(() => this.all.find((g) => g.id === this.#active) ?? this.all[0]);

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

  /** Closes a tab wherever it is open; where it showed, the last one shows. */
  close(tab: string) {
    for (const group of this.all) {
      if (!group.has(tab)) continue;
      group.tabs = group.tabs.filter((t) => t.id !== tab);
      if (group.shown === tab) group.shown = group.tabs.at(-1)?.id ?? '';
    }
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

  /** Tabs go by other ids now (`to`: a tab's new one, or its own); `describe`: what else changes with one. */
  rename(to: (id: string) => string, describe?: (id: string) => Partial<Tab>) {
    for (const group of this.all) {
      group.tabs = group.tabs.map((t) => {
        const id = to(t.id);
        return id === t.id ? t : { ...t, id, ...describe?.(id) };
      });
      group.shown = to(group.shown);
    }
  }
}
