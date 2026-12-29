import { describe, expect, it, vi } from 'vitest';

const core = vi.hoisted(() => ({
  given: { links: [] as string[], archives: [] as string[], games: [] as string[] },
  sure: true,
}));
vi.mock('@tauri-apps/api/core', () => ({ invoke: async () => core.given }));
vi.mock('#lib/tauri.ts', () => ({ confirm: async () => core.sure }));

import { Links, type LinksHost } from './links.svelte';
import type { Collections } from './collections.svelte';
import type { Downloads } from './downloads.svelte';
import type { Installing } from './installing.svelte';
import type { Ready } from './loads';
import type { Operations } from './operations.svelte';
import { picks } from '#lib/picks.svelte.ts';
import type { Candidate, Game, GameView, NexusLinks } from '#lib/types.ts';

const game = (id: string, nexusDomain: string) => ({ id, name: id, nexusDomain, library: 'lib' }) as Game;

/** Alba (open) and Brin both on Nexus's "alba"; Cyra on "cyra". `pick` answers the game question. */
function host(
  log: string[] = [],
  options: {
    open?: boolean;
    pick?: string | null;
    links?: NexusLinks;
    candidates?: Candidate[];
    awaited?: Record<string, object>;
    signedIn?: boolean;
    dismissed?: string[];
    none?: boolean;
  } = {},
) {
  vi.spyOn(picks, 'ask').mockImplementation(async ({ rows }) => {
    log.push(`asked: ${rows.map((r) => r.id).join(',')}`);
    return options.pick === null ? null : [options.pick ?? 'Alba'];
  });
  const h: LinksHost = {
    call: async <T>(command: string) =>
      ((command === 'game_candidates' ? options.candidates : options.links) ?? null) as T,
    ask: () => {},
    notify: (severity, message, _suggestion, action) =>
      void log.push(`${severity}: ${message}${action ? ` [${[action].flat().map((a) => a.label)}]` : ''}`),
    current: options.open === false ? null : ({ game: { id: 'Alba' } } as unknown as GameView),
    games: options.none ? [] : [game('Alba', 'alba'), game('Brin', 'alba'), game('Cyra', 'cyra')],
    downloads: {
      awaited: (of: string, modId: number) => options.awaited?.[`${of} ${modId}`],
      downloadFile: async (g: Game, link: string) => (log.push(`download ${link} for ${g.id}`), 'D:\\dl\\got.zip'),
    } as unknown as Downloads,
    operations: {
      loads: {
        gather: (work: () => Promise<unknown>) => work(),
        arrived: () => {},
        ready: ({ path, target, into }: Ready) =>
          void log.push(`ready: ${path} for ${into ?? 'the open game'} (${target.game})`),
      },
    } as unknown as Operations,
    installing: {
      install: async (files: string[], options?: { target?: { game: string }; replace?: string }) =>
        void log.push(
          `install ${files}${options?.target ? ` into ${options.target.game}` : ''}${options?.replace ? ` over ${options.replace}` : ''}`,
        ),
    } as unknown as Installing,
    restores: { arrived: async () => false },
    collections: {
      arrived: async (_game: Game, fileId: number) => fileId === 77 && !!log.push('a collection takes 77'),
      openLink: async (g: Game, slug: string) => void log.push(`collection ${slug} of ${g.id}`),
    } as unknown as Collections,
    signInFor: async () => options.signedIn ?? true,
    launch: async (g) => void log.push(`launch ${g.id}`),
    takeBack: () => {},
    addGame: (appId) => void log.push(`add ${appId ?? 'which?'}`),
    isDismissed: (notice) => !!options.dismissed?.includes(notice),
    takeLinks: () => void log.push('take links'),
  };
  return h;
}

describe('Links', () => {
  it('launches a game Steam starts through Stroma, one it knows', async () => {
    const log: string[] = [];
    core.given = { links: [], archives: [], games: ['Cyra', 'gone'] };
    await new Links(host(log, { open: false })).takeGiven();
    expect(log).toEqual(['launch Cyra']);
    core.given = { links: [], archives: [], games: [] };
  });

  it('downloads nothing without a sign-in', async () => {
    const log: string[] = [];
    await new Links(host(log, { signedIn: false })).download('nxm://cyra/mods/1/files/2?key=x');
    expect(log).toEqual([]);
  });

  it("downloads a link's file into the game it is for, asking which when several are, and offers to install it", async () => {
    const log: string[] = [];
    await new Links(host(log)).download('nxm://cyra/mods/1/files/2?key=x');
    await new Links(host(log, { pick: 'Brin' })).download('nxm://alba/mods/1/files/2');
    expect(log).toEqual([
      'download nxm://cyra/mods/1/files/2?key=x for Cyra',
      'ready: D:\\dl\\got.zip for Cyra (Cyra)',
      'asked: Alba,Brin',
      'download nxm://alba/mods/1/files/2 for Brin',
      'ready: D:\\dl\\got.zip for Brin (Brin)',
    ]);
    const here: string[] = [];
    await new Links(host(here, { pick: 'Alba' })).download('nxm://alba/mods/1/files/2');
    expect(here.at(-1)).toBe('ready: D:\\dl\\got.zip for the open game (Alba)');
    const waited: string[] = [];
    await new Links(host(waited)).download('nxm://cyra/mods/1/files/77?key=x');
    expect(waited.at(-1)).toBe('a collection takes 77'); // (nothing to click)
    // (Install clicked later goes into the game the file is for, whichever is open by then)
    const later: string[] = [];
    const h = host(later);
    let install = () => {};
    h.operations.loads.ready = (r) => void (install = () => r.install([r.path], r.target));
    await new Links(h).download('nxm://cyra/mods/1/files/2');
    install();
    expect(later.at(-1)).toBe('install D:\\dl\\got.zip into Cyra');
  });

  it('installs what was dropped into a mod list before its file was there', async () => {
    const log: string[] = [];
    const target = { game: 'Cyra', profile: 'Hard' };
    const awaited = { 'Cyra 9': { name: 'Nine', target, place: { above: null, group: 'X' } } };
    await new Links(host(log, { awaited })).download('nxm://cyra/mods/9/files/77?key=x');
    expect(log.at(-1)).toBe('install D:\\dl\\got.zip into Cyra'); // (where it was dropped, before a collection's turn)
  });

  it('installs what was asked for in Stroma, into the game it was asked for', async () => {
    const got = async (file: number, waits: object) => {
      const log: string[] = [];
      const awaited = { 'Brin 9': { name: 'Nine', target: { game: 'Brin', profile: 'Hard' }, ...waits } };
      await new Links(host(log, { awaited })).download(`nxm://alba/mods/9/files/${file}`);
      return log.slice(1); // (no question for which of the two games)
    };
    expect(await got(2, {})).toEqual(['install D:\\dl\\got.zip into Brin']);
    expect(await got(2, { fileId: 2, replace: 'Old' })).toEqual(['install D:\\dl\\got.zip into Brin over Old']);
    // (another file taken on the page: it isn't the update, and replaces nothing unasked)
    expect(await got(3, { fileId: 2, replace: 'Old' })).toEqual(['install D:\\dl\\got.zip into Brin']);
    expect(await got(77, {})).toEqual(['a collection takes 77']);
  });

  it('keeps a link until its game is in Stroma, and offers to add it', async () => {
    const log: string[] = [];
    const h = host(log, { candidates: [{ name: 'Dorne', appId: 7, nexusDomain: 'dorne' } as Candidate] });
    const actions: (() => void)[] = [];
    const { notify } = h;
    h.notify = (severity, message, suggestion, action) => {
      notify(severity, message, suggestion, action);
      for (const a of [action ?? []].flat()) actions.push(a.run);
    };
    const links = new Links(h);
    await links.download('nxm://dorne/mods/1/files/2?key=old');
    await links.download('nxm://Dorne/mods/1/files/2?key=new'); // (clicked again)
    expect(links.waitingFor).toEqual(['Dorne']);
    actions[0]();
    await links.gamesChanged(); // (another game was added)
    expect(log).toEqual([
      "info: The download is for Dorne, which isn't in Stroma yet. [Add Dorne]",
      "info: The download is for Dorne, which isn't in Stroma yet. [Add Dorne]",
      'add 7',
    ]);
    log.length = 0;
    (h.games as Game[]).push(game('Dorne', 'dorne'));
    h.takeBack = (message) => void log.push(`gone: ${message}`);
    await links.gamesChanged();
    await links.gamesChanged(); // (once)
    expect(links.waitingFor).toEqual([]);
    expect(log).toEqual([
      "gone: The download is for Dorne, which isn't in Stroma yet.",
      'download nxm://Dorne/mods/1/files/2?key=new for Dorne',
      'ready: D:\\dl\\got.zip for Dorne (Dorne)',
    ]);
  });

  it("opens a collection's link, and says so for a game it can't name; a cancelled question does nothing", async () => {
    const log: string[] = [];
    await new Links(host(log, { pick: 'Alba' })).download('nxm://alba/collections/abc/revisions/3');
    await new Links(host(log)).download('nxm://elsewhere/mods/1/files/2');
    await new Links(host(log, { pick: null })).download('nxm://alba/mods/1/files/2');
    expect(log).toEqual([
      'asked: Alba,Brin',
      'collection abc of Alba',
      `info: The download is for a game that isn't in Stroma yet ("elsewhere" on Nexus Mods). [Add a Game...]`,
      'asked: Alba,Brin',
    ]);
  });

  it('installs the archives given into the open game, else says to open one, then takes the links', async () => {
    const log: string[] = [];
    core.given = { links: ['nxm://cyra/mods/1/files/2'], archives: ['D:\\a.zip'], games: [] };
    await new Links(host(log)).takeGiven();
    await new Links(host(log, { open: false })).takeGiven();
    expect(log.filter((l) => !l.startsWith('download') && !l.startsWith('ready'))).toEqual([
      'install D:\\a.zip',
      'info: Open a game to install the archive into, then choose Install with Stroma again.',
    ]);
  });

  it("asks before taking another program's links, and offers them after a sign-in", async () => {
    expect(await new Links(host([], { links: { ours: false, other: null } })).mayTake()).toBe(true);
    core.sure = false;
    expect(await new Links(host([], { links: { ours: false, other: 'Vortex' } })).mayTake()).toBe(false);
    const log: string[] = [];
    await new Links(host(log, { links: { ours: true, other: null } })).offer();
    await new Links(host(log, { links: { ours: false, other: 'Vortex' } })).offer();
    expect(log).toEqual(["info: Open Nexus Mods links with Stroma? [Use Stroma,Don't Show Again]"]);
  });

  it('offers them at the start too, but not without a game, against another Stroma, or once told never again', async () => {
    const links = { ours: false, other: null };
    const log: string[] = [];
    await new Links(host(log, { links, none: true })).offerAtStart();
    await new Links(host(log, { links, dismissed: ['nexus-links'] })).offerAtStart();
    await new Links(host(log, { links: { ours: false, other: 'Stroma.exe' } })).offerAtStart();
    expect(log).toEqual([]);
    await new Links(host(log, { links })).offerAtStart();
    expect(log).toHaveLength(1);
  });
});
