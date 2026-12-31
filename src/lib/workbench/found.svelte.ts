/*
 * Found Files (core: library/found.rs, commands/found.rs): what Clean Up took out of the open game's folder, a pane at
 * the bottom of the Explorer, where VS Code has the Timeline with its older copies of files and their Restore. Each
 * clean-up is a row with its files under it; whole or in part they go back into the game's folder (Put Back), become a
 * mod, or are deleted. The pane is there only while a game has some.
 */
import { invoke } from '@tauri-apps/api/core';
import { bytes, plural } from '#lib/format.ts';
import { pressOf } from '#lib/keybindings.ts';
import { load, READING, valueOf, type Loaded } from '#lib/loaded.ts';
import { isTextFile } from '#lib/textfiles.ts';
import type { TreeRow } from '#lib/tree.ts';
import type { FoundFolder, Game, MenuEntry, PutBackDone } from '#lib/types.ts';
import type { Workbench } from './context';
import { bytesTold, type Operations } from './operations.svelte.ts';
import { fromBin, TO_BIN } from './texts';

export interface FoundRow extends TreeRow {
  folder: string;
  /** A file's path in the game's folder; none: the clean-up itself. */
  path?: string;
}

export interface FoundHost extends Pick<Workbench, 'call' | 'notify' | 'current'> {
  /** The games, and the open one's profile, read again. */
  refresh(): Promise<void>;
  confirm(message: string, detail: string, button: string): Promise<boolean>;
  makeMod(game: Game, folder: string): Promise<void>;
  /** Shows a text file of the clean-up `folder` in an editor tab, to read. */
  readText(game: string, folder: string, path: string): void;
  /** Calls the core, a failure being the caller's to tell. */
  core<T>(command: string, args?: Record<string, unknown>): Promise<T>;
  readonly operations: Operations;
}

/** The pane's rows: the clean-ups, newest first, each with its files unless it is folded. */
export function foundRows(folders: FoundFolder[], folded: Record<string, boolean>): FoundRow[] {
  return folders.flatMap(({ folder, files }) => {
    const row: FoundRow = {
      key: folder,
      depth: 0,
      label: folder,
      icon: 'folder',
      description: [plural(files.length, 'file'), bytes(files.reduce((n, f) => n + f.size, 0))].join(' · '),
      title: `Taken out by Clean Up on ${folder}`,
      folder,
      foldable: files.length > 0,
      action: { icon: 'discard', label: 'Put Back' },
    };
    if (folded[folder]) return [row];
    return [
      row,
      ...files.map((f) => {
        const at = f.path.lastIndexOf('\\');
        return {
          key: `${folder}|${f.path}`,
          depth: 1,
          label: f.path.slice(at + 1),
          icon: 'file',
          description: f.path.slice(0, Math.max(at, 0)),
          aside: [f.steam ? 'changed' : '', bytes(f.size)].filter(Boolean).join(' · '),
          title: f.steam ? `${f.path}\nOne of the game's own files, changed` : f.path,
          folder,
          path: f.path,
          foldable: false,
          action: { icon: 'discard', label: 'Put Back' },
        };
      }),
    ];
  });
}

/** What rows stand for, by clean-up: its files, or all of it (an empty list) when its own row is among them. */
export function byFolder(rows: FoundRow[]): Map<string, string[]> {
  const all = new Map<string, string[]>();
  const whole = new Set(rows.filter((r) => r.path === undefined).map((r) => r.folder));
  for (const { folder, path } of rows) {
    const paths = all.get(folder) ?? [];
    all.set(folder, whole.has(folder) || path === undefined ? [] : [...paths, path]);
  }
  return all;
}

export class Found {
  read = $state.raw<Loaded<FoundFolder[]>>(READING);
  #host: FoundHost;
  /** The game read last. */
  #game = '';
  #asked = 0;

  constructor(host: FoundHost) {
    this.#host = host;
  }

  get folders(): FoundFolder[] {
    return valueOf(this.read) ?? [];
  }

  /** The files of `game` are read. */
  has = (game: string) => this.#game === game && this.read.state === 'there';

  /** Reads the open game's again; what shows stays meanwhile, unless it is another game's. */
  async load() {
    const game = this.#host.current?.game;
    if (!game) return;
    if (this.#game !== game.id) this.read = READING;
    this.#game = game.id;
    const asked = ++this.#asked;
    const read = await load(
      'found files',
      () => invoke<FoundFolder[]>('found_files', { game: game.id }),
      () => void this.load(),
    );
    if (asked === this.#asked) this.read = read;
  }

  /** Put Back: into the game's folder again, where each file was. The core asks about what that would replace. */
  async putBack(game: Game, rows: FoundRow[]) {
    const host = this.#host;
    if (host.operations.runs(`put-back:${game.id}`)) return;
    const all: PutBackDone = { files: [], failed: [], kept: [], skipped: 0 };
    for (const [folder, paths] of byFolder(rows)) {
      const done = await host.operations.run(
        {
          id: `put-back:${game.id}`,
          title: `Putting files back into ${game.name}'s folder`,
          failed: `Couldn't put files back into ${game.name}'s folder`,
          again: () => void this.putBack(game, rows),
          asksFirst: true,
        },
        (tell) =>
          host.core<PutBackDone | null>('put_back_found', { game: game.id, folder, paths, progress: bytesTold(tell) }),
      );
      if (!done) break; // (cancelled, or told why not)
      all.files.push(...done.files);
      all.failed.push(...done.failed);
      all.kept.push(...done.kept);
      all.skipped += done.skipped;
    }
    await this.#changed();
    if (all.files.length)
      host.notify(
        'info',
        `Put ${plural(all.files.length, 'file')} back into ${game.name}'s folder.`,
        [
          all.skipped && `${plural(all.skipped, 'file')} stayed in Found Files.`,
          all.kept.length &&
            `Game Output has its own version of ${all.kept.length === 1 ? `'${all.kept[0]}'` : plural(all.kept.length, 'file')}, which the game gets instead.`,
        ]
          .filter(Boolean)
          .join(' '),
      );
    if (all.failed.length) {
      const [[path, why], ...more] = all.failed;
      const rest = more.length ? `, and ${plural(more.length, 'other file')}` : '';
      host.notify(
        'error',
        `Couldn't put back '${path}'${rest}: ${why.replace(/\.?$/, '.')}`,
        more.length ? 'They are still in Found Files; the log names each one.' : 'It is still in Found Files.',
      );
    }
  }

  /** Delete: to the Recycle Bin, asked first. */
  async delete(game: Game, rows: FoundRow[]) {
    const parts = byFolder(rows);
    const count = [...parts].reduce(
      (n, [folder, paths]) => n + (paths.length || (this.folders.find((f) => f.folder === folder)?.files.length ?? 0)),
      0,
    );
    const [first] = rows;
    const what =
      rows.length === 1
        ? first.path === undefined
          ? `the Found Files of ${first.folder} (${plural(count, 'file')})`
          : `'${first.label}'`
        : `these ${plural(count, 'file')}`;
    if (!(await this.#host.confirm(`Are you sure you want to delete ${what}?`, fromBin(count), TO_BIN))) return;
    for (const [folder, paths] of parts) await this.#host.call('delete_found', { game: game.id, folder, paths });
    await this.#changed();
  }

  /** Enter, a double click: a text to read here, else the file in File Explorer. */
  open = (game: Game, row: FoundRow) => {
    if (row.path !== undefined && isTextFile(row.path)) this.#host.readText(game.id, row.folder, row.path);
    else this.reveal(game, [row]);
  };

  reveal = (game: Game, rows: FoundRow[]) =>
    void this.#host.call('reveal_found', {
      game: game.id,
      files: rows.map(({ folder, path }) => ({ folder, path })),
    });

  menu(game: Game, row: FoundRow, picked: FoundRow[]): MenuEntry[] {
    return [
      ...(picked.length === 1 && row.path !== undefined && isTextFile(row.path)
        ? [{ label: 'Open', keybinding: 'Enter', run: () => this.open(game, row) }, 'separator' as const]
        : []),
      { label: 'Put Back', run: () => void this.putBack(game, picked) },
      ...(row.path === undefined && picked.length === 1
        ? [{ label: 'Make a Mod', run: () => void this.#makeMod(game, row.folder) }]
        : []),
      'separator',
      { label: 'Reveal in File Explorer', keybinding: 'Shift+Alt+R', run: () => this.reveal(game, picked) },
      'separator',
      { label: 'Delete', keybinding: 'Delete', run: () => void this.delete(game, picked) },
    ];
  }

  /** The menu's keys on a row: whether it was one. */
  key(game: Game, e: KeyboardEvent, picked: FoundRow[]): boolean {
    const press = pressOf(e);
    if (press === 'delete') void this.delete(game, picked);
    else if (press === 'shift+alt+r') this.reveal(game, picked);
    else return false;
    return true;
  }

  async #makeMod(game: Game, folder: string) {
    await this.#host.makeMod(game, folder);
    await this.load();
  }

  async #changed() {
    await Promise.all([this.load(), this.#host.refresh()]);
  }
}
