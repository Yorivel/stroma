import { describe, expect, it, vi } from 'vitest';

/** The core's answers, by command. */
const core = vi.hoisted(() => ({ answers: {} as Record<string, unknown>, asked: [] as string[] }));
vi.mock('@tauri-apps/api/core', () => ({
  invoke: async (command: string) => {
    core.asked.push(command);
    return core.answers[command];
  },
}));
vi.mock('$lib/log', () => ({ log: { warn: () => {} } }));

import { Downloads, type DownloadsHost } from './downloads.svelte';
import type { Download, DownloadUpdate, DownloadsView, GameView, ModFile } from '$lib/types';

const download = (key: string, modId: number, installed: string[] = []): Download =>
  ({
    key,
    modId,
    name: key,
    archives: [{ file: `${key}.zip` }],
    installed: installed.map((name) => ({ name, version: null, fileId: null })),
  }) as unknown as Download;

function host(noted: string[] = []): DownloadsHost {
  return {
    call: async <T>(command: string) => core.answers[command] as T,
    notify: () => {},
    current: {
      game: { id: 'lib/Alba', profile: 'Default' },
      entries: [{ name: 'Alpha', isSeparator: false, version: '1.2' }],
    } as unknown as GameView,
    ask: () => {},
    requirementsNoted: (game) => void noted.push(game),
  };
}

describe('Downloads', () => {
  it("shows a tracked mod as its download's row where it is downloaded, and offers the rest", () => {
    const d = new Downloads(host());
    d.view = { folder: 'D:\\dl', chosen: false, downloads: [download('a', 1, ['Alpha'])] } as DownloadsView;
    d.tracked = [
      { modId: 1, installed: ['Alpha'] },
      { modId: 2, installed: [] },
    ];
    d.pages = { 2: { modId: 2, name: 'Beta', version: '3', author: 'Kim' } as never };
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
    d.view = { folder: '', chosen: false, downloads: [download('a', 1)] } as DownloadsView;
    d.updates = { a: { key: 'a' } as DownloadUpdate };
    expect(Object.keys(d.rowUpdates).sort()).toEqual(['a', 'tracked:1']);
  });

  it("reads again from Nexus on Refresh, and the mod list once the pages' requirements were noted", async () => {
    const noted: string[] = [];
    const d = new Downloads(host(noted));
    d.files = { 1: [] as ModFile[] };
    d.descriptions = { 1: 'old' };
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

  it('reads a page, its files and its description once', async () => {
    const d = new Downloads(host());
    d.pages = { 5: { modId: 5 } as never };
    core.asked = [];
    d.readPage(5);
    d.files = { 5: [] };
    await d.readFiles(5);
    d.descriptions = { 5: '' };
    d.readDescription(5);
    expect(core.asked).toEqual([]);
  });
});
