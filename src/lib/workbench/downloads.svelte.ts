/*
 * The downloads' area (#10, #47): the Downloads view's contents (read while it shows, and for the mod list's update
 * flags), the Nexus Mods pages they show with their files and descriptions, the installed downloads' updates, and
 * the account's tracked and endorsed mods of the game, and what a row's menu does with them: getting a mod's file,
 * installing, updating, tracking, deleting. Moved out of Workbench.svelte in #66.
 */
import { untrack } from 'svelte';
import { invoke } from '@tauri-apps/api/core';
import { copyText } from '#lib/dom.ts';
import type { Dragged } from '#lib/drag.svelte.ts';
import { placeAt } from '#lib/tree.ts';
import { byName, bytes, currentFiles, nameLines, plural } from '#lib/format.ts';
import { pressOf } from '#lib/keybindings.ts';
import { log } from '#lib/log.ts';
import { load, READING, there, valueOf, type Loaded } from '#lib/loaded.ts';
import { picks, type News } from '#lib/picks.svelte.ts';
import { parseBBCode, textOf } from '#lib/bbcode.ts';
import { linesOf, newerThan } from '#lib/changelog.ts';
import { FILE_KINDS, filesOf, suggested, waitingFiles, type PageFile } from '#lib/pagefiles.ts';
import { confirm } from '#lib/tauri.ts';
import { grouped } from '#lib/commands.ts';
import { CHOOSE_PLACES, fromBin, TO_BIN } from './texts';
import type {
  AdultContent,
  Arriving,
  Download,
  DownloadArchive,
  DownloadUpdate,
  DownloadsView,
  Entry,
  FomodAnswer,
  Game,
  LeftDownload,
  ListPlace,
  MenuEntry,
  ModFile,
  ModUpdates,
  NexusPage,
  TrackedMod,
} from '#lib/types.ts';
import { pictured } from '#lib/adult.ts';
import { byDownload, differentFile, isPossible, isWaiting, leading, newVersion, POSSIBLE } from '#lib/updates.ts';
import { targetOf, type Target, type Workbench } from './context';
import type { Installed, Installing, InstallSubject } from './installing.svelte';
import { placeBefore, type NeededMods } from './needed';
import {
  bytesTold,
  type About,
  type Operation,
  type Operations,
  type Subject,
  type Within,
  type Work,
} from './operations.svelte';
import type { SignInReason } from './nexusaccount.svelte';

/** A mod's page on Nexus Mods, and the version of it the user has. */
interface ModPageRef {
  id: number;
  version: string | null;
}

/** What the downloads need of the workbench besides the shared context. */
export interface DownloadsHost extends Workbench {
  /** The game's pages were read: their requirements went into its Mod.toml files (`changed`: the mod list is read
   *  again), and its mods can be offered their pages' names. */
  pagesRead(game: string, changed: boolean): void;
  /** The account is Premium: files download from here (a free one gets them on their page). */
  readonly premium: boolean;
  /** Changes something of a mod in `target`'s profile and shows its list again. */
  edit(command: string, args: Record<string, unknown>, target: Target): Promise<unknown>;
  /** Asks for a sign-in where there is none; whether the download can go on. */
  signInFor(reason: SignInReason): Promise<boolean>;
  /** What the account shows of adult content. */
  readonly adult: AdultContent;
  /** The shown game's name on Nexus Mods (null: not there, or not known yet). */
  readonly nexusDomain: string | null;
  readonly installing: Installing;
  readonly needed: NeededMods;
  /** A long task in a notification, with its progress and a Cancel (the core's task `id`). */
  readonly operations: Operations;
  /** A mod's Auto Update and Ignore Updates (#46). */
  updateEntries(mods: { name: string; updates?: ModUpdates | null }[]): MenuEntry[];
  /** The menu entries that show a mod: beside the open tab, and in the mod list. */
  showEntries(name: string): MenuEntry[];
  /** The button that shows the mods just installed in `target`. */
  showInstalled(target: Target, names: string[]): { label: string; run: () => void };
  /** The Downloads view, where each update has its button. */
  showUpdates(): void;
  /** The name the Nexus Mods tab's cards have for a page of `game`. */
  cardName(game: string, modId: number): string | undefined;
  /** Moves installed mods of the open profile to a place in its list. */
  moveTo(names: string[], place: ListPlace): Promise<unknown>;
  /** The open profile's list is locked: only its collection's next revision changes it. */
  readonly locked: boolean;
  /** A mod's page opened in the browser for its download (a free account's way). */
  pageOpened(): void;
}

/** How many pages `readPages` asks for at a time: one request of the core's (nexus/pages.rs `BATCH`). */
const PAGE_STEP = 50;

/** The profile a download is for, with what downloading into it needs. */
export interface Place {
  game: Game;
  target: Target;
  /** The game's name on Nexus Mods. */
  domain: string;
}

/** What is known of one game's mods on Nexus Mods and its downloads. Kept per game: the mod numbers of two games overlap,
 *  and an answer belongs to the game it was asked for, whichever is open by then. */
interface Known {
  /** The Downloads view's contents, and how the reading of them stands. */
  view: DownloadsView | null;
  read: Loaded<unknown>;
  /** The Nexus pages, by page id (kept by the core for the run; Refresh asks Nexus again). */
  pages: Record<number, NexusPage>;
  /** The pages' files and descriptions (BBCode), by page id (read as a page opens), and why some couldn't be read. */
  files: Record<number, ModFile[]>;
  filesFailed: Record<number, string>;
  descriptions: Record<number, string>;
  descriptionsFailed: Record<number, string>;
  /** The installed files' updates; null while they are read. */
  updates: DownloadUpdate[] | null;
  /** The tracked mods, and those the account endorsed (page ids); null: no one signed in, or not read. */
  tracked: TrackedMod[] | null;
  endorsed: Set<number> | null;
  /** A Nexus Mods tab card's row (#87), while its page shows in the Secondary Side Bar. */
  browsed: Download | null;
}

const NOTHING: Known = {
  view: null,
  read: READING,
  pages: {},
  files: {},
  filesFailed: {},
  descriptions: {},
  descriptionsFailed: {},
  updates: null,
  tracked: null,
  endorsed: null,
  browsed: null,
};

/** How a Nexus file is to be got. */
export interface GetOptions {
  /** The installed mod it takes the place of, without asking. */
  replace?: string;
  /** Its installer's answers. */
  answers?: FomodAnswer[];
  /** The profile it is for: the open one unless given. */
  into?: Place | null;
  /** The mod's name, where its page may not have been read yet. */
  name?: string;
  /** Where in the profile's mod list it goes: the end unless given. */
  place?: ListPlace;
  /** A step of other work (a collection): a failure is thrown to it. */
  within?: Within;
  /** What it needs was asked about already. */
  asked?: boolean;
}

/** A mod asked for in Stroma whose file only comes with a link from Nexus Mods (a free account): it is installed as it
 *  comes, where it was meant for. */
interface Awaited {
  game: string;
  modId: number;
  name: string;
  target: Target;
  /** Where it was dropped in the list; none: the end. */
  place?: ListPlace;
  /** The file whose page was opened. The user can take another one there: then the next two don't count. */
  fileId?: number;
  /** The installed mod that file takes the place of. */
  replace?: string;
  /** That file's installer's answers. */
  answers?: FomodAnswer[];
}

const NO_UPDATES: DownloadUpdate[] = [];

/** `failed` without the pages `ids`. */
const without = (failed: Record<number, string>, ids: number[]): Record<number, string> =>
  Object.fromEntries(Object.entries(failed).filter(([id]) => !ids.includes(+id)));

/** What a page has, as it stands. */
function standing<T>(value: T | undefined, why: string | undefined, retry: () => void): Loaded<T> {
  if (value !== undefined) return there(value);
  return why === undefined ? READING : { state: 'failed', why, retry };
}

export class Downloads {
  /** What is known of each game, by its id (raw: only ever replaced whole; read without proxies). */
  #known = $state.raw<Record<string, Known>>({});
  /** The game whose downloads were read last. */
  game = '';
  /** How many reads of pages for the view are under way (its rows show skeletons meanwhile). */
  pageReads = $state(0);
  /** The selected row's key. */
  selected = $state<string | null>(null);
  #host: DownloadsHost;

  constructor(host: DownloadsHost) {
    this.#host = host;
  }

  #of = (game: string | undefined): Known => (game === undefined ? undefined : this.#known[game]) ?? NOTHING;

  // (what reads and takes in never follows what is known: an effect that asked would ask again with each answer, a
  // failure's too, and without end)

  /** Takes in what is known of `game` now. */
  learn(game: string, what: Partial<Known>) {
    untrack(() => (this.#known = { ...this.#known, [game]: { ...this.#of(game), ...what } }));
  }

  /** What is known of the open game. */
  #open = $derived.by(() => this.#of(this.#host.current?.game.id));
  // Its parts, each followed by itself: files that came, or didn't, leave what shows the pages alone.
  view = $derived(this.#open.view);
  read = $derived(this.#open.read);
  #pages = $derived(this.#open.pages);
  /** The pages as they show: adult ones without pictures the account doesn't show. */
  pages = $derived.by(() => {
    const { adult } = this.#host;
    return Object.fromEntries(Object.entries(this.#pages).map(([id, page]) => [id, pictured(page, adult)])) as Record<
      number,
      NexusPage
    >;
  });
  files = $derived(this.#open.files);
  #filesFailed = $derived(this.#open.filesFailed);
  descriptions = $derived(this.#open.descriptions);
  #descriptionsFailed = $derived(this.#open.descriptionsFailed);
  #browsed = $derived(this.#open.browsed);
  tracked = $derived(this.#open.tracked);
  endorsed = $derived(this.#open.endorsed);
  #updates = $derived(this.#open.updates);
  /** The game's, whichever profile is open. */
  allUpdates = $derived(this.#updates ?? NO_UPDATES);
  /** Those the open profile shows: none while its list is locked. */
  updates = $derived.by(() => (this.#host.locked ? NO_UPDATES : this.allUpdates));
  /** The updates that wait: of installed mods, and not ignored. */
  updatable = $derived(this.updates.filter(isWaiting));
  /** The files that could be an update: the user is asked about each (#145). */
  possible = $derived(this.updates.filter(isPossible));
  /** An installed mod's. */
  updateOf = (name: string) => this.updates.find((u) => u.modName === name);
  #byDownload = $derived(byDownload(this.updates));
  /** The game whose updates `updates` has; none while they are read. */
  updatesGame = $derived.by(() => this.#updates && (this.#host.current?.game.id ?? null));

  trackedIds = $derived(new Set(this.tracked?.map((t) => t.modId) ?? []));
  /** Tracked mods as the view's rows: the same row as in the other sections where the mod is downloaded, else one
   *  without archives (DownloadList offers it from Nexus Mods). */
  trackedRows = $derived.by(() => {
    if (!this.tracked) return null;
    // (looked up by map: a search per tracked mod made each batch of pages cost tracked x downloads)
    const downloadOf = new Map(this.view?.downloads.map((d) => [d.modId, d]));
    const versionOf = new Map(this.#host.current?.entries.flatMap((e) => (e.isSeparator ? [] : [[e.name, e.version]])));
    return this.tracked.map((t): Download => ({
      modId: t.modId,
      name: this.pages[t.modId]?.name ?? `Mod ${t.modId}`,
      archives: [],
      installed: t.installed.map((name) => ({ name, version: versionOf.get(name) ?? null, fileId: null })),
      ...downloadOf.get(t.modId),
      key: `tracked:${t.modId}`,
    }));
  });
  /** The tracked mods that aren't installed, as the mod list's rows ("Tracked, Not Installed"). */
  availableMods = $derived(
    this.trackedRows
      ?.filter((d) => !d.installed.length)
      .map((d): Entry => {
        const page = d.modId === null ? undefined : this.pages[d.modId];
        return {
          name: page?.name ?? d.name,
          isSeparator: false,
          enabled: true,
          priority: null,
          version: page?.version ?? null,
          missing: false,
          parts: null,
          nexusId: d.modId,
          author: page?.author ?? null,
        };
      }) ?? null,
  );
  /** The rows' updates, by key: the downloads', and the tracked rows' of the same mods. */
  rowUpdates = $derived({
    ...this.#byDownload,
    ...Object.fromEntries(
      (this.view?.downloads ?? [])
        .filter((d) => this.#byDownload[d.key] && d.modId !== null)
        .map((d) => [`tracked:${d.modId}`, this.#byDownload[d.key]]),
    ),
  });
  /** A row by its key: a download, a tracked mod, or the Nexus Mods tab's last. */
  row = (key: string): Download | null =>
    [...(this.view?.downloads ?? []), ...(this.trackedRows ?? []), ...(this.#browsed ? [this.#browsed] : [])].find(
      (d) => d.key === key,
    ) ?? null;

  /** A tracked mod's row, by the mod list's row for it. */
  trackedRow = (mod: Entry) => this.trackedRows?.find((d) => d.modId === mod.nexusId);
  /** The downloads that hold an installed mod. */
  holding = (name: string) => this.view?.downloads.find((d) => d.installed.some((i) => i.name === name));
  /** An archive in the downloads folder, by its file name. */
  archive = (file: string) => `${this.view?.folder ?? ''}\\${file}`;
  #filesKnown = (d: Download) => (d.modId === null ? undefined : this.files[d.modId]);
  /** The downloaded files of a mod that wait for Install, the main one first (lib/pagefiles.ts). */
  waiting = (d: Download): PageFile[] => waitingFiles(d, this.#filesKnown(d), this.rowUpdates[d.key]);

  /** The file Install takes of a mod without asking: its main one. */
  #paths = (d: Download): string[] => {
    const waiting = this.waiting(d);
    return waiting.length ? [this.archive((suggested(waiting) ?? waiting[0]).archive!.file)] : [];
  };

  /** Install of a mod's row or page (#144): its one waiting file at once, of several those ticked on a card. They go into
   *  the list main file first. */
  async installWaiting(d: Download, place?: ListPlace) {
    const host = this.#host;
    const target = targetOf(host.current);
    if (!target) return;
    const path = ({ archive }: PageFile) => this.archive(archive!.file);
    if (this.waiting(d).length > 1 && d.modId !== null) await this.readFiles(d.modId); // (which one is the main file)
    const known = this.#of(target.game);
    const waiting = waitingFiles(
      d,
      d.modId === null ? undefined : known.files[d.modId],
      byDownload(known.updates ?? [])[d.key],
    );
    let files = waiting;
    if (waiting.length > 1) {
      const first = suggested(waiting);
      const picked = await picks.many({
        title: `Install ${(d.modId === null ? undefined : this.#nameOf(target.game, d.modId)) ?? d.name}`,
        detail: 'Which of its files do you want?',
        rows: waiting.map((f) => ({
          id: f.key,
          label: f.version && !f.name.includes(f.version) ? `${f.name} ${f.version}` : f.name,
          icon: 'archive',
          description: [f.file && (FILE_KINDS[f.file.category] ?? 'File'), bytes(f.archive!.size)]
            .filter(Boolean)
            .join(' · '),
          picked: f === first,
        })),
        accept: (n) => `Install ${plural(n, 'File')}`,
      });
      if (!picked) return;
      files = waiting.filter((f) => picked.includes(f.key));
    }
    if (files.length) await host.installing.install(files.map(path), { target, place });
  }

  /** Reads the game's downloads, then their Nexus pages (`fresh`: asked again). Nexus out of reach leaves the names
   *  the downloads' notes give, and is only logged; the answer is why it is, else null. */
  async load(fresh = false): Promise<string | null> {
    const host = this.#host;
    const game = host.current?.game.id;
    if (!game) return null;
    this.game = game;
    if (fresh) {
      this.learn(game, { files: {}, filesFailed: {}, descriptions: {}, descriptionsFailed: {} });
      this.#asked.delete(game);
    }
    if (untrack(() => this.#of(game).read.state) === 'failed') this.learn(game, { read: READING });
    const read = await load(
      `downloads of ${game}`,
      () => invoke<DownloadsView>('downloads', { game }),
      () => void this.load(),
    );
    this.learn(game, { read });
    const view = valueOf(read);
    if (!view) return read.state === 'failed' ? read.why : null;
    this.learn(game, { view });
    if (game !== host.current?.game.id) return null;
    const ids = [...new Set(view.downloads.flatMap((d) => (d.modId === null ? [] : [d.modId])))];
    void this.loadTracked(game, false); // (the account's lists cost requests: only the Tracked section's Refresh reads them again)
    if (!ids.length) {
      this.learn(game, { updates: [] });
      return null;
    }
    try {
      await this.#readPages(game, ids, fresh);
      const updates = await invoke<DownloadUpdate[]>('download_updates', { game, fresh });
      this.learn(game, { updates });
      if (game !== host.current?.game.id) return null;
      // (the requirements the pages list go into the mods' Mod.toml: the list's warnings show them)
      const changed = await invoke<boolean>('note_requirements', { game });
      if (host.current?.game.id === game) host.pagesRead(game, changed);
      return null;
    } catch (e) {
      console.warn(`Nexus Mods: ${e}`);
      return String(e);
    }
  }

  /** Reads the folder again, quietly; what else is read of the downloads only when there are others now. */
  async readAgain() {
    const { game, view } = this;
    if (!view || game !== this.#host.current?.game.id) return;
    const now = await invoke<DownloadsView>('downloads', { game }).catch(() => null);
    if (now && JSON.stringify(now) !== JSON.stringify(view)) await this.load();
  }

  /** The mods or downloads of `game` changed: read again when it shows, else once it is opened again. */
  async changed(game: string) {
    if (this.#host.current?.game.id === game) await this.load();
    else if (this.game === game) this.game = '';
  }

  /** [`nexus_pages`] for the view, counted in `pageReads`; the pages join `pages` a step at a time, so a long list
   *  fills in as they come instead of all its rows at once (which froze the window). */
  async #readPages(game: string, ids: number[] | undefined, fresh: boolean) {
    this.pageReads += 1;
    try {
      const all = ids ?? [];
      for (let at = 0; at < all.length; at += PAGE_STEP) {
        const pages = await invoke<NexusPage[]>('nexus_pages', { game, ids: all.slice(at, at + PAGE_STEP), fresh });
        this.#keep(game, pages);
        if (game !== this.#host.current?.game.id) return;
      }
    } finally {
      this.pageReads -= 1;
    }
  }

  #keep(game: string, pages: NexusPage[]) {
    const known = untrack(() => this.#of(game).pages);
    this.learn(game, { pages: { ...known, ...Object.fromEntries(pages.map((p) => [p.modId, p])) } });
  }

  /** Reads what a mod page says of itself, unless it was read. */
  readPage(id: number) {
    const game = this.#host.current?.game.id;
    if (!game || untrack(() => this.pages[id])) return;
    invoke<NexusPage[]>('nexus_pages', { game, ids: [id], fresh: false })
      .then((pages) => this.#keep(game, pages))
      .catch((e) => log.warn(`Nexus Mods page ${id}: ${e}`));
  }

  /** The pages whose files were asked for, by game: each once, also one Nexus says nothing about. */
  #asked = new Map<string, Set<number>>();
  /** Reads pages' files, those not asked for yet, in one request. */
  async readFiles(...modIds: number[]) {
    const game = this.#host.current?.game.id;
    if (!game) return;
    const asked = this.#asked.get(game) ?? new Set();
    const files = untrack(() => this.files);
    const ids = modIds.filter((id) => !files[id] && !asked.has(id));
    if (!ids.length) return;
    this.#asked.set(game, asked);
    ids.forEach((id) => asked.add(id));
    const failed = (why: (id: number) => string | null) => {
      const others = without(
        untrack(() => this.#of(game).filesFailed),
        ids,
      );
      const these = ids.flatMap((id) => (why(id) === null ? [] : [[id, why(id)!] as const]));
      this.learn(game, { filesFailed: { ...others, ...Object.fromEntries(these) } });
    };
    failed(() => null);
    try {
      const found = await invoke<Record<number, ModFile[]>>('nexus_files', { game, modIds: ids });
      this.learn(game, { files: { ...this.#of(game).files, ...found } });
      failed((id) => (found[id] ? null : 'Nexus Mods says nothing about them'));
    } catch (e) {
      ids.forEach((id) => asked.delete(id)); // (asked again when their cards show again)
      failed(() => String(e));
      log.warn(`Nexus Mods files: ${e}`);
    }
  }

  /** Asks Nexus for a page's files again (the user asks). */
  #askAgain(id: number) {
    this.#asked.get(this.#host.current?.game.id ?? '')?.delete(id);
    return this.readFiles(id);
  }

  /** A page's files as they stand. */
  filesOf = (id: number): Loaded<ModFile[]> =>
    standing(this.files[id], this.#filesFailed[id], () => void this.#askAgain(id));

  /** A page's description as it stands. */
  descriptionOf = (id: number): Loaded<string> =>
    standing(this.descriptions[id], this.#descriptionsFailed[id], () => this.readDescription(id));

  /** Reads a page's description, unless it was read. */
  readDescription(modId: number) {
    const game = this.#host.current?.game.id;
    if (!game || untrack(() => this.descriptions[modId]) !== undefined) return;
    const failed = () =>
      without(
        untrack(() => this.#of(game).descriptionsFailed),
        [modId],
      );
    this.learn(game, { descriptionsFailed: failed() });
    invoke<string | null>('nexus_description', { game, modId })
      .then((text) => this.learn(game, { descriptions: { ...this.#of(game).descriptions, [modId]: text ?? '' } }))
      .catch((e) => {
        log.warn(`Nexus Mods description ${modId}: ${e}`);
        this.learn(game, { descriptionsFailed: { ...failed(), [modId]: String(e) } });
      });
  }

  async loadTracked(game: string, fresh: boolean) {
    try {
      const found = await invoke<TrackedMod[] | null>('nexus_tracked', { game, fresh });
      this.learn(game, { tracked: found });
      if (game !== this.#host.current?.game.id) return;
      const ids = found?.map((t) => t.modId).filter((id) => !this.pages[id]) ?? [];
      if (ids.length || fresh)
        await this.#readPages(
          game,
          found?.map((t) => t.modId),
          fresh,
        );
    } catch (e) {
      this.learn(game, { tracked: null });
      log.warn(`tracked mods: ${e}`);
    }
  }

  async loadEndorsed(game: string, fresh = false) {
    try {
      const found = await invoke<number[] | null>('nexus_endorsed', { game, fresh });
      this.learn(game, { endorsed: found && new Set(found) });
    } catch (e) {
      this.learn(game, { endorsed: null });
      log.warn(`endorsements: ${e}`);
    }
  }

  /** Endorses a mod page on Nexus Mods (or abstains), then reads the endorsements again. Nexus says why it refuses
   *  (a mod never downloaded from it). */
  async setEndorsed(pages: ModPageRef[], endorse: boolean) {
    const game = this.#host.current?.game.id;
    if (!game) return;
    const ask = ({ id, version }: ModPageRef) => invoke('nexus_endorse', { game, modId: id, version, endorse });
    if (await this.#askEach(pages, endorse ? 'endorse' : 'abstain from', ask)) await this.loadEndorsed(game);
  }

  /** Asks Nexus Mods something about each page (`what`: "endorse"), and names those it refused. Whether any was done. */
  async #askEach(pages: ModPageRef[], what: string, ask: (page: ModPageRef) => Promise<unknown>): Promise<boolean> {
    const host = this.#host;
    const names = new Map(host.current?.entries.flatMap((e) => (e.nexusId ? [[e.nexusId, e.name] as const] : [])));
    const refused: { name: string; why: string }[] = [];
    for (const page of pages)
      try {
        await ask(page);
      } catch (e) {
        refused.push({ name: names.get(page.id) ?? this.pages[page.id]?.name ?? `Mod ${page.id}`, why: String(e) });
      }
    if (refused.length && pages.length === 1) host.notify('error', `Couldn't ${what} the mod: ${refused[0].why}`);
    else if (refused.length)
      host.notify(
        'error',
        `Couldn't ${what} ${refused.length} of ${pages.length} mods.`,
        '',
        undefined,
        refused.map(({ name, why }) => `${name}: ${why}`),
      );
    return refused.length < pages.length;
  }

  /** Someone signed out: the account's lists go. */
  signedOut() {
    const games = untrack(() => Object.keys(this.#known));
    for (const game of games) this.learn(game, { tracked: null, endorsed: null });
  }

  /** A mod page's row: as the Downloads view has it, or made up from the installed mods when it isn't there. */
  rowOf(modId: number, name?: string): Download {
    const listed = [...(this.view?.downloads ?? []), ...(this.trackedRows ?? [])].find((d) => d.modId === modId);
    if (listed) return listed;
    const installed = this.#host.current?.entries.filter((e) => !e.isSeparator && e.nexusId === modId) ?? [];
    return {
      key: `page:${modId}`,
      modId,
      name: name ?? installed[0]?.name ?? `Mod ${modId}`,
      archives: [],
      installed: installed.map((e) => ({ name: e.name, version: e.version, fileId: null })),
    };
  }

  /** Takes in a Nexus Mods tab card's row (#87), for its page. */
  browse(row: Download) {
    const game = this.#host.current?.game.id;
    if (game) this.learn(game, { browsed: row });
    this.selected = row.key;
  }

  /** What the button of a mod not downloaded yet says: Premium accounts install it from here, free ones get it on its
   *  page (Nexus gives them no download without the page's key). */
  getLabel = $derived.by(() => (this.#host.premium ? 'Install' : 'Download'));

  /** The open profile with what a download into it needs, kept while questions and downloads take their time; null:
   *  no game is open, or it isn't on Nexus Mods. */
  openPlace(): Place | null {
    const { current, nexusDomain: domain } = this.#host;
    const target = targetOf(current);
    return current && target && domain ? { game: current.game, target, domain } : null;
  }

  /** `target` with what downloading into it needs, while its game is open. */
  placeOf(target: Target): Place | null {
    const open = this.openPlace();
    return open?.target.game === target.game ? { ...open, target } : null;
  }

  /** A Nexus file: downloaded and installed (Premium; `replace`: over that mod, not asked), else its page, where Mod
   *  Manager Download brings it back. Without `fileId`, all the mod's files. `into`: the profile it is for, the open one
   *  unless given. */
  async getFile(modId: number, fileId?: number, options: GetOptions = {}): Promise<Installed | null> {
    const host = this.#host;
    const { into = this.openPlace(), replace, answers, within, name, place } = options;
    if (!into) return null;
    const { game, target, domain } = into;
    if (!(await host.signInFor({ name: this.#nameOf(game.id, modId) ?? name, from: 'page' }))) return null;
    if (fileId !== undefined && host.premium) {
      const what = `'${this.#nameOf(game.id, modId) ?? name ?? 'The mod'}'`;
      if (!within && !replace && !options.asked && !(await host.needed.before(into, { what, modIds: [modId], place })))
        return null;
      return host.operations.loads.gather(async () => {
        const path = await this.downloadFile(
          game,
          `nxm://${domain}/mods/${modId}/files/${fileId}`,
          () => void this.getFile(modId, fileId, { ...options, into, asked: true }),
          {
            within,
            name,
            profile: replace ? undefined : target.profile,
            arriving: this.#arriving(target, modId, name, place),
          },
        );
        if (!path) return null;
        const subject = { modId, fileId, name: this.#nameOf(game.id, modId) ?? name };
        return host.installing.install([path], {
          replace,
          answers: answers && { [path]: answers },
          target,
          within,
          subject,
          place,
          asked: true,
        });
      });
    }
    const called = this.#nameOf(game.id, modId) ?? name ?? 'A mod';
    const waits = { game: game.id, modId, name: called, target, place, fileId, replace, answers };
    host.operations.failures.awaits(game.id, modId);
    this.#awaited = [...this.#awaited.filter((a) => a.game !== game.id || a.modId !== modId), waits];
    const url = `https://www.nexusmods.com/${domain}/mods/${modId}?tab=files`;
    void host.call('open_link', { url: fileId === undefined ? url : `${url}&file_id=${fileId}` });
    host.pageOpened();
    return null;
  }

  /** The mods waited for, until their link comes or Stroma closes. */
  #awaited = $state.raw<Awaited[]>([]);

  /** What was waited for of a mod whose link came; `take`: it is there now. */
  awaited(game: string, modId: number, take = false): Awaited | undefined {
    const found = this.#awaited.find((a) => a.game === game && a.modId === modId);
    if (take) this.#awaited = this.#awaited.filter((a) => a !== found);
    return found;
  }

  /** Where in the open list one waited for shows: before what needs it, once that is there. */
  #placeOf = ({ target, place }: Pick<Awaited, 'target' | 'place'>): ListPlace => {
    const entries = this.#host.current?.entries ?? [];
    if (!place) return placeAt(entries, entries.length);
    return (place.before && placeBefore(this.#host.current, target, place.before)) ?? place;
  };

  #arriving = (target: Target, modId: number, name = 'A mod', place?: ListPlace) =>
    place && { profile: target.profile, name: this.#nameOf(target.game, modId) ?? name, place };

  /** The mods on their way to a place in the open profile's list, and those that failed on it. */
  arriving = $derived.by((): Arriving[] => {
    const target = targetOf(this.#host.current);
    if (!target) return [];
    const { operations } = this.#host;
    // (what takes a mod's place has that mod's row)
    const awaited = this.#awaited.filter(
      (a) => a.game === target.game && a.target.profile === target.profile && !a.replace,
    );
    const runs = operations.all.flatMap((o) => {
      const { game, arriving, modIds } = o.about ?? {};
      if (game !== target.game || arriving?.profile !== target.profile) return [];
      if (awaited.some((a) => modIds?.includes(a.modId))) return []; // (its own row says it)
      return [{ ...arriving, ...this.#runningRow(o) }];
    });
    const failed = operations.failures.all.filter(
      (f) => f.target.game === target.game && f.target.profile === target.profile,
    );
    const waits = awaited.map((a) => {
      const missed = failed.find((f) => f.modIds.includes(a.modId));
      const runs = operations.all.find((o) => o.about?.game === a.game && o.about.modIds?.includes(a.modId));
      return {
        name: a.name,
        place: this.#placeOf(a),
        ...(runs && this.#runningRow(runs)),
        key: `${a.modId}`,
        detail: runs ? this.#runningRow(runs).detail : (missed?.why ?? 'Waiting for the download from Nexus Mods'),
        ...(!runs && missed && { failed: true, retry: missed.retry }),
        cancel: () => {
          this.awaited(a.game, a.modId, true);
          if (runs) operations.cancel(runs.id);
          if (missed) operations.failures.remove(missed.key);
        },
      };
    });
    const entries = this.#host.current?.entries ?? [];
    const stay = failed
      .filter((f) => !awaited.some((a) => f.modIds.includes(a.modId))) // (its own row says it)
      .map((f) => ({
        key: f.key,
        name: f.name,
        place: f.place ?? placeAt(entries, entries.length),
        detail: f.why,
        failed: true,
        retry: f.retry,
        cancel: () => operations.failures.remove(f.key),
      }));
    return [...waits, ...runs, ...stay];
  });
  #runningRow(o: Operation) {
    const { operations } = this.#host;
    const says = o.detail || (o.paused ? '' : `${o.about?.doing ?? 'Installing'}...`);
    return {
      key: o.id,
      detail: o.paused ? ['Paused', says].filter(Boolean).join(', ') : says,
      cancel: () => operations.cancel(o.id),
      resume: o.paused ? () => operations.resume(o.id) : undefined,
    };
  }

  /** The mods of these rows as they are dragged into a mod list: those installed move there, the others are installed
   *  there; null: nothing of them can be. */
  dragged(rows: Download[]): { dragged: Dragged; label: string } | null {
    const host = this.#host;
    const target = targetOf(host.current);
    const usable = rows.filter((d) => d.installed.length || d.archives.length || d.modId !== null);
    if (!target || !usable.length) return null;
    const put = async (place: ListPlace) => {
      const installed = usable.flatMap((d) => d.installed.map((m) => m.name));
      if (installed.length) await host.moveTo(installed, place);
      const fresh = usable.filter((d) => !d.installed.length);
      const here = fresh.filter((d) => d.archives.length);
      const several = here.filter((d) => this.waiting(d).length > 1);
      const files = here.filter((d) => !several.includes(d)).flatMap((d) => this.#paths(d));
      if (files.length) await host.installing.install(files, { target, place });
      for (const d of several) await this.installWaiting(d, place); // (asks which, as its button does)
      const missing = fresh.filter((d) => !d.archives.length);
      // (asked once for all of them)
      if (!missing.length || !(await host.signInFor({ name: name(missing[0]), from: 'page' }))) return;
      for (const d of missing) await this.getMod(d.modId!, { place, name: d.name });
    };
    const name = (d: Download) => (d.modId === null ? undefined : this.#nameOf(target.game, d.modId)) ?? d.name;
    return {
      dragged: { kind: 'mods', game: target.game, put: (place) => void put(place) },
      label: usable.length === 1 ? name(usable[0]) : plural(usable.length, 'mod'),
    };
  }

  /** A mod page's name, from what was read of it. */
  #nameOf = (game: string, modId: number) => this.#of(game).pages[modId]?.name ?? this.#host.cardName(game, modId);

  /** The Nexus pages whose files are being asked for, for their Install (`game|page id`). */
  #asking = $state.raw<string[]>([]);

  /** What runs on a mod of the open game, for its button. */
  doing = (mod: Subject): Work | undefined => {
    const game = this.#host.current?.game.id;
    if (!game) return undefined;
    if (this.#asking.includes(`${game}|${mod.modId}`)) return { label: this.#host.premium ? 'Installing' : 'Opening' };
    return this.#host.operations.on(game, mod);
  };

  /** The mod and the file an archive in the game's downloads is, as far as they are known. */
  subjectOf(game: string, file: string): InstallSubject | undefined {
    const { view, pages } = this.#of(game);
    const mod = view?.downloads.find((d) => d.archives.some((a) => a.file === file));
    if (!mod) return undefined;
    const name = (mod.modId === null ? undefined : pages[mod.modId]?.name) ?? mod.name;
    return { modId: mod.modId, fileId: mod.archives.find((a) => a.file === file)?.fileId ?? null, name };
  }

  /** A mod not downloaded yet: its main file, asked which when its page has several. A free account gets that file's
   *  own page. */
  async getMod(modId: number, { place, name }: Pick<GetOptions, 'place' | 'name'> = {}) {
    const host = this.#host;
    const into = this.openPlace();
    if (!into) return;
    if (!(await host.signInFor({ name: this.#nameOf(into.game.id, modId) ?? name, from: 'page' }))) return;
    const asking = `${into.game.id}|${modId}`;
    if (this.#asking.includes(asking)) return;
    this.#asking = [...this.#asking, asking];
    try {
      await this.#askAgain(modId);
    } finally {
      this.#asking = this.#asking.filter((a) => a !== asking);
    }
    const files = this.#of(into.game.id).files[modId];
    if (!files) {
      if (!host.premium) return void (await this.getFile(modId, undefined, { into, place, name })); // (the page lists them)
      return void host.notify('error', "Nexus Mods couldn't be asked for the mod's files.");
    }
    const main = files.filter((f) => f.category === 'MAIN');
    const offered = main.length ? main : currentFiles(files);
    if (!offered.length) return void host.notify('info', 'The mod has no files to download on Nexus Mods.');
    if (offered.length === 1) return void (await this.getFile(modId, offered[0].fileId, { into, place, name }));
    const title = this.#of(into.game.id).pages?.[modId]?.name ?? name ?? 'Several Files';
    const file = await this.whichFile(title, offered);
    if (file !== null) await this.getFile(modId, file, { into, place, name });
  }

  /** Which of a page's files should come, asked on a card; null: cancelled. `arrives`: it may come while the user types. */
  async whichFile(title: string, offered: ModFile[], arrives = false): Promise<number | null> {
    const picked = await picks.one({
      title,
      detail: `Its page has ${offered.length} files. Which one should be ${this.#host.premium ? 'installed' : 'downloaded'}?`,
      rows: offered.map((f) => ({
        id: `${f.fileId}`,
        label: f.name,
        icon: 'archive',
        description: [
          f.version,
          f.size && bytes(f.size * 1024),
          f.description && textOf(parseBBCode(f.description)).replace(/\s+/g, ' ').trim(),
        ]
          .filter(Boolean)
          .join(' · '),
      })),
      accept: this.#host.premium ? 'Install' : 'Open Its Page',
      arrives,
    });
    return picked === null ? null : Number(picked);
  }

  /** The installed mods being updated, by name: a second click while one is on its way does nothing. */
  #updating = new Set<string>();
  /** "Update to ...": the update's archive when it is downloaded, else (a Premium account) downloaded from Stroma, then
   *  installed in the mod's place; a free account gets its file on Nexus Mods, where Mod Manager Download brings it
   *  back (Nexus gives free accounts no download without its page's key). `auto`: Auto Update's (no page to open). */
  async update(u: DownloadUpdate, auto = false): Promise<void> {
    await this.#updater(u, auto)();
  }
  /** Those of a row: of a page with several installed files, all that wait. */
  updateRow = (d: Download) => this.updateAll((this.rowUpdates[d.key] ?? []).filter(isWaiting));

  /** The possible update asked about now (PossibleUpdate.svelte), and what its card answers. */
  asked = $state.raw<{ update: DownloadUpdate; answer: (isUpdate: boolean | null) => void } | null>(null);
  /** Asks about possible updates, one after the other, until one is closed without an answer. */
  async askAbout(updates: DownloadUpdate[]) {
    const target = targetOf(this.#host.current);
    if (!target || this.asked) return;
    let answered = false;
    for (const update of updates) {
      const { promise, resolve } = Promise.withResolvers<boolean | null>();
      this.asked = { update, answer: resolve };
      const isUpdate = await promise;
      this.asked = null;
      const file = differentFile(update);
      if (isUpdate === null || !file) break;
      await this.#host.edit('answer_update', { name: update.modName, file, isUpdate }, target);
      answered = true;
    }
    if (answered) await this.changed(target.game);
  }
  /** Several updates one after the other. A free account's open a page each, so it is asked first
   *  (openerService.ts; explorer's "Are you sure you want to open {0} files?"). */
  async updateAll(all: DownloadUpdate[]) {
    if (this.#host.premium && all.length > 1) return this.#updateTogether(all);
    const updates = all.map((u) => this.#updater(u));
    const pages = this.#host.premium ? 0 : all.filter((u) => u.file && !this.#archiveOf(u)).length;
    const goOn =
      pages < 2 ||
      (await confirm(
        `Do you want to open ${pages} pages on Nexus Mods?`,
        'With a free account each update is downloaded from its page, with Mod Manager Download.',
        '&Open Pages',
      ));
    if (goOn) for (const update of updates) await update();
  }
  /** Update All Mods (Premium): the mods with an update on a card, to untick from, with what is new in each; those the user
   *  changed say so (each is asked about before it is replaced, as always). */
  async offerUpdates() {
    const { current } = this.#host;
    const versions = new Map(current?.entries.map((e) => [e.name, e]));
    const items = this.updatable
      .map((u) => {
        const mod = versions.get(u.modName);
        const modId = this.row(u.key)?.modId ?? null;
        const versionsOf: [string | null, string] = [mod?.version ?? null, newVersion(u) || 'the newest file'];
        return {
          id: u.modName,
          label: u.modName,
          picture: (modId === null ? null : this.pages[modId]?.thumbnailUrl) ?? null,
          versions: versionsOf,
          warning: mod?.changes ? 'You changed its files: Stroma asks what to keep' : undefined,
          picked: true,
          more: modId === null ? undefined : { label: "What's New", read: () => this.#newIn(modId, u.installedFile) },
        };
      })
      .sort((a, b) => byName(a.label, b.label));
    if (!items.length) return this.#noUpdates();
    const offered = this.updatable;
    const game = current?.game.id;
    const picked = await picks.many({
      title: 'Update Mods',
      detail: `${plural(items.length, 'mod')} in ${current?.game.name} ${items.length === 1 ? 'has' : 'have'} an update.`,
      rows: items,
      accept: (n) => (n ? `Update ${plural(n, 'Mod')}` : 'Update'),
    });
    if (picked && this.#host.current?.game.id === game)
      await this.updateAll(picked.flatMap((name) => offered.find((u) => u.modName === name) ?? []));
  }

  /** What is new on a page since the file that is `installed`. */
  async #newIn(id: number, installed: number | null): Promise<News[]> {
    await this.readFiles(id);
    const read = this.filesOf(id);
    if (read.state === 'failed') throw read.why;
    return newerThan(valueOf(read) ?? [], installed).map((f) => ({ version: f.version ?? f.name, lines: linesOf(f) }));
  }

  /** The mods with a page that can't be checked: which of its files is installed isn't known, nor told by the version. */
  get #unchecked(): string {
    const names = this.updates
      .filter((u) => u.update.kind === 'unknown' && u.updates !== 'ignore')
      .map((u) => u.modName);
    if (!names.length) return '';
    const [many, more] = [names.length > 1, names.length - 5];
    // (a notification keeps no lines)
    const named = `'${names.slice(0, 5).join("', '")}'${more > 0 ? ` and ${more} more` : ''}`;
    return `${plural(names.length, 'mod')} can't be checked, as Stroma doesn't know which file of ${many ? 'their pages' : 'its page'} is installed: ${named}. Install the file you want from ${many ? 'each page' : 'the page'} once.`;
  }
  /** What a look for updates that found none says. */
  #noUpdates() {
    const { current, notify } = this.#host;
    const unchecked = this.#unchecked;
    if (unchecked) notify('info', `No updates found for ${current?.game.name}.`, unchecked);
    else if (!this.updates.length)
      notify(
        'info',
        `${current?.game.name} has no mods to check.`,
        'Only mods from Nexus Mods can be checked for updates.',
      );
    else notify('info', `Every mod of ${current?.game.name} is up to date.`);
  }

  /** What a look for updates says while the open list is locked: none of them show there. */
  tellLocked() {
    const { current, notify } = this.#host;
    if (!current) return;
    const others = this.allUpdates.filter(isWaiting).length;
    notify(
      'info',
      `The mod list of '${current.game.profile}' is locked, so its mods stay at the versions they have.`,
      others ? `${plural(others, 'mod')} of your other profiles ${others === 1 ? 'has' : 'have'} an update.` : '',
    );
  }

  /** Check for Mod Updates: the installed mods' files are asked of Nexus Mods again, and what came of it is said. */
  async checkForUpdates() {
    const host = this.#host;
    const { current } = host;
    if (!current) return;
    const game = current.game.id;
    const failed = await this.load(true);
    if (host.current?.game.id !== game) return;
    if (failed !== null)
      return host.notify('error', `Couldn't check ${current.game.name}'s mods for updates: ${failed}`, '', {
        label: 'Retry',
        run: () => void this.checkForUpdates(),
      });
    if (host.locked) return this.tellLocked();
    const { possible } = this;
    const [count, maybe] = [this.updatable.length, possible.length];
    const has = (n: number, what: string) =>
      `${plural(n, 'mod')} of ${current.game.name} ${n === 1 ? 'has' : 'have'} ${what}`;
    if (!count && !maybe) return this.#noUpdates();
    host.notify(
      'info',
      count
        ? `${has(count, 'an update')}${maybe ? `, ${maybe} more possibly` : ''}.`
        : `${has(maybe, 'a possible update')}.`,
      this.#unchecked,
      [
        ...(count && host.premium ? [{ label: 'Update All...', run: () => this.offerUpdates() }] : []),
        ...(count ? [{ label: 'Show Updates', run: () => host.showUpdates() }] : []),
        ...(maybe ? [{ label: POSSIBLE, run: () => void this.askAbout(possible) }] : []),
      ],
    );
  }

  /** Several updates of a Premium account as one task: one notification with the progress, one that says what came of
   *  it. One that fails leaves the others. */
  async #updateTogether(all: DownloadUpdate[]) {
    const host = this.#host;
    const target = targetOf(host.current);
    if (!target) return;
    const id = `update-mods:${target.game}`;
    const { operations } = host;
    if (operations.runs(id)) return host.notify('info', 'Mods are being updated already.');
    const steps = all.map((u) => ({ u, name: u.modName, run: this.#updater(u) }));
    const updated: string[] = [];
    const failed: { u: DownloadUpdate; why: string }[] = [];
    await operations.run(
      { id, title: `Updating ${all.length} mods`, failed: "Couldn't update the mods", cancel: () => {} },
      async (tell) => {
        for (const [i, { u, name, run }] of steps.entries()) {
          if (operations.stopped(id)) break;
          const show = (share: number) => tell(`${name} (${i + 1} of ${steps.length})`, (i + share) / steps.length);
          show(0);
          try {
            const done = await run({ id, tell: (_, share) => show(share ?? 0) });
            updated.push(...(done?.installed.map((m) => m.name) ?? []));
            failed.push(...(done?.failed.map((f) => ({ u, why: `${name}: ${f.reason}` })) ?? []));
          } catch (e) {
            failed.push({ u, why: `${name}: ${String(e)}` }); // (the others go on)
          }
        }
      },
    );
    if (updated.length)
      host.notify('info', `Updated ${updated.length === 1 ? `'${updated[0]}'` : `${updated.length} mods`}.`, '', {
        ...host.showInstalled(target, updated),
      });
    if (!failed.length) return;
    const told = failed.slice(0, 5).map((f) => f.why);
    if (failed.length > told.length) told.push(`And ${failed.length - told.length} more.`);
    host.notify('error', `Couldn't update ${plural(failed.length, 'mod')}. ${told.join(' ')}`, '', {
      label: 'Retry',
      run: () => void this.updateAll(failed.map((f) => f.u)),
    });
  }

  /** The same, made now and done when its turn comes: in the profile open now, whatever is opened meanwhile. `within`:
   *  a step of the update of several. */
  #updater(u: DownloadUpdate, auto = false): (within?: Within) => Promise<Installed | null> {
    const host = this.#host;
    const { file, modName } = u;
    if (!file) return async () => null;
    const into = this.openPlace();
    const target = targetOf(host.current);
    const modId = this.row(u.key)?.modId ?? null;
    const archive = this.#archiveOf(u);
    const path = archive && this.archive(archive.file);
    return async (within) => {
      if (this.#updating.has(modName)) return null;
      this.#updating.add(modName);
      try {
        const options = { replace: modName, within };
        if (path) return await host.installing.install([path], { ...options, target });
        if (modId !== null && (!auto || host.premium))
          return await this.getFile(modId, file.fileId, { ...options, into });
        return null;
      } finally {
        this.#updating.delete(modName);
      }
    };
  }
  /** An update's file, where it is downloaded already. */
  #archiveOf = ({ key, file }: DownloadUpdate) => this.row(key)?.archives.find((a) => a.fileId === file?.fileId);

  /** Each file Auto Update took this run. */
  #autoUpdated = new Set<string>();
  /** Auto Update (Premium): each mod set to it updates once its update is found (each file once a run). */
  autoUpdate(found: DownloadUpdate[]) {
    // (the updates may still be those of the game shown before)
    if (!this.#host.premium || this.updatesGame !== this.#host.current?.game.id) return;
    for (const u of found) {
      // (one that the user called a different file, though Nexus links it, or for a merged mod: theirs to take)
      const key = u.update.kind === 'available' && !u.update.byHand ? `${u.modName}:${u.update.fileId}` : '';
      if (u.updates !== 'auto' || !key || this.#autoUpdated.has(key)) continue;
      this.#autoUpdated.add(key);
      // (its question comes when the user is there for it)
      const changed = this.#host.current?.entries.find((e) => e.name === u.modName)?.changes;
      if (changed)
        this.#host.notify(
          'info',
          `There is an update for '${u.modName}'. You changed its files, so it isn't installed by itself.`,
          '',
          { label: 'Update...', run: () => void this.update(u) },
        );
      else void this.update(u, true);
    }
  }

  /** The account's tracked and endorsed mods asked of Nexus again (two requests of its allowance): the Nexus Mods
   *  tab's Refresh. */
  refreshLists() {
    const game = this.#host.current?.game.id;
    if (!game) return;
    void this.loadTracked(game, true);
    void this.loadEndorsed(game, true);
  }

  /** Tracks or untracks a mod page on Nexus Mods; the list kept this run follows (no request to read it again). */
  async setTracked(pages: ModPageRef[], track: boolean) {
    const game = this.#host.current?.game.id;
    if (!game) return;
    const ask = ({ id }: ModPageRef) => invoke('nexus_track', { game, modId: id, track });
    if (await this.#askEach(pages, track ? 'track' : 'untrack', ask)) await this.loadTracked(game, false);
  }

  /** Tracks every installed mod's Nexus page the account doesn't track yet, asked first with the count: each is a
   *  request of the account's allowance. One refused (a page taken down) leaves the others tracked. */
  async trackAllInstalled() {
    const host = this.#host;
    const current = host.current;
    const game = current?.game.id;
    if (!current || !game || !this.tracked) return;
    const pages = new Set(current.entries.flatMap((e) => (e.nexusId ? [e.nexusId] : [])));
    const ids = [...pages].filter((id) => !this.trackedIds.has(id));
    /** The installed mods of these pages, by name as the list has them. */
    const named = (pages: number[]) =>
      current.entries.filter((e) => e.nexusId && pages.includes(e.nexusId)).map((e) => e.name);
    if (!ids.length)
      return void host.notify(
        'info',
        'Every installed mod from Nexus Mods is tracked already.',
        '',
        undefined,
        named([...pages]),
      );
    const n = ids.length === 1 ? '1 installed mod' : `${ids.length} installed mods`;
    const sure = await confirm(
      `Track ${n} on Nexus Mods?`,
      ids.length === 1
        ? "It costs a request of your account's API allowance."
        : `Each costs a request of your account's API allowance (${ids.length} in all).`,
      '&Track',
    );
    if (!sure) return;
    const refused: string[] = [];
    const done: number[] = [];
    for (const modId of ids) {
      try {
        await invoke('nexus_track', { game, modId, track: true });
        done.push(modId);
      } catch (e) {
        refused.push(`${modId}: ${e}`);
      }
    }
    await this.loadTracked(game, false);
    if (refused.length) {
      log.warn(`tracking installed mods, refused: ${refused.join('; ')}`);
      const left = ids.filter((id) => !done.includes(id));
      host.notify(
        'warning',
        `Nexus Mods refused to track ${left.length} of ${ids.length} mods; the others are tracked.`,
        '',
        undefined,
        named(left),
      );
    } else host.notify('info', `Tracked ${n} on Nexus Mods.`, '', undefined, named(done));
  }

  /** A mod page of the open game on Nexus Mods, in the browser. */
  openPage(modId: number | null) {
    const url = this.pageUrl(modId);
    if (url) void this.#host.call('open_link', { url });
  }

  /** A mod page's address; null: the game isn't on Nexus Mods, or the mod has no page. */
  pageUrl(modId: number | null) {
    const domain = this.#host.nexusDomain;
    return domain && modId !== null ? `https://www.nexusmods.com/${domain}/mods/${modId}` : null;
  }

  /** Mod pages' entries, wherever the mods show (#47, #87): open them or copy their addresses; track and endorse them
   *  while someone is signed in. Of several, those that aren't yet follow. */
  pageEntries(of: ModPageRef[]): MenuEntry[] {
    const pages = [...new Map(of.map((page) => [page.id, page])).values()];
    const urls = pages.flatMap(({ id }) => this.pageUrl(id) ?? []);
    if (!urls.length) return [];
    const { endorsed } = this;
    const untracked = pages.filter(({ id }) => !this.trackedIds.has(id));
    const unendorsed = pages.filter(({ id }) => !endorsed?.has(id));
    const several = pages.length > 1;
    const all = several ? ' All' : '';
    return [
      { label: several ? `Open ${pages.length} Pages` : 'Open Its Page', run: () => void this.#openPages(pages) },
      { label: several ? 'Copy Links' : 'Copy Link', run: () => void copyText(urls.join('\r\n')) },
      ...(this.tracked
        ? [
            untracked.length
              ? { label: `Track${all}`, run: () => void this.setTracked(untracked, true) }
              : { label: `Untrack${all}`, run: () => void this.setTracked(pages, false) },
          ]
        : []),
      ...(endorsed
        ? [
            unendorsed.length
              ? { label: `Endorse${all}`, run: () => void this.setEndorsed(unendorsed, true) }
              : { label: `Abstain from Endorsing${all}`, run: () => void this.setEndorsed(pages, false) },
          ]
        : []),
    ];
  }

  /** (so many tabs at once are asked about) */
  async #openPages(pages: ModPageRef[]) {
    const MANY = 10;
    const question = `Do you want to open ${pages.length} pages on Nexus Mods?`;
    if (pages.length > MANY && !(await confirm(question, 'Each opens in a tab of your browser.', '&Open Pages')))
      return;
    for (const { id } of pages) this.openPage(id);
  }

  /** The Nexus Mods submenu of whatever has a page there, in every menu; empty groups are left out. */
  nexusMenu = (...groups: MenuEntry[][]): MenuEntry => {
    const submenu = grouped(...groups);
    return { label: 'Nexus Mods', disabled: !submenu.length, run: () => {}, submenu };
  };

  /** A download's or tracked mod's Manage menu (also its right-click menu): install it (again), its updates, its Nexus
   *  page, its installed mod, its archive in File Explorer, and deleting it. */
  menu(d: Download, picked: Download[] = [d]): MenuEntry[] {
    if (picked.length > 1) return this.#menuOfSeveral(picked);
    const host = this.#host;
    const page = d.modId !== null && !!host.nexusDomain;
    const id = d.modId;
    const checked = leading(this.rowUpdates[d.key]);
    const mod = d.installed[0]?.name;
    const onNexus = id === null ? [] : this.pageEntries([{ id, version: d.installed[0]?.version ?? null }]);
    const waiting = this.waiting(d);
    const again = filesOf(d, this.#filesKnown(d)).filter((f) => f.state === 'installed' && f.archive);
    const only = d.archives.length === 1 ? d.archives[0] : null;
    const updates = checked ? host.updateEntries([{ name: checked.modName, updates: checked.updates }]) : [];
    return grouped(
      d.archives.length
        ? [
            ...(waiting.length
              ? [{ label: waiting.length > 1 ? 'Install...' : 'Install', run: () => void this.installWaiting(d) }]
              : []),
            ...again.map((f) => ({
              label: d.archives.length > 1 ? `Reinstall '${f.name}'` : 'Reinstall',
              run: () => void host.installing.install([this.archive(f.archive!.file)]),
            })),
            // (of several files, each has it in its own menu on the mod's page)
            ...(only
              ? [
                  {
                    label: CHOOSE_PLACES,
                    run: () => void host.installing.sortFiles({ archive: this.archive(only.file) }),
                  },
                ]
              : []),
          ]
        : !mod && id !== null
          ? [{ label: this.getLabel, disabled: !page, run: () => void this.getMod(id) }]
          : [],
      [
        // (its page is what Open, a double click and Enter show)
        ...(mod ? host.showEntries(mod).slice(-1) : []),
        ...(onNexus.length || updates.length ? [this.nexusMenu(onNexus, updates)] : []),
      ],
      d.archives.length
        ? [
            { label: 'Reveal in File Explorer', keybinding: 'Shift+Alt+R', run: () => this.#reveal([d]) },
            { label: 'Delete', keybinding: 'Del', run: () => void this.remove([d]) },
          ]
        : [],
    );
  }

  /** One archive's menu on its mod's page: Update or Install, its files, where it is, and deleting only it. */
  archiveMenu = (archive: DownloadArchive, first: MenuEntry): MenuEntry[] =>
    grouped(
      [
        first,
        {
          label: CHOOSE_PLACES,
          run: () => void this.#host.installing.sortFiles({ archive: this.archive(archive.file) }),
        },
      ],
      [
        { label: 'Reveal in File Explorer', run: () => this.#revealFiles([archive.file]) },
        { label: 'Delete', run: () => void this.#removeArchive(archive) },
      ],
    );

  #revealFiles = (files: string[]) =>
    void this.#host.call('reveal_downloads', { game: this.#host.current?.game.id, files });
  #reveal = (picked: Download[]) => this.#revealFiles(picked.flatMap((d) => d.archives.map((a) => a.file)));

  /** Deletes one archive, asked first; the mod installed from it stays. */
  async #removeArchive({ file, installed }: DownloadArchive) {
    const game = this.#host.current?.game.id;
    if (!game) return;
    const stays = installed.length ? 'The mod installed from it stays. ' : '';
    if (!(await confirm(`Are you sure you want to delete '${file}'?`, stays + fromBin(1), TO_BIN))) return;
    await this.#host.call('delete_download', { game, files: [file] });
    await this.changed(game);
  }

  /** The menu of several rows: what can be done to all of them at once. */
  #menuOfSeveral(picked: Download[]): MenuEntry[] {
    const archived = picked.filter((d) => d.archives.length);
    const waiting = archived.filter((d) => !d.installed.length);
    // (several rows are one action: of a mod with several files its main one)
    const paths = waiting.flatMap((d) => this.#paths(d));
    const checked = picked.flatMap((d) => this.rowUpdates[d.key] ?? []);
    const updates = checked.filter((u) => u.update.kind === 'available');
    const pages = this.pageEntries(
      picked.flatMap((d) => (d.modId === null ? [] : [{ id: d.modId, version: d.installed[0]?.version ?? null }])),
    );
    const choices = checked.length
      ? this.#host.updateEntries(checked.map((u) => ({ name: u.modName, updates: u.updates })))
      : [];
    return grouped(
      [
        ...(waiting.length ? [{ label: 'Install', run: () => void this.#host.installing.install(paths) }] : []),
        ...(updates.length ? [{ label: 'Update', run: () => void this.updateAll(updates) }] : []),
      ],
      pages.length || choices.length ? [this.nexusMenu(pages, choices)] : [],
      archived.length
        ? [
            {
              label: 'Reveal in File Explorer',
              keybinding: 'Shift+Alt+R',
              run: () => this.#reveal(archived),
            },
            { label: 'Delete', keybinding: 'Del', run: () => void this.remove(archived) },
          ]
        : [],
    );
  }

  /** The list's own keys: Del deletes the rows' archives, Shift+Alt+R shows them in File Explorer. Whether it was one. */
  key = (e: KeyboardEvent, _: Download, picked: Download[]): boolean => {
    const press = pressOf(e);
    if (press === 'delete') void this.remove(picked);
    else if (press === 'shift+alt+r') {
      if (picked.some((d) => d.archives.length)) this.#reveal(picked);
    } else return false;
    return true;
  };

  /** Deletes downloads' archives, asked once for all of them, as the Explorer asks; the mods installed from them stay. */
  async remove(downloads: Download[]) {
    const game = this.#host.current?.game.id;
    const gone = downloads.filter((d) => d.archives.length);
    if (!game || !gone.length) return;
    const nameOf = (d: Download) => (d.modId === null ? undefined : this.pages[d.modId])?.name ?? d.name;
    const files = gone.flatMap((d) => d.archives.map((a) => a.file));
    const where = [
      ...(files.length > gone.length
        ? gone.length === 1
          ? [`${nameLines(files, 'file')}\n\n`]
          : [`They have ${files.length} files.`]
        : []),
      ...(gone.some((d) => d.installed.length) ? ['The mods installed from them stay.'] : []),
      fromBin(files.length),
    ]
      .join(' ')
      .replace('\n ', '\n');
    const sure = await confirm(
      gone.length === 1
        ? `Are you sure you want to delete '${nameOf(gone[0])}'?`
        : `Are you sure you want to delete the following ${gone.length} downloads?`,
      gone.length === 1 ? where : `${nameLines(gone.map(nameOf), 'download')}\n\n${where}`,
      TO_BIN,
    );
    if (!sure) return;
    await this.#host.call('delete_download', { game, files });
    await this.changed(game);
  }

  /** Downloads a link's file into the game's downloads (the core's task `download:<game>:<file id>`: several run at
   *  once); the file's path (null when cancelled, paused, refused or already downloading: said already). `again`: all
   *  of what the file is wanted for, for Retry and Resume. `within`: a step of other work. */
  async downloadFile(
    game: Game,
    link: string,
    again: () => void,
    {
      within,
      name: given,
      profile,
      arriving,
    }: Pick<GetOptions, 'within' | 'name'> & Pick<About, 'profile' | 'arriving'> = {},
  ): Promise<string | null> {
    const host = this.#host;
    const [, modId, fileId] = /\/mods\/(\d+)\/files\/(\d+)/.exec(link) ?? [];
    const task = `download:${game.id}:${fileId}`;
    const name = this.#nameOf(game.id, Number(modId)) ?? given;
    const { operations } = host;
    if (operations.runs(task)) {
      host.notify('info', `${name ? `'${name}'` : 'That file'} is downloading already.`);
      return null;
    }
    const what = name ? `'${name}'` : 'a file';
    const cancel = (keep: boolean) => () => void host.call('cancel_task', { id: task, keep });
    const path = await operations.run(
      {
        id: task,
        title: `Downloading ${what}`,
        about: {
          game: game.id,
          name,
          doing: 'Downloading',
          modIds: [Number(modId)],
          fileIds: [Number(fileId)],
          profile,
          arriving,
        },
        failed: `Couldn't download ${what}`,
        again,
        cancel: cancel(false),
        pause: cancel(true),
        within,
      },
      (tell) => invoke<string | null>('download_nxm', { game: game.id, link, progress: bytesTold(tell) }),
    );
    if (path) void this.changed(game.id);
    return path ?? null;
  }

  /** The downloads an earlier run left unfinished, cut off or paused: paused ones again, with Resume and Cancel. */
  async showLeft(games: Game[]) {
    const host = this.#host;
    const left = await host.call<LeftDownload[]>('unfinished_downloads');
    for (const { game: id, domain, modId, fileId, name, have, size } of left ?? []) {
      const game = games.find((g) => g.id === id);
      if (!game) continue;
      const what = name ? `'${name}'` : 'a file';
      const task = `download:${id}:${fileId}`;
      const into = { game, target: { game: id, profile: game.profile }, domain };
      host.operations.left(
        {
          id: task,
          title: `Downloading ${what}`,
          about: { game: id, name: name ?? undefined, doing: 'Downloading', modIds: [modId], fileIds: [fileId] },
          failed: `Couldn't download ${what}`,
          again: () => void this.getFile(modId, fileId, { into, name: name ?? undefined }),
          cancel: () => void host.call('cancel_task', { id: task }),
        },
        size ? `${bytes(have)} of ${bytes(size)}` : bytes(have),
        size ? have / size : null,
        size ? [have, size] : undefined,
      );
    }
  }

  /** "Change Downloads Folder..." (the folder picker), or with `reset` back to the game's own Downloads\. */
  async chooseFolder(reset = false) {
    const game = this.#host.current?.game.id;
    if (!game) return;
    const command = reset ? 'reset_downloads_folder' : 'choose_downloads_folder';
    const view = await this.#host.call<DownloadsView>(command, { game });
    if (view) {
      this.learn(game, { view });
      await this.load();
    }
  }
}
