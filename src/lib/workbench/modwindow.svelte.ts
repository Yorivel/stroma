/*
 * The mod window's area (#54, ModWindow.svelte) and Game Output's files (#53): which mod is open and on which tab, its
 * files, its text files (saved, or asked about before the window goes), and what a file's menu does. Its Nexus Mods
 * tab, its buttons and its Manage menu stay in Workbench.svelte for now: they are the downloads' and the mod list's.
 * Moved out of Workbench.svelte in #66.
 */
import { log } from '#lib/log.ts';
import { load, READING, there, valueOf, type Loaded } from '#lib/loaded.ts';
import { invoke } from '@tauri-apps/api/core';
import { confirm } from '#lib/tauri.ts';
import { copyText } from '#lib/dom.ts';
import { byPath, nameLines, nameProblem, type NameProblem } from '#lib/format.ts';
import { pressOf } from '#lib/keybindings.ts';
import { isTextFile } from '#lib/textfiles.ts';
import { baseName, folderOf, isAt, movedPath, pathIn, shownPath, type FileRow } from '#lib/tree.ts';
import type { Entry, FileView, MenuEntry, ModWindowTab, TextView } from '#lib/types.ts';
import { MOD_PROGRAM, PROGRAM, type Tools } from './tools.svelte';
import { fromBin, leaveTexts, saveText, TO_BIN, type UnsavedTexts } from './texts';
import { targetOf, type Target, type Workbench } from './context';

/** What the mod window needs of the workbench besides the shared context. */
export interface ModWindowHost extends Workbench {
  /** Whether a file of a mod has text not saved in a tab of its own. */
  unsavedTab: (mod: string, path: string) => boolean;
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
  /** Previous or Next went to a mod: the list follows. */
  went(mod: Entry): void;
  /** Where a text file opens, when not in the window's own Text Files tab. */
  openText?(mod: string, path: string): void;
}

/** What was cut or copied: one for every place a mod's files show. */
export class FileClip {
  /** What was cut or copied, of the game `game`. */
  clip = $state.raw<(CutOrCopied & { game: string }) | null>(null);
  /** The files copied in Windows, when they were last looked at (core: `copied_files`): `at` counts what was put on the
   *  clipboard. */
  copied = $state.raw<{ paths: string[]; at: number }>({ paths: [], at: 0 });
  /** That count at the last Cut or Copy here: files copied in Windows since then are the ones Paste means. */
  takenAt = $state(0);
}

const fileName = (path: string) => baseName(shownPath(path));

/** What a command made in the files: its path, or one that wasn't there before (`files`: those of now, as they show). */
export type Made = string | ((files: string[]) => string | undefined);

/** A file or folder of a mod that goes by another path. */
export interface FileMove {
  old: { mod: string; path: string };
  now: { mod: string; path: string };
}

/** The files cut or copied in a mod's window, until others are (the core's `CutOrCopied`). */
interface CutOrCopied {
  source: string;
  paths: string[];
  cut: boolean;
}

/** The files' paths, a folder's before those of what is in it. */
const inOrder = (files: FileView[]): string[] => files.map((f) => f.path).sort((a, b) => a.length - b.length);

/** What the commands that rename and paste a mod's files move, for the files open in tabs. */
export function movesOf(command: string, args: Record<string, unknown>): FileMove[] {
  const mod = String(args.name);
  if (command === 'rename_mod_file') {
    const path = String(args.path);
    const ending = path.slice(shownPath(path).length); // (a hidden one stays hidden)
    const to = String(args.to).replaceAll('/', '\\') + (baseName(path) === fileName(path) ? '' : ending);
    return [{ old: { mod, path }, now: { mod, path: pathIn(folderOf(path), to) } }];
  }
  const { source, paths, cut } = args.files as CutOrCopied;
  if (!cut) return [];
  return paths.map((path) => ({
    old: { mod: source, path },
    now: { mod, path: pathIn(String(args.into), baseName(path)) },
  }));
}

/** A name being typed in the files: a new file's or folder's in `parent`, or `path`'s new one. */
export interface Naming {
  kind: 'file' | 'folder' | 'rename';
  parent: string;
  path: string | null;
}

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
    /** Gives up notes that couldn't be saved. */
    dropNotes: () => void;
    openNext: (by: -1 | 1) => void;
    renameTitle: () => void;
  }>();
  /** The name being typed, and what is typed. */
  naming = $state.raw<Naming | null>(null);
  typed = $state('');
  #clipboard: FileClip;
  /** The last file that went by another name (null: it is gone), for the text open in the window. */
  lastMove = $state.raw<(path: string) => string | null>((path) => path);
  /** A file made here that opens as text once the window's files have it. */
  #made: string | null = null;
  #host: ModWindowHost;

  constructor(host: ModWindowHost, clipboard = new FileClip()) {
    this.#host = host;
    this.#clipboard = clipboard;
  }

  get clip() {
    return this.#clipboard.clip;
  }
  set clip(clip) {
    this.#clipboard.clip = clip;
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
    this.turnTo(mod, tab);
    this.#host.show();
    void this.lookAtClipboard();
  }

  /** Starts over with `mod` (null: Game Output): what was open has been left. */
  turnTo(mod: Entry | null, tab: ModWindowTab) {
    this.open = { name: mod?.name ?? null, tab, file: null };
    this.files = READING;
    this.unsaved = [];
    this.naming = null;
    this.#made = null;
    this.#host.opened(mod);
  }

  /** Where the open mod is among `shown`, the mods as the list shows them (those of the profile when it isn't in there),
   *  for the window's Previous and Next, which keep its tab. */
  navigation(shown: Entry[]): { current: number; total: number; go: (to: number) => void } | undefined {
    const { mod } = this;
    if (!mod) return undefined;
    const at = (list: Entry[]) => list.findIndex((e) => e.name === mod.name);
    const mods = at(shown) >= 0 ? shown : (this.#host.current?.entries.filter((e) => !e.isSeparator) ?? []);
    return { current: at(mods), total: mods.length, go: (to) => void this.#go(mods[to]) };
  }
  async #go(mod: Entry) {
    const { tab } = this.open;
    await this.show(mod, tab === 'nexus' && mod.nexusId == null ? 'files' : tab);
    if (this.open.name === mod.name) this.#host.went(mod);
  }

  /** Reads the window's files (as it opens, and after every change); a mod gone closes it. A cleanup, which drops
   *  the answer once the window has moved on. */
  read(): (() => void) | undefined {
    const host = this.#host;
    if (!host.shown || !host.current) return;
    void [this.saved, this.#again];
    const { name } = this.open;
    if (name !== null && !this.mod) return void host.hide();
    // (Game Output's header counts them on every tab)
    if (name !== null && !['files', 'text'].includes(this.open.tab)) return;
    let gone = false;
    const { id: game } = host.current.game;
    const again = () => {
      this.files = READING;
      this.#again += 1;
    };
    void load(`files of ${name}`, () => invoke<FileView[]>('mod_files', { game, name }), again).then((files) => {
      if (gone) return;
      this.files = files.state === 'there' ? there(files.value.sort(byPath)) : files;
      this.#openMade();
    });
    return () => (gone = true);
  }
  /** The file just made opens (fileActions.ts openExplorerAndCreate): not before the list has it, or the Text Files tab
   *  would show the list's first instead. */
  #openMade() {
    const made = this.#made?.toLowerCase();
    const file = made && valueOf(this.files)?.find((f) => !f.dir && shownPath(f.path).toLowerCase() === made)?.path;
    if (!file) return;
    this.#made = null;
    if (this.open.tab === 'files') this.openText(file);
  }

  /** Opens a text file of the mod: in the Text Files tab, or where the host has them. */
  openText = (path: string) => {
    const { name } = this.open;
    if (name !== null && this.#host.openText) this.#host.openText(name, path);
    else this.open = { ...this.open, tab: 'text', file: path };
  };

  /** Reads the files again: something was done to them that the core doesn't tell. */
  readAgain = () => void (this.#again += 1);

  readText = (path: string) =>
    invoke<TextView>('mod_text', { game: this.#host.current?.game.id, name: this.open.name, path });

  /** Reads a file once more for its Revert File; one that can't be is told. */
  readTextAgain = (path: string) =>
    this.readText(path).catch((e) => {
      this.#host.notify('error', `Couldn't revert '${fileName(path)}': ${e}`);
      return null;
    });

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
    this.view?.dropNotes(); // (saved, or given up: going, they aren't saved after all)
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

  // --- A mod's files made, renamed, moved and deleted, as in VS Code's Explorer (fileActions.contribution.ts)

  /** The paths in the window's files, as they show. */
  #shown = () => (this.files.state === 'there' ? this.files.value.map((f) => shownPath(f.path)) : []);

  /** Starts typing the name of a new file or folder in `parent` ('': at the top). */
  startNew(kind: 'file' | 'folder', parent: string) {
    this.typed = '';
    this.naming = { kind, parent, path: null };
  }
  startRename(path: string) {
    this.typed = fileName(path);
    this.naming = { kind: 'rename', parent: folderOf(path), path };
  }

  /** What is wrong with the name being typed: slashes make folders, as in VS Code. */
  get nameWrong(): NameProblem {
    const { naming } = this;
    if (!naming) return null;
    const parent = shownPath(naming.parent);
    const parts = this.typed.trim().split(/[\\/]/);
    const own = naming.path && shownPath(naming.path).toLowerCase();
    const whole = pathIn(parent, parts.join('\\')).toLowerCase();
    const taken = this.#shown().some((path) => path.toLowerCase() === whole && whole !== own);
    for (const part of parts) {
      const wrong = nameProblem('file or folder', part, taken && parts.length === 1 ? [part] : []);
      if (wrong) return wrong;
    }
    return taken ? ['A file or folder ', parts.join('\\'), ' already exists. Please choose a different name.'] : null;
  }

  /** The typing ended: `keep` keeps a good name. The path to show then (null: nothing changed). */
  endNaming = async (keep: boolean): Promise<string | null> => {
    const { naming, typed, nameWrong } = this;
    this.naming = null;
    const to = typed.trim().replaceAll('/', '\\');
    if (!keep || !naming || nameWrong) return null;
    const { name } = this.open;
    if (naming.path === null) {
      const path = pathIn(naming.parent, to);
      this.#made = naming.kind === 'file' && isTextFile(path) ? shownPath(path) : null;
      const made = await this.#host.edit('new_mod_file', { name, path, folder: naming.kind === 'folder' });
      if (!made) this.#made = null;
      return made ? shownPath(path) : null;
    }
    if (to === fileName(naming.path)) return null;
    const path = pathIn(shownPath(naming.parent), to);
    const from = shownPath(naming.path);
    this.lastMove = (at) => movedPath(shownPath(at), from, path);
    return (await this.#host.edit('rename_mod_file', { name, path: naming.path, to })) ? path : null;
  };

  /** Cut or Copy of `files`. */
  take(files: FileView[], cut: boolean) {
    const { name } = this.open;
    const game = this.#host.current?.game.id;
    if (name && game && files.length) this.clip = { game, source: name, paths: inOrder(files), cut };
    void this.lookAtClipboard().then(() => (this.#clipboard.takenAt = this.#clipboard.copied.at));
  }

  /** Looks whether files were copied in Windows: as the window opens, and whenever Stroma's gets the focus back. */
  lookAtClipboard = async () => {
    if (!this.#host.shown) return;
    try {
      this.#clipboard.copied = (await invoke<{ paths: string[]; at: number } | null>('copied_files')) ?? {
        paths: [],
        at: 0,
      };
    } catch (e) {
      log.warn(`Windows' clipboard: ${e}`);
    }
  };
  /** Whether Paste means the files copied in Windows: nothing was cut or copied here since. */
  get #fromWindows(): boolean {
    return (
      this.#clipboard.copied.paths.length > 0 && (!this.clip || this.#clipboard.copied.at !== this.#clipboard.takenAt)
    );
  }
  /** Whether what was cut or copied can go into this mod. */
  get canPaste(): boolean {
    if (this.#host.running) return false;
    return this.#fromWindows || (!!this.clip && this.clip.game === this.#host.current?.game.id);
  }
  /** Whether `path` is cut: dimmed until it is pasted. */
  isCut = (path: string) =>
    !!this.clip?.cut && this.clip.source === this.open.name && this.clip.paths.some((p) => isAt(path, p));

  /** Pastes into the folder of `row` (itself, when it is one; null: the top): what was cut asks before it takes the
   *  place of other files. The path to show then. */
  paste = async (row: FileRow | null): Promise<Made | null> => {
    await this.lookAtClipboard();
    const { clip } = this;
    const { name } = this.open;
    if (!this.canPaste || name === null) return null;
    let into = row ? (row.file.dir ? row.file.path : folderOf(row.file.path)) : '';
    if (this.#fromWindows) {
      const { paths } = this.#clipboard.copied;
      // (asked: what was copied outside isn't seen here, fileActions.ts "explorer.confirmPasteNative")
      const sure = await confirm(
        paths.length > 1
          ? `Are you sure you want to paste the following ${paths.length} files?`
          : `Are you sure you want to paste '${baseName(paths[0])}'?`,
        paths.length > 1 ? nameLines(paths.map(baseName), 'file') : '',
        '&Paste',
      );
      return sure ? this.#add(name, paths, into, true) : null;
    }
    if (!clip) return null;
    // (a folder pasted on itself: beside it, fileActions.ts)
    if (clip.source === name && clip.paths.includes(into)) into = folderOf(into);
    const made = await this.#put(name, clip, into);
    if (clip.cut && made !== undefined) this.clip = null; // (also when some couldn't go: fileActions.ts pasteFileHandler)
    return made ?? null;
  };

  /** Whether dragged files can go into the folder `into` ('': the top): there is one that isn't there, and none goes into
   *  itself. */
  canMove = (files: FileView[], into: string): boolean =>
    this.open.name !== null &&
    !this.#host.running &&
    files.some((f) => folderOf(f.path) !== into) &&
    !files.some((f) => f.dir && isAt(into, f.path));

  /** Moves dragged files into the folder `into`, asked first (explorerViewer.ts FileDragAndDrop.drop). The path to show
   *  then. */
  moveInto = async (files: FileView[], into: string): Promise<Made | null> => {
    const { name } = this.open;
    const moving = files.filter((f) => folderOf(f.path) !== into);
    if (name === null || !this.canMove(moving, into)) return null;
    const paths = inOrder(moving);
    const where = into ? `into '${fileName(into)}'` : `to the top of '${name}'`;
    const sure = await confirm(
      paths.length > 1
        ? `Are you sure you want to move the following ${paths.length} files or folders ${where}?`
        : `Are you sure you want to move '${fileName(paths[0])}' ${where}?`,
      paths.length > 1 ? nameLines(paths.map(shownPath), 'file') : '',
      '&Move',
    );
    return sure ? ((await this.#put(name, { source: name, paths, cut: true }, into)) ?? null) : null;
  };

  /** Copies files dropped from Windows into the folder `into`, asked first where they take the place of others
   *  (fileImportExport.ts ExternalFileImport). The path to show then. */
  addFiles = async (paths: string[], into: string): Promise<Made | null> => {
    const { name } = this.open;
    return name === null || this.#host.running ? null : this.#add(name, paths, into, false);
  };
  /** `beside`: under names of their own where those are taken. */
  async #add(name: string, paths: string[], into: string, beside: boolean): Promise<Made | null> {
    const target = targetOf(this.#host.current);
    const before = new Set(this.#shown());
    let there: string[] | null = [];
    if (!beside) there = await this.#host.call<string[]>('replaced_in_mod', { game: target?.game, name, into, paths });
    if (!there || !(await this.#mayReplace(there))) return null;
    const args = { name, into, paths, beside, replace: there.length > 0 };
    if (!(await this.#host.edit('add_to_mod', args, target))) return null;
    return beside ? (now) => now.find((path) => !before.has(path)) : pathIn(shownPath(into), baseName(paths[0]));
  }

  /** Asks before the files `there` are replaced; true when there are none. */
  async #mayReplace(there: string[]): Promise<boolean> {
    if (!there.length) return true;
    const one = there.length === 1;
    return confirm(
      one
        ? `A file or folder with the name '${baseName(there[0])}' already exists in the destination folder. Do you want to replace it?`
        : `${there.length} files or folders with these names already exist in the destination folder. Do you want to replace them?`,
      `${one ? '' : nameLines(there, 'file') + '\n\n'}${fromBin(there.length)}`,
      '&Replace',
    );
  }

  /** Copies or moves files into a folder of the mod `name`. The path to show then; undefined: the user said no; null: it
   *  failed. */
  async #put(name: string, { source, paths, cut }: CutOrCopied, into: string): Promise<Made | null | undefined> {
    const to = paths.map((path) => pathIn(shownPath(into), fileName(path)));
    const before = new Set(this.#shown());
    if (cut) {
      const there = to.filter((path, i) => before.has(path) && !(source === name && path === shownPath(paths[i])));
      if (!(await this.#mayReplace(there))) return undefined;
      if (source === name) {
        const from = paths.map(shownPath);
        this.lastMove = (at) => from.reduce((path, f, i) => movedPath(path, f, to[i]), shownPath(at));
      }
    }
    const files = { source, paths, cut };
    const view = await this.#host.edit('paste_mod_files', { name, into, files, replace: cut });
    if (!view) return null;
    return cut ? to[0] : (now) => now.find((path) => !before.has(path));
  }

  /** Deletes a mod's files and folders, asked first. */
  async deleteFiles(files: FileView[]) {
    const { name } = this.open;
    if (!files.length || name === null || this.#host.running) return;
    const paths = files.map((f) => f.path);
    const [first] = files;
    const unsaved =
      this.unsaved.some((path) => paths.some((p) => isAt(path, p))) ||
      paths.some((p) => this.#host.unsavedTab(name, p));
    const sure = await confirm(
      files.length > 1
        ? `Are you sure you want to delete the following ${files.length} files or folders?`
        : `Are you sure you want to delete '${fileName(first.path)}'${first.dir ? ' and its contents' : ''}?`,
      `${files.length > 1 ? nameLines(paths.map(shownPath), 'file') + '\n\n' : ''}${
        unsaved ? "What you typed there and didn't save is lost. " : ''
      }${fromBin(files.length)}`,
      TO_BIN,
    );
    if (!sure) return;
    this.lastMove = (at) => (paths.some((p) => isAt(at, p)) ? null : at);
    await this.#host.edit('delete_mod_files', { name, paths });
  }

  /** Copy Path: where the files are, a line for each. */
  async copyPaths(files: FileView[]) {
    const game = this.#host.current?.game.id;
    const mod = this.open.name;
    const at = files.map(({ path }) =>
      this.#host.call<string>('editor_file_path', { file: { kind: 'mod', game, mod, path } }),
    );
    const paths = (await Promise.all(at)).filter((path) => path !== null);
    if (paths.length) await copyText(paths.join('\r\n'));
  }

  /** The keys of VS Code's Explorer on a row of a mod's files. What the window does then: `show` the path. */
  fileKey = (e: KeyboardEvent, row: FileRow, selected: FileRow[], show: (made: Made | null) => void): boolean => {
    const files = selected.map((r) => r.file);
    const press = pressOf(e);
    const { running } = this.#host;
    if (this.open.name === null) {
      if (press !== 'delete') return false;
      void this.deleteRows(selected);
    } else if (press === 'f2' && !running) this.startRename(row.file.path);
    else if (press === 'delete') void this.deleteFiles(files);
    else if (press === 'ctrl+x' && !running) this.take(files, true);
    else if (press === 'ctrl+c') this.take(files, false);
    else if (press === 'ctrl+v') void this.paste(row).then(show);
    else if (press === 'shift+alt+c') void this.copyPaths(files);
    else if (press === 'escape' && this.clip?.cut) this.clip = null;
    else return false;
    return true;
  };

  /** What the window's empty space offers: a mod's top folder. */
  blankMenu = (show: (made: Made | null) => void): MenuEntry[] =>
    this.open.name === null
      ? []
      : [
          ...this.#newEntries(''),
          { label: 'Reveal in File Explorer', run: () => this.revealFile('') },
          'separator',
          this.#pasteEntry(null, show),
        ];
  #newEntries = (parent: string): MenuEntry[] => {
    const disabled = this.#host.running;
    return [
      { label: 'New File...', disabled, run: () => this.startNew('file', parent) },
      { label: 'New Folder...', disabled, run: () => this.startNew('folder', parent) },
    ];
  };
  #pasteEntry = (row: FileRow | null, show: (made: Made | null) => void): MenuEntry => ({
    label: 'Paste',
    keybinding: 'Ctrl+V',
    disabled: !this.canPaste,
    run: () => void this.paste(row).then(show),
  });

  /** The right-click menu of a file in the window: VS Code's Explorer's, with what its eye does, or where Game Output's
   *  file can go. */
  fileMenu = (row: FileRow, selected: FileRow[], show?: (made: Made | null) => void): MenuEntry[] => {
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
    const relative = {
      label: 'Copy Relative Path',
      run: () => void copyText(files.map((f) => shownPath(f.path)).join('\r\n')),
    };
    // (the list of texts beside the editor has no folders and no names to type in)
    const edits: MenuEntry[] =
      open.name === null || !show
        ? []
        : [
            ...(one ? ['separator' as const] : []), // (Reveal is one file's)
            { label: 'Cut', keybinding: 'Ctrl+X', disabled: running, run: () => this.take(files, true) },
            { label: 'Copy', keybinding: 'Ctrl+C', run: () => this.take(files, false) },
            ...(dir && one ? [this.#pasteEntry(row, show)] : []),
            'separator',
            { label: 'Copy Path', keybinding: 'Shift+Alt+C', run: () => void this.copyPaths(files) },
            relative,
            'separator',
            ...(one
              ? [{ label: 'Rename...', keybinding: 'F2', disabled: running, run: () => this.startRename(path) }]
              : []),
            { label: 'Delete', keybinding: 'Del', disabled: running, run: () => void this.deleteFiles(files) },
          ];
    return [
      ...(edits.length && dir && one ? [...this.#newEntries(path), 'separator' as const] : []),
      ...(program && one
        ? [
            { label: 'Run', disabled: !!cannot, run: () => void tools.modProgram(path, false) },
            { label: 'Add to Tools', run: () => void tools.modProgram(path, true) },
            'separator' as const,
          ]
        : []),
      ...(text && one
        ? [{ label: 'Edit', keybinding: 'Enter', run: () => this.openText(path) }, 'separator' as const]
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
      ...(edits.length ? edits : [relative]),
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
          ? `Are you sure you want to delete the following ${paths.length} files or folders?`
          : 'Are you sure you want to delete all files in Game Output?',
      `${paths.length > 1 ? nameLines(paths.map(shownPath), 'file') + '\n\n' : ''}The files the game and its mods wrote can include mods' settings. ${fromBin(paths.length)}`,
      TO_BIN,
    );
    if (sure) await this.#host.edit('delete_output', { paths });
  }
}
