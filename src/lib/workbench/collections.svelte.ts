/*
 * The Collections area (#64): the game's Nexus Mods collections, one opened in an editor tab, which revision each
 * profile was installed from, and Install and Update. Moved out of Workbench.svelte in #66.
 */
import { picks } from '#lib/picks.svelte.ts';
import { invoke } from '@tauri-apps/api/core';
import { load, READING, type Loaded } from '#lib/loaded.ts';
import { collectionChanges, undoneBy, undoneText, type CollectionChanges } from '#lib/collections.ts';
import { copyText } from '#lib/dom.ts';
import { bytes, plural } from '#lib/format.ts';
import { log } from '#lib/log.ts';
import { choose } from '#lib/tauri.ts';
import type {
  AccountView,
  CollectionCard,
  CollectionDetails,
  CollectionMember,
  CollectionMemberState,
  CollectionPlan,
  DownloadsView,
  FomodAnswer,
  Game,
  GameView,
  InstalledCollection,
  MenuEntry,
  PickItem,
  QuickRequest,
  Tab,
} from '#lib/types.ts';
import type CollectionsView from '#lib/components/CollectionsView.svelte';
import { targetOf, type Target, type Workbench } from './context';
import type { Downloads, GetOptions, Place } from './downloads.svelte';
import type { Installed, InstallOptions } from './installing.svelte';
import type { Operations, Tell, Within } from './operations.svelte';
import type { SignInReason } from './nexusaccount.svelte';

/** What the Collections area needs of the workbench besides the shared context. */
export interface CollectionsHost extends Workbench {
  readonly games: Game[];
  readonly account: AccountView | null;
  readonly downloads: Downloads;
  /** Asks for a sign-in where there is none; whether the download can go on. */
  signInFor(reason: SignInReason): Promise<boolean>;
  openTab(tab: Tab): void;
  openProfile(game: string, profile: string): void;
  /** An edit of the target's list (its command, with the game and profile added); null when it failed. */
  edit(command: string, args: Record<string, unknown>, target: Target): Promise<GameView | null>;
  /** Makes a profile of the open game and opens it; its name, or null when it couldn't be made. */
  createProfile(name: string): Promise<string | null>;
  /** The target's list is locked (#147): only its own collection's next revision goes in. */
  isLocked(target: Target): boolean;
  /** Makes a copy of the target's profile, named in place. */
  duplicate(target: Target): void;
  readonly operations: Operations;
  installMods(files: string[], options: InstallOptions): Promise<Installed | null>;
  getFile(modId: number, fileId: number, options: GetOptions): Promise<Installed | null>;
  /** Says how many of a collection's mods (`of`: the run's id) are left to download from Nexus Mods; not `first`: only
   *  where that is still said. Null: none any more. */
  tellLeft(of: string, message: string | null, first: boolean): void;
  /** Reads the target's list again when it is the open one. */
  showAgain(target: Target): Promise<void>;
  cleanUpUnusedMods(outdated: Record<string, string>, target: Target): Promise<void>;
}

/** The tab's id for the collection `slug` of `game`. */
export const tabId = (game: string, slug: string) => `collection:${game}|${slug}`;

/** An opened collection's tab (`collection:<game>|<slug>`): the list's card at once, the details once read. */
interface OpenCollection {
  game: string;
  card: CollectionCard;
  details?: CollectionDetails | null;
  /** How the reading of the details stands. */
  read?: Loaded<unknown>;
}

/** A collection of a game's profile being installed. */
interface Run {
  into: Place;
  slug: string;
  name: string;
}

/** How many of the mods that couldn't be installed are named in the notification. */
const TOLD = 3;

const runId = (t: Target, slug: string) => `collection:${t.game}|${t.profile}|${slug}`;
const toDownload = (left: number, name: string) => `${plural(left, 'mod')} of ${name} to download from Nexus Mods.`;

/** Where earlier revisions' mods are kept: `game|slug|revision`. */
const oldKey = (game: string, slug: string, revision: number) => `${game}|${slug}|${revision}`;

export class Collections {
  /** The view, once shown (focus). */
  view = $state<CollectionsView>();
  tabs = $state<Record<string, OpenCollection>>({});
  /** What is searched in the view, by game (kept while another view shows). */
  searches = $state<Record<string, string>>({});
  /** The open game's records: which revision each profile was installed from. */
  installed = $state<InstalledCollection[]>([]);
  /** Earlier revisions' mods, read when a page needs them; null when Nexus couldn't say. */
  oldRevisions = $state<Record<string, CollectionMember[] | null>>({});
  /** The game the records are of (another's are dropped at once). */
  #installedGame = '';
  /** What each revision asks beyond its list, once read: by `game|slug`. */
  #plans = new Map<string, CollectionPlan>();
  /** The work on the profiles' records, one after the other. */
  #settling: Promise<void> = Promise.resolve();
  #host: CollectionsHost;

  constructor(host: CollectionsHost) {
    this.#host = host;
  }

  /** A game moved to another library: its collections' tabs are of its new id. */
  gameMoved(old: string, id: string) {
    this.tabs = Object.fromEntries(
      Object.entries(this.tabs).map(([tab, open]) =>
        open.game === old ? [tabId(id, open.card.slug), { ...open, game: id }] : [tab, open],
      ),
    );
  }

  /** Opens `card` (a collection of `game`) in a tab, reading its details the first time. */
  async open(game: string, card: CollectionCard) {
    const id = tabId(game, card.slug);
    this.tabs[id] ??= { game, card };
    this.#host.openTab({ id, label: card.name, icon: 'extensions' });
    await this.#read(id);
  }

  async #read(id: string) {
    const { game, card, details: known } = this.tabs[id];
    const downloads = this.#host.downloads;
    if (downloads.game !== game) void downloads.load(); // (each mod's state comes from the game's downloads)
    if (known !== undefined) return;
    this.tabs[id].read = READING;
    const read = await load(
      `collection ${card.slug}`,
      () => invoke<CollectionDetails | null>('collection', { game, slug: card.slug }),
      () => void this.#read(id),
    );
    const details = read.state === 'there' ? read.value : undefined;
    this.tabs[id] = { ...this.tabs[id], card: card.revision ? card : (details ?? card), details, read };
  }

  /** The tab of a collection that was open when Stroma was closed, from its id and the `name` it had: read when it first
   *  shows (`shown`). Null: no collection's, or its game is gone. */
  restored(id: string, games: { id: string }[], name?: string): Tab | null {
    const game = games.find((g) => id.startsWith(tabId(g.id, '')))?.id;
    if (game === undefined) return null;
    const slug = id.slice(tabId(game, '').length);
    // (its revision, never 0 on Nexus Mods, says that nothing more is known of it)
    const numbers = { endorsements: 0, downloads: 0, revision: 0, mods: 0, size: 0 };
    const card = { slug, name: name ?? slug, summary: '', author: '', picture: null, adult: false, ...numbers };
    this.tabs[id] = { game, card };
    return { id, label: card.name, icon: 'extensions' };
  }

  /** Tab `id` shows: one that came back with the start is read now, once its game is the one shown. */
  shown(id: string) {
    const open = this.tabs[id];
    if (open && !open.read && open.details === undefined && this.#host.current?.game.id === open.game)
      void this.#read(id);
  }

  /** Opens the collection `slug` of `game` known only by its slug: its details read first (again when `fresh`). */
  async openSlug(game: string, slug: string, fresh = false) {
    const known = this.tabs[tabId(game, slug)];
    if (known && !fresh) return this.open(game, known.card);
    const details = await this.#host.call<CollectionDetails | null>('collection', { game, slug });
    if (!details) return this.#host.notify('error', 'Nexus Mods has no such collection.');
    this.tabs[tabId(game, slug)] = { game, card: details, details };
    await this.open(game, details);
  }

  /** A collection's link: its page in the game's profile (Install works on the open game). */
  async openLink(game: Game, slug: string) {
    if (this.#host.current?.game.id !== game.id) this.#host.openProfile(game.id, game.profile);
    await this.openSlug(game.id, slug, true);
  }

  async loadInstalled() {
    const game = this.#host.current?.game.id;
    if (!game) return;
    if (game !== this.#installedGame) this.installed = [];
    this.#installedGame = game;
    this.installed = (await this.#host.call<InstalledCollection[]>('installed_collections', { game, ask: true })) ?? [];
  }

  /** The open profile's record of the collection `slug` of `game`; none for a copy, which is only based on it. */
  record(game: string, slug: string): InstalledCollection | undefined {
    const current = this.#host.current;
    if (current?.game.id !== game) return undefined;
    return this.installed.find((c) => c.slug === slug && c.profile === current.game.profile && !c.copyOf);
  }

  /** The mods of the revision the open profile has of the collection on `tab`'s page (null: not read, or none). */
  old(tab: OpenCollection | undefined): CollectionMember[] | null {
    const record = tab?.details && this.record(tab.game, tab.details.slug);
    if (record?.revision == null) return null;
    return this.oldRevisions[oldKey(tab!.game, record.slug, record.revision)] ?? null;
  }

  /** Reads the mods of the revision the open profile has, when the collection on `tab`'s page is newer. */
  async readOld(tab: OpenCollection | undefined) {
    const record = tab?.details && this.record(tab.game, tab.details.slug);
    if (!tab?.details || record?.revision == null || record.revision >= tab.details.revision) return;
    const key = oldKey(tab.game, record.slug, record.revision);
    if (key in this.oldRevisions) return;
    this.oldRevisions[key] = null;
    const args = { game: tab.game, slug: record.slug, revision: record.revision };
    this.oldRevisions[key] = (await this.#host.call<CollectionMember[] | null>('collection_revision', args)) ?? null;
  }

  /** An installed collection's Update in the view: its profile opened, then its latest revision's page. */
  async reviewUpdate(c: InstalledCollection) {
    const current = this.#host.current;
    if (!current) return;
    const game = current.game.id;
    if (c.profile !== current.game.profile) this.#host.openProfile(game, c.profile);
    await this.openSlug(game, c.slug, true);
  }

  /** Update: the latest revision applied to the open profile: the new and changed mods installed as Install does (new
   *  optional ones asked; a changed optional one taken when its old file was in use). An old file stays on until the
   *  new one is in, and the mods the revision has no more until all of it is ({@link settle}). */
  async update(game: string, details: CollectionDetails) {
    const into = this.#place(game);
    const record = this.record(game, details.slug);
    const old = record?.revision != null && this.oldRevisions[oldKey(game, details.slug, record.revision)];
    if (!into || !old) return;
    const changes = collectionChanges(old, details.members);
    const fresh = details.members.filter((m) => changes.added.has(m.fileId) || changes.changed.has(m.fileId));
    const wanted = fresh.filter((m) => {
      const was = changes.changed.get(m.fileId);
      return !m.optional || (was !== undefined && this.memberState(was).kind === 'installed');
    });
    const asked = await this.#askOptional(
      details.name,
      fresh.filter((m) => m.optional && changes.added.has(m.fileId)),
    );
    if (asked && (await this.#mayUndo(into.target, details, changes, wanted)))
      await this.#start(into, details, [...wanted, ...asked]);
  }

  /** Before an update undoes what the user changed in the list since (#147): asks, naming it. Unasked where it is as the
   *  collection made it. */
  async #mayUndo(
    target: Target,
    { slug, name, revision, members }: CollectionDetails,
    changes: CollectionChanges,
    wanted: CollectionMember[],
  ): Promise<boolean> {
    const host = this.#host;
    const downloads = await host.call<DownloadsView>('downloads', { game: target.game });
    const list = await host.call<GameView>('game_view', { ...target });
    if (!downloads || !list) return false; // (said already)
    const mods = new Map(downloads.downloads.map((d) => [d.modId, d.installed]));
    const places = new Map(list.entries.flatMap((e, i) => (e.enabled && !e.isSeparator ? [[e.name, i] as const] : [])));
    const byFile = new Map(members.map((m) => [m.fileId, m]));
    const undone = undoneBy(wanted, changes, (await this.#plan(target.game, slug))?.before ?? [], {
      modsOf: (modId) => mods.get(modId) ?? [],
      placeOf: (mod) => places.get(mod) ?? null,
      member: (fileId) => byFile.get(fileId),
    });
    const text = undoneText(undone);
    if (!text) return true;
    const chosen = await choose(
      `Update '${name}' to revision ${revision}? It undoes some of your changes to '${target.profile}'.`,
      `${text}\n\nA copy of the profile keeps the list as it is now.`,
      ['&Update', 'Make a &Copy...'],
      'warning',
    );
    if (chosen === 1) host.duplicate(target);
    return chosen === 0;
  }

  /** Continue: gets what a collection of the open profile still waits for. */
  async continue(game: string, slug: string) {
    const into = this.#place(game);
    const record = this.record(game, slug);
    if (!into || !record?.installing) return;
    const members = await this.#members(game, slug, record.installing.revision);
    if (members) await this.#fetch({ into, slug, name: record.name }, members);
  }

  /** Finish Without the Rest: the open profile takes the collection as it is, the mods still to come left out. */
  async finish(game: string, slug: string) {
    const target = targetOf(this.#host.current);
    if (target?.game === game) await this.settle(target, slug);
  }

  /** Where a collection's mod stands for the open game: by its file's id among the downloads' installed mods and
   *  archives (another file of its page installed: `other`). */
  memberState(m: CollectionMember, game = this.#host.current?.game.id): CollectionMemberState {
    // (another game's collection: the numbers of its mods are other mods here)
    if (game !== this.#host.current?.game.id) return { kind: 'missing' };
    const downloads = this.#host.downloads;
    const d = downloads.view?.downloads.find((x) => x.modId === m.modId);
    const installed = d?.installed.find((i) => i.fileId === m.fileId);
    if (installed) return { kind: 'installed', name: installed.name, version: installed.version };
    const archive = d?.archives.find((a) => a.fileId === m.fileId);
    if (archive) return { kind: 'downloaded', file: downloads.archive(archive.file) };
    return d?.installed.length ? { kind: 'other', name: d.installed[0].name } : { kind: 'missing' };
  }

  /** A row's button on a collection's Mods tab: its archive installed, or its file got (Premium: downloaded and
   *  installed; a free account: its file on Nexus Mods, whose Mod Manager Download brings it here), its installer
   *  given the choices of the collection `slug`. */
  async getMember(game: string, slug: string, m: CollectionMember) {
    const into = this.#place(game);
    if (!into) return;
    const state = this.memberState(m);
    // (before the collection's choices are read: they need the account too)
    if (state.kind !== 'downloaded' && !(await this.#host.signInFor({ name: m.name, from: 'page' }))) return;
    const answers = (await this.#plan(game, slug))?.answers[m.fileId];
    if (state.kind === 'downloaded')
      await this.#host.installMods([state.file], {
        answers: answers && { [state.file]: answers },
        target: into.target,
      });
    else await this.#host.getFile(m.modId, m.fileId, { answers, into, name: m.name });
  }

  /** Install: into a new profile named after the collection or the one in use (asked), then its optional mods
   *  asked in one list. The mods installed already are turned on, downloaded ones
   *  installed and the rest downloaded (Premium) or left to their row's button (a free account: Nexus asks for each
   *  file's page); each installer is given the collection's choices, and the list is put in the collection's order. */
  async install(game: string, details: CollectionDetails) {
    const { current } = this.#host;
    const into = this.#place(game);
    if (!current || !into) return;
    if (!(await this.#host.signInFor({ name: details.name, from: 'collection' }))) return;
    const plan = await this.#plan(game, details.slug);
    const names = new Set(current.profiles.map((p) => p.name.toLowerCase()));
    let name = details.name.replace(/[<>:"/\\|?*]/g, '').trim() || 'Collection';
    for (let n = 2; names.has(name.toLowerCase()); n++) name = `${details.name} (${n})`;
    const recommended = plan?.newProfile ?? true;
    const isLocked = this.#host.isLocked(into.target);
    const where = await picks.one({
      title: `Install ${details.name}`,
      detail: `${isLocked ? `The mod list of '${current.game.profile}' is locked, so they go into a profile of their own.` : 'Where should its mods go?'}${this.#byHand(details)}`,
      rows: [
        {
          id: 'new',
          label: `A new profile, '${name}'`,
          description: `${recommended ? 'Recommended. ' : ''}Your other profiles stay as they are.`,
        },
        ...(isLocked
          ? []
          : [
              {
                id: 'current',
                label: `The open profile, '${current.game.profile}'`,
                description: 'Beside the mods it has.',
              },
            ]),
      ],
      accept: details.members.some((m) => m.optional) ? 'Continue' : 'Install',
    });
    if (!where) return;
    const asked = await this.#askOptional(
      details.name,
      details.members.filter((m) => m.optional),
    );
    if (!asked) return;
    const lock = where === 'new';
    if (lock) {
      const made = await this.#host.createProfile(name);
      if (made === null) return;
      into.target = { game, profile: made };
    }
    await this.#start(into, details, [...details.members.filter((m) => !m.optional), ...asked], lock);
  }

  /** What a free account is in for, before a collection starts (#125): Nexus Mods has it confirm each file. */
  #byHand({ members }: CollectionDetails): string {
    if (this.#host.account?.account?.premium) return '';
    const left = (optional: boolean) =>
      members.filter((m) => m.optional === optional && !['installed', 'downloaded'].includes(this.memberState(m).kind));
    const [files, more] = [left(false).length, left(true).length];
    if (!files && !more) return '';
    const picked = more ? 'the optional ones you pick' : '';
    const what = files ? [plural(files, 'file'), picked].filter(Boolean).join(', and ') : `only ${picked}`;
    return ` With a free Nexus Mods account, you download them by hand, each on its own page: ${what}.`;
  }

  /** A collection's right-click menu in the Collections view: Open (`open`), what `more` adds, its page's links. */
  menu(game: string, slug: string, open: () => void, more: MenuEntry[] = []): MenuEntry[] {
    const domain = this.#host.games.find((g) => g.id === game)?.nexusDomain;
    const url = domain ? `https://www.nexusmods.com/games/${domain}/collections/${slug}` : null;
    return [
      { label: 'Open', run: open },
      ...more,
      'separator',
      { label: 'Open on Nexus Mods', disabled: !url, run: () => url && void this.#host.call('open_link', { url }) },
      { label: 'Copy Link', disabled: !url, run: () => url && void copyText(url) },
    ];
  }

  /** The game's open profile, kept while a collection is installed into it; null: another game is open. */
  #place(game: string): Place | null {
    const { current, games } = this.#host;
    const target = targetOf(current);
    const domain = games.find((g) => g.id === game)?.nexusDomain;
    return current && target?.game === game && domain ? { game: current.game, target, domain } : null;
  }

  /** The revision's choices and order (they need a signed-in account: without one, the list alone). */
  async #plan(game: string, slug: string): Promise<CollectionPlan | null> {
    const key = `${game}|${slug}`;
    const known = this.#plans.get(key);
    if (known || !this.#host.account?.account) return known ?? null;
    const plan = await this.#host.call<CollectionPlan | null>('collection_plan', { game, slug });
    if (plan) this.#plans.set(key, plan);
    return plan;
  }

  /** The mods of a collection's revision; null when Nexus couldn't say. */
  async #members(game: string, slug: string, revision: number): Promise<CollectionMember[] | null> {
    const key = oldKey(game, slug, revision);
    const details = this.tabs[tabId(game, slug)]?.details;
    if (details?.revision === revision) return details.members;
    this.oldRevisions[key] ??= await this.#host.call<CollectionMember[] | null>('collection_revision', {
      game,
      slug,
      revision,
    });
    return this.oldRevisions[key];
  }

  /** A collection's optional mods asked in one list, none ticked: those taken, or null when it was cancelled. */
  async #askOptional(collection: string, optional: CollectionMember[]): Promise<CollectionMember[] | null> {
    if (!optional.length) return [];
    const picked = await picks.many({
      title: `Optional Mods of ${collection}`,
      detail: 'Tick those you want as well. Its other mods are installed in any case.',
      rows: optional.map((m) => ({
        id: `${m.fileId}`,
        label: m.name,
        icon: 'package',
        description: m.author,
        aside: bytes(m.size),
      })),
      accept: (n) => (n ? `Install with ${plural(n, 'Optional Mod')}` : 'Install without Them'),
      none: true,
    });
    return picked && optional.filter((m) => picked.includes(`${m.fileId}`));
  }

  /** Install's and Update's work: keeps that the profile waits for `wanted`, then gets them. `lock`: the profile was made
   *  for it, and its list is locked once they are in. */
  async #start(into: Place, details: CollectionDetails, wanted: CollectionMember[], lock = false) {
    const { slug, name, revision } = details;
    const { target } = into;
    const records = await this.#records(target.game);
    const kept = await this.#record(target, {
      slug,
      name,
      revision: records?.find((r) => r.slug === slug && r.profile === target.profile)?.revision ?? null,
      installing: { revision, mods: wanted.length, waiting: wanted.map((m) => m.fileId), ...(lock && { lock }) },
    });
    if (!kept) return;
    await this.#showRecords(target.game);
    await this.#fetch({ into, slug, name }, details.members);
  }

  /** Gets the mods of `members` the profile waits for: downloaded ones installed, the rest downloaded and installed
   *  (Premium) or left to their row's button (a free account), each installer given the collection's choices: one
   *  running work, however many mods. They are turned on and put in order as they come ({@link settle}). */
  async #fetch({ into, slug, name }: Run, members: CollectionMember[]) {
    const host = this.#host;
    const { target } = into;
    if (host.operations.runs(runId(target, slug))) return;
    await this.settle(target); // (those installed already)
    const waiting = await this.#waiting(target, slug);
    const view = waiting.length ? await host.call<DownloadsView>('downloads', { game: target.game }) : null;
    if (!view) return;
    const answers = (await this.#plan(target.game, slug))?.answers ?? {};
    const archives = new Map(view.downloads.flatMap((d) => d.archives.map((a) => [a.fileId, a.file])));
    const wanted = members.filter((x) => waiting.includes(x.fileId));
    const here = wanted.filter((m) => archives.has(m.fileId));
    // (not now: what is downloaded still goes in)
    if (here.length < wanted.length) await host.signInFor({ name, from: 'collection' });
    const premium = !!host.account?.account?.premium;
    const missing = premium ? wanted.filter((m) => !archives.has(m.fileId)) : [];
    const steps = [...here, ...missing];
    const id = runId(target, slug);
    /** Why a mod isn't in, by its name. */
    const reasons = new Map<string, string>();
    let stopped = false;
    const run = async (tell: Tell) => {
      /** Shows the step that is `share` (0 to 1) of the way through `count` steps from `first` on. */
      const show = (first: number, count: number, share: number) => {
        const at = first + Math.min(Math.floor(share * count), count - 1);
        tell(`${steps[at].name} (${at + 1} of ${steps.length})`, (first + share * count) / steps.length);
      };
      const within = (first: number, count = 1): Within => ({ id, tell: (_, p) => show(first, count, p ?? 0) });
      const failed = (done: Installed | null, of: (file: string) => string) => {
        for (const f of done?.failed ?? []) reasons.set(of(f.file), f.reason);
      };
      if (here.length) {
        show(0, here.length, 0);
        const path = (m: CollectionMember) => `${view.folder}\\${archives.get(m.fileId)}`;
        const given = here.flatMap((m) => (answers[m.fileId] ? [[path(m), answers[m.fileId]]] : []));
        const options = { answers: Object.fromEntries(given), target, within: within(0, here.length) };
        const done = await host.installMods(here.map(path), options);
        failed(done, (file) => here.find((m) => path(m) === file)?.name ?? file);
      }
      for (const [i, m] of missing.entries()) {
        if (host.operations.stopped(id)) break;
        const first = here.length + i;
        show(first, 1, 0);
        try {
          const options = { answers: answers[m.fileId], into, name: m.name, within: within(first) };
          failed(await host.getFile(m.modId, m.fileId, options), () => m.name);
        } catch (e) {
          reasons.set(m.name, String(e)); // (the others go on)
        }
      }
      stopped = host.operations.stopped(id);
      return true;
    };
    const again = () => void this.#fetch({ into, slug, name }, members);
    if (steps.length) {
      const failed = `Couldn't install ${name}`;
      const done = await host.operations.run({ id, title: `Installing ${name}`, failed, again, cancel: () => {} }, run);
      // (stopped: its page has Continue)
      if (!done || stopped) return;
    }
    const rest = await this.#waiting(target, slug);
    const left = rest.length;
    if (!left) return;
    if (premium) {
      const names = wanted.filter((m) => rest.includes(m.fileId)).map((m) => m.name);
      const told = names.slice(0, TOLD).map((n) => (reasons.has(n) ? `${n}: ${reasons.get(n)}` : `${n}.`));
      if (names.length > TOLD) told.push(`And ${names.length - TOLD} more.`);
      host.notify('warning', `${plural(left, 'mod')} of ${name} couldn't be installed. ${told.join(' ')}`, '', [
        { label: 'Retry', run: again },
      ]);
    } else host.tellLeft(id, toDownload(left, name), true);
  }

  /** A file that came from Nexus Mods (a link's, `path`): installed into the profile whose collection waits for it.
   *  False: none does. */
  async arrived(game: Game, fileId: number, path: string): Promise<boolean> {
    const records = (await this.#records(game.id)) ?? [];
    const waits = records.filter((r) => r.installing?.waiting.includes(fileId));
    if (!waits.length) return false;
    const { current } = this.#host;
    const open = current?.game.id === game.id ? current.game.profile : game.profile;
    const first = waits.find((r) => r.profile === open) ?? waits[0];
    const answers = (await this.#plan(game.id, first.slug))?.answers[fileId];
    await this.#host.installMods([path], {
      answers: answers && { [path]: answers },
      target: { game: game.id, profile: first.profile },
    });
    for (const r of waits) if (r !== first) await this.settle({ game: game.id, profile: r.profile });
    return true;
  }

  /** Brings the collections being installed into the profile up to date with the mods that are in: those just come
   *  turned on and put in the collection's order, the older file each replaces turned off. With the last one in, the
   *  mods the revision has no more go off too, the revision is recorded and the clean-up offered. `finish`: the
   *  collection that is to end without the rest. */
  settle(target: Target, finish?: string): Promise<void> {
    this.#settling = this.#settling
      .then(() => this.#settle(target, finish))
      .catch((e) => log.error(`collections: ${String(e)}`));
    return this.#settling;
  }

  async #settle(target: Target, finish?: string) {
    const records = (await this.#records(target.game)) ?? [];
    const mine = records.filter((r) => r.profile === target.profile && r.installing);
    if (!mine.length) return;
    const view = await this.#host.call<DownloadsView>('downloads', { game: target.game });
    if (!view) return;
    const names = new Map(view.downloads.flatMap((d) => d.installed.map((i) => [i.fileId, i.name])));
    for (const record of mine) {
      await this.#settleOne(target, record, names, record.slug === finish);
      const left = (await this.#waiting(target, record.slug)).length;
      this.#host.tellLeft(runId(target, record.slug), left ? toDownload(left, record.name) : null, false);
    }
    await this.#showRecords(target.game);
  }

  async #settleOne(target: Target, record: InstalledCollection, names: Map<number | null, string>, finish: boolean) {
    const host = this.#host;
    const { slug, name, installing } = record;
    if (!installing) return;
    const came = new Set(installing.waiting.filter((id) => names.has(id)));
    const waiting = installing.waiting.filter((id) => !came.has(id));
    const done = finish || !waiting.length;
    if (!came.size && !done) return;
    const named = (ids: Iterable<number>) => [...ids].flatMap((id) => names.get(id) ?? []);
    // (what the revision changes is needed to turn the old files off: unknown now, the next try does all of it)
    let [replaced, removed]: [string[], string[]] = [[], []];
    let instead: string[][] = [];
    if (record.revision !== null) {
      const old = await this.#members(target.game, slug, record.revision);
      const members = await this.#members(target.game, slug, installing.revision);
      if (!old || !members) return;
      const changes = collectionChanges(old, members);
      const now = [...changes.changed].filter(([id]) => (done ? names.has(id) && !waiting.includes(id) : came.has(id)));
      replaced = named(now.map(([, was]) => was.fileId));
      // (a new version that another profile had already gets the old one's place)
      instead = now.flatMap(([id, was]) => (came.has(id) && names.has(was.fileId) ? [named([was.fileId, id])] : []));
      removed = done ? named(changes.removed.map((m) => m.fileId)) : [];
    }
    const on = named(came);
    const turned = { names: on, enabled: true, ...(instead.length && { instead }) };
    if (on.length && !(await host.edit('settle_mods', turned, target))) return;
    const off = [...replaced, ...removed];
    if (off.length && !(await host.edit('settle_mods', { names: off, enabled: false }, target))) return;
    const before = (await this.#plan(target.game, slug))?.before ?? [];
    const pairs = before
      .filter(([a, b]) => (came.has(a) || came.has(b)) && names.has(a) && names.has(b))
      .map(([a, b]) => named([a, b]));
    // (an order that can't be made is told; the mods are in all the same)
    if (pairs.length) await host.edit('put_mods_before', { pairs }, target);
    const revision = done ? installing.revision : record.revision;
    // (one that ends without some of its mods isn't as it was made)
    const lock = done && !waiting.length && !!installing.lock;
    const next = done ? null : { ...installing, waiting };
    const kept = await this.#record(target, { slug, name, revision, installing: next }, lock);
    if (!kept || !done) return;
    if (lock) await host.showAgain(target);
    if (!waiting.length) host.notify('info', `All of ${name} is installed.`);
    const why = `Outdated: ${name} revision ${revision} no longer uses it`;
    // (not waited for: it asks)
    if (off.length) void host.cleanUpUnusedMods(Object.fromEntries(off.map((n) => [n, why])), target);
  }

  /** The records of the game's profiles, without asking Nexus Mods for newer revisions. */
  #records(game: string) {
    return this.#host.call<InstalledCollection[]>('installed_collections', { game, ask: false });
  }

  async #waiting(target: Target, slug: string): Promise<number[]> {
    const records = (await this.#records(target.game)) ?? [];
    return records.find((r) => r.slug === slug && r.profile === target.profile)?.installing?.waiting ?? [];
  }

  #record(
    { game, profile }: Target,
    record: Pick<InstalledCollection, 'slug' | 'name' | 'revision' | 'installing'>,
    lock = false,
  ): Promise<boolean | null> {
    return this.#host.call<boolean>('record_collection', { game, profile, ...record, lock });
  }

  /** The view's and the page's records after a change (the latest revisions as they were read). */
  async #showRecords(game: string) {
    const records = await this.#records(game);
    if (!records || this.#host.current?.game.id !== game) return;
    const latest = new Map(this.#installedGame === game ? this.installed.map((r) => [r.slug, r.latest]) : []);
    this.#installedGame = game;
    this.installed = records.map((r) => ({ ...r, latest: latest.get(r.slug) ?? null }));
  }
}
