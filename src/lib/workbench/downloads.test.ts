import { describe, expect, it, vi } from 'vitest';

/** The core's answers, by command. */
const core = vi.hoisted(() => ({
  answers: {} as Record<string, unknown>,
  asked: [] as string[],
  log: [] as string[],
  fails: '',
}));
vi.mock('@tauri-apps/api/core', () => ({
  Channel: class {},
  invoke: async (command: string, args?: { link?: string }) => {
    core.asked.push(command);
    if (command === 'download_nxm') return (core.log.push(`download ${args?.link}`), 'D:\\dl\\got.zip');
    if (core.fails) throw core.fails;
    return core.answers[command];
  },
}));
vi.mock('#lib/log.ts', () => ({ log: { warn: () => {} } }));
const sure = vi.hoisted(() => ({ answer: true }));
vi.mock('#lib/tauri.ts', () => ({ confirm: async () => sure.answer }));

import { Downloads, type DownloadsHost } from './downloads.svelte';
import type { Installing } from './installing.svelte';
import type { Download, DownloadUpdate, DownloadsView, GameView, MenuEntry, ModFile } from '#lib/types.ts';

const download = (key: string, modId: number, installed: string[] = []): Download =>
  ({
    key,
    modId,
    name: key,
    archives: [{ file: `${key}.zip` }],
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
    notify: () => {},
    current: {
      game: { id: 'lib/Alba', profile: 'Default' },
      entries: [{ name: 'Alpha', isSeparator: false, version: '1.2' }],
    } as unknown as GameView,
    ask: () => {},
    moveTo: async (names, place) => void log.push(`move ${names} above ${place.above?.name}`),
    pagesRead: (game, changed) => void (changed && noted.push(game)),
    premium,
    nexusDomain: 'alba',
    installing: {
      install: async (files: string[], options?: { replace?: string }) =>
        void log.push(`install ${files} over ${options?.replace}`),
      sortFiles: async () => {},
    } as unknown as Installing,
    operations: {
      run: async (_o: unknown, work: (tell: () => void) => unknown) => work(() => {}),
      runs: () => false,
      all: [],
    } as never,
    updateEntries: () => [{ label: 'Ignore Updates', run: () => {} }],
    showInModList: (name) => void log.push(`show ${name}`),
    cardName: () => undefined,
    pageOpened: () => void log.push('page opened'),
  };
}
const labels = (entries: MenuEntry[]) => entries.map((e) => (typeof e === 'object' ? e.label : '-'));

describe('Downloads', () => {
  it('deletes one archive of several, and only it', async () => {
    const log: string[] = [];
    const d = new Downloads(host([], log));
    const archive = { file: 'a-1.0.zip', installed: [] } as unknown as Download['archives'][number];
    const menu = d.archiveMenu(archive, { label: 'Install', run: () => {} });
    expect(labels(menu)).toEqual(['Install', 'Choose Files...', '-', 'Reveal in File Explorer', '-', 'Delete']);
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
    expect(d.archivePath(download('a', 1))).toBe('D:\\dl\\a.zip');
    expect(d.holding('Alpha')?.key).toBe('a');
  });

  it("gives a tracked row its download's update", () => {
    const d = new Downloads(host());
    d.learn('lib/Alba', { view: { folder: '', chosen: false, downloads: [download('a', 1)] } as DownloadsView });
    d.learn('lib/Alba', { updates: { a: { key: 'a' } as DownloadUpdate } });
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
      download_updates: [{ key: 'a' }],
      note_requirements: true,
      nexus_tracked: null,
    };
    await d.load(true);
    expect(d.files).toEqual({});
    expect(d.descriptions).toEqual({});
    expect(d.game).toBe('lib/Alba');
    expect(d.pages[1]?.name).toBe('Alpha');
    expect(Object.keys(d.updates)).toEqual(['a']);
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
    d.learn('lib/Alba', { updates: { a: { key: 'a', modName: 'Alpha', updates: null } as unknown as DownloadUpdate } });
    expect(labels(d.menu(download('a', 1, ['Alpha'])))).toEqual([
      'Reinstall',
      'Choose Files...',
      '-',
      'Ignore Updates',
      '-',
      'Open on Nexus Mods',
      'Copy Link',
      'Untrack',
      'Show in Mod List',
      'Reveal in File Explorer',
      '-',
      'Delete',
    ]);
    const notDownloaded = { ...download('b', 2), archives: [] };
    expect(labels(d.menu(notDownloaded))).toEqual(['Download', '-', 'Open on Nexus Mods', 'Copy Link', 'Track']);
  });

  it('updates from the downloaded archive, else gets the file: Premium from here, a free account on its page', async () => {
    for (const premium of [false, true]) {
      const log: string[] = [];
      const d = new Downloads(host([], log, premium));
      d.learn('lib/Alba', { view: { folder: 'D:\\dl', chosen: false, downloads: [] } as unknown as DownloadsView });
      const update = { key: 'a', modName: 'Alpha', file: { fileId: 9 } } as unknown as DownloadUpdate;
      d.learn('lib/Alba', { updates: { a: update } });
      await d.update({ ...download('a', 1, ['Alpha']), archives: [{ file: 'new.zip', fileId: 9 }] } as never);
      await d.update({ ...download('a', 1, ['Alpha']), archives: [] });
      expect(log).toEqual([
        'install D:\\dl\\new.zip over Alpha',
        premium
          ? 'download nxm://alba/mods/1/files/9'
          : 'open_link {"url":"https://www.nexusmods.com/alba/mods/1?tab=files&file_id=9"}',
        premium ? 'install D:\\dl\\got.zip over Alpha' : 'page opened',
      ]);
    }
  });

  it('auto-updates each found file once, and only for Premium', () => {
    const log: string[] = [];
    const d = new Downloads(host([], log, true));
    d.learn('lib/Alba', {
      view: { folder: 'D:\\dl', chosen: false, downloads: [download('a', 1, ['Alpha'])] } as DownloadsView,
    });
    const found = { key: 'a', updates: 'auto', update: { kind: 'available', fileId: 9 }, modName: 'Alpha' };
    const updates = { a: { ...found, file: { fileId: 9 } } as unknown as DownloadUpdate };
    d.learn('lib/Brin', { updates }); // (another game's: not this one's)
    d.autoUpdate([found as unknown as DownloadUpdate]);
    expect(log).toEqual([]);
    d.learn('lib/Alba', { updates });
    d.autoUpdate([found as unknown as DownloadUpdate]);
    d.autoUpdate([found as unknown as DownloadUpdate]);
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
    expect(labels(d.menu(picked[0], picked))).toEqual(['Install', '-', 'Delete']);
    await d.remove(picked);
    expect(log).toEqual(['delete_download {"game":"lib/Alba","files":["a.zip","b.zip"]}']);
  });
});
