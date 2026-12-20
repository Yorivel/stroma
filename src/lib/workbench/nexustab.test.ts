import { describe, expect, it } from 'vitest';
import { NexusTabArea, type NexusTabHost } from './nexustab.svelte';
import type { Downloads } from './downloads.svelte';
import type { ModWindowArea } from './modwindow.svelte';
import type { Entry, GameView, ModWindowTab } from '#lib/types.ts';

const page = (id: number, tab = '') => `https://www.nexusmods.com/alba/mods/${id}${tab && `?tab=${tab}`}`;

/** Alba open, its window at Alpha (page 1), Beta (page 2) installed too; `links` gets what went to the browser,
 *  `opened` the windows opened. */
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
    downloads: { view: null, trackedRows: null } as unknown as Downloads,
    modWindow: { mod: alpha, shown: true, open: { tab: 'nexus' } } as unknown as ModWindowArea,
    nexusDomain: 'alba',
    openModWindow: (mod, tab) => void opened.push([mod.name, tab]),
  };
}

describe('NexusTabArea', () => {
  it("follows the game's mod links in the tab, back again, and the rest in the browser", () => {
    const links: string[] = [];
    const tab = new NexusTabArea(host(links));
    expect(tab.pageId).toBe(1);
    expect(tab.download?.installed.map((i) => i.name)).toEqual(['Alpha']);
    tab.follow(page(7, 'files'));
    expect([tab.pageId, tab.subTab]).toEqual([7, 'files']);
    expect(tab.download?.name).toBe('Mod 7');
    tab.follow(page(7, 'logs'));
    expect(tab.trail).toEqual([7]);
    expect(tab.subTab).toBe('changelog');
    tab.back();
    expect(tab.pageId).toBe(1);
    tab.follow('https://www.nexusmods.com/other/mods/3');
    tab.follow(page(7, 'images'));
    expect(links).toEqual(['https://www.nexusmods.com/other/mods/3', page(7, 'images')]);
  });

  it("opens an installed mod's window from a collection's page, and the browser for the others", () => {
    const links: string[] = [];
    const opened: [string, ModWindowTab][] = [];
    const tab = new NexusTabArea(host(links, opened));
    tab.open(page(2, 'files'));
    tab.open(page(9));
    expect(opened).toEqual([['Beta', 'nexus']]);
    expect(tab.subTab).toBe('files');
    expect(links).toEqual([page(9)]);
  });
});
