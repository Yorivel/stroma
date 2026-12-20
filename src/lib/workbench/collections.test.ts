import { describe, expect, it, vi } from 'vitest';

vi.mock('#lib/dom.ts', () => ({ copyText: async () => {} }));

import { Collections, type CollectionsHost } from './collections.svelte';
import type { Downloads } from './downloads.svelte';
import type { CollectionDetails, CollectionMember, Game, GameView, PickItem, QuickRequest } from '#lib/types.ts';

const member = (modId: number, fileId: number, optional = false) =>
  ({ modId, fileId, name: `Mod ${modId}`, author: 'A', size: 1, optional }) as CollectionMember;
const details = (revision: number, members: CollectionMember[]) =>
  ({ slug: 'abc', name: 'Night City', revision, members }) as CollectionDetails;

/** Alba's Default profile open; mod 1 installed (file 10), mod 2 downloaded (file 20), mod 3 with another file in.
 *  The quick input answers each question with the next of `answers` (an id, or null to cancel). */
function host(answers: (string | null)[] = [], log: string[] = []) {
  const downloads = {
    game: 'Alba',
    view: {
      downloads: [
        { modId: 1, installed: [{ fileId: 10, name: 'One', version: '1' }], archives: [] },
        { modId: 2, installed: [], archives: [{ fileId: 20, file: 'two.zip' }] },
        { modId: 3, installed: [{ fileId: 31, name: 'Three' }], archives: [] },
      ],
    },
    archive: (file: string) => `D:\\dl\\${file}`,
    load: async () => void log.push('downloads'),
  } as unknown as Downloads;
  const calls: [string, unknown][] = [];
  const h: CollectionsHost = {
    call: async <T>(command: string, args?: Record<string, unknown>) => {
      calls.push([command, args]);
      return (command === 'installed_collections' ? [] : null) as T;
    },
    notify: (severity, message) => void log.push(`${severity}: ${message}`),
    current: {
      game: { id: 'Alba', profile: 'Default' },
      profiles: [{ name: 'Default' }, { name: 'Night City' }],
    } as unknown as GameView,
    ask: (request: QuickRequest) => {
      const id = answers.shift();
      if (id == null) request.oncancel?.();
      else request.onpick?.({ id, label: id } as PickItem);
    },
    games: [{ id: 'Alba', nexusDomain: 'alba' } as Game],
    account: null,
    downloads,
    openTab: (tab) => void log.push(`tab ${tab.id}`),
    openProfile: (game, profile) => void log.push(`profile ${game}:${profile}`),
    edit: async (command, args) => void log.push(`${command} ${JSON.stringify(args)}`),
    createProfile: async (name) => void log.push(`new profile ${name}`),
    installMods: async (files) => void log.push(`install ${files?.join(',')}`),
    getFile: async (modId, fileId) => void log.push(`get ${modId}/${fileId}`),
    cleanUpUnusedMods: async (outdated) => void log.push(`clean ${Object.keys(outdated ?? {}).join(',')}`),
  };
  return { h, calls, log };
}

describe('Collections', () => {
  it("tells each mod's state from the game's downloads", () => {
    const c = new Collections(host().h);
    expect(c.memberState(member(1, 10))).toEqual({ kind: 'installed', name: 'One', version: '1' });
    expect(c.memberState(member(2, 20))).toEqual({ kind: 'downloaded', file: 'D:\\dl\\two.zip' });
    expect(c.memberState(member(3, 30))).toEqual({ kind: 'other', name: 'Three' });
    expect(c.memberState(member(4, 40))).toEqual({ kind: 'missing' });
  });

  it('installs into a new profile (its name kept free), the optional mods asked, signed out: the list alone', async () => {
    const { h, calls, log } = host(['new', 'yes']);
    const c = new Collections(h);
    await c.install('Alba', details(2, [member(1, 10), member(2, 20), member(4, 40, true)]));
    expect(calls.map(([command]) => command)).not.toContain('collection_plan');
    expect(log).toEqual([
      'new profile Night City (2)',
      'install D:\\dl\\two.zip',
      'info: 1 mod of Night City to download from Nexus Mods',
      'downloads',
      'set_mod_enabled {"names":["One"],"enabled":true}',
    ]);
    expect(calls).toContainEqual([
      'record_collection',
      { game: 'Alba', profile: 'Default', slug: 'abc', name: 'Night City', revision: 2 },
    ]);
  });

  it('stops when the profile question or an optional mod is cancelled', async () => {
    for (const answers of [[null], ['current', null]]) {
      const { h, log } = host(answers);
      await new Collections(h).install('Alba', details(2, [member(1, 10), member(4, 40, true)]));
      expect(log).toEqual([]);
    }
  });

  it("reads an older installed revision's mods once, and updates: the gone ones off, then cleaned up", async () => {
    const { h, calls, log } = host();
    const c = new Collections(h);
    c.installed = [{ profile: 'Default', slug: 'abc', name: 'Night City', revision: 1, latest: 2 }];
    const tab = { game: 'Alba', card: details(2, []), details: details(2, [member(2, 20)]) };
    h.call = async <T>(command: string, args?: Record<string, unknown>) => {
      calls.push([command, args]);
      return (command === 'collection_revision' ? [member(1, 10)] : null) as T;
    };
    await c.readOld(tab);
    await c.readOld(tab);
    expect(calls.filter(([command]) => command === 'collection_revision')).toHaveLength(1);
    expect(c.old(tab)).toEqual([member(1, 10)]);
    await c.update('Alba', tab.details);
    expect(log).toEqual([
      'set_mod_enabled {"names":["One"],"enabled":false}',
      'install D:\\dl\\two.zip',
      'downloads',
      'clean One',
    ]);
  });

  it("gives a collection's menu its page's links", () => {
    const c = new Collections(host().h);
    const labels = c.menu('Alba', 'abc', () => {}).map((e) => (typeof e === 'object' ? e.label : '-'));
    expect(labels).toEqual(['Open', '-', 'Open on Nexus Mods', 'Copy Link']);
    const unknown = c.menu('Gone', 'abc', () => {});
    expect(unknown.some((e) => typeof e === 'object' && e.label === 'Copy Link' && e.disabled)).toBe(true);
  });
});
