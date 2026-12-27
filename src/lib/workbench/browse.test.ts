import { describe, expect, it } from 'vitest';

import {
  NexusBrowse,
  allowed,
  choiceOf,
  rows,
  tabId,
  toggled,
  withFacts,
  type BrowseChoice,
  type BrowseFacts,
  type BrowseHost,
} from './browse.svelte';
import type { NexusCard } from '#lib/types.ts';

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
  rows(
    withFacts(cards, facts, true, () => 'Gone Mod'),
    choice(c),
    facts,
    search,
    showHidden,
  ).map((r) => r.name);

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
    expect(browse.reads).toEqual({});
  });

  it('shows one source, narrowed by filters that combine, most endorsed first', () => {
    expect(names({})).toEqual(['Beta', 'Alpha', 'Gamma', 'Gone Mod']);
    expect(names({ show: 'history' })).toEqual(['Alpha', 'Gamma']);
    expect(names({ show: 'history', only: ['notInstalled'] })).toEqual(['Gamma']);
    expect(names({ show: 'tracked' })).toEqual(['Beta']);
    // (no endorsement list read: the scan's own flags)
    expect(names({ show: 'endorsed' })).toEqual(['Gamma']);
    expect(names({ show: 'updates' })).toEqual(['Alpha']);
    expect(names({ only: ['required'] })).toEqual(['Gamma']);
    expect(names({ show: 'history', sort: 'downloaded' })).toEqual(['Gamma', 'Alpha']);
    expect(names({ sort: 'name' }, 'some')).toEqual(['Beta']);
  });

  it("marks installed mods Nexus Mods no longer lists, once a scan read every page, and hides what's hidden", () => {
    const gone = withFacts(cards, facts, true, () => 'Gone Mod').find((c) => c.modId === 9);
    expect(gone).toMatchObject({ gone: true, installed: ['Gone Mod'] });
    expect(withFacts(cards, facts, false, () => '').some((c) => c.modId === 9)).toBe(false);
    expect(names({ hidden: [2] })).toEqual(['Alpha', 'Gamma', 'Gone Mod']);
    expect(names({ hidden: [2] }, '', true)).toContain('Beta');
  });

  it('leaves adult mods out unless the account shows them, but for the installed ones, and says how many', () => {
    const adult = card(5, 'Red', { adult: true, thumbnailUrl: 'red.png' });
    const own = card(1, 'Alpha', { adult: true });
    const hidden = { shown: false, blurred: false };
    const installed = new Set([1]);
    expect([adult, own, cards[1]].map((c) => allowed(c, hidden, installed))).toEqual([false, true, true]);
    expect(allowed(adult, { shown: true, blurred: true }, installed)).toBe(true);
    let account = hidden;
    const browse = new NexusBrowse({
      current: { game: { id: 'g' }, entries: [{ name: 'Alpha', nexusId: 1 }] },
      downloads: { updates: {}, tracked: null, endorsed: null, pages: {} },
      get adult() {
        return account;
      },
    } as unknown as BrowseHost);
    browse.catalogues = { g: { cards: [own, adult, cards[1]], scanned: 1, failed: null, scanning: null } };
    const names = () => browse.rows('g', '').map((c) => c.name);
    expect([names(), browse.adultHidden('g')]).toEqual([['Beta', 'Alpha'], 1]);
    expect(browse.catalogueShown('g')?.cards.map((c) => c.modId)).toEqual([1, 2]);
    const red = { ...adult, installed: [], update: false, gone: false };
    expect(browse.picture(red)).toBeNull();
    account = { shown: true, blurred: false };
    expect([names().length, browse.adultHidden('g'), browse.picture(red)]).toEqual([3, 0, 'red.png']);
    account = { shown: true, blurred: true };
    expect(browse.picture(red)).toBeNull();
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
