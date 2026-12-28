import { invoke } from '@tauri-apps/api/core';
import { beforeEach, describe, expect, it, vi } from 'vitest';

import {
  NexusBrowse,
  allowed,
  choiceOf,
  goneCards,
  orderOf,
  questionOf,
  rows,
  sortsOf,
  tabId,
  toggled,
  tooShort,
  withFacts,
  type BrowseChoice,
  type BrowseFacts,
  type BrowseHost,
} from './browse.svelte';
import type { DownloadHistory, NexusCard, NexusQuery } from '#lib/types.ts';

vi.mock('@tauri-apps/api/core', () => ({ invoke: vi.fn() }));
vi.mock('#lib/log.ts', () => ({ log: { warn: vi.fn() } }));

const card = (modId: number, name: string, more: Partial<NexusCard> = {}): NexusCard => ({
  modId,
  name,
  summary: null,
  author: null,
  version: null,
  endorsements: 0,
  downloads: 0,
  thumbnailUrl: null,
  createdAt: null,
  updatedAt: null,
  downloaded: null,
  tracked: false,
  endorsed: false,
  adult: false,
  ...more,
});
const facts: BrowseFacts = {
  installed: new Map([
    [1, ['Alpha']],
    [9, ['Gone Mod']],
  ]),
  updates: new Set([1]),
  tracked: new Set([2]),
  endorsed: null,
  required: new Set([3]),
  gone: new Set([9]),
};
const cards = [
  card(1, 'Alpha', { endorsements: 5, downloaded: '2026-01-01T00:00:00Z' }),
  card(2, 'Beta', { endorsements: 9, author: 'Someone' }),
  card(3, 'Gamma', { endorsements: 1, endorsed: true, downloaded: '2026-06-01T00:00:00Z' }),
];
const choice = (c: Partial<BrowseChoice> = {}): BrowseChoice => ({
  show: 'all',
  only: [],
  sort: 'endorsements',
  hidden: [],
  places: {},
  ...c,
});
const names = (c: Partial<BrowseChoice>, search = '', showHidden = false) =>
  rows(withFacts(cards, facts), choice(c), facts, search, showHidden).map((r) => r.name);

describe('the Nexus Mods tab', () => {
  it('goes on with a game that moved to another library, its tab and choices with it', () => {
    const browse = new NexusBrowse({} as BrowseHost);
    browse.tabs = { [tabId('a/Alba')]: 'a/Alba', [tabId('a/Brin')]: 'a/Brin' };
    browse.choose('a/Alba', { sort: 'name' });
    browse.gameMoved('a/Alba', 'b/Alba');
    expect(browse.tabs).toEqual({ [tabId('b/Alba')]: 'b/Alba', [tabId('a/Brin')]: 'a/Brin' });
    expect([browse.choice('b/Alba').sort, browse.choice('a/Alba').sort]).toEqual(['name', 'endorsements']);
  });

  it('gives the tab open at the last start back, while its game is there', () => {
    const browse = new NexusBrowse({ current: null, nexusDomain: null } as unknown as BrowseHost);
    const id = tabId('a/Alba');
    expect(browse.restored(id, [{ id: 'a/Brin', name: 'Brin' }])).toBeNull();
    expect(browse.restored(id, [{ id: 'a/Alba', name: 'Alba' }])?.label).toBe('Nexus Mods: Alba');
    browse.shown(id); // (its game isn't the one shown yet: read once it is)
    expect(browse.view('a/Alba', '')).toMatchObject({ cards: [], total: null, read: { state: 'reading' } });
  });

  it('narrows the history itself: filters that combine, the search, the order', () => {
    expect(names({})).toEqual(['Beta', 'Alpha', 'Gamma']);
    expect(names({ show: 'history' })).toEqual(['Alpha', 'Gamma']);
    expect(names({ show: 'history', only: ['notInstalled'] })).toEqual(['Gamma']);
    expect(names({ show: 'tracked' })).toEqual(['Beta']);
    // (no endorsement list read: the page's own flag)
    expect(names({ show: 'endorsed' })).toEqual(['Gamma']);
    expect(names({ show: 'updates' })).toEqual(['Alpha']);
    expect(names({ only: ['required'] })).toEqual(['Gamma']);
    expect(names({ show: 'history', sort: 'downloaded' })).toEqual(['Gamma', 'Alpha']);
    expect(names({ sort: 'name' }, 'some')).toEqual(['Beta']);
  });

  it("marks the pages Nexus Mods no longer lists, and hides what's hidden", () => {
    expect(goneCards(facts, () => 'Gone Mod')).toMatchObject([
      { modId: 9, name: 'Gone Mod', gone: true, installed: ['Gone Mod'] },
    ]);
    expect(names({ hidden: [2] })).toEqual(['Alpha', 'Gamma']);
    expect(names({ hidden: [2] }, '', true)).toContain('Beta');
  });

  const shown = { shown: true, blurred: false };
  const hiddenAdult = { shown: false, blurred: false };
  const ask = (c: Partial<BrowseChoice>, search = '', adult = shown, f = facts, showHidden = false) =>
    questionOf(choice(c), f, search, showHidden, adult);

  it('asks Nexus Mods for certain mods by their numbers, and for all without', () => {
    expect(ask({}, ' Lux a VIA')?.question).toEqual({
      search: 'lux via',
      only: undefined,
      sort: 'endorsements',
      without: [],
    });
    expect(ask({ show: 'tracked' })?.question.only).toEqual([2]);
    expect(ask({ show: 'tracked', only: ['installed'] })?.question.only).toEqual([]); // (nothing: nothing is asked)
    expect(ask({ only: ['installed'] })?.question.only).toEqual([1, 9]);
    expect(ask({ show: 'endorsed' })).toBeNull(); // (the list isn't known)
    expect([tooShort('a b'), tooShort('ab'), tooShort(' ')]).toEqual([true, false, false]);
  });

  it('leaves the hidden and the installed mods out of what is asked, not out of which list it is', () => {
    const before = ask({ only: ['notInstalled'], hidden: [4] })!;
    expect(before.question.without).toEqual([4, 1, 9]);
    const more = { ...facts, installed: new Map([...facts.installed, [5, ['New']]]) };
    const after = ask({ only: ['notInstalled'], hidden: [4, 6] }, '', shown, more)!;
    expect(after.key).toBe(before.key); // (hiding or installing one doesn't ask again)
    expect(ask({ hidden: [4] }, '', shown, facts, true)!.question.without).toEqual([]);
    expect(ask({ hidden: [4] }, '', shown, facts, true)!.key).not.toBe(ask({ hidden: [4] })!.key);
  });

  it('asks without adult mods unless the account shows them, but for the installed ones of a list', () => {
    expect(ask({}, '', hiddenAdult)?.question).toMatchObject({ hideAdult: true, adultToo: [] });
    expect(ask({ only: ['installed'] }, '', hiddenAdult)?.question).toMatchObject({ adultToo: [1, 9] });
    expect(ask({})?.question.hideAdult).toBeUndefined();
    const adult = card(5, 'Red', { adult: true, thumbnailUrl: 'red.png' });
    const installed = new Set([1]);
    expect([adult, card(1, 'Alpha', { adult: true }), cards[1]].map((c) => allowed(c, hiddenAdult, installed))).toEqual(
      [false, true, true],
    );
    const picture = (account: typeof shown) => new NexusBrowse({ adult: account } as BrowseHost).picture(adult);
    expect([hiddenAdult, shown, { shown: true, blurred: true }].map(picture)).toEqual([null, 'red.png', null]);
  });

  it('sorts by the last download only in the history: Nexus Mods does not know it', () => {
    expect(orderOf({ show: 'all', sort: 'downloaded' })).toBe('endorsements');
    expect(orderOf({ show: 'history', sort: 'downloaded' })).toBe('downloaded');
    expect(sortsOf('all').map((s) => s.id)).not.toContain('downloaded');
    expect(sortsOf('history')).toHaveLength(sortsOf('all').length + 1);
  });

  it('turns Installed and Not Installed off for each other, and reads State.toml with unknown names as defaults', () => {
    expect(toggled(['installed', 'hasUpdate'], 'notInstalled')).toEqual(['hasUpdate', 'notInstalled']);
    expect(toggled(['hasUpdate'], 'hasUpdate')).toEqual([]);
    expect(
      choiceOf({
        show: 'history',
        only: ['installed', 'nonsense'],
        sort: 'odd',
        hidden: [4],
        places: { history: 3, all: -5, tracked: 1.5 },
      }),
    ).toEqual({
      show: 'history',
      only: ['installed'],
      sort: 'endorsements',
      hidden: [4],
      places: { history: 3, all: 0, tracked: 1 },
    });
    expect(choiceOf(undefined).show).toBe('all');
  });

  it('keeps the place of each source and of a search, until other filters or another order make other pages', () => {
    const browse = new NexusBrowse({} as BrowseHost);
    browse.goTo('g', '', 240);
    browse.choose('g', { show: 'history' });
    expect(browse.firstOf('g', '')).toBe(0);
    browse.goTo('g', '', 80);
    browse.goTo('g', 'sword', 160);
    expect(['', 'sword', 'swor'].map((s) => browse.firstOf('g', s))).toEqual([80, 160, 0]);
    browse.setHidden('g', 7, true);
    browse.choose('g', { show: 'all' });
    expect(['', 'sword'].map((s) => browse.firstOf('g', s))).toEqual([240, 0]); // (the search's was the history's)
    const again = new NexusBrowse({} as BrowseHost);
    again.restore(browse.saved(), 40);
    expect([again.firstOf('g', ''), again.perPage]).toEqual([240, 40]);
    again.choose('g', { sort: 'endorsements', only: [] }); // (what is on already)
    expect(again.firstOf('g', '')).toBe(240);
    again.choose('g', { sort: 'name' });
    expect(again.firstOf('g', '')).toBe(0);
    again.restore(undefined, 33); // (no size there is)
    expect(again.perPage).toBe(40);
  });
});

describe('what the Nexus Mods tab asks for', () => {
  const LONG = 500;
  /** What was asked, in order. */
  let asked: [string, NexusQuery | undefined][] = [];
  let kept: DownloadHistory | null = null;
  let fails = false;
  const mods = () => asked.flatMap(([command, query]) => (command === 'nexus_mods' ? [query!] : []));

  beforeEach(() => {
    asked = [];
    fails = false;
    kept = { account: '11', cards: [], read: null, stopped: null, reading: null };
    vi.mocked(invoke).mockImplementation(async (command, args) => {
      const query = (args as { query?: NexusQuery }).query;
      asked.push([command, query]);
      if (fails) throw 'no connection';
      if (command === 'nexus_history') return kept;
      if (!query) return true;
      const all = query.only ?? Array.from({ length: LONG }, (_, i) => i + 1);
      const cards = all.filter((id) => !query.only || id !== 13).map((id) => card(id, `Mod ${id}`));
      return { cards: cards.slice(query.offset, query.offset + 80), total: cards.length };
    });
  });

  /** An open tab of the game `g`, filled. */
  async function opened() {
    const told: string[] = [];
    const host = {
      current: { game: { id: 'g', name: 'G' }, entries: [] },
      nexusDomain: 'g',
      downloads: {
        game: 'g',
        updates: {},
        pages: {},
        tracked: [],
        trackedIds: new Set(),
        endorsed: new Set(),
        refreshLists() {},
      },
      accountKnown: true,
      adult: { shown: true, blurred: false },
      readAdult: async () => {},
      openTab() {},
      notify: (_: string, message: string) => void told.push(message),
      call: async (command: string, args: Record<string, unknown>) => invoke(command, args),
    };
    const browse = new NexusBrowse(host as unknown as BrowseHost);
    await browse.open();
    return { browse, told, host };
  }
  /** Shows what the tab shows, and waits for the answer. */
  async function look(browse: NexusBrowse, search = '') {
    browse.look('g', search);
    await new Promise((done) => setTimeout(done));
    return browse.view('g', search);
  }

  it('asks for nothing before it is known who is signed in', async () => {
    const { browse, host } = await opened();
    host.accountKnown = false;
    browse.accountChanged();
    vi.mocked(invoke).mockClear();
    await look(browse);
    expect(invoke).not.toHaveBeenCalled();
    host.accountKnown = true;
    browse.accountChanged();
    await new Promise((done) => setTimeout(done));
    await look(browse);
    expect(vi.mocked(invoke).mock.calls.filter(([command]) => command === 'nexus_mods')).toHaveLength(1);
  });

  it('one request for the tab, one for a page further, none for a page seen', async () => {
    const { browse } = await opened();
    expect(browse.view('g', '').read.state).toBe('reading');
    const first = await look(browse);
    expect([first.cards.length, first.total, first.at.pages, mods().length]).toEqual([80, LONG, 7, 1]);
    browse.goTo('g', '', 80);
    expect((await look(browse)).cards[0].modId).toBe(81);
    browse.goTo('g', '', 0);
    await look(browse);
    expect(mods().map((q) => q.offset)).toEqual([0, 80]);
    await look(browse, 'mod');
    expect(mods()).toHaveLength(3);
    await look(browse, 'x'); // (one letter)
    expect(mods()).toHaveLength(3);
    browse.refresh('g');
    await look(browse);
    expect(mods()).toHaveLength(4);
  });

  it('two requests for a page of 160, and without a limit the next ones at the end of the list', async () => {
    const { browse } = await opened();
    browse.perPage = 160;
    expect((await look(browse)).cards).toHaveLength(160);
    expect(mods()).toHaveLength(2);
    browse.perPage = 0;
    const { cards } = await look(browse);
    expect([cards.length, mods().length]).toEqual([80, 2]);
    browse.cardsShown('g', '', cards.slice(0, 20)); // (not at its end)
    expect((await look(browse)).cards).toHaveLength(80);
    browse.cardsShown('g', '', cards.slice(-20));
    expect((await look(browse)).cards).toHaveLength(160);
    browse.cardsShown('g', '', browse.view('g', '').cards.slice(-20));
    expect((await look(browse)).cards).toHaveLength(240);
    expect(mods()).toHaveLength(3);
  });

  it('asks again for a list seen long ago, but not under someone who looks at it', async () => {
    const { browse } = await opened();
    await look(browse);
    const later = vi.spyOn(Date, 'now').mockReturnValue(Date.now() + 11 * 60_000);
    await look(browse);
    expect(mods()).toHaveLength(1);
    browse.lists.left(); // (another tab shows)
    await look(browse);
    expect(mods()).toHaveLength(2);
    later.mockRestore();
  });

  it('says why a list did not come, and asks again only when told to', async () => {
    const { browse } = await opened();
    fails = true;
    const { read } = await look(browse);
    expect(read).toMatchObject({ state: 'failed', why: 'no connection' });
    await look(browse);
    expect(mods()).toHaveLength(1);
    fails = false;
    if (read.state === 'failed') read.retry!();
    expect((await look(browse)).cards).toHaveLength(80);
    expect(mods()).toHaveLength(2);
  });

  it('shows the history without asking for the mods, and only the pages on the screen are asked for again', async () => {
    const day = '2026-01-01T00:00:00Z';
    kept!.cards = [card(12, 'Old Name', { downloaded: day }), card(13, 'Gone', { downloaded: day })];
    const { browse } = await opened();
    browse.choose('g', { show: 'history', sort: 'name' });
    const { cards, total } = await look(browse);
    expect([cards.map((c) => c.name), total, mods().length]).toEqual([['Gone', 'Old Name'], 2, 0]);
    browse.cardsShown('g', '', cards);
    browse.cardsShown('g', '', cards);
    const now = (await look(browse)).cards;
    expect(mods().map((q) => q.only)).toEqual([[13, 12]]);
    expect(now.map((c) => [c.name, c.gone, c.downloaded])).toEqual([
      ['Gone', true, day],
      ['Mod 12', false, day],
    ]);
  });

  it('looks up earlier downloads only when told to, and a download meanwhile is in once', async () => {
    const { browse, told } = await opened();
    browse.choose('g', { show: 'history' });
    await look(browse);
    expect(asked.map(([command]) => command)).toEqual(['nexus_history']);
    await browse.histories.start('g');
    await browse.histories.start('g'); // (it is under way)
    expect(asked.map(([command]) => command)).toEqual(['nexus_history', 'nexus_read_history']);
    const step = { account: '11', domain: 'g', cards: [], reading: null, ended: false, failed: null };
    browse.step({ ...step, cards: [card(5, 'Five', { downloaded: '2026-12-01T00:00:00Z' })] });
    browse.step({ ...step, cards: [card(5, 'Five', { downloaded: '2020-01-01T00:00:00Z' })], reading: [320, 500] });
    browse.step({ ...step, account: '22', cards: [card(6, 'Six', { downloaded: '2020-01-01T00:00:00Z' })] });
    expect(browse.histories.of('g')?.reading).toEqual([320, 500]);
    expect(browse.view('g', '').cards.map((c) => c.downloaded)).toEqual(['2026-12-01T00:00:00Z']);
    kept = { ...kept!, stopped: [320, 500] };
    browse.step({ ...step, ended: true, failed: 'no connection' });
    await look(browse);
    expect(told[0]).toContain('no connection');
    expect(browse.histories.of('g')).toMatchObject({ reading: null, stopped: [320, 500] });
  });
});
