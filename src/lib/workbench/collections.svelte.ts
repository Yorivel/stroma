/*
 * The Collections area (#64): the game's Nexus Mods collections, one opened in an editor tab, which revision each
 * profile was installed from, and Install and Update. Moved out of Workbench.svelte in #66.
 */
import { collectionChanges } from '#lib/collections.ts';
import { copyText } from '#lib/dom.ts';
import { bytes, plural } from '#lib/format.ts';
import type {
  AccountView,
  CollectionCard,
  CollectionDetails,
  CollectionMember,
  CollectionMemberState,
  CollectionPlan,
  FomodAnswer,
  Game,
  InstalledCollection,
  MenuEntry,
  PickItem,
  QuickRequest,
  Tab,
} from '#lib/types.ts';
import type CollectionsView from '#lib/components/CollectionsView.svelte';
import type { Workbench } from './context';
import type { Downloads } from './downloads.svelte';

/** What the Collections area needs of the workbench besides the shared context. */
export interface CollectionsHost extends Workbench {
  readonly games: Game[];
  readonly account: AccountView | null;
  readonly downloads: Downloads;
  openTab(tab: Tab, preview?: boolean): void;
  openProfile(game: string, profile: string): void;
  /** An edit of the open profile's list (its command, with the game and profile added). */
  edit(command: string, args: Record<string, unknown>): Promise<unknown>;
  createProfile(name: string): Promise<void>;
  installMods(files?: string[], replace?: string, answers?: Record<string, FomodAnswer[]>): Promise<void>;
  getFile(modId: number, fileId?: number, replace?: string, answers?: FomodAnswer[]): Promise<void>;
  cleanUpUnusedMods(outdated?: Record<string, string>): Promise<void>;
}

/** An opened collection's tab (`collection:<game>|<slug>`): the list's card at once, the details once read. */
interface OpenCollection {
  game: string;
  card: CollectionCard;
  details?: CollectionDetails | null;
}

/** Where earlier revisions' mods are kept: `game|slug|revision`. */
const oldKey = (game: string, slug: string, revision: number) => `${game}|${slug}|${revision}`;

export class Collections {
  /** The view, once shown (focus). */
  view = $state<CollectionsView>();
  tabs = $state<Record<string, OpenCollection>>({});
  /** The open game's records: which revision each profile was installed from. */
  installed = $state<InstalledCollection[]>([]);
  /** Earlier revisions' mods, read when a page needs them; null when Nexus couldn't say. */
  oldRevisions = $state<Record<string, CollectionMember[] | null>>({});
  /** The game the records are of (another's are dropped at once). */
  #installedGame = '';
  #host: CollectionsHost;

  constructor(host: CollectionsHost) {
    this.#host = host;
  }

  /** Opens `card` (a collection of `game`) in a preview tab, reading its details the first time. */
  async open(game: string, card: CollectionCard) {
    const id = `collection:${game}|${card.slug}`;
    this.tabs[id] ??= { game, card };
    this.#host.openTab({ id, label: card.name, icon: 'extensions' }, true);
    const downloads = this.#host.downloads;
    if (downloads.game !== game) void downloads.load(); // (each mod's state comes from the game's downloads)
    if (this.tabs[id].details !== undefined) return;
    const details = await this.#host.call<CollectionDetails | null>('collection', { game, slug: card.slug });
    this.tabs[id] = { ...this.tabs[id], details };
  }

  /** Opens the collection `slug` of `game` known only by its slug: its details read first (again when `fresh`). */
  async openSlug(game: string, slug: string, fresh = false) {
    const known = this.tabs[`collection:${game}|${slug}`];
    if (known && !fresh) return this.open(game, known.card);
    const details = await this.#host.call<CollectionDetails | null>('collection', { game, slug });
    if (!details) return this.#host.notify('error', 'Nexus Mods has no such collection.');
    this.tabs[`collection:${game}|${slug}`] = { game, card: details, details };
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
    this.installed = (await this.#host.call<InstalledCollection[]>('installed_collections', { game })) ?? [];
  }

  /** The open profile's record of the collection `slug` of `game`. */
  record(game: string, slug: string): InstalledCollection | undefined {
    const current = this.#host.current;
    if (current?.game.id !== game) return undefined;
    return this.installed.find((c) => c.slug === slug && c.profile === current.game.profile);
  }

  /** The mods of the revision the open profile has of the collection on `tab`'s page (null: not read, or none). */
  old(tab: OpenCollection | undefined): CollectionMember[] | null {
    const record = tab?.details && this.record(tab.game, tab.details.slug);
    return (record && this.oldRevisions[oldKey(tab.game, record.slug, record.revision)]) ?? null;
  }

  /** Reads the mods of the revision the open profile has, when the collection on `tab`'s page is newer. */
  async readOld(tab: OpenCollection | undefined) {
    const record = tab?.details && this.record(tab.game, tab.details.slug);
    if (!tab?.details || !record || record.revision >= tab.details.revision) return;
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

  /** Update: the latest revision applied to the open profile. Its mods gone and the files it replaces are turned
   *  off, then the new and changed ones installed as Install does (new optional ones asked; a changed optional one
   *  taken when its old file was in use). */
  async update(game: string, details: CollectionDetails) {
    const record = this.record(game, details.slug);
    const old = record && this.oldRevisions[oldKey(game, details.slug, record.revision)];
    if (!this.#host.current || !record || !old) return;
    const changes = collectionChanges(old, details.members);
    const fresh = details.members.filter((m) => changes.added.has(m.fileId) || changes.changed.has(m.fileId));
    const wanted = fresh.filter((m) => {
      const was = changes.changed.get(m.fileId);
      return !m.optional || (was !== undefined && this.#installedName(was).length > 0);
    });
    const asked = await this.#askOptional(
      details.name,
      fresh.filter((m) => m.optional && changes.added.has(m.fileId)),
    );
    if (!asked) return;
    const off = [...changes.removed, ...changes.changed.values()].flatMap((m) => this.#installedName(m));
    if (off.length) await this.#host.edit('set_mod_enabled', { names: off, enabled: false });
    await this.#installMembers(game, details, [...wanted, ...asked]);
    const why = `Outdated: ${details.name} revision ${details.revision} no longer uses it`;
    await this.#host.cleanUpUnusedMods(Object.fromEntries(off.map((n) => [n, why])));
  }

  /** Where a collection's mod stands for the open game: by its file's id among the downloads' installed mods and
   *  archives (another file of its page installed: `other`). */
  memberState(m: CollectionMember): CollectionMemberState {
    const downloads = this.#host.downloads;
    const d = downloads.view?.downloads.find((x) => x.modId === m.modId);
    const installed = d?.installed.find((i) => i.fileId === m.fileId);
    if (installed) return { kind: 'installed', name: installed.name, version: installed.version };
    const archive = d?.archives.find((a) => a.fileId === m.fileId);
    if (archive) return { kind: 'downloaded', file: downloads.archive(archive.file) };
    return d?.installed.length ? { kind: 'other', name: d.installed[0].name } : { kind: 'missing' };
  }

  /** A row's button on a collection's Mods tab: its archive installed, or its file got (Premium: downloaded and
   *  installed; a free account: its file on Nexus Mods, whose Mod Manager Download brings it here). */
  getMember(m: CollectionMember) {
    const state = this.memberState(m);
    if (state.kind === 'downloaded') void this.#host.installMods([state.file]);
    else void this.#host.getFile(m.modId, m.fileId);
  }

  /** Install: into a new profile named after the collection or the one in use (asked), then its optional mods
   *  asked one by one (as a FOMOD installer's steps). The mods installed already are turned on, downloaded ones
   *  installed and the rest downloaded (Premium) or left to their row's button (a free account: Nexus asks for each
   *  file's page); each installer is given the collection's choices, and the list is put in the collection's order. */
  async install(game: string, details: CollectionDetails) {
    const current = this.#host.current;
    if (current?.game.id !== game) return;
    const plan = await this.#plan(game, details.slug);
    const names = new Set(current.profiles.map((p) => p.name.toLowerCase()));
    let name = details.name.replace(/[<>:"/\\|?*]/g, '').trim() || 'Collection';
    for (let n = 2; names.has(name.toLowerCase()); n++) name = `${details.name} (${n})`;
    const recommended = plan?.newProfile ?? true;
    const where = await this.#pick({
      title: `Install ${details.name}`,
      placeholder: 'Where should its mods go?',
      items: [
        { id: 'new', label: `New Profile: ${name}`, icon: 'add', description: recommended ? 'Recommended' : undefined },
        { id: 'current', label: `Current Profile: ${current.game.profile}`, icon: 'layers' },
      ],
    });
    if (!where) return;
    const asked = await this.#askOptional(
      details.name,
      details.members.filter((m) => m.optional),
    );
    if (!asked) return;
    if (where.id === 'new') await this.#host.createProfile(name);
    await this.#installMembers(game, details, [...details.members.filter((m) => !m.optional), ...asked], plan);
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

  /** The revision's choices and order (they need a signed-in account: without one, the list alone). */
  async #plan(game: string, slug: string): Promise<CollectionPlan | null> {
    return this.#host.account?.account
      ? await this.#host.call<CollectionPlan | null>('collection_plan', { game, slug })
      : null;
  }

  #installedName(m: CollectionMember): string[] {
    const s = this.memberState(m);
    return s.kind === 'installed' ? [s.name] : [];
  }

  /** The quick pick as a question: the item picked, or null when it was cancelled. */
  #pick(request: Omit<QuickRequest, 'onpick' | 'oncancel'>): Promise<PickItem | null> {
    return new Promise((resolve) => this.#host.ask({ ...request, onpick: resolve, oncancel: () => resolve(null) }));
  }

  /** A collection's optional mods asked one by one (as a FOMOD installer's steps): those taken, or null when it was
   *  cancelled. */
  async #askOptional(collection: string, optional: CollectionMember[]): Promise<CollectionMember[] | null> {
    const taken: CollectionMember[] = [];
    for (const [i, m] of optional.entries()) {
      const take = await this.#pick({
        title: `${collection}: Optional Mod ${i + 1} of ${optional.length}`,
        placeholder: m.name,
        items: [
          { id: 'yes', label: `Install ${m.name}`, icon: 'check', description: `${m.author} · ${bytes(m.size)}` },
          { id: 'no', label: 'Skip It', icon: 'close' },
        ],
      });
      if (!take) return null;
      if (take.id === 'yes') taken.push(m);
    }
    return taken;
  }

  /** Install's and Update's work in the open profile: `wanted` installed (downloaded ones installed, the rest got),
   *  each installer given the collection's choices, all of them turned on and put in its order, and the revision
   *  recorded. `plan` is read when not given. */
  async #installMembers(
    game: string,
    details: CollectionDetails,
    wanted: CollectionMember[],
    plan?: CollectionPlan | null,
  ) {
    const host = this.#host;
    if (host.current?.game.id !== game) return;
    const profile = host.current.game.profile;
    if (plan === undefined) plan = await this.#plan(game, details.slug);
    const answersOf = (m: CollectionMember) => plan?.answers[m.fileId];
    const states = wanted.map((m) => [m, this.memberState(m)] as const);
    const downloaded = states.flatMap(([m, s]) => (s.kind === 'downloaded' ? [[m, s.file] as const] : []));
    if (downloaded.length) {
      const given = Object.fromEntries(
        downloaded.flatMap(([m, file]) => (answersOf(m) ? [[file, answersOf(m)!]] : [])),
      );
      await host.installMods(
        downloaded.map(([, file]) => file),
        undefined,
        given,
      );
    }
    const missing = states.filter(([, s]) => s.kind === 'missing' || s.kind === 'other').map(([m]) => m);
    if (host.account?.account?.premium) {
      for (const m of missing) await host.getFile(m.modId, m.fileId, undefined, answersOf(m));
    } else if (missing.length) {
      host.notify(
        'info',
        `${plural(missing.length, 'mod')} of ${details.name} to download from Nexus Mods`,
        "Nexus Mods asks free accounts to download each file from its page: the collection's Mods tab has a " +
          'Download button for each, and Mod Manager Download installs it here.',
      );
    }
    await host.downloads.load();
    const on = wanted.flatMap((m) => this.#installedName(m));
    if (on.length) await host.edit('set_mod_enabled', { names: on, enabled: true });
    if (plan?.before.length) {
      const nameOf = (fileId: number) => {
        const m = details.members.find((x) => x.fileId === fileId);
        return m ? (this.#installedName(m)[0] ?? null) : null;
      };
      const pairs = plan.before.flatMap(([a, b]) => {
        const [first, second] = [nameOf(a), nameOf(b)];
        return first && second ? [[first, second]] : [];
      });
      if (pairs.length) await host.edit('put_mods_before', { pairs });
    }
    const record = { game, profile, slug: details.slug, name: details.name, revision: details.revision };
    await host.call('record_collection', record);
    await this.loadInstalled();
  }
}
