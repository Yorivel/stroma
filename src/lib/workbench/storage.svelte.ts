/*
 * The libraries' area (#39, #43; core: storage.rs, backup.rs): the Storage page's libraries and each game's sizes,
 * and what is done with them: backups, moving a game to another library, importing a backup, a drive's default
 * library, forgetting a library; the menus of a library and of the page's games (the Explorer view's too). Moved out
 * of Workbench.svelte in #66.
 */
import { picks } from '#lib/picks.svelte.ts';
import { OUTSIDE } from '#lib/home.ts';
import { invoke } from '@tauri-apps/api/core';
import { entryOf, type TargetCommand } from '#lib/commands.ts';
import { load, READING, valueOf, type Loaded } from '#lib/loaded.ts';
import { copyText } from '#lib/dom.ts';
import { choose } from '#lib/tauri.ts';
import { bytes, plural } from '#lib/format.ts';
import { baseName, folderOf } from '#lib/tree.ts';
import type {
  BackupView,
  Game,
  GameSizes,
  ImportedGame,
  LibraryView,
  LiteCheck,
  MenuEntry,
  Place,
  StorageGame,
} from '#lib/types.ts';
import type { Workbench } from './context';
import { playEntries, type GameCommands } from './gamecommands';
import { liteQuestion, LITE } from './litebackup';
import type { Restores } from './restores.svelte';
import { bytesTold, shareTold, type Operations } from './operations.svelte';

/** What the libraries need of the workbench besides the shared context. */
export interface StorageHost extends Workbench {
  /** The games Stroma has, as the core read them last. */
  readonly games: Game[];
  /** The ids of the games running now. */
  readonly running: string[];
  /** The Storage page is the open modal. */
  readonly shown: boolean;
  /** Reads the games again (after one moved, came in or went). */
  refresh(): Promise<void>;
  /** A game goes by another id now (its library is in it): its tabs follow, and the games are read again. */
  moved(old: string, id: string): Promise<void>;
  /** Launch, Play Without Mods and Check Game Files, as every menu of a game has them. */
  readonly gameCommands: GameCommands;
  /** Shows the game's Found Files in the Explorer (Show Found Files), opening the game first. */
  showFound(game: Game): void;
  /** Turning that on for starts outside Stroma asks first (its warning about online games): whether to go on. */
  /** ('steam': on, and set up in Steam as well) */
  confirmOutside(game: Game): Promise<boolean | 'steam' | null>;
  /** Asks before Steam restarts, to put what `game` needs into its Launch Options (`on`) or take it out: shows them as they
   * are and as they will be. */
  confirmSteam(game: Game, on: boolean): Promise<boolean>;
  /** A long task in a notification, with its progress and a Cancel (the core's task `id`). */
  readonly operations: Operations;
  /** What a Lite backup needs besides the import. */
  readonly restores: Pick<Restores, 'prepare' | 'imported'>;
}

/** A library as the move and import picks list it: its folder, and what is known of its drive. */
const libraryItem = (l: LibraryView, extra: string[] = []) => ({
  id: l.id,
  label: l.dir,
  icon: 'library',
  description: [l.own ? 'own folder' : '', l.drive ? `${bytes(l.drive.free)} free` : '', ...extra]
    .filter(Boolean)
    .join(' · '),
});

export class Storage {
  libraries = $state<LibraryView[]>([]);
  /** How the reading of them stands. */
  read = $state.raw<Loaded<LibraryView[]>>(READING);
  /** Each game's sizes, by id (undefined: being counted). */
  sizes = $state<Record<string, GameSizes | undefined>>({});
  /** The backups made on this PC, the newest first. */
  backups = $state.raw<BackupView[]>([]);
  #host: StorageHost;

  constructor(host: StorageHost) {
    this.#host = host;
  }

  /** Reads the libraries; each game's sizes after, one by one (with `known`, only those not counted yet this run). */
  async load(known = false) {
    if (this.read.state === 'failed') this.read = READING;
    this.read = await load(
      'libraries',
      () => invoke<LibraryView[]>('storage'),
      () => void this.load(known),
    );
    void this.#loadBackups();
    const libraries = valueOf(this.read);
    if (!libraries) return;
    this.libraries = libraries;
    for (const game of libraries.flatMap((l) => l.games))
      if (!known || !(game.id in this.sizes)) void this.countSizes(game);
  }

  async #loadBackups() {
    this.backups = (await this.#host.call<BackupView[]>('backups_made')) ?? this.backups;
  }

  /** A listed backup's right-click menu, with those selected with it. */
  backupMenu = (picked: BackupView[]): MenuEntry[] => {
    const [one, more] = picked;
    const there = picked.filter((b) => b.size !== null);
    return [
      ...(more ? [] : [{ label: 'Import...', disabled: !there.length, run: () => void this.importListed(one) }]),
      { label: 'Reveal in File Explorer', disabled: !there.length, run: () => this.revealBackups(there) },
      { label: `Copy Path${more ? 's' : ''}`, run: () => void copyText(picked.map((b) => b.file).join('\n')) },
      'separator',
      { label: 'Remove from List', keybinding: 'Delete', run: () => void this.forgetBackups(picked) },
    ];
  };

  revealBackups = (backups: BackupView[]) =>
    void this.#host.call('reveal_backups', { files: backups.map((b) => b.file) });

  /** Import Backup... for one of the list. */
  async importListed({ file }: BackupView) {
    const name = await this.#host.call<string>('game_in_backup', { file });
    if (name) await this.#import(file, name);
  }

  /** Remove from List: the backup itself stays where it is. */
  async forgetBackups(picked: BackupView[]) {
    for (const { file } of picked) await this.#host.call('forget_backup', { file });
    await this.#loadBackups();
  }

  async countSizes(game: StorageGame) {
    this.sizes = { ...this.sizes, [game.id]: undefined };
    const sizes = await this.#host.call<GameSizes>('storage_sizes', { game: game.id });
    if (sizes) this.sizes = { ...this.sizes, [game.id]: sizes };
  }

  /** The page and the games, read again after a change to them. */
  async #reread() {
    await Promise.all([this.load(), this.#host.refresh()]);
  }

  /** "Back Up..." (one game or several) and "Back Up All Games...": what goes in with the mods (asked on
   *  a card), then the core's save dialog for one game, or a folder asked once for several (one zip each, #43). */
  backUp = async (list: StorageGame[]) => {
    const host = this.#host;
    if (!list.length) return;
    const [game] = list;
    const one = list.length === 1;
    const counted = list.map((g) => this.sizes[g.id]?.downloads);
    const downloads = counted.includes(undefined) ? undefined : counted.reduce<number>((a, n) => a + (n ?? 0), 0);
    const profiles = list.reduce((n, g) => n + g.profiles, 0);
    const picked = await picks.many({
      title: one ? `Back Up ${game.name}` : `Back Up ${list.length} Games`,
      detail: 'Your own mods and the files you changed always go in. What else?',
      rows: [
        {
          id: 'mods',
          label: 'Mods You Can Download Again',
          description: 'Without them it is a Lite backup: much smaller, and restoring it downloads them.',
          picked: true,
        },
        { id: 'profiles', label: 'Profiles', aside: plural(profiles, 'profile'), picked: true },
        { id: 'downloads', label: 'Downloads', aside: downloads === undefined ? undefined : bytes(downloads) },
      ],
      accept: 'Back Up...',
      none: true,
    });
    if (!picked) return;
    const include = { profiles: picked.includes('profiles'), downloads: picked.includes('downloads') };
    if (picked.includes('mods')) await this.#backUp(list, { ...include, lite: false });
    else await this.#backUpLite(list, include);
  };

  /** A Lite backup: which mods can be left out is found out first, and told with the sizes before anything is written. */
  async #backUpLite(list: StorageGame[], include: { profiles: boolean; downloads: boolean }) {
    const host = this.#host;
    const what = list.length === 1 ? list[0].name : `${list.length} games`;
    const id = 'lite';
    if (host.operations.runs(id)) return host.notify('info', 'Stroma is already checking mods for a Lite backup.');
    const check = await host.operations.run(
      {
        id,
        title: `Checking which mods of ${what} can be downloaded again`,
        failed: `Couldn't check the mods of ${what} for a Lite backup`,
        again: () => void this.#backUpLite(list, include),
        cancel: () => void host.call('cancel_task', { id }),
      },
      (tell) =>
        invoke<LiteCheck>('check_lite', { games: list.map((g) => g.id), ...include, progress: shareTold(tell) }),
    );
    if (!check) return;
    const { message, detail, buttons } = liteQuestion(what, check);
    const chosen = await choose(message, detail, buttons);
    if (chosen !== null) await this.#backUp(list, { ...include, lite: buttons[chosen] === LITE });
  }

  async #backUp(list: StorageGame[], include: { profiles: boolean; downloads: boolean; lite: boolean }) {
    const host = this.#host;
    const [game] = list;
    const one = list.length === 1;
    const id = one ? `backup:${game.id}` : 'backup:all';
    const what = one ? game.name : `${list.length} games`;
    const task = {
      id,
      title: `Backing up and checking ${what}`,
      failed: `Couldn't back up ${what}`,
      again: () => void this.#backUp(list, include),
      cancel: () => void host.call('cancel_task', { id }),
      asksFirst: true,
    };
    if (one) {
      const file = await host.operations.run(task, (tell) =>
        invoke<string | null>('back_up_game', { game: game.id, ...include, progress: bytesTold(tell) }),
      );
      void this.#loadBackups();
      if (file) host.notify('info', `Backed up ${game.name} to ${file}.`);
      return;
    }
    const files = await host.operations.run(task, (tell) =>
      invoke<string[] | null>('back_up_games', { games: list.map((g) => g.id), ...include, progress: bytesTold(tell) }),
    );
    void this.#loadBackups();
    if (files?.length) host.notify('info', `Backed up ${plural(files.length, 'game')} to ${folderOf(files[0])}.`);
  }

  /** "Back Up All Games...": every game of every connected library (the page's list, read first if needed). */
  async backUpAll() {
    if (!this.libraries.length) await this.load();
    this.backUp(this.libraries.filter((l) => l.connected).flatMap((l) => l.games));
  }

  /** "Make Default for This Drive": Add Game puts this drive's new games in this library (one per drive, #43). */
  async #toggleDriveDefault(library: LibraryView) {
    await this.#host.call('set_drive_default', { library: library.id, on: !library.driveDefault });
    await this.load(true);
  }

  #hasRoom(game: StorageGame, from: LibraryView, to: LibraryView): boolean {
    const size = this.sizes[game.id]?.total;
    return size === undefined || !to.drive || to.drive.root === from.drive?.root || to.drive.free > size;
  }

  /** Why `game` can't be dropped on the library `to`, when there is more to say than that it is there already. */
  refuses = (game: StorageGame, from: LibraryView, to: LibraryView): string | undefined => {
    if (!to.connected) return 'Not connected';
    return this.#hasRoom(game, from, to) ? undefined : 'Not enough room';
  };

  /** "Move to Library...": the libraries to move to (those without room for it on another drive disabled), or a
   *  folder of the user's own; then the move, with its progress when it copies. `dropped`: the library it was dropped on,
   *  nothing to ask then. */
  move = (game: StorageGame, from: LibraryView, dropped?: LibraryView) => {
    const host = this.#host;
    const size = this.sizes[game.id]?.total;
    const others = this.libraries.filter((l) => l.connected && l.id !== from.id);
    const run = async (target: { library?: string; own?: string }, dir: string) => {
      const id = `move:${game.id}`;
      const moved = await host.operations.run(
        {
          id,
          title: `Moving ${game.name}`,
          failed: `Couldn't move ${game.name}`,
          again: () => void run(target, dir),
          cancel: () => void host.call('cancel_task', { id }),
        },
        (tell) =>
          invoke<{ id: string; left: string | null; trouble: string | null } | null>('move_game', {
            game: game.id,
            library: target.library,
            own: target.own,
            progress: bytesTold(tell),
          }),
      );
      if (!moved) return;
      await Promise.all([this.load(), host.moved(game.id, moved.id)]);
      const place = host.games.find((g) => g.id === moved.id)?.library ?? dir;
      if (moved.left)
        host.notify('warning', `Moved ${game.name} to ${place}, but its old folder is still there: ${moved.left}.`);
      else host.notify('info', `Moved ${game.name} to ${place}.`);
      if (moved.trouble)
        host.notify('warning', `${game.name} has moved, but not all is set up for it: ${moved.trouble}.`);
    };
    if (dropped) return void run({ library: dropped.id }, dropped.dir);
    host.ask({
      title: `Move ${game.name}${size === undefined ? '' : ` (${bytes(size)})`} to`,
      placeholder: 'Pick a library',
      items: [
        ...others.map((l) => ({
          ...libraryItem(l, this.#hasRoom(game, from, l) ? [] : ['not enough room']),
          disabled: !this.#hasRoom(game, from, l),
        })),
        { id: 'own', label: 'Choose a Folder of Your Own...', icon: 'folder-opened' },
      ],
      onpick: async (item) => {
        if (item.id !== 'own') return void run({ library: item.id }, item.label);
        const dir = await host.call<string | null>('pick_own_folder', { game: game.name });
        if (dir) void run({ own: dir }, dir);
      },
    });
  };

  /** "Import Backup...": the backup picked, then the library (asked unless `into` is given), then the copy. */
  async importBackup(into?: LibraryView) {
    const picked = await this.#host.call<[string, string] | null>('pick_backup');
    if (picked) await this.#import(...picked, into);
  }

  async #import(file: string, name: string, into?: LibraryView) {
    const host = this.#host;
    const run = async (library: LibraryView) => {
      const again = () => void run(library);
      const prepared = await host.restores.prepare({ file, name, library: library.id, again });
      if (!prepared) return;
      const task = `import:${file}`;
      const imported = await host.operations.run(
        {
          id: task,
          title: `Importing ${name}`,
          failed: `Couldn't import ${name}`,
          again,
          cancel: () => void host.call('cancel_task', { id: task }),
        },
        (tell) =>
          invoke<ImportedGame | null>('import_backup', { file, library: library.id, progress: bytesTold(tell) }),
      );
      if (!imported) return;
      await this.#reread();
      const { id, notOutside } = imported;
      if (notOutside === null) host.notify('info', `Imported ${name} into ${library.dir}.`);
      else this.#notOutside(id, name, `Imported ${name} into ${library.dir}, but`, notOutside);
      if (prepared.lite) await host.restores.imported(id, prepared);
    };
    if (into) return void run(into);
    // (read now: the first thing done on a new PC may be an import, before anything has asked for the libraries)
    await this.load(true);
    const libraries = this.libraries.filter((l) => l.connected);
    if (!libraries.length) {
      const why = this.read.state === 'failed' ? this.read.why : 'No library is connected.';
      const label = 'Try Again';
      return host.notify('error', `Couldn't import ${name}.`, why, { label, run: () => void this.#import(file, name) });
    }
    host.ask({
      title: `Import "${baseName(file)}" into`,
      placeholder: 'Pick a library',
      items: libraries.map((l) => libraryItem(l)),
      onpick: (item) => {
        const library = libraries.find((l) => l.id === item.id);
        if (library) void run(library);
      },
    });
  }

  /** The game plays its mods outside Stroma, but they couldn't be made ready for that (`why`): said, with a way to try again. */
  #notOutside(id: string, name: string, start: string, why: string) {
    const again = async () => {
      try {
        await invoke<Game>('set_mods_outside', { game: id, on: true });
        this.#host.notify('info', `${name}'s mods are ready: started outside Stroma, it plays them.`);
      } catch (e) {
        this.#notOutside(id, name, `${name} still isn't ready:`, String(e));
      }
      await this.#host.refresh();
    };
    this.#host.notify('warning', `${start} started outside Stroma it has no mods yet.`, why, {
      label: 'Try Again',
      run: () => void again(),
    });
  }

  /** A library's or a game's folder in Explorer. */
  revealFolder = (library: string, game?: string) => void this.#host.call('open_library_folder', { library, game });

  libraryMenu = (library: LibraryView): MenuEntry[] => [
    { label: 'Reveal in File Explorer', disabled: !library.connected, run: () => this.revealFolder(library.id) },
    { label: 'Copy Path', run: () => void copyText(library.dir) },
    'separator',
    {
      label: 'Make Default for This Drive',
      checked: library.driveDefault,
      // (a drive's own StromaLibrary is its default whenever no other library is: nothing to turn off)
      disabled: !library.connected || (library.driveDefault && !library.own),
      run: () => void this.#toggleDriveDefault(library),
    },
    'separator',
    {
      label: 'Back Up All Games...',
      disabled: !library.connected || !library.games.length,
      run: () => void this.backUp(library.games),
    },
    { label: 'Import Backup Here...', disabled: !library.connected, run: () => void this.importBackup(library) },
    'separator',
    { label: 'Remove Library from List...', run: () => void this.#forget(library) },
  ];

  /** `move` for a game known by its id only (the empty list's "Change..."). */
  async changePlace(id: string) {
    await this.load(true);
    for (const library of this.libraries) {
      const game = library.games.find((g) => g.id === id);
      if (game) return this.move(game, library);
    }
  }
  /** "Remove Library from List...": the core asks first; then the page and the games are read again. */
  async #forget(library: LibraryView) {
    if (await this.#host.call<boolean>('forget_library', { library: library.id })) await this.#reread();
  }

  /** The menu of games picked on the page (or a game's folder in the Explorer view). */
  gameMenu = (library: LibraryView, picked: StorageGame[]): MenuEntry[] => {
    const host = this.#host;
    const one = picked.length === 1;
    const game = () => host.games.find((g) => g.id === picked[0]?.id);
    const runs = one && host.running.includes(picked[0].id);
    const { checkFiles, findFaulty } = host.gameCommands;
    const target = game();
    // (they act on one game)
    const plays = one && target ? [...playEntries(host.gameCommands, target), 'separator' as const] : [];
    return [
      ...plays,
      ...(one ? [{ label: 'Reveal in File Explorer', run: () => this.revealFolder(library.id, picked[0].name) }] : []),
      {
        label: `Copy Path${one ? '' : 's'}`,
        run: () => void copyText(picked.map((g) => `${library.dir}\\${g.name}`).join('\r\n')),
      },
      ...(one ? [this.openFolderEntry(picked[0].id)] : []),
      'separator',
      ...(one && target ? [entryOf(checkFiles, target), entryOf(findFaulty, target)] : []),
      ...(one && game() ? this.outsideEntry(game()!) : []),
      ...(one && game() ? this.foundEntry(game()!) : []),
      { label: 'Recount Sizes', run: () => picked.forEach((g) => void this.countSizes(g)) },
      'separator',
      { label: 'Back Up...', disabled: !picked.length, run: () => this.backUp(picked) },
      ...(one
        ? [
            { label: 'Move to Library...', disabled: runs, run: () => this.move(picked[0], library) },
            { ...entryOf(this.removal, picked[0], 'Del'), disabled: runs },
          ]
        : []),
    ];
  };

  /** "Open Folder" (#78), in every menu of a game: its folders in File Explorer (the Explorer view showed them before
   *  it became the game's folder). */
  openFolderEntry = (game: string): MenuEntry => {
    const reveal = (kind: Place['kind']) => () =>
      void this.#host.call('reveal_location', { place: kind === 'logs' ? { kind } : { kind, game } });
    const folders: [string, Place['kind']][] = [
      ['Game Folder', 'gameFolder'],
      ['Mods', 'mods'],
      ['Downloads', 'downloads'],
      ['Profiles', 'profiles'],
      ['Game Output', 'output'],
      // (once a clean-up moved files out)
      ...(this.#host.games.find((g) => g.id === game)?.found.length
        ? [['Found Files', 'found'] as [string, Place['kind']]]
        : []),
    ];
    return {
      label: 'Open Folder',
      run: () => {},
      submenu: [
        ...folders.map(([label, kind]) => ({ label, run: reveal(kind) })),
        'separator',
        { label: 'Logs', run: reveal('logs') },
      ],
    };
  };

  /** Found Files, in every menu of a game that has some: showing them, and making a mod of a clean-up's (newest first). */
  foundEntry = (game: Game): MenuEntry[] =>
    game.found.length
      ? [
          { label: 'Show Found Files', run: () => this.#host.showFound(game) },
          {
            label: 'Make a Mod from Found Files',
            run: () => {},
            submenu: game.found.map((folder) => ({
              label: folder,
              run: () => void this.makeModFromFound(game, folder),
            })),
          },
        ]
      : [];

  /** A clean-up's folder (`folder`, else the newest) made a mod, turned off at the bottom of the list. */
  async makeModFromFound(game: Game, folder?: string) {
    const name = await this.#host.call<string>('make_mod_from_found', { game: game.id, folder });
    if (!name) return;
    await this.#host.refresh();
    this.#host.notify(
      'info',
      `The files found in ${game.name}'s folder are the mod '${name}' now.`,
      'It is turned off at the end of the mod list.',
    );
  }

  /** "Load Mods When Started Outside Stroma" (#75), a toggle in every menu of a game: whether a start outside Stroma plays its mods
   *  (none for a game whose plugin has no folder DLL). Off while it runs; the games are read again after. */
  outsideEntry = (game: Game): MenuEntry[] => {
    const host = this.#host;
    if (game.outside === 'unsupported') return [];
    const on = game.outside === 'on';
    return [
      {
        label: OUTSIDE,
        checked: on,
        disabled: host.running.includes(game.id),
        run: () => void this.toggleOutside(game),
      },
      ...this.steamEntry(game),
    ];
  };

  /** What the game's mods need in its Launch Options in Steam: put in there, or taken out again when Stroma put it there.
   *  (None when the user has it all in there.) */
  steamEntry = (game: Game): MenuEntry[] => {
    const on = game.steamOptions === 'missing';
    if (!(on ? game.outside === 'on' : game.steamOptions === 'ours')) return [];
    const disabled = this.#host.running.includes(game.id) || this.steamBusy;
    const label = on ? 'Set Up in Steam...' : 'Take Out of Steam...';
    return [{ label, disabled, run: () => void this.setInSteam(game, on) }];
  };

  /** Steam restarts for its Launch Options: one at a time. */
  steamBusy = $state(false);

  /** Puts what `game` needs into its Launch Options in Steam (`on`), or takes it out; `asked`: the user agreed already. */
  setInSteam = async (game: Game, on: boolean, asked = false) => {
    const host = this.#host;
    if (this.steamBusy || (!asked && !(await host.confirmSteam(game, on)))) return;
    this.steamBusy = true;
    try {
      const now = await invoke<Game>('set_steam_options', { game: game.id, on });
      if (on && now.steamOptions === 'missing') throw `${game.name}'s Launch Options aren't as they should be`;
      host.notify(
        'info',
        on
          ? now.steamOptions
            ? `${game.name} is set up in Steam: started there, it plays its main profile's mods.`
            : `${game.name}'s mods need nothing in Steam now.`
          : `Stroma is out of ${game.name}'s Launch Options in Steam.`,
      );
    } catch (e) {
      host.notify('error', String(e), '', {
        label: on ? 'Copy and Open Steam' : 'Open Steam',
        run: () => void this.steamByHand(game, on),
      });
    } finally {
      this.steamBusy = false;
      await host.refresh();
    }
  };

  /** Steam opened at the game's Launch Options, with what belongs in there copied (`copy`). */
  steamByHand = async (game: Game, copy = true) => {
    const host = this.#host;
    if (copy) {
      const line = await host.call<string>('steam_launch_line', { game: game.id });
      if (!line) return;
      await copyText(line);
    }
    await host.call('open_steam_launch_options', { game: game.id });
  };

  /** That switched (the menus' toggle, the command palette's); the games read again after. */
  toggleOutside = async (game: Game) => {
    const on = game.outside !== 'on';
    // (Steam has Stroma's line already: nothing to do there, and nothing to ask)
    const ask = on && !(game.throughSteam && game.steamOptions === 'ours');
    const answer = !ask || (await this.#host.confirmOutside(game));
    if (!answer) return;
    if (!(await this.#host.call<Game>('set_mods_outside', { game: game.id, on }))) return;
    await this.#host.refresh();
    if (answer === 'steam') await this.setInSteam(game, true, true);
    else if (!on && game.steamOptions === 'ours')
      this.#host.notify(
        'info',
        `Started outside Stroma, ${game.name} has no mods now.`,
        'What Stroma put into its Launch Options in Steam does nothing now and can stay.',
        { label: 'Take Out of Steam...', run: () => void this.setInSteam(game, false) },
      );
  };

  /** Remove Game from Stroma..., in a game's menus and the palette. */
  readonly removal: TargetCommand<Pick<Game, 'id' | 'name'>> = {
    label: 'Remove Game from Stroma...',
    enabled: (game) => !this.#host.running.includes(game.id),
    run: (game) => void this.remove(game),
  };

  /** "Remove Game from Stroma...": the core asks first; then the games are read again, and the page while it shows. */
  remove = async (game: { id: string }) => {
    const host = this.#host;
    // (null: it failed, maybe half way: read again as well, so that what is left shows)
    if ((await host.call<boolean>('remove_game', { game: game.id })) === false) return;
    await Promise.all([host.shown ? this.load() : undefined, host.refresh()]);
  };
}
