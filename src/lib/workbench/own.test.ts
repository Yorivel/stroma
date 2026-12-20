import { describe, expect, it } from 'vitest';

import { ownEntries, ownText, type OwnHost } from './own';
import type { MenuEntry, Profile, QuickRequest } from '#lib/types.ts';

const profile = (name: string, saves: boolean, kept = false): Profile => ({
  name,
  enabledCount: 0,
  own: [
    { kind: 'saves', on: saves, kept },
    { kind: 'settings', on: false, kept: false },
  ],
});

function host(profiles: Profile[], sure = true) {
  const asked: QuickRequest[] = [];
  const edits: [string, Record<string, unknown>][] = [];
  const h: OwnHost = {
    profiles,
    running: false,
    ask: (r) => void asked.push(r),
    confirm: async () => sure,
    edit: async (command, args) => void edits.push([command, args]),
    reveal: () => {},
  };
  return { h, asked, edits };
}
const item = (entries: MenuEntry[], label: string) =>
  entries.find((e): e is Exclude<MenuEntry, 'separator'> => typeof e === 'object' && e.label === label)!;

describe('a profile’s own saves and settings', () => {
  it('ticks what it has, asks how own ones start, offers the kept ones', () => {
    const p = profile('P', false, true);
    const { h, asked, edits } = host([p, profile('Q', true)]);
    const entries = ownEntries(h, p);
    expect([item(entries, 'Own Saves').checked, item(entries, 'Own Settings').checked]).toEqual([false, false]);
    item(entries, 'Own Saves').run();
    expect(asked[0].items?.map((i) => i.id)).toEqual(['empty', 'copy', 'kept']);
    asked[0].onpick?.(asked[0].items![1]);
    expect(edits).toEqual([['set_own_folders', { name: 'P', kind: 'saves', on: true, start: 'copy' }]]);
    expect(ownEntries(h, { ...p, own: [] })).toEqual([]);
    expect(item(ownEntries(host([p]).h, p), 'Copy Saves To').disabled).toBe(true);
  });

  it('asks where own ones go when turned off, and copies saves once confirmed', async () => {
    const p = profile('P', true);
    const { h, asked, edits } = host([p, profile('Q', false)]);
    const entries = ownEntries(h, p);
    item(entries, 'Own Saves').run();
    asked[0].onpick?.(asked[0].items![1]);
    expect(edits[0]).toEqual(['set_own_folders', { name: 'P', kind: 'saves', on: false, merge: true }]);
    const to = item(entries, 'Copy Saves To')
      .submenu!.filter((e) => typeof e === 'object')
      .map((e) => e.label);
    expect(to).toEqual(['Q', 'Shared Saves']);
    item(item(entries, 'Copy Saves To').submenu!, 'Shared Saves').run();
    await Promise.resolve();
    await Promise.resolve();
    expect(edits[1]).toEqual(['copy_saves', { from: 'P', to: null }]);
    expect(ownText(p)).toBe('own saves');
  });
});
