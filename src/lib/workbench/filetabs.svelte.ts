/*
 * Files in editor tabs (#78): Stroma's own TOML files and a game's Game.toml (as VS Code opens its settings and
 * keybindings JSON in its own editor), the game's own text files and Found Files' (read only), a profile's settings files
 * (Saves & Settings), and mods' text files
 * (FileEditor.svelte; core: commands/explorer.rs `editor_file`, a mod's through the mod window's `mod_text`). Which are open, their changes, saving them and leaving them.
 */
import { invoke } from '@tauri-apps/api/core';
import { copyText } from '#lib/dom.ts';
import { baseName, isAt, movedPath, shownPath } from '#lib/tree.ts';
import type { Game, MenuEntry, Tab, TextView } from '#lib/types.ts';
import type { Target, Workbench } from './context';
import { FileText } from './filetext.svelte';
import { saveText, type UnsavedTexts } from './texts';

/** What the workbench gives the file tabs besides the shared context. */
export interface FileTabsHost extends Workbench {
  /** Opens (or shows) an editor tab, the modal closing (the file opens in the editor behind it). */
  openTab(tab: Tab, preview: boolean): void;
  /** Gives open tabs other ids (`to`: a tab's new one, or its own). */
  renameTabs(to: (id: string) => string, describe: (id: string) => Partial<Tab>): void;
  /** Whether the files of a mod of `game` may be changed (asked when a locked list uses it). */
  mayChangeFiles(game: string, mod: string): Promise<boolean>;
  /** The profile of an open tab's game that is shown, when it has its own Game Output (#147). */
  ownOutput(game: string): string | undefined;
  /** Reads the games again (a Game.toml saved). */
  refresh(): Promise<void>;
}

/** Which file a tab has (core: commands::explorer::EditorFile). */
export type EditorFile =
  | { kind: 'settings' | 'keybindings' }
  | { kind: 'game'; game: string }
  | { kind: 'in-game'; game: string; path: string }
  /** A settings file of the game, as the Saves view lists it for the profile: its own, or the shared one. */
  | { kind: 'own-settings'; game: string; profile: string; name: string }
  /** A file of Game Output: of the one `profile` has of its own, else of the shared one. */
  | { kind: 'output'; game: string; path: string; profile?: string }
  /** A file a clean-up (`folder`) took out of the game's folder. */
  | { kind: 'found'; game: string; folder: string; path: string }
  /** `against`: another mod's file it is compared with. `profile`: the one whose own Game Output may have the copy the
   *  game reads. */
  | {
      kind: 'mod';
      game: string;
      mod: string;
      path: string;
      against?: { mod: string; path: string };
      profile?: string;
    };

export interface FileTab {
  /** Stays when the file goes by another name. */
  key: number;
  /** What was typed, whichever editors show it. */
  text: FileText;
  file: EditorFile;
  name: string;
  /** What the file is, over the editor. */
  note: string;
  readOnly: boolean;
}

/** The id of a file's tab. */
function tabId(file: EditorFile): string {
  if (file.kind === 'game') return `file:game:${file.game}`;
  if (file.kind === 'in-game') return `file:in-game:${file.game}:${file.path}`;
  if (file.kind === 'own-settings') return `file:own-settings:${file.game}:${file.profile}:${file.name}`;
  // (a profile only where it has its own Game Output, and last: the ids of earlier versions have none)
  const own = 'profile' in file && file.profile ? `:${file.profile}` : '';
  if (file.kind === 'output') return `file:output:${file.game}:${file.path}${own}`;
  if (file.kind === 'found') return `file:found:${file.game}:${file.folder}:${file.path}`;
  if (file.kind === 'mod') {
    const against = file.against ? `:${file.against.mod}:${file.against.path}` : '';
    return `file:mod:${file.game}:${file.mod}:${file.path}${against}${own}`;
  }
  return `file:${file.kind}`;
}

type ModFile = Extract<EditorFile, { kind: 'mod' }>;
const modNote = ({ mod, against }: ModFile) =>
  against
    ? `Left: ${against.mod}'s file, only to be read here. Right: ${mod}'s, your changes are kept when the mod updates.`
    : `${mod}'s file, the copy the game reads: your changes are kept when the mod updates.`;
/** What a mod's file is told apart by in its tab. */
const whose = ({ mod, against, profile }: ModFile) =>
  (against ? `${against.mod} ↔ ${mod}` : mod) + (profile ? ` · ${profile}` : '');

/** What a file's id doesn't say. */
interface About {
  /** Its name (else its path's end). */
  name?: string;
  /** Its game's name. */
  game?: string;
}

/** What a file's tab and the line over its editor say. */
function describe(
  file: EditorFile,
  about: About,
): Pick<FileTab, 'name' | 'note' | 'readOnly'> & Pick<Tab, 'description'> {
  switch (file.kind) {
    case 'settings':
      return {
        name: 'Settings.toml',
        note: "Stroma's settings, as the Settings page writes them: they apply as you save.",
        readOnly: false,
      };
    case 'keybindings':
      return {
        name: 'Keybindings.toml',
        note: 'Your keyboard shortcuts, as the Keyboard Shortcuts page writes them: they apply as you save.',
        readOnly: false,
      };
    case 'game':
      return {
        name: 'Game.toml',
        note: `${about.game} in Stroma: its profile, its folders, how it starts. A file that wouldn't read isn't saved.`,
        readOnly: false,
        description: about.game,
      };
    case 'in-game':
      return {
        name: about.name ?? baseName(file.path),
        note: "The game's own file: it can only be read here, as mods never change the game's files.",
        readOnly: true,
        description: file.path.includes('\\') ? file.path.slice(0, file.path.lastIndexOf('\\')) : undefined,
      };
    case 'own-settings':
      return {
        name: file.name,
        note: `The game's settings, as ${file.profile} has them. While the game runs they can't be saved here.`,
        readOnly: false,
        description: file.profile,
      };
    case 'output':
      return {
        name: baseName(file.path),
        note: "Written while the game or a tool ran. While the game runs it can't be saved here.",
        readOnly: false,
        description: file.profile ? `Game Output · ${file.profile}` : 'Game Output',
      };
    case 'found':
      return {
        name: baseName(file.path),
        note: "Taken out of the game's folder, so the game doesn't read it. It can only be read here.",
        readOnly: true,
        description: 'Found Files',
      };
    case 'mod':
      return {
        name: about.name ?? baseName(shownPath(file.path)),
        note: modNote(file),
        readOnly: false,
        description: whose(file),
      };
  }
}

export class FileTabs {
  /** The files open, by tab id. */
  tabs = $state<Record<string, FileTab>>({});
  /** Which have changes not saved, by tab id. */
  readonly dirty: Record<string, boolean> = $derived.by(() =>
    Object.fromEntries(Object.entries(this.tabs).map(([id, tab]) => [id, tab.text.dirty])),
  );
  #host: FileTabsHost;
  #keys = 0;
  /** The files of the tabs closed, to open them again. */
  #closed = new Map<string, FileTab>();

  constructor(host: FileTabsHost) {
    this.#host = host;
  }

  /** `preview`: in the tab the next one takes, the focus staying where it is. */
  #open(file: EditorFile, about: About = {}, preview = false) {
    this.#host.openTab(this.#take(file, about), preview);
  }

  /** A new tab's key, and its file's text: read and saved as the file is called by then. */
  #keyed(): Pick<FileTab, 'key' | 'text'> {
    const key = ++this.#keys;
    const now = () => {
      const tab = Object.values(this.tabs).find((t) => t.key === key);
      if (!tab) throw new Error('its tab was closed');
      return tab;
    };
    const text = new FileText({
      get name() {
        return now().name;
      },
      get readOnly() {
        return now().readOnly;
      },
      read: async () => this.read(now()),
      readOther: () => this.other(now()),
      readAgain: () => this.readAgain(now()),
      write: (typed, view) => this.write(now(), typed, view),
    });
    return { key, text };
  }

  /** Takes a file in, and answers its tab. */
  #take(file: EditorFile, about: About = {}): Tab {
    const id = tabId(file);
    const { description, ...opened } = describe(file, about);
    const { key, text } = this.tabs[id] ?? this.#keyed();
    this.tabs = { ...this.tabs, [id]: { ...opened, file, key, text } };
    const title = 'path' in file ? [description, file.path] : [description, opened.name];
    if (file.kind === 'in-game') title.shift(); // (its path has the folder)
    return {
      id,
      label: opened.name,
      icon: opened.readOnly ? 'lock' : file.kind === 'mod' && file.against ? 'compare-changes' : 'file',
      description,
      title: title.filter(Boolean).join(' · '),
    };
  }

  /** The tab of a file that was open when Stroma was closed, from its id: read when it first shows (a file that is gone
   *  says so there, as in VS Code). Null: no file's, or its game is gone. */
  restored(id: string, games: Game[]): Tab | null {
    const [of, kind, at, ...rest] = id.split(':'); // (no name in Windows has a colon)
    if (of !== 'file') return null;
    if (kind === 'settings' || kind === 'keybindings') return this.#take({ kind });
    const game = games.find((g) => g.id === at);
    if (!game) return null;
    if (kind === 'game') return this.#take({ kind, game: at }, { game: game.name });
    if (kind === 'in-game' && rest.length === 1) return this.#take({ kind, game: at, path: rest[0] });
    if (kind === 'own-settings' && rest.length === 2)
      return this.#take({ kind, game: at, profile: rest[0], name: rest[1] });
    if (kind === 'output' && (rest.length === 1 || rest.length === 2))
      return this.#take({ kind, game: at, path: rest[0], profile: rest[1] });
    if (kind === 'found' && rest.length === 2) return this.#take({ kind, game: at, folder: rest[0], path: rest[1] });
    if (kind === 'mod' && rest.length >= 2 && rest.length <= 5) {
      const against = rest.length >= 4 ? { mod: rest[2], path: rest[3] } : undefined;
      const profile = rest.length % 2 ? rest.at(-1) : undefined;
      return this.#take({ kind, game: at, mod: rest[0], path: rest[1], against, profile });
    }
    return null;
  }

  settings = () => this.#open({ kind: 'settings' });
  keybindings = () => this.#open({ kind: 'keybindings' });

  /** A game's Game.toml (VS Code's workspace settings). */
  game = (game: Game) => this.#open({ kind: 'game', game: game.id }, { game: game.name });

  /** A file of the game's folder that is the game's own: read only (mods never change those). */
  inGame = (game: string, path: string, name: string, preview = false) =>
    this.#open({ kind: 'in-game', game, path }, { name }, preview);

  /** A settings file of the game, as the profile has it (Saves & Settings). */
  ownSettings = ({ game, profile }: Target, name: string) => this.#open({ kind: 'own-settings', game, profile, name });

  /** A text file of the Game Output that the shown profile plays with. */
  output = (game: string, path: string, preview = false) =>
    this.#open({ kind: 'output', game, path, profile: this.#host.ownOutput(game) }, {}, preview);

  /** A file of Found Files, to read. */
  found = (game: string, folder: string, path: string) => this.#open({ kind: 'found', game, folder, path });

  /** A mod's text file (`path` in its folder): the copy the game reads, editable as in its mod window. */
  inMod = (game: string, mod: string, path: string, name: string, preview = false) =>
    this.#open({ kind: 'mod', game, mod, path, profile: this.#host.ownOutput(game) }, { name }, preview);

  /** The game's file `path` of `mod` beside the one of mod `against` (fileCommands.ts COMPARE_RESOURCE_COMMAND_ID: what
   *  is compared with at the left). */
  async compare({ game, profile }: Target, path: string, mod: string, against: string) {
    const names = [mod, against];
    const own = this.#host.ownOutput(game); // (before the wait: another one may be shown after it)
    const paths = await this.#host.call<string[]>('paths_in_mods', { game, profile, names, path });
    if (!paths) return;
    this.#open({ kind: 'mod', game, mod, path: paths[0], against: { mod: against, path: paths[1] }, profile: own });
  }

  /** What a file tab's menu offers beside closing it (editor.contribution.ts EditorTitleContext). */
  menu(id: string): MenuEntry[] {
    const tab = this.tabs[id];
    if (!tab) return [];
    const { file } = tab;
    const path = 'path' in file ? file.path : tab.name;
    const copy = async () => {
      const at = await this.#host.call<string>('editor_file_path', { file });
      if (at) void copyText(at);
    };
    return [
      { label: 'Copy Path', run: () => void copy() },
      { label: 'Copy Relative Path', run: () => void copyText(path) },
      'separator',
      { label: 'Reveal in File Explorer', run: () => void this.#host.call('reveal_editor_file', { file }) },
    ];
  }

  /** Reads a file again for its Revert File; one that can't be is told. */
  readAgain = (tab: FileTab) =>
    this.read(tab).catch((e) => {
      this.#host.notify('error', `Couldn't revert '${tab.name}': ${e}`);
      return null;
    });

  read = (tab: FileTab) =>
    tab.file.kind === 'mod' ? this.#modText(tab.file, tab.file) : invoke<TextView>('editor_file', { file: tab.file });

  #modText = ({ game, profile }: ModFile, { mod, path }: { mod: string; path: string }) =>
    invoke<TextView>('mod_text', { game, profile, name: mod, path });

  /** Reads the file a tab's is compared with; undefined: it is not compared. */
  other = ({ file }: FileTab) => {
    const against = file.kind === 'mod' ? file.against : undefined;
    if (file.kind !== 'mod' || !against) return undefined;
    return this.#modText(file, against);
  };

  /** Saves a tab's text: its new stamp, null when it wasn't saved. */
  async write(tab: FileTab, text: string, view: TextView): Promise<string | null> {
    // (not `call`: its null is an error, the core's is a file changed meanwhile)
    const { file } = tab;
    const save = (stamp: string | null) =>
      file.kind === 'mod'
        ? invoke<string | null>('save_mod_text', {
            game: file.game,
            profile: file.profile,
            name: file.mod,
            path: file.path,
            text,
            encoding: view.encoding,
            stamp,
          })
        : invoke<string | null>('save_editor_file', { file, text, encoding: view.encoding, stamp });
    if (file.kind === 'mod' && !(await this.#host.mayChangeFiles(file.game, file.mod))) return null;
    try {
      const stamp = await saveText(tab.name, view.stamp, save);
      // (a Mod.toml: what it says shows in the mod list)
      const shows = tab.file.kind === 'game' || (tab.file.kind === 'mod' && tab.file.path === 'Mod.toml');
      if (stamp !== null && shows) await this.#host.refresh();
      return stamp;
    } catch (e) {
      this.#host.notify('error', String(e));
      return null;
    }
  }

  /** The files among `ids` (any tabs; default all the files) with changes that aren't saved. */
  unsavedTexts(ids: string[] = Object.keys(this.tabs)): UnsavedTexts {
    const dirty = ids.filter((id) => this.tabs[id] && this.dirty[id]);
    return {
      names: dirty.map((id) => this.tabs[id].name),
      save: async () => {
        for (const id of dirty) if (this.tabs[id] && !(await this.tabs[id].text.save())) return false;
        return true;
      },
    };
  }

  /** The open files go by other names (`to`: a file's new one, or itself): each keeps what was typed. One that takes the
   *  place of another open file takes its tab too, as that file is gone: but not from one with changes not saved, when it has
   *  none itself. */
  follow(to: (file: EditorFile) => EditorFile) {
    const ids = new Map<string, string>();
    const tabs: [string, FileTab][] = Object.entries(this.tabs).map(([id, tab]) => {
      const file = to(tab.file);
      ids.set(id, tabId(file));
      if (file.kind === 'own-settings') return [tabId(file), { ...tab, file, note: describe(file, {}).note }];
      if (file.kind !== 'mod') return [tabId(file), { ...tab, file }];
      return [tabId(file), { ...tab, file, name: baseName(shownPath(file.path)), note: modNote(file) }];
    });
    const renamed = [...ids].filter(([old, id]) => old !== id);
    if (!renamed.length) return;
    const moved = new Set(renamed.map(([, id]) => id));
    const was = (id: string, { key }: FileTab) => this.tabs[id]?.key === key;
    const taken = tabs.filter(([id, tab]) => moved.has(id) && was(id, tab));
    const unsaved = new Set(taken.flatMap(([id, tab]) => (tab.text.dirty ? [id] : [])));
    const comes = (id: string) => tabs.some(([to, tab]) => to === id && !was(to, tab) && tab.text.dirty);
    const now = Object.fromEntries(
      tabs.filter(([id, tab]) => !moved.has(id) || was(id, tab) === (unsaved.has(id) && !comes(id))),
    );
    const kept = new Set(Object.values(now).map((tab) => tab.key));
    const replaced = tabs.filter(([, tab]) => !kept.has(tab.key));
    this.tabs = now;
    for (const [, tab] of replaced) tab.text.dispose();
    this.#host.renameTabs(
      (id) => ids.get(id) ?? id,
      (id) => {
        const tab = this.tabs[id];
        if (tab?.file.kind === 'own-settings' || tab?.file.kind === 'output')
          return { description: describe(tab.file, {}).description };
        return tab?.file.kind === 'mod' ? { label: tab.name, description: whose(tab.file) } : {};
      },
    );
  }

  /** A file or folder of a mod goes by another path (`to`), maybe in another mod. */
  movePath(game: string, old: { mod: string; path: string }, now: { mod: string; path: string }) {
    const open = new Set(this.ofMod(game, old.mod));
    this.follow((file) => {
      if (file.kind !== 'mod' || !open.has(tabId(file)) || !isAt(file.path, old.path)) return file;
      return { ...file, mod: now.mod, path: movedPath(file.path, old.path, now.path) };
    });
  }

  /** The open files of Game Output (`own`: the one that profile has of its own) at `paths`, or in one of those folders (none:
   *  all of them), by tab id. */
  outputAt = (game: string, paths: string[], own?: string) =>
    Object.entries(this.tabs).flatMap(([id, { file }]) =>
      file.kind === 'output' &&
      file.game === game &&
      file.profile === own &&
      (!paths.length || paths.some((p) => isAt(file.path, p)))
        ? [id]
        : [],
    );

  /** Files of Game Output went into the mod `mod`: those open go on there. */
  outputToMod(game: string, paths: string[], mod: string, own?: string) {
    const open = new Set(this.outputAt(game, paths, own));
    this.follow((file) =>
      file.kind === 'output' && open.has(tabId(file))
        ? { kind: 'mod', game, mod, path: file.path, profile: own }
        : file,
    );
  }

  /** The profile `own` shares the game's Game Output again: its open files go on there when they were `moved`; else those to
   *  close, by tab id (one with changes not saved stays open, as VS Code leaves a deleted file's editor). */
  outputShared(game: string, own: string, moved: boolean): string[] {
    const was = ({ file }: FileTab) =>
      (file.kind === 'mod' || (moved && file.kind === 'output')) && file.game === game && file.profile === own;
    const shared = (file: EditorFile) => tabId({ ...file, profile: undefined } as EditorFile);
    // (the shared one is open as well: one tab of it is enough)
    const twice = Object.entries(this.tabs).flatMap(([id, tab]) =>
      was(tab) && this.tabs[shared(tab.file)] ? [id] : [],
    );
    const gone = moved ? [] : this.outputAt(game, [], own).filter((id) => !this.dirty[id]);
    this.follow((file) => {
      const tab = this.tabs[tabId(file)];
      return tab && was(tab) && !twice.includes(tabId(file)) ? ({ ...file, profile: undefined } as EditorFile) : file;
    });
    return [...gone, ...twice.filter((id) => !this.dirty[id])];
  }

  /** The files open of a game's mod, by tab id. */
  ofMod = (game: string, mod: string) =>
    Object.entries(this.tabs).flatMap(([id, { file }]) =>
      file.kind === 'mod' && file.game === game && file.mod.toLowerCase() === mod.toLowerCase() ? [id] : [],
    );

  /** Those at `path` of the mod: the file, or those in the folder. */
  at = (game: string, mod: string, path: string) =>
    this.ofMod(game, mod).filter((id) => {
      const { file } = this.tabs[id];
      return file.kind === 'mod' && isAt(file.path, path);
    });

  /** The names of those with changes not saved. */
  unsavedIn = (game: string, mod: string) =>
    this.ofMod(game, mod).flatMap((id) => (this.dirty[id] ? [this.tabs[id].name] : []));

  /** A mod renamed: its open files go on under its new name. */
  renameMod(game: string, old: string, mod: string) {
    const isIt = (name: string) => name.toLowerCase() === old.toLowerCase();
    this.follow((file) => {
      if (file.kind !== 'mod' || file.game !== game) return file;
      const against = file.against && isIt(file.against.mod) ? { ...file.against, mod } : file.against;
      return { ...file, mod: isIt(file.mod) ? mod : file.mod, against };
    });
  }

  /** A profile renamed: its open files go on under its new name. */
  renameProfile(game: string, old: string, profile: string) {
    this.follow((file) =>
      'profile' in file && file.game === game && file.profile === old ? { ...file, profile } : file,
    );
  }

  /** The open settings files of a profile, by tab id (`names`: of these alone). */
  settingsOf = (game: string, profile: string, names?: string[]) =>
    Object.entries(this.tabs).flatMap(([id, { file }]) =>
      file.kind === 'own-settings' &&
      file.game === game &&
      file.profile === profile &&
      (!names || names.includes(file.name))
        ? [id]
        : [],
    );

  /** The editor tabs open now: a closed tab's file goes. */
  keep(open: Set<string>) {
    const gone = Object.entries(this.tabs).filter(([id]) => !open.has(id));
    if (!gone.length) return;
    for (const [id, tab] of gone) this.#closed.set(id, tab);
    this.tabs = Object.fromEntries(Object.entries(this.tabs).filter(([id]) => open.has(id)));
    for (const [, tab] of gone) tab.text.dispose();
  }

  /** A closed tab's file again, before its tab opens (Reopen Closed Editor); whether it is a file's. */
  reopen(id: string): boolean {
    const tab = this.#closed.get(id);
    if (!tab) return false;
    this.#closed.delete(id);
    this.tabs = { ...this.tabs, [id]: { ...tab, ...this.#keyed() } };
    return true;
  }

  /** `tabs` with each file tab's dot following its changes; the same array when none changed. */
  dotted(tabs: Tab[]): Tab[] {
    if (!tabs.some((t) => this.tabs[t.id] && !!t.dirty !== !!this.dirty[t.id])) return tabs;
    return tabs.map((t) => (this.tabs[t.id] ? { ...t, dirty: !!this.dirty[t.id] } : t));
  }
}
