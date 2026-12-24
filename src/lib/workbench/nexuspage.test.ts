import { describe, expect, it, vi } from 'vitest';
import { choosePage, pageIn, search, type NexusPageHost } from './nexuspage';
import type { Entry, GameView, ModFile, NexusCard, QuickRequest } from '#lib/types.ts';

const card = (modId: number, name: string, endorsements: number) =>
  ({ modId, name, author: 'Kim', endorsements }) as NexusCard;
const cards = [card(1, 'Better Hair', 5), card(2, 'Hair Pack', 90), card(3, 'Roads', 400)];

describe('Choose Nexus Page...', () => {
  it('reads a pasted link or number', () => {
    expect(pageIn('https://www.nexusmods.com/cyberpunk2077/mods/107?tab=files', 'cyberpunk2077')).toBe(107);
    expect(pageIn('https://www.nexusmods.com/games/Cyberpunk2077/mods/107', 'cyberpunk2077')).toBe(107);
    expect(pageIn(' 107 ', 'cyberpunk2077')).toBe(107);
    expect(pageIn('https://www.nexusmods.com/skyrim/mods/107', 'cyberpunk2077')).toBeNull();
    expect(pageIn('Hair 2', 'cyberpunk2077')).toBeNull();
  });

  it('finds mods by the words of their name or author, the most endorsed first', () => {
    expect(search(cards, 'hair').map((c) => c.modId)).toEqual([2, 1]);
    expect(search(cards, 'kim better').map((c) => c.modId)).toEqual([1]);
  });

  it('asks for the page, then its file, and says both to the core', async () => {
    const asked: QuickRequest[] = [];
    const log: string[] = [];
    let files: ModFile[] | null = [
      { fileId: 21, name: 'Main', version: '2.0', category: 'MAIN', date: 2 },
      { fileId: 20, name: 'Main', version: '1.0', category: 'OLD_VERSION', date: 1 },
    ] as ModFile[];
    const host: NexusPageHost = {
      call: async () => null,
      notify: (_, message) => void log.push(message),
      current: { game: { id: 'Alba', profile: 'P' }, entries: [] } as unknown as GameView,
      ask: (request) => void asked.push(request),
      nexusDomain: 'alba',
      cards: () => cards,
      readCards: async () => {},
      filesOf: async () => files,
      edit: async (command, args) => {
        log.push(`${command} ${JSON.stringify(args)}`);
        return {} as GameView;
      },
      changed: async (game) => void log.push(`changed ${game}`),
    };
    const mod = { name: 'hair', version: '1.0', nexusId: null } as Entry;
    await choosePage(host, mod);
    const pick = (at: number) => asked[at].onpick!(asked[at].find?.('hair')[0] ?? asked[at].items![1]);
    expect(asked[0].value).toBe('hair');
    pick(0);
    await vi.waitFor(() => expect(asked).toHaveLength(2));
    expect(asked[1].active).toBe('20');
    pick(1);
    await vi.waitFor(() => expect(log.at(-1)).toBe('changed Alba'));
    expect(log[0]).toBe('set_nexus_page {"name":"hair","nexusId":2,"fileId":20,"version":"1.0"}');
    // (no files to pick from: the page alone)
    files = null;
    pick(0);
    await vi.waitFor(() => expect(log).toHaveLength(6));
    expect(log[3]).toBe('set_nexus_page {"name":"hair","nexusId":2,"fileId":null,"version":null}');
  });
});
