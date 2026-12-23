/*
 * The Explorer view (#78, core: virtual_folder.rs): the open profile's game folder as the game sees it, the mods
 * merged in; each file's winning mod at its end, the game's own files dimmed. Folders are read as they open, from one
 * compiled index the core keeps until the profile or its mods change (`fresh`). Its rows, menus and keys.
 */
import { invoke } from '@tauri-apps/api/core';
import { load, READING, valueOf, type Loaded } from '#lib/loaded.ts';
import { byName } from '#lib/format.ts';
import { copyText } from '#lib/dom.ts';
import { pressOf } from '#lib/keybindings.ts';
import { isTextFile } from '#lib/textfiles.ts';
import type { TreeRow } from '#lib/tree.ts';
import type { FolderEntry, MenuEntry } from '#lib/types.ts';
import type { Workbench } from './context';

/** What the Explorer needs of the workbench besides the shared context. */
export interface GameFolderHost extends Workbench {
  showInModList(name: string): void;
  /** Whether mod `name` shares files with others (the mod list's conflicts flag; inside archives too). */
  hasConflicts(name: string): boolean;
  /** The Conflicts view, at mod `name` (the mod list's Show Conflicts). */
  showConflicts(name: string): void;
  /** Opens a mod's text file (`path`, in the mod's folder) in an editor tab; `mod` null: Game Output's, in its window. */
  editText(mod: string | null, path: string): void;
  /** Shows one of the game's own text files (`path` in the game's folder), read only. */
  viewText(path: string, name: string): void;
  /** A change to the shown game, answered with its view (Workbench's `edit`). */
  edit(command: string, args: Record<string, unknown>): Promise<unknown>;
}

/** A row of the Explorer: a file or folder of the game's folder. */
export interface FolderRow extends TreeRow {
  entry: FolderEntry;
}

/** What the game writes to and mods don't own: named as the mod list names it (core: session::OUTPUT). */
const OUTPUT = 'Game Output';

/** The game's folder: each listed folder's entries, by path ('' the game's folder itself). */
export class GameFolder {
  /** The folders read, by path. */
  listed = $state<Record<string, FolderEntry[]>>({});
  /** How the reading of the game's folder itself stands (null: no game is open). */
  read = $state.raw<Loaded<unknown> | null>(null);
  /** The folders unfolded, by path (all start folded, as VS Code's Explorer's). */
  unfolded = $state<Record<string, boolean>>({});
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
    for (const path of Object.keys(this.unfolded).filter((p) => this.unfolded[p])) {
      const found = await this.#list(path, false);
      if (found) listed[path] = found;
    }
    if (of === this.#of) this.listed = listed;
  }

  async #list(path: string, fresh: boolean) {
    const game = this.#host.current?.game;
    if (!game) return null;
    const args = { game: game.id, profile: game.profile, path, fresh };
    return (await this.#host.call<FolderEntry[]>('game_folder', args))?.sort(inOrder);
  }

  /** The rows showing: the unfolded folders' entries under them. */
  get rows(): FolderRow[] {
    const out: FolderRow[] = [];
    const add = (path: string, depth: number) => {
      for (const entry of this.listed[path] ?? []) {
        out.push(row(entry, depth));
        if (entry.dir && this.unfolded[entry.path]) add(entry.path, depth + 1);
      }
    };
    add('', 0);
    return out;
  }

  /** What the tree shows folded: every folder not unfolded. */
  get folded(): Record<string, boolean> {
    return Object.fromEntries(this.rows.filter((r) => r.foldable).map((r) => [r.key, !this.unfolded[r.key]]));
  }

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
   *  key, null when the folder doesn't have it (VS Code's Reveal in Explorer View). */
  async unfoldTo(path: string): Promise<string | null> {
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
        this.unfolded = unfolded;
        return found.path;
      }
      unfolded[found.path] = true;
      at = found.path;
    }
    return null;
  }

  /** Folds every folder (Collapse Folders in Explorer). */
  collapseAll() {
    this.unfolded = {};
  }

  #reveal = (entry: FolderEntry) => {
    const game = this.#host.current?.game.id;
    if (game && entry.real) void this.#host.call('reveal_game_file', { game, path: entry.path });
  };

  /** Whether the entry opens in the editor: a text file (a mod's to edit, the game's own to read). */
  #editable = (entry: FolderEntry) => !entry.dir && !!entry.real && isTextFile(entry.path);

  /** Enter or a double click on a file: a text file in the editor, else the file in File Explorer. */
  open = ({ entry }: FolderRow) => {
    if (entry.dir) return;
    if (this.#editable(entry)) this.#edit(entry);
    else this.#reveal(entry);
  };

  #edit(entry: FolderEntry) {
    if (!entry.mod) return this.#host.viewText(entry.path, entry.name);
    const output = entry.mod === OUTPUT;
    this.#host.editText(output ? null : entry.mod, (output ? entry.path : entry.inMod) ?? entry.path);
  }

  /** A row's right-click menu: VS Code's Explorer's Reveal and Copy Path entries, with the file's mod's. */
  menu = ({ entry }: FolderRow): MenuEntry[] => {
    const mod = entry.mod;
    const modEntries: MenuEntry[] = mod
      ? [
          { label: 'Show in Mod List', run: () => this.#host.showInModList(mod) },
          ...(this.#host.hasConflicts(mod)
            ? [{ label: 'Show Conflicts', run: () => this.#host.showConflicts(mod) }]
            : []),
          ...(entry.inMod !== null && mod !== OUTPUT
            ? [{ label: 'Hide in Mod', run: () => void this.#hide(entry) }]
            : []),
          'separator',
        ]
      : [];
    return [
      ...(this.#editable(entry) ? [{ label: 'Open', run: () => this.#edit(entry) }, 'separator' as const] : []),
      ...modEntries,
      {
        label: 'Reveal in File Explorer',
        keybinding: 'Shift+Alt+R',
        disabled: !entry.real,
        run: () => this.#reveal(entry),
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

  /** The file hidden in its mod (as the mod window's Files tab hides it): the next mod down, or the game's, wins. */
  async #hide(entry: FolderEntry) {
    if (!entry.mod || entry.inMod === null) return;
    await this.#host.edit('hide_mod_files', { name: entry.mod, paths: [entry.inMod], hidden: true });
  }

  /** Keys on a row, VS Code's Explorer's: Shift+Alt+R reveals it, Shift+Alt+C copies its path (with Ctrl: the path
   *  in the game's folder). */
  key = (e: KeyboardEvent, { entry }: FolderRow): boolean => {
    const press = pressOf(e);
    if (press === 'shift+alt+r') this.#reveal(entry);
    else if (press === 'shift+alt+c' && entry.real) void copyText(entry.real);
    else if (press === 'ctrl+shift+alt+c') void copyText(entry.path);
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
