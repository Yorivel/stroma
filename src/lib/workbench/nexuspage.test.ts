import { describe, expect, it, vi } from 'vitest';
import { choosePage, pageIn, type NexusPageHost } from './nexuspage';
import { NexusLists } from './nexuslists.svelte';
import type { Entry, GameView, ModFile, NexusCard, NexusQuery, QuickRequest } from '#lib/types.ts';

vi.mock('#lib/log.ts', () => ({ log: { warn: vi.fn() } }));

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

  it('asks Nexus Mods once the typing stops, and says how that stands before it says that none match', async () => {
    vi.useFakeTimers();
    const asked: QuickRequest[] = [];
    const queries: NexusQuery[] = [];
    let answer: () => NexusCard[] = () => [cards[1], cards[0]];
    const host = {
      current: { game: { id: 'Alba', profile: 'P' }, entries: [] } as unknown as GameView,
      ask: (request: QuickRequest) => void asked.push(request),
      nexusDomain: 'alba',
      adultShown: false,
      lists: new NexusLists(async (_, query) => {
        queries.push(query);
        await new Promise((done) => setTimeout(done, 50));
        const found = answer();
        return { cards: found, total: found.length };
      }),
    };
    await choosePage(host as unknown as NexusPageHost, { name: 'hair', nexusId: null } as Entry);
    const [{ busy, find, noMatches, ontype }] = asked;
    const says = () => (noMatches as () => string)();
    expect([find!('hair'), busy!(), says()]).toEqual([[], true, 'Looking on Nexus Mods...']);
    await vi.runAllTimersAsync();
    expect(find!('hair').map((i) => i.label)).toEqual(['Hair Pack', 'Better Hair']);
    expect(queries).toMatchObject([{ search: 'hair', hideAdult: true, offset: 0 }]);
    // (each letter on its way asks nothing)
    answer = () => [];
    for (const typed of ['hai', 'ha', 'h', 'ro', 'roa']) ontype!(typed);
    expect([find!('roa'), busy!()]).toEqual([[], true]);
    await vi.runAllTimersAsync();
    expect(queries.map((q) => q.search)).toEqual(['hair', 'roa']);
    expect([busy!(), says()]).toEqual([false, 'No matching mods. Paste the link of its page']);
    find!('h');
    expect([busy!(), says()]).toEqual([false, 'Type at least two letters of a word. Paste the link of its page']);
    answer = () => {
      throw 'no connection';
    };
    ontype!('roads');
    await vi.runAllTimersAsync();
    expect(find!('roads')).toEqual([]);
    expect(says()).toBe("Nexus Mods couldn't be asked: no connection. Paste the link of its page");
    // (a pasted link: that page alone, by its number until its name is there)
    answer = () => [cards[2]];
    const link = 'https://www.nexusmods.com/alba/mods/3';
    ontype!(link);
    expect(find!(link).map((i) => i.label)).toEqual(['Mod 3']);
    await vi.runAllTimersAsync();
    expect(find!(link).map((i) => i.label)).toEqual(['Roads']);
    expect(queries.at(-1)).toMatchObject({ only: [3] });
    vi.useRealTimers();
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
      adultShown: true,
      lists: new NexusLists(async () => ({ cards: [cards[1], cards[0]], total: 2 })),
      filesOf: async () => files,
      edit: async (command, args) => {
        log.push(`${command} ${JSON.stringify(args)}`);
        return {} as GameView;
      },
      changed: async (game) => void log.push(`changed ${game}`),
    };
    const mod = { name: 'hair', version: '1.0', nexusId: null } as Entry;
    await choosePage(host, mod);
    await vi.waitFor(() => expect(asked[0].find!('hair')).toHaveLength(2));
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
