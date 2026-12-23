/*
 * The mod window's area (#54, ModWindow.svelte) and Game Output's files (#53): which mod is open and on which tab, its
 * files, its text files (saved, or asked about before the window goes), and what a file's menu does. Its Nexus Mods
 * tab, its buttons and its Manage menu stay in Workbench.svelte for now: they are the downloads' and the mod list's.
 * Moved out of Workbench.svelte in #66.
 */
import { load, READING, there, type Loaded } from '#lib/loaded.ts';
import { invoke } from '@tauri-apps/api/core';
import { confirm } from '#lib/tauri.ts';
import { copyText } from '#lib/dom.ts';
import { byPath, nameLines, nameProblem } from '#lib/format.ts';
import { isTextFile } from '#lib/textfiles.ts';
import { baseName, shownPath, type FileRow } from '#lib/tree.ts';
import type { Entry, FileView, MenuEntry, ModWindowTab, TextView } from '#lib/types.ts';
import { MOD_PROGRAM, PROGRAM, type Tools } from './tools.svelte';
import { fromBin, leaveTexts, saveText, TO_BIN, type UnsavedTexts } from './texts';
import { targetOf, type Target, type Workbench } from './context';

/** What the mod window needs of the workbench besides the shared context. */
export interface ModWindowHost extends Workbench {
  /** The window is the open modal. */
  readonly shown: boolean;
  show(): void;
  hide(): void;
  /** The open game is running: its files stay as they are. */
  readonly running: boolean;
  /** A change to the open game, or to `target` (the core answers with the new view). */
  edit(command: string, args: Record<string, unknown>, target?: Target | null): Promise<unknown>;
  /** A mod's programs run as tools, or join them. */
  readonly tools: Tools;
  /** The window opened at a mod (null: Game Output): its Nexus Mods tab starts over. */
  opened(mod: Entry | null): void;
}

const fileName = (path: string) => baseName(shownPath(path));

export class ModWindowArea {
  /** The mod whose window is open (null: Game Output's), the open tab, and the text file in it. */
  open = $state<{ name: string | null; tab: ModWindowTab; file: string | null }>({
    name: null,
    tab: 'files',
    file: null,
  });
  /** Its files. */
  files = $state.raw<Loaded<FileView[]>>(READING);
  /** Counts the readings asked for by Try Again. */
  #again = $state(0);
  /** Its text files with changes that aren't saved. */
  unsaved = $state<string[]>([]);
  /** How often a text file was saved: its size in the list is read again. */
  saved = $state(0);
  /** The window itself (saving all its texts). */
  view = $state<{
    saveAll: () => Promise<boolean>;
    saveNotes: () => Promise<boolean>;
    openNext: (by: -1 | 1) => void;
  }>();
  #host: ModWindowHost;

  constructor(host: ModWindowHost) {
    this.#host = host;
  }

  /** The window is open. */
  get shown(): boolean {
    return this.#host.shown;
  }

  /** The open mod as the list has it (null: Game Output's window, or the window is shut). */
  get mod(): Entry | null {
    const { name } = this.open;
    if (!this.#host.shown) return null;
    return this.#host.current?.entries.find((e) => !e.isSeparator && e.name === name) ?? null;
  }

  /** Opens the window of `mod` (null: Game Output's); one that is open goes first, if it can. */
  async show(mod: Entry | null, tab: ModWindowTab = 'files') {
    const name = mod?.name ?? null;
    if (this.#host.shown) {
      if (this.open.name === name) return void (this.open.tab = tab);
      if (!(await this.canLeave())) return;
    }
    this.open = { name, tab, file: null };
    this.files = READING;
    this.unsaved = [];
    this.#host.opened(mod);
    this.#host.show();
  }

  /** Reads the window's files (as it opens, and after every change); a mod gone closes it. A cleanup, which drops
   *  the answer once the window has moved on. */
  read(): (() => void) | undefined {
    const host = this.#host;
    if (!host.shown || !host.current) return;
    void [this.saved, this.#again];
    const { name } = this.open;
    if (name !== null && !this.mod) return void host.hide();
    if (this.open.tab === 'notes') return;
    let gone = false;
    const { id: game } = host.current.game;
    const again = () => {
      this.files = READING;
      this.#again += 1;
    };
    void load(`files of ${name}`, () => invoke<FileView[]>('mod_files', { game, name }), again).then((files) => {
      if (!gone) this.files = files.state === 'there' ? there(files.value.sort(byPath)) : files;
    });
    return () => (gone = true);
  }

  readText = (path: string) =>
    invoke<TextView>('mod_text', { game: this.#host.current?.game.id, name: this.open.name, path });

  /** Saves a text file of the window's mod; changed by something else since it was read: only if the user says so.
   *  Its new stamp; null: not saved. */
  writeText = async (path: string, text: string, view: TextView): Promise<string | null> => {
    const host = this.#host;
    // (not `call`: its null is an error, the core's is a file changed meanwhile)
    const file = { game: host.current?.game.id, name: this.open.name, path };
    const save = (stamp: string | null) =>
      invoke<string | null>('save_mod_text', { ...file, text, encoding: view.encoding, stamp });
    try {
      const stamp = await saveText(fileName(path), view.stamp, save);
      if (stamp !== null) this.saved += 1;
      return stamp;
    } catch (e) {
      host.notify('error', String(e));
      return null;
    }
  };

  /** What would be lost with the window: text files with changes, and notes that couldn't be saved (they are saved
   *  first). */
  async unsavedTexts(): Promise<UnsavedTexts> {
    if (!this.#host.shown) return { names: [], save: async () => true };
    const view = this.view;
    const notes = !view || (await view.saveNotes());
    return {
      names: [...this.unsaved.map(fileName), ...(notes ? [] : ['Notes'])],
      save: async () => !!view && (await view.saveAll()) && (await view.saveNotes()),
    };
  }

  /** Before the window goes: what isn't saved is saved or given up, as the user says (VS Code's question). Whether it
   *  can go. */
  async canLeave(): Promise<boolean> {
    if (!(await leaveTexts(await this.unsavedTexts()))) return false;
    this.unsaved = [];
    return true;
  }

  /** Closes the window, if it can go; whether it did. */
  close = async (): Promise<boolean> => {
    if (!(await this.canLeave())) return false;
    if (this.#host.shown) this.#host.hide();
    return true;
  };

  hideFiles = (files: FileView[], hidden: boolean) =>
    void this.#host.edit('hide_mod_files', { name: this.open.name, paths: files.map((f) => f.path), hidden });

  revealFile = (path: string) =>
    void this.#host.call('reveal_mod_file', { game: this.#host.current?.game.id, name: this.open.name, path });

  /** The right-click menu of a file in the window: what its eye does, or where Game Output's file can go. */
  fileMenu = (row: FileRow, selected: FileRow[]): MenuEntry[] => {
    const { open } = this;
    const { tools, running } = this.#host;
    const files = selected.map((r) => r.file);
    const hidden = files.every((f) => f.hidden);
    const { path, dir } = row.file;
    const text = open.name !== null && open.tab !== 'text' && !dir && isTextFile(shownPath(path));
    // (a program among a mod's files: run beside the game as a tool, seeing the mods)
    const program = open.name !== null && !dir && !row.file.hidden && PROGRAM.test(path);
    const cannot = program ? tools.problem(MOD_PROGRAM) : null;
    // (what works on one file is left out for several: the row under the pointer alone would be a guess)
    const one = selected.length === 1;
    return [
      ...(program && one
        ? [
            { label: 'Run', disabled: !!cannot, run: () => void tools.modProgram(path, false) },
            { label: 'Add to Tools', run: () => void tools.modProgram(path, true) },
            'separator' as const,
          ]
        : []),
      ...(text && one
        ? [
            { label: 'Edit', keybinding: 'Enter', run: () => (this.open = { ...open, tab: 'text', file: path }) },
            'separator' as const,
          ]
        : []),
      ...(open.name === null
        ? this.outputEntries(files.map((f) => f.path))
        : [
            {
              label: hidden ? 'Show to the Game' : 'Hide from the Game',
              disabled: running,
              run: () => this.hideFiles(files, !hidden),
            },
          ]),
      'separator',
      ...(one
        ? [{ label: 'Reveal in File Explorer', keybinding: 'Shift+Alt+R', run: () => this.revealFile(path) }]
        : []),
      { label: 'Copy Relative Path', run: () => void copyText(files.map((f) => shownPath(f.path)).join('\n')) },
    ];
  };

  /** What can be done with files of Game Output (none: all of them). */
  outputEntries(paths: string[]): MenuEntry[] {
    const { running } = this.#host;
    return [
      { label: 'Create Mod from Files...', disabled: running, run: () => this.#modFromOutput(paths) },
      { label: 'Move Files to Mod...', disabled: running, run: () => this.#outputToMod(paths) },
      'separator',
      {
        label: paths.length ? 'Delete' : 'Delete All Files...',
        keybinding: 'Del',
        disabled: running,
        run: () => void this.deleteOutput(paths),
      },
    ];
  }

  #modFromOutput(paths: string[]) {
    const host = this.#host;
    const names = host.current?.entries.filter((e) => !e.isSeparator).map((e) => e.name) ?? [];
    host.ask({
      title: 'Create Mod from Files',
      placeholder: 'Name of the mod',
      prompt: 'The files move out of Game Output into a new mod, which goes to the end of the list and is on.',
      validate: (value) => nameProblem('mod', value, names)?.join('') ?? null,
      onsubmit: (name) => void host.edit('output_to_mod', { paths, name: name.trim(), new: true }),
    });
  }

  #outputToMod(paths: string[]) {
    const host = this.#host;
    const list = host.current?.entries.filter((e) => !e.isSeparator && !e.missing) ?? [];
    host.ask({
      placeholder: 'Move the files to which mod?',
      items: list.map((e) => ({
        id: e.name,
        label: e.name,
        icon: 'package',
        description: e.enabled ? undefined : 'off in this profile',
      })),
      onpick: (item) => void this.#outputInto(item.id, paths),
    });
  }

  /** The files into the mod `name`, asked first when it has some of them already (others by the same names). */
  async #outputInto(name: string, paths: string[]) {
    const host = this.#host;
    const target = targetOf(host.current);
    const there = target && (await host.call<string[]>('output_replaces', { game: target.game, paths, name }));
    if (!there) return;
    const sure =
      !there.length ||
      (await confirm(
        there.length === 1
          ? `'${name}' already has '${fileName(there[0])}'. Do you want to replace it?`
          : `'${name}' already has ${there.length} of these files. Do you want to replace them?`,
        `${there.length === 1 ? '' : nameLines(there.map(shownPath), 'file') + '\n\n'}${
          there.length === 1 ? "The mod's own goes" : "The mod's own go"
        } to the Recycle Bin.`,
        '&Replace',
      ));
    if (sure) await host.edit('output_to_mod', { paths, name, new: false }, target);
  }

  /** Deletes Game Output's files in `rows`: none is nothing here, not all of them; not while the game runs. */
  async deleteRows(rows: FileRow[]) {
    if (rows.length && !this.#host.running) await this.deleteOutput(rows.map((r) => r.file.path));
  }

  async deleteOutput(paths: string[]) {
    const sure = await confirm(
      paths.length === 1
        ? `Are you sure you want to delete '${fileName(paths[0])}'?`
        : paths.length
          ? `Are you sure you want to delete the ${paths.length} selected files and folders?`
          : 'Are you sure you want to delete all files in Game Output?',
      `The files the game and its mods wrote can include mods' settings. ${fromBin(paths.length)}`,
      TO_BIN,
    );
    if (sure) await this.#host.edit('delete_output', { paths });
  }
}
