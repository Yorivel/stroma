/*
 * The Explorer view's area (#48, core: locations.rs): every library, its games and their folders, and Stroma's own;
 * what a folder's click, Enter, menu and keys do (the Home page's game cards and the breadcrumb's pickers use them
 * too). Moved out of Workbench.svelte in #66.
 */
import { copyText } from '#lib/dom.ts';
import { bytes } from '#lib/format.ts';
import { pressOf } from '#lib/keybindings.ts';
import type { LocationRow } from '#lib/tree.ts';
import type { Game, LocatedFolder, MenuEntry, Place } from '#lib/types.ts';
import type ExplorerTree from '#lib/components/ExplorerTree.svelte';
import type { Workbench } from './context';
import type { Storage } from './storage.svelte';

/** What the Explorer needs of the workbench besides the shared context. */
export interface ExplorerHost extends Workbench {
  readonly storage: Storage;
  readonly games: Game[];
  /** Opens a profile's mod list in its tab (`preview`: as a preview tab). */
  openProfile(game: string, profile: string, preview?: boolean): void;
  showDownloads(): void;
  showOutput(): void;
}

/** What Enter does on a folder Stroma shows itself, as its menu's first entry says. */
const OPENS: Partial<Record<Place['kind'], string>> = {
  profile: 'Open Mod List',
  mods: 'Open Mod List',
  downloads: 'Show Downloads',
  logs: 'Show Output',
};

/** The keys a library's or a game's menu (the Storage page's) has here: the Explorer's own. */
const KEYS: Record<string, string> = { 'Reveal in File Explorer': 'Shift+Alt+R', 'Copy Path': 'Shift+Alt+C' };

export class ExplorerArea {
  locations = $state<LocatedFolder[]>([]);
  /** What the user folded or unfolded there, kept while the view is away. */
  folded = $state<Record<string, boolean>>({});
  /** A breadcrumb picker's folds, anew each time it opens. */
  pickerFolded = $state<Record<string, boolean>>({});
  /** The view, once shown (focus, Collapse Folders). */
  view = $state<ExplorerTree>();
  #host: ExplorerHost;

  constructor(host: ExplorerHost) {
    this.#host = host;
  }

  async load() {
    const [found] = await Promise.all([this.#host.call<LocatedFolder[]>('locations'), this.#host.storage.load(true)]);
    if (found) this.locations = found;
  }

  /** A breadcrumb's picker: the open game's folders, or its profiles. */
  pickerLocations(of: string): LocatedFolder[] {
    const game = this.#host.current?.game.id;
    const folders = this.locations
      .flatMap((l) => l.children)
      .find(({ place }) => place.kind === 'game' && place.game === game)?.children;
    return (of === 'game' ? folders : folders?.find((l) => l.place.kind === 'profiles')?.children) ?? [];
  }

  /** A row's tooltip: where it is; a library's free space and a game's sizes with it. */
  title = ({ place, path, missing }: LocatedFolder): string => {
    const { storage } = this.#host;
    const lines = [path ?? 'Not found on this PC'];
    if (missing && path) lines.push(place.kind === 'library' ? 'Not connected' : "This folder isn't there");
    if (place.kind === 'library') {
      const drive = storage.libraries.find((l) => l.id === place.library)?.drive;
      if (drive) lines.push(`${bytes(drive.free)} free of ${bytes(drive.total)}`);
    } else if (place.kind === 'game') {
      const s = storage.sizes[place.game];
      lines.push(s ? `Mods ${bytes(s.mods)} · Downloads ${bytes(s.downloads)}` : 'Counting sizes...');
      if (s) lines.push(`Profiles ${bytes(s.profiles)} · Total ${bytes(s.total)}`);
    }
    return lines.join('\n');
  };

  #reveal = (place: Place) => void this.#host.call('reveal_location', { place });

  /** A click on a folder that opens in Stroma as a preview: a profile, in its tab. */
  pick = ({ location: { place } }: LocationRow) => {
    if (place.kind === 'profile') this.#host.openProfile(place.game, place.name, true);
  };

  /** Enter or a double click: what Stroma has for the folder (a game's or a profile's mod list, its downloads, the
   *  log), else the folder in File Explorer. One with folders under it only folds. */
  open = async ({ location, foldable }: Pick<LocationRow, 'location'> & { foldable?: boolean }) => {
    const host = this.#host;
    const { place } = location;
    if (place.kind === 'profile') host.openProfile(place.game, place.name);
    else if (place.kind === 'game' || place.kind === 'mods' || place.kind === 'downloads') {
      const game = host.games.find((g) => g.id === place.game);
      if (!game) return;
      const current = host.current;
      host.openProfile(game.id, current?.game.id === game.id ? current.game.profile : game.profile);
      if (place.kind === 'downloads') host.showDownloads();
    } else if (place.kind === 'logs') host.showOutput();
    else if (!foldable && !location.missing) this.#reveal(place);
  };

  /** A folder's right-click menu: a library's and a game's as on the Storage page, with the terminal beside Reveal in
   *  File Explorer; a profile's launch; every folder's Reveal, terminal and Copy Path (VS Code's Explorer's order). */
  menu = (row: Pick<LocationRow, 'location'>): MenuEntry[] | null => {
    const { storage } = this.#host;
    const { place, path, missing } = row.location;
    const terminal: MenuEntry = {
      label: 'Open in External Terminal',
      disabled: missing,
      run: () => void this.#host.call('open_terminal', { place }),
    };
    const library = storage.libraries.find((l) =>
      place.kind === 'library' ? l.id === place.library : place.kind === 'game' && place.game.startsWith(`${l.id}/`),
    );
    if (library) {
      const game = place.kind === 'game' ? library.games.find((g) => g.id === place.game) : undefined;
      if (place.kind === 'game' && !game) return null;
      const entries = game ? storage.gameMenu(library, [game]) : storage.libraryMenu(library);
      const reveal = entries.findIndex((e) => typeof e === 'object' && e.label === 'Reveal in File Explorer');
      return entries
        .toSpliced(reveal + 1, 0, terminal)
        .map((e) => (typeof e === 'object' && KEYS[e.label] ? { ...e, keybinding: KEYS[e.label] } : e));
    }
    const open = OPENS[place.kind];
    return [
      ...(open ? [{ label: open, run: () => void this.open(row) }, 'separator' as const] : []),
      {
        label: 'Reveal in File Explorer',
        keybinding: 'Shift+Alt+R',
        disabled: missing,
        run: () => this.#reveal(place),
      },
      terminal,
      'separator',
      { label: 'Copy Path', keybinding: 'Shift+Alt+C', disabled: !path, run: () => path && void copyText(path) },
    ];
  };

  /** Keys on a folder, VS Code's Explorer's: Shift+Alt+R reveals it, Shift+Alt+C copies its path. */
  key = (e: KeyboardEvent, { location }: Pick<LocationRow, 'location'>): boolean => {
    const key = pressOf(e);
    if (key === 'shift+alt+r' && !location.missing) this.#reveal(location.place);
    else if (key === 'shift+alt+c' && location.path) void copyText(location.path);
    else return false;
    return true;
  };
}
