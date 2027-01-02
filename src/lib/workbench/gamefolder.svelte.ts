/*
 * The Explorer view (#78, core: virtual_folder.rs): the open profile's game folder as the game sees it, the mods
 * merged in; each file's winning mod at its end, the game's own files dimmed. Folders are read as they open, from one
 * compiled index the core keeps until the profile or its mods change (`fresh`). Its rows, menus and keys.
 */
import { invoke } from '@tauri-apps/api/core';
import { load, READING, valueOf, type Loaded, notInstalled } from '#lib/loaded.ts';
import { byName } from '#lib/format.ts';
import { copyText } from '#lib/dom.ts';
import { pressOf } from '#lib/keybindings.ts';
import { log } from '#lib/log.ts';
import { isTextFile } from '#lib/textfiles.ts';
import type { TreeRow } from '#lib/tree.ts';
import type { FolderEntry, FoundFile, GameView, MenuEntry } from '#lib/types.ts';
import { targetOf, type Target, type Workbench } from './context';

/** What the Explorer needs of the workbench besides the shared context. */
export interface GameFolderHost extends Workbench {
  /** The menu entries that show a mod: beside the open tab, and in the mod list. */
  showEntries(name: string): MenuEntry[];
  /** Whether mod `name` shares files with others (the mod list's conflicts flag; inside archives too). */
  hasConflicts(name: string): boolean;
  /** "Compare with 'Gamma'" for a file of `mod` at `path` of the game's folder that `others` have too. */
  compareEntries(path: string, mod: string, others: string[]): MenuEntry[];
  /** The Conflicts view, at mod `name` (the mod list's Show Conflicts). */
  showConflicts(name: string): void;
  /** Opens a mod's text file (`path`, in the mod's folder) in an editor tab; `mod` null: Game Output's. */
  editText(mod: string | null, path: string, preview: boolean): void;
  /** The open tab is a text file the Explorer has. */
  readonly textOpen: boolean;
  /** The mod's page, where one is open, goes to this mod. */
  followMod(name: string): void;
  /** Shows one of the game's own text files (`path` in the game's folder), read only. */
  viewText(path: string, name: string, preview: boolean): void;
  /** A change to the shown game, answered with its view (Workbench's `edit`). */
  edit(command: string, args: Record<string, unknown>, target?: Target | null): Promise<unknown>;
}

/** With more folders open than this, all are read at once instead of one by one. */
const MANY = 20;
/** A search waits this long after a key. */
const TYPING_MS = 100;
const wordsOf = (typed: string) => typed.replaceAll('/', '\\').toLowerCase().split(/\s+/).filter(Boolean);

/** A row of the Explorer: a file or folder of the game's folder. */
export interface FolderRow extends TreeRow {
  entry: FolderEntry;
}

/** What the game writes to and mods don't own: named as the mod list names it (core: session::OUTPUT). */
const OUTPUT = 'Game Output';

/** The game's folder: each listed folder's entries, by path ('' the game's folder itself). */
/** The game and profile a view is of. */
const placeOf = (view: GameView | null) => (view ? `${view.game.id}\n${view.game.profile}` : '');
const NOTHING_FOUND = { words: [], files: [], of: '' };

export class GameFolder {
  /** The folders read, by path. */
  listed = $state.raw<Record<string, FolderEntry[]>>({});
  /** How the reading of the game's folder itself stands (null: no game is open). */
  read = $state.raw<Loaded<unknown> | null>(null);
  /** The folders unfolded, by path (all start folded, as VS Code's Explorer's). */
  unfolded = $state.raw<Record<string, boolean>>({});
  /** The game and profile shown (another one starts folded again). */
  #of = '';
  #host: GameFolderHost;

  constructor(host: GameFolderHost) {
    this.#host = host;
  }

  /** Reads the game's folder again, and every unfolded folder: the profile or its mods changed (`fresh`). */
  async load(fresh = true) {
    const game = this.#host.current?.game;
    if (!game) return;
    const of = `${game.id}\n${game.profile}`;
    if (of !== this.#of) {
      this.#of = of;
      this.unfolded = {};
      this.listed = {};
      this.read = READING;
    } else if (this.read?.state === 'failed') this.read = READING;
    if (!game.install) return void (this.read = notInstalled(game));
    const found = await load(
      `game folder of ${game.id}`,
      () => invoke<FolderEntry[]>('game_folder', { game: game.id, profile: game.profile, path: '', fresh }),
      () => void this.load(fresh),
    );
    if (of !== this.#of) return;
    this.read = found;
    const root = valueOf(found);
    if (!root) return void (this.listed = {});
    const listed: Record<string, FolderEntry[]> = { '': root.sort(inOrder) };
    // (folders opened while these are read are read too)
    const asked = new Set<string>();
    for (;;) {
      const open = Object.keys(this.unfolded).filter((p) => this.unfolded[p] && !listed[p] && !asked.has(p));
      if (!open.length) break;
      for (const path of open) asked.add(path);
      if (open.length > MANY) Object.assign(listed, await this.#listAll());
      else
        for (const path of open) {
          const found = await this.#list(path, false);
          if (found) listed[path] = found;
        }
      if (of !== this.#of) return;
    }
    this.listed = listed;
  }

  async #list(path: string, fresh: boolean) {
    const game = this.#host.current?.game;
    if (!game) return null;
    const args = { game: game.id, profile: game.profile, path, fresh };
    return (await this.#host.call<FolderEntry[]>('game_folder', args))?.sort(inOrder);
  }

  /** Every folder's entries, by path. */
  async #listAll(): Promise<Record<string, FolderEntry[]> | null> {
    const game = this.#host.current?.game;
    if (!game) return null;
    const all = await this.#host.call<[string, FolderEntry[]][]>('game_folders', {
      game: game.id,
      profile: game.profile,
    });
    return all && Object.fromEntries(all.map(([path, entries]) => [path, entries.sort(inOrder)]));
  }

  /** The rows showing: the unfolded folders' entries under them. */
  rows = $derived.by((): FolderRow[] => {
    const out: FolderRow[] = [];
    const add = (path: string, depth: number) => {
      for (const entry of this.listed[path] ?? []) {
        out.push(row(entry, depth));
        if (entry.dir && this.unfolded[entry.path]) add(entry.path, depth + 1);
      }
    };
    add('', 0);
    return out;
  });

  /** What the tree shows folded: every folder not unfolded. */
  folded = $derived.by((): Record<string, boolean> =>
    Object.fromEntries(this.rows.filter((r) => r.foldable).map((r) => [r.key, !this.unfolded[r.key]])),
  );

  /** The tree folded or unfolded folders: an unfolded one not read yet is read. */
  fold = (next: Record<string, boolean>) => {
    const unfolded = { ...this.unfolded };
    for (const [path, folded] of Object.entries(next)) unfolded[path] = !folded;
    this.unfolded = unfolded;
    for (const path of Object.keys(unfolded).filter((p) => unfolded[p] && !this.listed[p]))
      void this.#list(path, false).then((found) => {
        if (found) this.listed = { ...this.listed, [path]: found };
      });
  };

  /** Unfolds the folders down to `path` (a path in the game's folder; those not read yet are read) and gives its row's
   *  key, null when the folder doesn't have it, or it isn't the one wanted (`is`; VS Code's Reveal in Explorer View). */
  async unfoldTo(path: string, is = (_: FolderEntry) => true): Promise<string | null> {
    if (!this.listed['']) await this.load(false);
    const names = path.split('\\').filter(Boolean);
    const unfolded = { ...this.unfolded };
    let at = '';
    for (const [i, name] of names.entries()) {
      const entries = this.listed[at] ?? (await this.#list(at, false));
      if (!entries) return null;
      if (!this.listed[at]) this.listed = { ...this.listed, [at]: entries };
      const found = entries.find((e) => e.name.toLowerCase() === name.toLowerCase());
      if (!found || (i < names.length - 1 && !found.dir)) return null;
      if (i === names.length - 1) {
        if (!is(found)) return null;
        this.unfolded = unfolded;
        return found.path;
      }
      unfolded[found.path] = true;
      at = found.path;
    }
    return null;
  }

  /** The row of the file an editor tab shows, unfolded to (null: the game doesn't get it): the game's own at `path`, or
   *  `mod`'s at `path` in its folder (where the game gets it is known once its row was read; else it is tried at the
   *  same path). */
  async rowOf(mod: string | null, path: string): Promise<string | null> {
    if (mod === null) return this.unfoldTo(path);
    const is = (e: FolderEntry) => e.mod === mod && e.inMod?.toLowerCase() === path.toLowerCase();
    const read = Object.values(this.listed).flat().find(is);
    return this.unfoldTo(read?.path ?? path, is);
  }

  /** The files the last search found, what was typed for it, and the profile it looked in (of which game). */
  #found = $state.raw<{ words: string[]; files: FoundFile[]; of: string }>(NOTHING_FOUND);
  /** The view the last search's index was compiled for: another one's mods may differ. */
  #searched: GameView | null = null;
  #typing: ReturnType<typeof setTimeout> | undefined;

  /** The files whose path has the words of `typed`: of those found last, until the core's answer is in. */
  found(typed: string): FoundFile[] {
    const words = wordsOf(typed);
    if (!words.length || !this.#found.words.length) return [];
    return this.#here.filter((f) => words.every((w) => f.path.toLowerCase().includes(w)));
  }
  /** What the last search found, when it was in the open profile: another game's files aren't this one's. */
  get #here(): FoundFile[] {
    return this.#found.of === placeOf(this.#host.current) ? this.#found.files : [];
  }

  /** The mod a found file comes from. */
  modOf = (path: string) => this.#here.find((f) => f.path === path)?.mod;

  /** Asks the core for the files with the words of `typed`, a moment after the last key. */
  search(typed: string) {
    clearTimeout(this.#typing);
    const { current } = this.#host;
    const words = wordsOf(typed);
    if (!current?.game.install || !words.length) return void (this.#found = NOTHING_FOUND);
    this.#typing = setTimeout(async () => {
      const { id: game, profile } = current.game;
      const fresh = this.#searched !== current;
      this.#searched = current;
      const files = await invoke<FoundFile[]>('find_game_files', { game, profile, typed, fresh }).catch((e) => {
        log.warn(`files of ${game}: ${e}`);
        return [];
      });
      // (another key came meanwhile: its own answer is on its way)
      const of = placeOf(current);
      if (placeOf(this.#host.current) === of && this.#asked === typed) this.#found = { words, files, of };
    }, TYPING_MS);
    this.#asked = typed;
  }
  #asked = '';

  hasFolders = $derived.by(() => !!this.listed['']?.some((e) => e.dir));
  /** No folder is open. */
  allFolded = $derived.by(() => !this.listed['']?.some((e) => e.dir && this.unfolded[e.path]));

  /** Folds every folder (Collapse Folders in Explorer). */
  collapseAll() {
    this.unfolded = {};
  }

  #expanding = false;
  /** Opens every folder (Expand Folders in Explorer). */
  async expandAll() {
    if (this.#expanding) return;
    this.#expanding = true;
    try {
      const of = this.#of;
      for (;;) {
        const { read, unfolded } = this;
        const all = await this.#listAll();
        // (another game, or a folder folded or opened meanwhile: that was the last thing asked for)
        if (!all || of !== this.#of || unfolded !== this.unfolded) return;
        if (read !== this.read) continue; // (the mods changed meanwhile: read again)
        this.listed = all;
        this.unfolded = Object.fromEntries(Object.keys(all).flatMap((path) => (path ? [[path, true]] : [])));
        return;
      }
    } finally {
      this.#expanding = false;
    }
  }

  #reveal = (rows: FolderRow[]) => {
    const game = this.#host.current?.game.id;
    const paths = rows.flatMap(({ entry }) => (entry.real ? [entry.path] : []));
    if (game && paths.length) void this.#host.call('reveal_game_files', { game, paths });
  };

  /** Whether the entry opens in the editor: a text file (a mod's to edit, the game's own to read). */
  #editable = (entry: FolderEntry) => !entry.dir && !!entry.real && isTextFile(entry.path);

  /** Enter or a double click on a file: a text file in the editor, else the file in File Explorer. */
  open = (row: FolderRow) => {
    const { entry } = row;
    if (entry.dir) return;
    if (this.#editable(entry)) this.#edit(entry);
    else this.#reveal([row]);
  };

  /** What dragging these rows into a group of tabs opens there: the files Stroma shows, none else. */
  opens = (rows: FolderRow[]): (() => void) | null => {
    const files = rows.map((r) => r.entry).filter((e) => !e.dir && this.#editable(e));
    return files.length ? () => files.forEach((e) => this.#edit(e)) : null;
  };

  /** The selection went to a row (a click, the arrows): what is open follows (#130), a file's text while the open tab is one,
   *  and the mod's page beside it. */
  follow = ({ entry }: FolderRow) => {
    if (this.#editable(entry) && this.#host.textOpen) this.#edit(entry, true);
    if (entry.mod && entry.mod !== OUTPUT) this.#host.followMod(entry.mod);
  };

  #edit(entry: FolderEntry, preview = false) {
    if (!entry.mod) return this.#host.viewText(entry.path, entry.name, preview);
    const output = entry.mod === OUTPUT;
    this.#host.editText(output ? null : entry.mod, (output ? entry.path : entry.inMod) ?? entry.path, preview);
  }

  /** A row's right-click menu: VS Code's Explorer's Reveal and Copy Path entries, with the file's mod's. */
  menu = (row: FolderRow, picked: FolderRow[] = [row]): MenuEntry[] => {
    const { entry } = row;
    if (picked.length > 1) return this.#menuOfSeveral(picked);
    const mod = entry.mod;
    const modEntries: MenuEntry[] = mod
      ? [
          ...this.#host.showEntries(mod),
          ...(this.#host.hasConflicts(mod)
            ? [{ label: 'Show Conflicts', run: () => this.#host.showConflicts(mod) }]
            : []),
          ...this.#host.compareEntries(entry.path, mod, entry.beats),
          ...(entry.inMod !== null && mod !== OUTPUT
            ? [{ label: 'Hide in Mod', run: () => void this.#hide(entry) }]
            : []),
          'separator',
        ]
      : [];
    return [
      ...(this.#editable(entry)
        ? [{ label: 'Open', keybinding: 'Enter', run: () => this.#edit(entry) }, 'separator' as const]
        : []),
      ...modEntries,
      {
        label: 'Reveal in File Explorer',
        keybinding: 'Shift+Alt+R',
        disabled: !entry.real,
        run: () => this.#reveal([row]),
      },
      'separator',
      {
        label: 'Copy Path',
        keybinding: 'Shift+Alt+C',
        disabled: !entry.real,
        run: () => entry.real && void copyText(entry.real),
      },
      { label: 'Copy Relative Path', keybinding: 'Ctrl+Shift+Alt+C', run: () => void copyText(entry.path) },
    ];
  };

  /** The menu of several rows: what can be done to all of them. */
  #menuOfSeveral(picked: FolderRow[]): MenuEntry[] {
    const hideable = picked.map((r) => r.entry).filter((e) => e.mod !== null && e.inMod !== null && e.mod !== OUTPUT);
    return [
      ...(hideable.length
        ? [{ label: 'Hide in Mods', run: () => void this.#hide(...hideable) }, 'separator' as const]
        : []),
      {
        label: 'Reveal in File Explorer',
        keybinding: 'Shift+Alt+R',
        disabled: !picked.some((r) => r.entry.real),
        run: () => this.#reveal(picked),
      },
      'separator',
      {
        label: 'Copy Paths',
        keybinding: 'Shift+Alt+C',
        disabled: !picked.some((r) => r.entry.real),
        run: () => void this.#copy(picked, 'real'),
      },
      { label: 'Copy Relative Paths', keybinding: 'Ctrl+Shift+Alt+C', run: () => void this.#copy(picked, 'path') },
    ];
  }

  /** The rows' paths, one on each line (fileActions.ts copyPathCommand). */
  #copy = (picked: FolderRow[], which: 'real' | 'path') =>
    copyText(picked.flatMap(({ entry }) => entry[which] ?? []).join('\r\n'));

  /** The file hidden in its mod (as the mod window's Files tab hides it): the next mod down, or the game's, wins. */
  async #hide(...entries: FolderEntry[]) {
    const target = targetOf(this.#host.current); // (kept for all of them, whatever is opened meanwhile)
    for (const name of new Set(entries.map((e) => e.mod))) {
      const paths = entries.flatMap((e) => (e.mod === name && e.inMod !== null ? [e.inMod] : []));
      await this.#host.edit('hide_mod_files', { name, paths, hidden: true }, target);
    }
  }

  /** Keys on a row, VS Code's Explorer's: Shift+Alt+R reveals it, Shift+Alt+C and Ctrl+C copy its path (Ctrl+Shift+
   *  Alt+C: the path in the game's folder). */
  key = (e: KeyboardEvent, _: FolderRow, picked: FolderRow[]): boolean => {
    const press = pressOf(e);
    if (press === 'shift+alt+r') this.#reveal(picked);
    else if ((press === 'shift+alt+c' || press === 'ctrl+c') && picked.some((r) => r.entry.real))
      void this.#copy(picked, 'real');
    else if (press === 'ctrl+shift+alt+c') void this.#copy(picked, 'path');
    else return false;
    return true;
  };
}

/** The Explorer's order: folders first, then by name. */
const inOrder = (a: FolderEntry, b: FolderEntry) => Number(b.dir) - Number(a.dir) || byName(a.name, b.name);

/** An entry's row: its mod at its end (and those it wins over in its tooltip), the game's own files dimmed. */
function row(entry: FolderEntry, depth: number): FolderRow {
  const over = entry.beats.length ? `\nWins over ${entry.beats.join(', ')}` : '';
  const from = entry.mod ? `\nFrom ${entry.mod}` : entry.dir ? '' : "\nThe game's own";
  return {
    key: entry.path,
    depth,
    label: entry.name,
    icon: entry.dir ? undefined : 'file',
    aside: entry.mod ? (entry.beats.length ? `${entry.mod} (over ${entry.beats.length})` : entry.mod) : undefined,
    dim: !entry.dir && !entry.mod,
    title: `${entry.real ?? entry.path}${from}${over}`,
    entry,
    foldable: entry.dir,
  };
}
