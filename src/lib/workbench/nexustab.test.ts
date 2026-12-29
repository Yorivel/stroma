import { describe, expect, it } from 'vitest';
import { NexusTabArea, type NexusTabHost } from './nexustab.svelte';
import type { Downloads } from './downloads.svelte';
import type { Entry, GameView, ModWindowTab } from '#lib/types.ts';

const page = (id: number, tab = '') => `https://www.nexusmods.com/alba/mods/${id}${tab && `?tab=${tab}`}`;

/** Alba open, its window at Alpha (page 1), Beta (page 2) installed too; `links` gets what went to the browser,
 *  `opened` the mods opened. */
function host(links: string[] = [], opened: [string, ModWindowTab][] = []): NexusTabHost {
  const alpha = { name: 'Alpha', isSeparator: false, nexusId: 1, version: '1' } as Entry;
  const beta = { name: 'Beta', isSeparator: false, nexusId: 2, version: '2' } as Entry;
  return {
    call: async <T>(command: string, args?: Record<string, unknown>) => {
      if (command === 'open_link') links.push(args?.url as string);
      return null as T;
    },
    notify: () => {},
    current: { game: { id: 'lib/Alba' }, entries: [alpha, beta] } as unknown as GameView,
    ask: () => {},
    downloads: { rowOf: (modId: number) => ({ modId }) } as unknown as Downloads,
    own: { modId: 1 },
    shown: true,
    nexusDomain: 'alba',
    openMod: async (mod, tab) => !!opened.push([mod.name, tab]),
  };
}

describe('NexusTabArea', () => {
  it("follows the game's mod links in the tab, back again, and the rest in the browser", () => {
    const links: string[] = [];
    const tab = new NexusTabArea(host(links));
    expect(tab.pageId).toBe(1);
    tab.follow(page(7, 'files'));
    expect([tab.pageId, tab.subTab]).toEqual([7, 'downloads']);
    expect(tab.download?.modId).toBe(7);
    tab.follow(page(7, 'logs'));
    expect(tab.trail).toEqual([7]);
    expect(tab.subTab).toBe('changelog');
    tab.back();
    expect(tab.pageId).toBe(1);
    tab.follow('https://www.nexusmods.com/other/mods/3');
    tab.follow(page(7, 'images'));
    expect(links).toEqual(['https://www.nexusmods.com/other/mods/3', page(7, 'images')]);
  });

  it("starts at the next mod's own page, with the part of it that was open", () => {
    const tab = new NexusTabArea(host());
    tab.opened('alba|1');
    tab.follow(page(7, 'files'));
    tab.tops.set('7|downloads', 90);
    // (read again, or installed: nothing moves)
    tab.opened('alba|1');
    expect([tab.pageId, tab.tops.size]).toEqual([7, 1]);
    tab.opened('alba|2');
    expect([tab.pageId, tab.subTab, tab.tops.size]).toEqual([1, 'downloads', 0]);
  });

  it("opens an installed mod's page from a collection's page, and the browser for the others", async () => {
    const links: string[] = [];
    const opened: [string, ModWindowTab][] = [];
    const tab = new NexusTabArea(host(links, opened));
    await tab.open(page(2, 'files'));
    await tab.open(page(9));
    expect(opened).toEqual([['Beta', 'nexus']]);
    expect(tab.subTab).toBe('downloads');
    expect(links).toEqual([page(9)]);
  });
});
