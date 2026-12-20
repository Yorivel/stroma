import { describe, expect, it, vi } from 'vitest';

vi.mock('#lib/dom.ts', () => ({ copyText: async () => {} }));

import { ExplorerArea, type ExplorerHost } from './explorer.svelte';
import type { Storage } from './storage.svelte';
import type { Game, GameView, LocatedFolder, MenuEntry, Place } from '#lib/types.ts';

const folder = (place: Place, path: string | null = 'C:\\x', missing = false) => ({
  location: { place, path, missing, children: [] } as unknown as LocatedFolder,
});
const labels = (entries: MenuEntry[] | null) =>
  (entries ?? []).map((e) => (typeof e === 'object' ? `${e.label}${e.keybinding ? ` (${e.keybinding})` : ''}` : '-'));

/** Alba (in library `lib`, profile Default open), with the Storage area's menus stubbed. */
function host(opened: string[] = [], shown: string[] = []): ExplorerHost {
  const alba = { id: 'lib/Alba', name: 'Alba', profile: 'Main' } as Game;
  const storage = {
    libraries: [{ id: 'lib', games: [{ id: 'lib/Alba' }] }],
    sizes: {},
    libraryMenu: () => [{ label: 'Reveal in File Explorer' }, { label: 'Copy Path' }],
    gameMenu: () => [{ label: 'Launch' }, 'separator', { label: 'Reveal in File Explorer' }, { label: 'Copy Path' }],
  } as unknown as Storage;
  return {
    call: async <T>() => null as T,
    notify: () => {},
    current: { game: { id: 'lib/Alba', profile: 'Default' } } as unknown as GameView,
    ask: () => {},
    storage,
    games: [alba],
    openProfile: (game, profile, preview) => void opened.push(`${game}:${profile}${preview ? ' (preview)' : ''}`),
    showDownloads: () => void shown.push('downloads'),
    showOutput: () => void shown.push('output'),
  };
}

describe('ExplorerArea', () => {
  it("gives a game's folder the Storage page's menu, with the terminal and the Explorer's keys", () => {
    const explorer = new ExplorerArea(host());
    expect(labels(explorer.menu(folder({ kind: 'game', game: 'lib/Alba' } as Place)))).toEqual([
      'Launch',
      '-',
      'Reveal in File Explorer (Shift+Alt+R)',
      'Open in External Terminal',
      'Copy Path (Shift+Alt+C)',
    ]);
    expect(explorer.menu(folder({ kind: 'game', game: 'lib/Gone' } as Place))).toBeNull();
    expect(labels(explorer.menu(folder({ kind: 'logs' } as Place)))[0]).toBe('Show Output');
  });

  it("opens the open profile for its game's folders, a profile as a preview on a click, and the views", async () => {
    const [opened, shown] = [[] as string[], [] as string[]];
    const explorer = new ExplorerArea(host(opened, shown));
    await explorer.open(folder({ kind: 'downloads', game: 'lib/Alba' } as Place));
    explorer.pick(folder({ kind: 'profile', game: 'lib/Alba', name: 'Main' } as Place) as never);
    await explorer.open(folder({ kind: 'logs' } as Place));
    expect(opened).toEqual(['lib/Alba:Default', 'lib/Alba:Main (preview)']);
    expect(shown).toEqual(['downloads', 'output']);
  });
});
