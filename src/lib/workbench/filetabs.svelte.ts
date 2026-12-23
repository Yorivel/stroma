/*
 * Files in editor tabs (#78): Stroma's own TOML files and a game's Game.toml (as VS Code opens its settings and
 * keybindings JSON in its own editor), the game's own text files, read only, and mods' text files the Explorer opens
 * (FileEditor.svelte; core: commands/explorer.rs `editor_file`, a mod's through the mod window's `mod_text`). Which are open, their changes, saving them and leaving them.
 */
import { invoke } from '@tauri-apps/api/core';
import type { Game, Tab, TextView } from '#lib/types.ts';
import type { Workbench } from './context';
import { leaveTexts, saveText } from './texts';

/** What the workbench gives the file tabs besides the shared context. */
export interface FileTabsHost extends Workbench {
  /** Opens (or shows) an editor tab, the modal closing (the file opens in the editor behind it). */
  openTab(tab: Tab): void;
  /** Reads the games again (a Game.toml saved). */
  refresh(): Promise<void>;
}

/** Which file a tab has (core: commands::explorer::EditorFile). */
export type EditorFile =
  | { kind: 'settings' | 'keybindings' }
  | { kind: 'game'; game: string }
  | { kind: 'in-game'; game: string; path: string }
  | { kind: 'mod'; game: string; mod: string; path: string };

export interface FileTab {
  file: EditorFile;
  name: string;
  /** What the file is, over the editor. */
  note: string;
  readOnly: boolean;
}

/** A file tab's editor, as far as leaving it goes (FileEditor.svelte). */
interface Editor {
  save(): Promise<boolean>;
}

export class FileTabs {
  /** The files open, by tab id. */
  tabs = $state<Record<string, FileTab>>({});
  /** Which have changes not saved, by tab id (bound to their editors). */
  dirty = $state<Record<string, boolean>>({});
  /** Their editors, by tab id. */
  editors = $state<Record<string, Editor>>({});
  #host: FileTabsHost;

  constructor(host: FileTabsHost) {
    this.#host = host;
  }

  #open(id: string, tab: FileTab, description?: string) {
    // (bound to its editor: never undefined, which a prop with a fallback refuses)
    this.dirty[id] ??= false;
    this.tabs = { ...this.tabs, [id]: tab };
    this.#host.openTab({ id, label: tab.name, icon: tab.readOnly ? 'lock' : 'file', description });
  }

  settings = () =>
    this.#open('file:settings', {
      file: { kind: 'settings' },
      name: 'Settings.toml',
      note: "Stroma's settings, as the Settings page writes them: they apply as you save.",
      readOnly: false,
    });

  keybindings = () =>
    this.#open('file:keybindings', {
      file: { kind: 'keybindings' },
      name: 'Keybindings.toml',
      note: 'Your keyboard shortcuts, as the Keyboard Shortcuts page writes them: they apply as you save.',
      readOnly: false,
    });

  /** A game's Game.toml (VS Code's workspace settings). */
  game = (game: Game) =>
    this.#open(
      `file:game:${game.id}`,
      {
        file: { kind: 'game', game: game.id },
        name: 'Game.toml',
        note: `${game.name} in Stroma: its profile, its folders, how it starts. A file that wouldn't read isn't saved.`,
        readOnly: false,
      },
      game.name,
    );

  /** A file of the game's folder that is the game's own: read only (mods never change those). */
  inGame = (game: string, path: string, name: string) =>
    this.#open(
      `file:in-game:${game}:${path}`,
      {
        file: { kind: 'in-game', game, path },
        name,
        note: "The game's own file: it can only be read here, as mods never change the game's files.",
        readOnly: true,
      },
      path.includes('\\') ? path.slice(0, path.lastIndexOf('\\')) : undefined,
    );

  /** A mod's text file (`path` in its folder): the copy the game reads, editable as in its mod window. */
  inMod = (game: string, mod: string, path: string, name: string) =>
    this.#open(
      `file:mod:${game}:${mod}:${path}`,
      {
        file: { kind: 'mod', game, mod, path },
        name,
        note: `${mod}'s file, the copy the game reads: your changes are kept when the mod updates.`,
        readOnly: false,
      },
      mod,
    );

  read = (tab: FileTab) =>
    tab.file.kind === 'mod'
      ? invoke<TextView>('mod_text', { game: tab.file.game, name: tab.file.mod, path: tab.file.path })
      : invoke<TextView>('editor_file', { file: tab.file });

  /** Saves a tab's text: its new stamp, null when it wasn't saved. */
  async write(tab: FileTab, text: string, view: TextView): Promise<string | null> {
    // (not `call`: its null is an error, the core's is a file changed meanwhile)
    const { file } = tab;
    const save = (stamp: string | null) =>
      file.kind === 'mod'
        ? invoke<string | null>('save_mod_text', {
            game: file.game,
            name: file.mod,
            path: file.path,
            text,
            encoding: view.encoding,
            stamp,
          })
        : invoke<string | null>('save_editor_file', { file, text, encoding: view.encoding, stamp });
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

  /** Before tabs close (`ids`, any tabs; all the files: the window): their changes saved or given up, as the user
   *  says. */
  canClose = async (ids: string[] = Object.keys(this.tabs)): Promise<boolean> => {
    const dirty = ids.filter((id) => this.tabs[id] && this.dirty[id]);
    return leaveTexts(
      dirty.map((id) => this.tabs[id].name),
      async () => {
        for (const id of dirty) if (!(await this.editors[id]?.save())) return false;
        return true;
      },
    );
  };

  /** The editor tabs open now: a closed tab's file goes. */
  keep(open: Set<string>) {
    const gone = Object.keys(this.tabs).filter((id) => !open.has(id));
    if (!gone.length) return;
    this.tabs = Object.fromEntries(Object.entries(this.tabs).filter(([id]) => open.has(id)));
    for (const id of gone) {
      delete this.dirty[id];
      delete this.editors[id];
    }
  }

  /** `tabs` with each file tab's dot following its changes; the same array when none changed. */
  dotted(tabs: Tab[]): Tab[] {
    if (!tabs.some((t) => this.tabs[t.id] && !!t.dirty !== !!this.dirty[t.id])) return tabs;
    return tabs.map((t) => (this.tabs[t.id] ? { ...t, dirty: !!this.dirty[t.id] } : t));
  }
}
