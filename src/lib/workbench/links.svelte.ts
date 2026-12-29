/*
 * Nexus Mods' links (#10, #46, core: nexus/download.rs, shell.rs) and "Install with Stroma" on archives (#36): what
 * Stroma was given (a Mod Manager Download link, a collection's link, an archive), and which program opens the links.
 * Moved out of Workbench.svelte in #66.
 */
import { picks } from '#lib/picks.svelte.ts';
import { invoke } from '@tauri-apps/api/core';
import { confirm } from '#lib/tauri.ts';
import type { Candidate, Game, NexusLinks } from '#lib/types.ts';
import type { Collections } from './collections.svelte';
import type { Target, Workbench } from './context';
import type { Downloads } from './downloads.svelte';
import type { Installing } from './installing.svelte';
import type { Operations } from './operations.svelte';
import type { SignInReason } from './nexusaccount.svelte';
import type { Restores } from './restores.svelte';

/** What the links need of the workbench besides the shared context. */
export interface LinksHost extends Workbench {
  readonly games: Game[];
  readonly downloads: Downloads;
  readonly installing: Installing;
  /** Asks for a sign-in where there is none; whether the download can go on. */
  signInFor(reason: SignInReason): Promise<boolean>;
  /** The mods of a Lite backup that wait for their files. */
  readonly restores: Pick<Restores, 'arrived'>;
  readonly collections: Collections;
  readonly operations: Operations;
  /** Launches a game as Home's Launch does. */
  launch(game: Game): Promise<void>;
  /** Adds the installed game with this Steam id; without one, asks which. */
  addGame(appId?: number): void;
  /** Takes back the notification with this message: it is no longer true. */
  takeBack(message: string): void;
  /** Whether the user said "Don't Show Again" to this notice. */
  isDismissed(notice: string): boolean;
  /** Switches Settings' Mod Manager Download Opens Stroma on (the user said yes already). */
  takeLinks(): void;
}

/** The offer to open the links, as the core and Settings' Dismissed Notices know it (placement.rs). */
const OFFER = 'nexus-links';
const OFFERED = 'Open Nexus Mods links with Stroma?';

/** The game a link is for, by its name on Nexus Mods. */
const domainOf = (link: string) => /^nxm:\/\/([^/?#]+)/i.exec(link)?.[1].toLowerCase() ?? '';

/** A link whose game isn't here yet: the game's name, if it is installed, and what was said about it. */
interface Waiting {
  link: string;
  name?: string;
  said: string;
}

export class Links {
  #host: LinksHost;

  constructor(host: LinksHost) {
    this.#host = host;
  }

  /** Downloads each link, installs each archive and launches each game (Steam starts it through Stroma) it was given (the core keeps them until taken: what was given
   *  at start waits for the window). Archives go into the game shown; with none shown, Stroma says to open one. */
  async takeGiven() {
    const host = this.#host;
    const given = await invoke<{ links: string[]; archives: string[]; games: string[] }>('take_given');
    if (given.archives.length) {
      if (host.current) await host.installing.install(given.archives);
      else host.notify('info', 'Open a game to install the archive into, then choose Install with Stroma again.');
    }
    for (const link of given.links) await this.download(link);
    for (const id of given.games) {
      const game = host.games.find((g) => g.id === id);
      if (game) await host.launch(game);
    }
  }

  // Which program opens Nexus Mods' links (#46): asked during setup, in Settings (Mod Manager Download Opens Stroma), at each
  // start and after connecting a Nexus account, until the user says Don't Show Again. Another program's links are only taken when the user says so.
  /** Whether Stroma may take the links: yes when nobody or Stroma has them, else as the user answers. */
  async mayTake(): Promise<boolean> {
    const links = await this.#host.call<NexusLinks>('nexus_links');
    if (!links?.other) return true;
    return confirm(
      `Open Nexus Mods links with Stroma instead of ${links.other}?`,
      `Mod Manager Download links open with ${links.other} now. Turning this off in Settings gives them back to it.`,
      'Use &Stroma',
    );
  }

  /** At the start, once there is a game with a page on Nexus Mods: another program may have taken the links since. */
  async offerAtStart() {
    if (this.#host.games.some((g) => g.nexusDomain)) await this.offer();
  }

  /** Offers to open Nexus Mods' links with Stroma, naming the program that has them. Another copy of Stroma keeps them. */
  async offer() {
    const host = this.#host;
    if (host.isDismissed(OFFER)) return;
    const links = await host.call<NexusLinks>('nexus_links');
    if (!links || links.ours || links.other?.toLowerCase() === 'stroma.exe') return;
    host.takeBack(OFFERED); // (made at the start already: only the newest stays)
    host.notify(
      'info',
      OFFERED,
      links.other
        ? `Mod Manager Download links open with ${links.other} now; Settings gives them back to it later.`
        : "Mod Manager Download on Nexus Mods then downloads into the game's downloads.",
      [
        { label: 'Use Stroma', run: () => host.takeLinks() },
        { label: "Don't Show Again", run: () => void host.call('dismiss_notice', { id: OFFER }) },
      ],
    );
  }

  /** Downloads the file a link names into the downloads of the game it is for (asked when several games are), with
   *  the progress in a notification, then offers to install it (one asked for in Stroma, or that a collection waits for, goes in at once). A collection's link (Nexus's "Download with Mod
   *  Manager" on a collection, #64) opens its page instead, in the game's profile. */
  async download(link: string) {
    const host = this.#host;
    const domain = domainOf(link);
    const modId = Number(/\/mods\/(\d+)/i.exec(link)?.[1]);
    const take = host.games.filter((g) => g.nexusDomain === domain);
    // (asked for in Stroma: it is known for which)
    const asked = take.filter((g) => host.downloads.awaited(g.id, modId));
    const found = asked.length ? asked : take;
    if (!found.length) return this.#wait(link, domain);
    const game =
      found.length === 1
        ? found[0]
        : await picks
            .one({
              title: 'Which game should the download go to?',
              rows: found.map((g) => ({ id: g.id, label: g.name, icon: 'layers', description: g.library })),
              accept: 'Download',
              arrives: true,
            })
            .then((id) => found.find((g) => g.id === id));
    if (!game) return;
    const collection = /^nxm:\/\/[^/]+\/collections\/([^/?#]+)/i.exec(link)?.[1];
    if (collection) return void host.collections.openLink(game, collection);
    const name = host.downloads.awaited(game.id, modId)?.name;
    if (!(await host.signInFor({ name, from: 'link' }))) return;
    await host.operations.loads.gather(() => this.#get(game, link, modId));
  }

  /** The links whose game isn't in Stroma yet (#125), until it is or Stroma closes. */
  #waiting = $state.raw<Waiting[]>([]);

  /** Their games' names, as far as they are installed here; the first start's card says that a download waits. */
  waitingFor = $derived([...new Set(this.#waiting.map((w) => w.name))]);

  /** Keeps a link until its game is added, and offers to add it. */
  async #wait(link: string, domain: string) {
    const host = this.#host;
    // (the same file clicked again has a new key: the newer one counts)
    const file = (of: string) => of.split('?')[0].toLowerCase();
    const game = (await host.call<Candidate[]>('game_candidates'))?.find((c) => c.nexusDomain === domain);
    const said = game
      ? `The download is for ${game.name}, which isn't in Stroma yet.`
      : `The download is for a game that isn't in Stroma yet ("${domain}" on Nexus Mods).`;
    this.#waiting = [...this.#waiting.filter((w) => file(w.link) !== file(link)), { link, name: game?.name, said }];
    host.notify(
      'info',
      said,
      'It starts once you add the game.',
      game
        ? { label: `Add ${game.name}`, run: () => host.addGame(game.appId) }
        : { label: 'Add a Game...', run: () => host.addGame() },
    );
  }

  /** The games in Stroma, or what is known of them, changed: the links that waited for one of them go on. */
  async gamesChanged() {
    const { games } = this.#host;
    const here = ({ link }: Waiting) => games.some((g) => g.nexusDomain === domainOf(link));
    const ready = this.#waiting.filter(here);
    if (!ready.length) return;
    this.#waiting = this.#waiting.filter((w) => !here(w));
    for (const { said } of ready) this.#host.takeBack(said);
    for (const { link } of ready) await this.download(link);
  }

  /** Downloads `game`'s file and goes on with it. */
  async #get(game: Game, link: string, modId: number) {
    const host = this.#host;
    const { loads } = host.operations;
    // (one asked for in Stroma is on its way into a list: it keeps its row there when it fails)
    const waits = host.downloads.awaited(game.id, modId);
    const profile = waits?.replace ? undefined : waits?.target.profile;
    const path = await host.downloads.downloadFile(game, link, () => void this.download(link), { profile });
    if (!path) return;
    // (one asked for in Stroma goes in at once, where it was meant for: dropped into a list, there; else a collection
    // that waits for the file comes first)
    const fileId = Number(/\/files\/(\d+)/i.exec(link)?.[1]);
    const awaited = host.downloads.awaited(game.id, modId, true);
    if (!awaited && (await host.restores.arrived(game, path))) return loads.arrived(game.id, path);
    if (!awaited?.place && fileId && (await host.collections.arrived(game, fileId, path)))
      return loads.arrived(game.id, path);
    if (awaited) {
      const { target, place, name } = awaited;
      const meant = awaited.fileId === undefined || awaited.fileId === fileId;
      const { replace, answers } = meant ? awaited : {};
      const options = { target, place, replace, answers: answers && { [path]: answers } };
      return void (await host.installing.install([path], { ...options, subject: { modId, fileId, name } }));
    }
    const here = host.current?.game.id === game.id;
    // (into the game it was downloaded for, whichever is open when Install is clicked)
    const target = { game: game.id, profile: (here ? host.current?.game.profile : undefined) ?? game.profile };
    const install = (paths: string[], target: Target) => void host.installing.install(paths, { target });
    loads.ready({ path, target, into: here ? undefined : game.name, install });
  }
}
