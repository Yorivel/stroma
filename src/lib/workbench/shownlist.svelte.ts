/*
 * What a group of tabs shows of one profile's mod list beside its entries (#165): each mod's marks, the sorting, what is
 * folded, its conflicts. Every group has its own, so that two lists can show at once; the side bar, the menus and the
 * keys go by the active group's.
 */
import { misfitTexts } from './misfits.ts';
import type { Downloads } from './downloads.svelte.ts';
import { READING, valueOf, type Loaded } from '#lib/loaded.ts';
import { BY_PRIORITY, shownColumns, type Flags, type Sort } from '#lib/modcolumns.ts';
import { pageFold, pageRuns } from '#lib/pagegroups.ts';
import { ruleInWords } from '#lib/rules.ts';
import { anyIgnored, fileCount, IN_GAME_FOLD, OUTPUT, thereEntries, withoutIgnored } from '#lib/tree.ts';
import {
  openAsks,
  unmet,
  type Entry,
  type GameView,
  type Misfits,
  type ModConflicts,
  type ModListState,
  type Outdated,
  type ScriptOfSeveral,
} from '#lib/types.ts';
import { isPossible, isWaiting, newVersion } from '#lib/updates.ts';

/** What the core found out about a profile's mods together. */
export interface FoundConflicts {
  read: Loaded<ModConflicts[]>;
  /** What of the mods doesn't fit the game's version. */
  misfits: Misfits | null;
  /** The mods a tool made with other mods than there are now: outdated.ts */
  outdated: Outdated[];
  /** A script that several of the mods change, and the game gets as one (#169). */
  scripts: ScriptOfSeveral | null;
}
export const NOT_FOUND_YET: FoundConflicts = { read: READING, misfits: null, outdated: [], scripts: null };

/** Each by the id of the profile's tab, but for the look all lists share. */
export interface ShownListHost {
  readonly views: Record<string, GameView>;
  readonly found: Record<string, FoundConflicts>;
  readonly state: ModListState;
  readonly sorts: Record<string, Sort>;
  readonly downloads: Pick<Downloads, 'game' | 'updates' | 'trackedIds' | 'endorsed'>;
  /** The newer version of the mod that holds ReShade (#80). */
  newerReShade(mod: Entry): string | undefined;
}

export class ShownList {
  #host: ShownListHost;
  #id: () => string;

  /** `id`: the tab of the profile it is of ('': none). */
  constructor(host: ShownListHost, id: () => string) {
    this.#host = host;
    this.#id = id;
  }

  get id(): string {
    return this.#id();
  }
  /** Null: no game is set up, or the profile isn't read yet. */
  readonly view: GameView | null = $derived.by(() => this.#host.views[this.id] ?? null);
  readonly #found = $derived.by(() => this.#host.found[this.id] ?? NOT_FOUND_YET);
  /** Its conflicts (core: conflicts.rs); a failure (the game isn't installed) shows in the Conflicts view only: the mod
   *  list works without them. */
  get conflictsRead(): Loaded<ModConflicts[]> {
    return this.#found.read;
  }
  get misfits(): Misfits | null {
    return this.#found.misfits;
  }
  get outdated(): Outdated[] {
    return this.#found.outdated;
  }
  get scripts(): ScriptOfSeveral | null {
    return this.#found.scripts;
  }
  readonly allConflicts: ModConflicts[] = $derived.by(() => valueOf(this.conflictsRead) ?? []);
  /** Those that show: without the ones the user ignores, unless Show Ignored Conflicts is on (#84). */
  readonly conflicts: ModConflicts[] = $derived.by(() =>
    this.#host.state['show-ignored-conflicts'] ? this.allConflicts : withoutIgnored(this.allConflicts),
  );
  readonly someIgnored: boolean = $derived.by(() => anyIgnored(this.allConflicts));
  /** Each mod's counts, for its flags. */
  readonly conflictCounts: Record<string, NonNullable<Flags['conflicts']>> = $derived.by(() =>
    Object.fromEntries(
      this.conflicts.map((m) => [
        m.name,
        { wins: fileCount(m.wins), loses: fileCount(m.loses), overridden: m.overridden },
      ]),
    ),
  );

  /** The mods in the game's own folder, as the list has them. */
  readonly there = $derived.by(() => thereEntries(this.view?.there));
  /** Its profile's list is locked. */
  readonly locked: boolean = $derived.by(() => {
    const { view } = this;
    return !!view?.profiles.find((p) => p.name === view.game.profile)?.locked;
  });

  /** Its sorting, until its tab closes (by a column since hidden: the load order again). */
  readonly sort: Sort = $derived.by(() => {
    const sort = this.#host.sorts[this.id] ?? BY_PRIORITY;
    const isShown =
      ['on', 'name'].includes(sort.by) || shownColumns(this.#host.state.columns).some((c) => c === sort.by);
    return isShown ? sort : BY_PRIORITY;
  });
  sortBy(sort: Sort) {
    this.#host.sorts[this.id] = sort;
  }

  /** What folds in the list: its separators, and the files of one page together. */
  readonly folds: string[] = $derived.by(() => [
    ...pageRuns(this.view?.entries ?? []).map(({ id }) => pageFold(id)),
    ...(this.view?.there?.length ? [IN_GAME_FOLD] : []),
    ...(this.view?.entries.filter((e) => e.isSeparator).map((e) => e.name) ?? []),
  ]);
  readonly folded: Record<string, boolean> = $derived.by(() =>
    Object.fromEntries((this.#host.state.folded[this.id] ?? []).map((name) => [name, true])),
  );
  readonly allFolded: boolean = $derived.by(() => this.folds.every((name) => this.folded[name]));
  readonly noneFolded: boolean = $derived.by(() => !this.folds.some((name) => this.folded[name]));
  /** Keeps the profile's folded separators (those of its list; none: no entry). */
  fold(folded: Record<string, boolean>) {
    const names = Object.keys(folded).filter((name) => folded[name]);
    const { [this.id]: _, ...others } = this.#host.state.folded;
    this.#host.state.folded = names.length ? { ...others, [this.id]: names } : others;
  }
  foldAll(fold: boolean) {
    this.fold(fold ? Object.fromEntries(this.folds.map((name) => [name, true])) : {});
  }

  /** It shows without the mods that are off (#167). */
  readonly hidesOff: boolean = $derived.by(() => this.#host.state['hide-off'].includes(this.id));
  hideOff(hides: boolean) {
    const others = this.#host.state['hide-off'].filter((id) => id !== this.id);
    this.#host.state['hide-off'] = hides ? [...others, this.id] : others;
  }

  /** What each mod's flags say, by name: its update on Nexus Mods (unless its updates are ignored), what to check,
   *  its conflicts, and the account's marks. */
  readonly flags: Record<string, Flags> = $derived.by(() => {
    const { downloads } = this.#host;
    const { view, conflictCounts } = this;
    const updates = new Map(
      downloads.game === view?.game.id ? downloads.updates.map((u) => [u.modName, u] as const) : [],
    );
    const flags: Record<string, Flags> = {};
    const ruleTexts: Record<string, string[]> = {};
    const unfit = misfitTexts(this.misfits?.files);
    for (const rule of view?.rules ?? [])
      for (const name of [rule.winner, rule.loser]) (ruleTexts[name.toLowerCase()] ??= []).push(ruleInWords(rule));
    for (const e of view?.entries ?? []) {
      if (e.isSeparator) continue;
      const newer = updates.get(e.name);
      flags[e.name] = {
        update: newer && isWaiting(newer) ? newVersion(newer) : this.#host.newerReShade(e),
        possible: isPossible(newer),
        retired: newer?.update.kind === 'retired' && newer.updates !== 'ignore',
        check: !!e.updateNote || e.missing,
        broken: !!e.trouble || !!e.brokenRecord,
        unfit: unfit[e.name],
        outdated: this.outdated.find((o) => o.mod === e.name),
        needs: unmet(e),
        asks: openAsks(e),
        conflicts: conflictCounts[e.name],
        rules: ruleTexts[e.name.toLowerCase()],
        tracked: e.nexusId != null && downloads.trackedIds.has(e.nexusId),
        endorsed: e.nexusId != null && !!downloads.endorsed?.has(e.nexusId),
      };
    }
    for (const { name, update } of view?.there ?? [])
      flags[name] = {
        ...{ update: update ? '' : undefined, conflicts: conflictCounts[name] },
        ...{ check: false, broken: false, tracked: false, endorsed: false },
      };
    flags[OUTPUT] = { check: false, broken: false, conflicts: conflictCounts[OUTPUT], tracked: false, endorsed: false };
    return flags;
  });
}
