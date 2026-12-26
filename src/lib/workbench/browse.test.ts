import { describe, expect, it } from 'vitest';

import {
  NexusBrowse,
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
  pages: {},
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

  it('turns Installed and Not Installed off for each other, and reads State.toml with unknown names as defaults', () => {
    expect(toggled(['installed', 'hasUpdate'], 'notInstalled')).toEqual(['hasUpdate', 'notInstalled']);
    expect(toggled(['hasUpdate'], 'hasUpdate')).toEqual([]);
    expect(
      choiceOf({ show: 'history', only: ['installed', 'nonsense'], sort: 'odd', hidden: [4], pages: { history: 3 } }),
    ).toEqual({
      show: 'history',
      only: ['installed'],
      sort: 'endorsements',
      hidden: [4],
      pages: { history: 3 },
    });
    expect(choiceOf(undefined).show).toBe('all');
  });

  it('keeps the page of each source and of a search, until other filters or another order make other pages', () => {
    const browse = new NexusBrowse({} as BrowseHost);
    browse.turn('g', '', 4);
    browse.choose('g', { show: 'history' });
    expect(browse.pageAt('g', '')).toBe(1);
    browse.turn('g', '', 2);
    browse.turn('g', 'sword', 3);
    expect(['', 'sword', 'swor'].map((s) => browse.pageAt('g', s))).toEqual([2, 3, 1]);
    browse.setHidden('g', 7, true);
    browse.choose('g', { show: 'all' });
    expect(browse.pageAt('g', '')).toBe(4);
    const again = new NexusBrowse({} as BrowseHost);
    again.restore(browse.saved(), 40);
    expect([again.pageAt('g', ''), again.perPage]).toEqual([4, 40]);
    again.choose('g', { sort: 'name' });
    expect(again.pageAt('g', '')).toBe(1);
  });

  it('keeps the first mod of a page in view when the pages get another size', () => {
    const browse = new NexusBrowse({} as BrowseHost);
    browse.restore(undefined, 33); // (no size there is)
    expect(browse.perPage).toBe(80);
    browse.turn('g', '', 4); // (from the 241st)
    browse.setPerPage(40);
    expect(browse.pageAt('g', '')).toBe(7);
    browse.setPerPage(0);
    expect(browse.pageAt('g', '')).toBe(1);
  });
});
