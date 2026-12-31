import { describe, expect, it, vi } from 'vitest';

/** The core's answers, by command. */
const core = vi.hoisted(() => ({
  answers: {} as Record<string, unknown>,
  asked: [] as string[],
  log: [] as string[],
  fails: '',
  /** A mod page whose requests are refused. */
  refused: 0,
}));
vi.mock('@tauri-apps/api/core', () => ({
  Channel: class {},
  invoke: async (command: string, args?: { link?: string; modId?: number }) => {
    core.asked.push(command);
    if (command === 'download_nxm') return (core.log.push(`download ${args?.link}`), 'D:\\dl\\got.zip');
    if (core.fails) throw core.fails;
    if (core.refused && args?.modId === core.refused) throw 'refused';
    return core.answers[command];
  },
}));
vi.mock('#lib/log.ts', () => ({ log: { warn: () => {} } }));
/** Whether the question about what a mod needs is answered with OK. */
const needs = { goOn: true };
const sure = vi.hoisted(() => ({ answer: true }));
vi.mock('#lib/tauri.ts', () => ({ confirm: async () => sure.answer }));

import { Downloads, type DownloadsHost } from './downloads.svelte';
import { CHOOSE_PLACES } from './texts';
import { picks, type PickRequest } from '#lib/picks.svelte.ts';
import { placeAt } from '#lib/tree.ts';
import { Failures } from './failures.svelte';
import type { Installing } from './installing.svelte';
import type { NeededMods } from './needed';
import type { OperationOptions } from './operations.svelte';
import type {
  Download,
  DownloadUpdate,
  DownloadsView,
  Game,
  GameView,
  MenuEntry,
  ModFile,
  NexusPage,
  QuickRequest,
} from '#lib/types.ts';

const download = (key: string, modId: number, installed: string[] = []): Download =>
  ({
    key,
    modId,
    name: key,
    archives: [{ file: `${key}.zip`, title: key, size: 1, modified: 1, fileId: null, version: null, installed }],
    installed: installed.map((name) => ({ name, version: null, fileId: null })),
  }) as unknown as Download;

/** `log` gathers what the actions do; `premium`: the account's. */
function host(noted: string[] = [], log: string[] = [], premium = false): DownloadsHost {
  core.log = log;
  return {
    call: async <T>(command: string, args?: Record<string, unknown>) => {
      if (command === 'open_link' || command === 'delete_download') log.push(`${command} ${JSON.stringify(args)}`);
      return core.answers[command] as T;
    },
    edit: async (command, args) => void log.push(`${command} ${JSON.stringify(args)}`),
    notify: () => {},
    current: {
      game: { id: 'lib/Alba', profile: 'Default' },
      entries: [{ name: 'Alpha', isSeparator: false, version: '1.2' }],
    } as unknown as GameView,
    ask: () => {},
    moveTo: async (names, place) => void log.push(`move ${names} above ${place.above?.name}`),
    pagesRead: (game, changed) => void (changed && noted.push(game)),
    premium,
    signInFor: async () => true,
    adult: { shown: false, blurred: false },
    nexusDomain: 'alba',
    installing: {
      install: async (files: string[], options?: { replace?: string }) =>
        void log.push(`install ${files} over ${options?.replace}`),
      sortFiles: async () => {},
    } as unknown as Installing,
    needed: { before: async () => needs.goOn } as unknown as NeededMods,
    operations: {
      run: async (_o: unknown, work: (tell: () => void) => unknown) => work(() => {}),
      runs: () => false,
      stopped: () => false,
      all: [],
      loads: { gather: (work: () => unknown) => work() },
      failures: new Failures(),
    } as never,
    updateEntries: () => [{ label: 'Ignore Updates', run: () => {} }],
    showEntries: (name) => [{ label: 'Show Mod', run: () => void log.push(`show ${name}`) }],
    showInstalled: (_, names) => ({ label: 'Show Mod', run: () => void log.push(`show ${names}`) }),
    showUpdates: () => {},
    cardName: () => undefined,
    locked: false,
    pageOpened: () => void log.push('page opened'),
  };
}
const labels = (entries: MenuEntry[]) => entries.map((e) => (typeof e === 'object' ? e.label : '-'));
const entryNamed = (entries: MenuEntry[], label: string) =>
  entries.find((e) => typeof e === 'object' && e.label === label);

describe('Downloads', () => {
  it('takes up what an earlier run left unfinished, for the game it is of', async () => {
    const left = {
      game: 'lib/Brin',
      domain: 'brin',
      modId: 7,
      fileId: 70,
      name: 'Seven',
      have: 1048576,
      size: 4194304,
    };
    core.answers = { unfinished_downloads: [left, { ...left, game: 'lib/Gone' }] };
    const log: string[] = [];
    const h = host([], log, true);
    const taken: { o: OperationOptions; detail: string; progress: number | null }[] = [];
    h.operations.left = (o, detail, progress) => void taken.push({ o, detail, progress });
    await new Downloads(h).showLeft([{ id: 'lib/Brin', profile: 'Main' } as Game]);
    expect(taken.map(({ o, detail, progress }) => [o.id, o.title, detail, progress])).toEqual([
      ['download:lib/Brin:70', "Downloading 'Seven'", '1.0 MB of 4.0 MB', 0.25],
    ]);
    taken[0].o.again!();
    await new Promise((done) => setTimeout(done));
    expect(log[0]).toBe('download nxm://brin/mods/7/files/70');
  });

  it("gives a mod page's row: the downloaded one, else one made up from the installed mods", async () => {
    const at = host();
    at.current!.entries[0].nexusId = 1;
    core.answers.downloads = { downloads: [download('beta', 2)] };
    const d = new Downloads(at);
    await d.load();
    expect(d.rowOf(2).key).toBe('beta');
    expect(d.rowOf(1)).toMatchObject({ name: 'Alpha', installed: [{ name: 'Alpha', version: '1.2' }] });
    expect([d.rowOf(7).name, d.rowOf(7, 'Gamma').name]).toEqual(['Mod 7', 'Gamma']);
  });

  it("shows an adult page's pictures only as the account does", () => {
    const h = host();
    const page = (modId: number, adult: boolean) =>
      ({ modId, name: 'P', adult, pictureUrl: 'large.png', thumbnailUrl: 'small.png' }) as NexusPage;
    const pictures = (shown: boolean, blurred: boolean) => {
      const d = new Downloads({ ...h, adult: { shown, blurred } });
      d.learn('lib/Alba', { pages: { 1: page(1, false), 2: page(2, true) } });
      return [1, 2].map((id) => [d.pages[id].pictureUrl, d.pages[id].thumbnailUrl]);
    };
    const [all, none] = [
      ['large.png', 'small.png'],
      [null, null],
    ];
    expect(pictures(false, false)).toEqual([all, none]);
    expect(pictures(true, true)).toEqual([all, none]);
    expect(pictures(true, false)).toEqual([all, all]);
  });

  it('downloads nothing when the question about what the mod needs is cancelled', async () => {
    const log: string[] = [];
    needs.goOn = false;
    await new Downloads(host([], log, true)).getFile(1, 2);
    needs.goOn = true;
    expect(log).toEqual([]);
    await new Downloads(host([], log, true)).getFile(1, 2);
    expect(log[0]).toMatch(/^download /);
  });

  it('deletes one archive of several, and only it', async () => {
    const log: string[] = [];
    const d = new Downloads(host([], log));
    const archive = { file: 'a-1.0.zip', installed: [] } as unknown as Download['archives'][number];
    const menu = d.archiveMenu(archive, { label: 'Install', run: () => {} });
    expect(labels(menu)).toEqual(['Install', CHOOSE_PLACES, '-', 'Reveal in File Explorer', 'Delete']);
    sure.answer = true;
    const entry = menu.at(-1);
    if (typeof entry === 'object') entry.run();
    await vi.waitFor(() => expect(log).toEqual(['delete_download {"game":"lib/Alba","files":["a-1.0.zip"]}']));
  });

  it("opens the file's own page for a free account", async () => {
    const log: string[] = [];
    core.answers.nexus_files = null;
    const d = new Downloads(host([], log));
    d.learn('lib/Alba', { files: { 7: [{ fileId: 70, category: 'MAIN', name: 'A' } as ModFile] } });
    await d.getMod(7);
    expect(log[0]).toContain('/mods/7?tab=files&file_id=70');
    expect(log[1]).toBe('page opened');
  });

  it('puts what is dropped into the list at its place, and waits for the file of a free account', async () => {
    const log: string[] = [];
    core.answers.nexus_files = null;
    const d = new Downloads(host([], log));
    d.learn('lib/Alba', {
      view: { folder: 'D:\\dl', chosen: false, downloads: [] } as unknown as DownloadsView,
      files: { 7: [{ fileId: 70, category: 'MAIN', name: 'A' } as ModFile] },
    });
    const place = { above: { name: 'Alpha', separator: false }, group: null };
    const missing = { ...download('c', 7), archives: [] };
    const source = d.dragged([download('a', 1, ['Mine']), download('b', 2), missing])!;
    expect(source.label).toBe('3 mods');
    if (source.dragged.kind === 'mods') source.dragged.put(place);
    await vi.waitFor(() => expect(log.at(-1)).toBe('page opened'));
    expect(log[0]).toBe('move Mine above Alpha');
    expect(log[1]).toBe('install D:\\dl\\b.zip over undefined');
    expect(d.arriving.map((a) => [a.name, a.detail])).toEqual([['c', 'Waiting for the download from Nexus Mods']]);
    expect(d.awaited('lib/Alba', 7)?.place).toEqual(place);
    d.arriving[0].cancel?.();
    expect(d.arriving).toEqual([]);
  });

  it('waits for whatever a free account was sent to a page for, an update without a row of its own', async () => {
    const d = new Downloads(host());
    await d.getFile(8, 80, { name: 'New' });
    await d.getFile(9, 90, { name: 'Update', replace: 'Alpha' });
    const entries = host().current!.entries;
    expect(d.arriving.map((a) => [a.name, a.place])).toEqual([['New', placeAt(entries, entries.length)]]);
    expect(d.awaited('lib/Alba', 9)).toMatchObject({ fileId: 90, replace: 'Alpha' });
  });

  it('shows what failed where it would be, and in the row of a mod that is waited for', async () => {
    const at = host();
    const d = new Downloads(at);
    const { failures } = at.operations;
    const failed = (name: string, modId: number, profile = 'Default') => ({
      target: { game: 'lib/Alba', profile },
      name,
      why: `Couldn't install: ${name} is broken`,
      ...{ files: [`${name}.zip`], modIds: [modId], fileIds: [] },
      retry: () => {},
    });
    failures.add(failed('Beta', 5));
    failures.add(failed('Elsewhere', 6, 'Test'));
    const entries = at.current!.entries;
    expect(d.arriving).toMatchObject([
      {
        name: 'Beta',
        detail: "Couldn't install: Beta is broken",
        failed: true,
        place: placeAt(entries, entries.length),
      },
    ]);
    d.arriving[0].cancel?.();
    expect(d.arriving).toEqual([]);
    await d.getFile(8, 80, { name: 'New' });
    failures.add(failed('New', 8));
    expect(d.arriving.map((a) => [a.name, a.detail, a.failed])).toEqual([
      ['New', "Couldn't install: New is broken", true],
    ]);
    await d.getFile(8, 80, { name: 'New' }); // (its page is opened anew: it is waited for again)
    expect(d.arriving.map((a) => a.detail)).toEqual(['Waiting for the download from Nexus Mods']);
  });

  it('installs the one file that waits at once, and asks which of several, the main one ticked', async () => {
    const log: string[] = [];
    const d = new Downloads(host([], log));
    const file = (fileId: number, name: string, category: string) =>
      ({ fileId, name, version: '1', category, date: fileId }) as ModFile;
    d.learn('lib/Alba', {
      view: { folder: 'D:\\dl', chosen: false, downloads: [] } as unknown as DownloadsView,
      files: { 5: [file(50, 'Main', 'MAIN'), file(51, 'Extra', 'OPTIONAL')] },
    });
    await d.installWaiting(download('b', 2));
    expect(log).toEqual(['install D:\\dl\\b.zip over undefined']);
    const archive = (fileId: number, title: string) => ({
      ...download('x', 5).archives[0],
      file: `${title}.zip`,
      title,
      fileId,
      version: '1',
    });
    const several = { ...download('c', 5), archives: [archive(51, 'Extra'), archive(50, 'Main')] };
    let asked: PickRequest | undefined;
    const ask = vi.spyOn(picks, 'ask').mockImplementation(async (r) => ((asked = r), r.rows.map((x) => x.id)));
    await d.installWaiting(several);
    expect(asked?.rows.map((r) => [r.label, !!r.picked])).toEqual([
      ['Main 1', true],
      ['Extra 1', false],
    ]);
    expect(log.at(-1)).toBe('install D:\\dl\\Main.zip,D:\\dl\\Extra.zip over undefined'); // (the main one first)
    ask.mockResolvedValue(null);
    await d.installWaiting(several);
    expect(log).toHaveLength(2);
    expect(labels(d.menu(several))).toContain('Install...');
    ask.mockRestore();
  });

  it('asks for a sign-in once for several dragged mods, and opens no page without one', async () => {
    const log: string[] = [];
    const asked: unknown[] = [];
    const at = { ...host([], log), signInFor: async (reason: object) => (asked.push(reason), false) };
    const d = new Downloads(at);
    const rows = [download('c', 7), download('d', 8)].map((r) => ({ ...r, archives: [] }));
    const { dragged } = d.dragged(rows)!;
    if (dragged.kind === 'mods') dragged.put({ above: null, group: null });
    await vi.waitFor(() => expect(asked).toEqual([{ name: 'c', from: 'page' }]));
    await d.getMod(9, { name: 'New' });
    await d.getFile(9, 90, { name: 'New' });
    expect(asked).toHaveLength(3);
    expect([log, d.arriving]).toEqual([[], []]);
  });

  it('puts a mod a free account fetches before the one that needs it, once that is there', async () => {
    const at = host();
    const d = new Downloads(at);
    const place = { above: null, group: null, before: [9] };
    await d.getFile(8, undefined, { name: 'Needed', place });
    expect(d.arriving[0].place).toEqual(place);
    at.current!.entries[0].nexusId = 9;
    await d.getFile(8, undefined, { name: 'Needed', place });
    expect(d.arriving.map((a) => a.place)).toEqual([{ above: { name: 'Alpha', separator: false }, group: null }]);
    expect(d.awaited('lib/Alba', 8, true)?.place).toEqual(place); // (the core finds it, whichever profile is open)
    expect(d.awaited('lib/Alba', 8)).toBeUndefined();
  });

  it("shows a tracked mod as its download's row where it is downloaded, and offers the rest", () => {
    const d = new Downloads(host());
    d.learn('lib/Alba', {
      view: { folder: 'D:\\dl', chosen: false, downloads: [download('a', 1, ['Alpha'])] } as DownloadsView,
    });
    d.learn('lib/Alba', {
      tracked: [
        { modId: 1, installed: ['Alpha'] },
        { modId: 2, installed: [] },
      ],
    });
    d.learn('lib/Alba', { pages: { 2: { modId: 2, name: 'Beta', version: '3', author: 'Kim' } as never } });
    expect(d.trackedRows?.map((r) => [r.key, r.archives.length])).toEqual([
      ['tracked:1', 1],
      ['tracked:2', 0],
    ]);
    expect(d.availableMods?.map((m) => [m.name, m.version, m.author])).toEqual([['Beta', '3', 'Kim']]);
    expect(d.trackedIds.has(2)).toBe(true);
    expect(d.archive('a.zip')).toBe('D:\\dl\\a.zip');
    expect(d.holding('Alpha')?.key).toBe('a');
  });

  it("gives a tracked row its download's update", () => {
    const d = new Downloads(host());
    d.learn('lib/Alba', { view: { folder: '', chosen: false, downloads: [download('a', 1)] } as DownloadsView });
    d.learn('lib/Alba', { updates: [{ key: 'a' } as DownloadUpdate] });
    expect(Object.keys(d.rowUpdates).sort()).toEqual(['a', 'tracked:1']);
  });

  it("reads again from Nexus on Refresh, and the mod list once the pages' requirements were noted", async () => {
    const noted: string[] = [];
    const d = new Downloads(host(noted));
    d.learn('lib/Alba', { files: { 1: [] as ModFile[] } });
    d.learn('lib/Alba', { descriptions: { 1: 'old' } });
    core.answers = {
      downloads: { folder: '', chosen: false, downloads: [download('a', 1)] },
      nexus_pages: [{ modId: 1, name: 'Alpha' }],
      download_updates: [{ key: 'a', update: { kind: 'current' } }],
      note_requirements: true,
      nexus_tracked: null,
    };
    await d.load(true);
    expect(d.files).toEqual({});
    expect(d.descriptions).toEqual({});
    expect(d.game).toBe('lib/Alba');
    expect(d.pages[1]?.name).toBe('Alpha');
    expect(d.updates.map((u) => u.key)).toEqual(['a']);
    expect(noted).toEqual(['lib/Alba']);
    expect(d.pageReads).toBe(0);
  });

  it('says why a page’s files, its description or the downloads can’t be read, and reads them again', async () => {
    const d = new Downloads(host());
    const states = () => [d.filesOf(5).state, d.descriptionOf(5).state, d.read.state];
    const readAll = async () => {
      d.readDescription(5);
      await Promise.all([d.readFiles(5), d.load()]);
    };
    expect(states()).toEqual(['reading', 'reading', 'reading']);
    core.fails = 'offline';
    await readAll();
    expect(states()).toEqual(['failed', 'failed', 'failed']);
    core.fails = '';
    core.answers = {
      nexus_files: { 5: [] },
      nexus_description: null,
      downloads: { folder: '', chosen: false, downloads: [] },
    };
    for (const of of [d.filesOf(5), d.descriptionOf(5), d.read]) if (of.state === 'failed') of.retry?.();
    await new Promise((done) => setTimeout(done));
    expect(states()).toEqual(['there', 'there', 'there']);
  });

  it('keeps two games apart whose mods have the same numbers, and files an answer under the game asked for', async () => {
    const h = host() as { current: GameView } & DownloadsHost;
    const d = new Downloads(h);
    const open = (id: string) => (h.current = { game: { id, profile: 'Default' }, entries: [] } as unknown as GameView);
    core.answers = { nexus_files: { 5: [{ fileId: 1 }] }, nexus_description: 'of Alba' };
    const reading = d.readFiles(5);
    d.readDescription(5);
    open('lib/Brin'); // (before the answers are in)
    await reading;
    expect([d.files[5], d.descriptions[5], d.filesOf(5).state]).toEqual([undefined, undefined, 'reading']);
    core.answers = { nexus_files: { 5: [{ fileId: 2 }] } };
    await d.readFiles(5);
    expect(d.files[5]).toEqual([{ fileId: 2 }]);
    open('lib/Alba');
    expect([d.files[5], d.descriptions[5]]).toEqual([[{ fileId: 1 }], 'of Alba']);
  });

  it('reads a page, its files and its description once', async () => {
    const d = new Downloads(host());
    d.learn('lib/Alba', { pages: { 5: { modId: 5 } as never } });
    core.asked = [];
    d.readPage(5);
    d.learn('lib/Alba', { files: { 5: [] } });
    await d.readFiles(5);
    d.learn('lib/Alba', { descriptions: { 5: '' } });
    d.readDescription(5);
    expect(core.asked).toEqual([]);
  });

  it("gives a row's menu what fits it: install or get, updates, its page, tracking, its mod, its archive", () => {
    const d = new Downloads(host());
    d.learn('lib/Alba', { tracked: [{ modId: 1, installed: ['Alpha'] }] });
    d.learn('lib/Alba', {
      updates: [
        { key: 'a', modName: 'Alpha', updates: null, update: { kind: 'current' } } as unknown as DownloadUpdate,
      ],
    });
    expect(labels(d.menu(download('a', 1, ['Alpha'])))).toEqual([
      'Reinstall',
      CHOOSE_PLACES,
      '-',
      'Show Mod',
      'Nexus Mods',
      '-',
      'Reveal in File Explorer',
      'Delete',
    ]);
    const nexus = (of: Download) => {
      const entry = d.menu(of).find((e) => typeof e === 'object' && e.label === 'Nexus Mods');
      return labels((entry as { submenu: MenuEntry[] }).submenu);
    };
    expect(nexus(download('a', 1, ['Alpha']))).toEqual([
      'Open Its Page',
      'Copy Link',
      'Untrack',
      '-',
      'Ignore Updates',
    ]);
    const notDownloaded = { ...download('b', 2), archives: [] };
    expect(labels(d.menu(notDownloaded))).toEqual(['Download', '-', 'Nexus Mods']);
    expect(nexus(notDownloaded)).toEqual(['Open Its Page', 'Copy Link', 'Track']);
  });

  it('updates from the downloaded archive, else gets the file: Premium from here, a free account on its page', async () => {
    for (const premium of [false, true]) {
      const log: string[] = [];
      const d = new Downloads(host([], log, premium));
      const shown = (archives: unknown[]) =>
        d.learn('lib/Alba', {
          view: {
            folder: 'D:\\dl',
            chosen: false,
            downloads: [{ ...download('a', 1, ['Alpha']), archives }],
          } as unknown as DownloadsView,
        });
      const update = { key: 'a', modName: 'Alpha', file: { fileId: 9 } } as unknown as DownloadUpdate;
      d.learn('lib/Alba', { updates: [update] });
      shown([{ file: 'new.zip', fileId: 9 }]);
      await d.update(update);
      shown([]);
      await d.update(update);
      expect(log).toEqual([
        'install D:\\dl\\new.zip over Alpha',
        premium
          ? 'download nxm://alba/mods/1/files/9'
          : 'open_link {"url":"https://www.nexusmods.com/alba/mods/1?tab=files&file_id=9"}',
        premium ? 'install D:\\dl\\got.zip over Alpha' : 'page opened',
      ]);
    }
  });

  it('auto-updates each found file once, and only for Premium', async () => {
    const log: string[] = [];
    const d = new Downloads(host([], log, true));
    d.learn('lib/Alba', {
      view: { folder: 'D:\\dl', chosen: false, downloads: [download('a', 1, ['Alpha'])] } as DownloadsView,
    });
    const found = {
      key: 'a',
      updates: 'auto',
      update: { kind: 'available', fileId: 9 },
      modName: 'Alpha',
      file: { fileId: 9 },
    };
    const updates = [found as unknown as DownloadUpdate];
    d.learn('lib/Brin', { updates }); // (another game's: not this one's)
    d.autoUpdate([found as unknown as DownloadUpdate]);
    expect(log).toEqual([]);
    d.learn('lib/Alba', { updates });
    // (one the user called a different file, though Nexus links it, and one that only could be an update: left)
    const kinds = [
      { ...found.update, byHand: true },
      { kind: 'possible', fileId: 9 },
    ];
    d.autoUpdate(kinds.map((update) => ({ ...found, update }) as unknown as DownloadUpdate));
    expect(log).toEqual([]);
    d.autoUpdate([found as unknown as DownloadUpdate]);
    d.autoUpdate([found as unknown as DownloadUpdate]);
    await vi.waitFor(() => expect(log).not.toEqual([]));
    expect(log.filter((l) => l.startsWith('download'))).toHaveLength(1);
    const free: string[] = [];
    new Downloads(host([], free, false)).autoUpdate([found as unknown as DownloadUpdate]);
    expect(free).toEqual([]);
  });

  it("deletes a download's archives only when the user says so", async () => {
    const log: string[] = [];
    const d = new Downloads(host([], log));
    core.answers = { downloads: null };
    sure.answer = false;
    await d.remove([download('a', 1)]);
    expect(log).toEqual([]);
    sure.answer = true;
    await d.remove([download('a', 1)]);
    expect(log).toEqual(['delete_download {"game":"lib/Alba","files":["a.zip"]}']);
  });

  it('acts on several downloads at once: one question, one deletion', async () => {
    const log: string[] = [];
    const d = new Downloads(host([], log));
    core.answers = { downloads: null };
    sure.answer = true;
    const picked = [download('a', 1), download('b', 2, ['Beta']), { ...download('c', 3), archives: [] }];
    expect(labels(d.menu(picked[0], picked))).toEqual([
      'Install',
      '-',
      'Nexus Mods',
      '-',
      'Reveal in File Explorer',
      'Delete',
    ]);
    expect(labels((entryNamed(d.menu(picked[0], picked), 'Nexus Mods') as { submenu: MenuEntry[] }).submenu)).toEqual([
      'Open 3 Pages',
      'Copy Links',
    ]);
    await d.remove(picked);
    expect(log).toEqual(['delete_download {"game":"lib/Alba","files":["a.zip","b.zip"]}']);
  });

  it('tracks and endorses several at once: those that are not yet, and names the refused', async () => {
    const log: string[] = [];
    const said: unknown[][] = [];
    const d = new Downloads({ ...host([], log), notify: (...of: unknown[]) => void said.push(of) } as DownloadsHost);
    d.learn('lib/Alba', { tracked: [{ modId: 1 }] as never, endorsed: new Set([2]) });
    const pages = [1, 2, 3].map((id) => ({ id, version: null }));
    const all = labels(d.pageEntries(pages));
    expect(all).toEqual(['Open 3 Pages', 'Copy Links', 'Track All', 'Endorse All']);
    expect(labels(d.pageEntries([pages[0]]))).toEqual(['Open Its Page', 'Copy Link', 'Untrack', 'Endorse']);
    core.answers = { nexus_tracked: [] };
    core.refused = 3;
    (entryNamed(d.pageEntries(pages), 'Track All') as { run: () => void }).run();
    await vi.waitFor(() => expect(said).toHaveLength(1));
    expect(said[0][1]).toBe("Couldn't track 1 of 2 mods.");
    expect(said[0][4]).toEqual(['Mod 3: refused']);
    core.refused = 0;
  });

  it("asks which of a page's files should come, and what each is", async () => {
    let asked: PickRequest | undefined;
    const reply = [['21'], null];
    vi.spyOn(picks, 'ask').mockImplementation(async (r) => ((asked = r), reply.shift()!));
    const d = new Downloads(host([], [], true));
    const files = [
      { fileId: 20, name: 'Main', version: '1.0', size: 2048, description: '[b]For[/b] the old\nversion' },
      { fileId: 21, name: 'Main AE' },
    ] as ModFile[];
    expect(await d.whichFile('Mod', files, true)).toBe(21);
    expect(asked).toMatchObject({ title: 'Mod', one: true, arrives: true });
    expect(asked!.rows.map((r) => r.description)).toEqual(['1.0 · 2.0 MB · For the old version', '']);
    expect(await d.whichFile('Mod', files)).toBeNull();
  });

  it("names the mods it can't check, and calls the rest up to date only without any", async () => {
    const told: string[] = [];
    const h = host();
    h.notify = (_severity, message, detail) => void told.push(`${message} ${detail ?? ''}`.trim());
    const d = new Downloads(h);
    const mod = (modName: string, kind: string, updates: 'ignore' | null = null) => ({
      key: modName,
      modName,
      updates,
      installedFile: null,
      update: { kind, fileId: 9 },
      file: { fileId: 9 },
    });
    const check = async (...updates: object[]) => {
      core.answers = {
        downloads: { folder: '', chosen: false, downloads: [download('a', 1)] },
        nexus_pages: [],
        download_updates: updates,
      };
      await d.checkForUpdates();
      return told.splice(0).join('|');
    };
    h.current!.game.name = 'Alba';
    h.current!.game.profile = 'Theirs';
    (h as { locked: boolean }).locked = true;
    expect(await check(mod('Alpha', 'available'))).toBe(
      "The mod list of 'Theirs' is locked, so its mods stay at the versions they have. 1 mod of your other profiles has an update.",
    );
    (h as { locked: boolean }).locked = false;
    expect(await check(mod('Alpha', 'current'), mod('Beta', 'unknown', 'ignore'))).toBe(
      'Every mod of Alba is up to date.',
    );
    // (no mods, or none with a page)
    expect(await check()).toBe('Alba has no mods to check. Only mods from Nexus Mods can be checked for updates.');
    expect(await check(mod('Alpha', 'current'), mod('Beta', 'unknown'))).toMatch(
      /^No updates found for Alba\. 1 mod can't be checked.* its page is installed: 'Beta'\./,
    );
    expect(await check(mod('Alpha', 'available'), mod('Beta', 'unknown'), mod('Gamma', 'unknown'))).toMatch(
      /^1 mod of Alba has an update\. 2 mods can't be checked.*: 'Beta', 'Gamma'\./,
    );
  });

  it('asks about each possible update until one is closed, and the core keeps the answers', async () => {
    const log: string[] = [];
    const d = new Downloads(host([], log));
    const possible = (name: string, fileId: number) =>
      ({
        key: name,
        modName: name,
        updates: null,
        update: { kind: 'possible', fileId },
        file: { fileId, groupId: 4, date: 20 },
        mine: { fileId: 1, category: 'MAIN', date: 10 },
      }) as unknown as DownloadUpdate;
    d.learn('lib/Alba', { updates: [possible('Alpha', 7), possible('Beta', 8), possible('Gamma', 9)] });
    expect([d.updatable.length, d.possible.length]).toEqual([0, 3]);
    const asked = d.askAbout(d.possible);
    for (const answer of [false, true, null]) {
      const { update, answer: say } = d.asked!;
      log.push(`asked ${update.modName}`);
      say(answer);
      await vi.waitFor(() => expect(d.asked?.update).not.toBe(update));
    }
    await asked;
    const file = (id: number) => `{"file":${id},"group":4,"date":20,"installed-offered":true}`;
    expect(log.filter((l) => /^(asked|answer_update)/.test(l))).toEqual([
      'asked Alpha',
      `answer_update {"name":"Alpha","file":${file(7)},"isUpdate":false}`,
      'asked Beta',
      `answer_update {"name":"Beta","file":${file(8)},"isUpdate":true}`,
      'asked Gamma',
    ]);
  });

  it('updates several as one task, from a list to untick from, and says what came of it', async () => {
    const told: string[] = [];
    const steps: string[] = [];
    let request: PickRequest | undefined;
    vi.spyOn(picks, 'ask').mockImplementation(async (r) => ((request = r), r.rows.map((row) => row.id)));
    const h = host([], [], true);
    h.notify = (severity, message) => void told.push(`${severity}: ${message}`);
    h.current!.entries = [
      { name: 'Alpha', isSeparator: false, version: '1.2', changes: 2 },
      { name: 'Beta', isSeparator: false, version: '1.0' },
      { name: 'Gamma', isSeparator: false, version: '1.0' },
    ] as unknown as GameView['entries'];
    h.operations.run = (async (_o: unknown, work: (tell: (step: string) => void) => unknown) =>
      work((step) => steps.push(step))) as never;
    h.installing.install = async (files, options) => {
      if (options?.replace === 'Beta') throw 'The archive is damaged';
      return { installed: [{ name: options!.replace!, new: false }], failed: [] } as never;
    };
    const d = new Downloads(h);
    const update = (name: string, modId: number, updates: 'ignore' | null = null) =>
      ({
        key: name,
        modName: name,
        updates,
        update: { kind: 'available', fileId: modId * 10 },
        file: { fileId: modId * 10, version: '2.0' },
      }) as unknown as DownloadUpdate;
    const names = ['Beta', 'Alpha', 'Gamma'];
    d.learn('lib/Alba', {
      view: {
        folder: 'D:\\dl',
        chosen: false,
        downloads: names.map((n, i) => download(n, i + 1, [n])),
      } as DownloadsView,
      updates: [update('Alpha', 2), update('Beta', 1), update('Gamma', 3, 'ignore')],
    });
    d.offerUpdates();
    expect(request?.rows.map((r) => [r.label, r.versions, r.warning, r.picked])).toEqual([
      ['Alpha', ['1.2', '2.0'], expect.stringContaining('You changed'), true],
      ['Beta', ['1.0', '2.0'], undefined, true],
    ]);
    await vi.waitFor(() => expect(told).toHaveLength(2));
    expect(steps).toEqual(['Alpha (1 of 2)', 'Beta (2 of 2)']);
    expect(told).toEqual(["info: Updated 'Alpha'.", "error: Couldn't update 1 mod. Beta: The archive is damaged"]);
  });
});
