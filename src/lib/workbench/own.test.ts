import { describe, expect, it, vi } from 'vitest';

import {
  deleteSaves,
  openSave,
  ownEntries,
  ownForCopy,
  ownText,
  saveGroups,
  saveMenu,
  saveRows,
  type OwnHost,
  type SaveRow,
} from './own';
import { picks } from '#lib/picks.svelte.ts';
import type { GameView, MenuEntry, Profile, SavesView } from '#lib/types.ts';

const profile = (name: string, saves: boolean, kept = false): Profile => ({
  name,
  main: true,
  enabledCount: 0,
  locked: false,
  edited: false,
  basedOn: null,
  own: [
    { kind: 'saves', on: saves, kept },
    { kind: 'settings', on: false, kept: false },
  ],
});

function host(profiles: Profile[], sure = true, there: string[] = []) {
  const edits: [string, Record<string, unknown>][] = [];
  const questions: string[] = [];
  const h: OwnHost = {
    profiles,
    target: { game: 'l/G', profile: 'P' },
    running: false,
    confirm: async (message, detail) => {
      questions.push(`${message} ${detail}`);
      return sure;
    },
    replaced: async () => there,
    edit: async (command, args) => void edits.push([command, args]),
    reveal: () => {},
    openText: (target, name) => void edits.push(['open', { ...target, name }]),
    act: async (target, files, action, to) => void edits.push([action, { ...target, files, to }]),
  };
  return { h, edits, questions };
}
/** Picks the card's row `at`, and lets what follows run. */
const pick = async (at: number) => {
  await picks.answer(picks.now!, [picks.now!.rows[at].id]);
  await new Promise((done) => setTimeout(done));
};
const item = (entries: MenuEntry[], label: string) =>
  entries.find((e): e is Exclude<MenuEntry, 'separator'> => typeof e === 'object' && e.label === label)!;

describe('a profile’s own saves and settings', () => {
  it("gives a collection's copy saves and Game Output of its own, unless it has them or the game names none", async () => {
    const { h, edits } = host([]);
    const basedOn = { collections: ['Theirs'], original: 'Theirs' };
    const target = { game: 'l/G', profile: 'Copy' };
    const view = {} as GameView;
    const gets = (p: Profile) => ownForCopy(async (...e) => h.edit(...e).then(() => view), p, target);
    const output = (on: boolean) => ({ kind: 'output' as const, on, kept: false });
    expect(await gets(profile('Copy', false))).toEqual({ view: null, saves: false });
    expect(await gets({ ...profile('Copy', true), basedOn })).toEqual({ view: null, saves: false });
    expect(await gets({ ...profile('Copy', false), basedOn, own: [output(true)] })).toEqual({
      view: null,
      saves: false,
    });
    expect(edits).toEqual([]);
    expect(await gets({ ...profile('Copy', true), basedOn, own: [output(false)] })).toEqual({ view, saves: false });
    const both = { ...profile('Copy', false), basedOn };
    expect(await gets({ ...both, own: [...both.own, output(false)] })).toEqual({ view, saves: true });
    const own = { name: 'Copy', on: true };
    expect(edits.map(([, args]) => args)).toEqual([
      { ...own, kind: 'output', start: 'copy' },
      { ...own, kind: 'output', start: 'copy' },
      { ...own, kind: 'saves', start: 'empty' },
    ]);
  });

  it('switches Game Output as one thing, in its words', async () => {
    const p = { ...profile('P', false), own: [{ kind: 'output' as const, on: true, kept: false }] };
    const { h, edits, questions } = host([p], true, ['a.ini']);
    const entries = ownEntries(h, p);
    expect(entries.flatMap((e) => (typeof e === 'object' ? [e.label] : []))).toEqual([
      'Own Game Output',
      'Open Game Output Folder',
    ]);
    item(entries, 'Own Game Output').run();
    expect(picks.now!.rows.map((r) => r.label)).toEqual([
      'Keep It Aside',
      'Move It into the Shared Game Output',
      'Delete It',
    ]);
    await pick(1);
    expect(questions[0]).toContain("The shared Game Output already has 'a.ini'");
    expect(edits).toEqual([['set_own_folders', { name: 'P', kind: 'output', on: false, off: 'merge' }]]);
    expect(ownText(p)).toBe('own Game Output');
  });

  it('ticks what it has, asks how own ones start, offers the kept ones', async () => {
    const p = profile('P', false, true);
    const { h, edits } = host([p, profile('Q', true)]);
    const entries = ownEntries(h, p);
    expect([item(entries, 'Own Saves').checked, item(entries, 'Own Settings').checked]).toEqual([false, false]);
    item(entries, 'Own Saves').run();
    expect(picks.now!.rows.map((r) => r.id)).toEqual(['empty', 'copy', 'kept']);
    await pick(1);
    expect(edits).toEqual([['set_own_folders', { name: 'P', kind: 'saves', on: true, start: 'copy' }]]);
    expect(ownEntries(h, { ...p, own: [] })).toEqual([]);
    expect(item(ownEntries(host([p]).h, p), 'Copy Saves To').disabled).toBe(true);
  });

  it('asks where own ones go when turned off, and copies saves', async () => {
    const p = profile('P', true);
    const { h, edits } = host([p, profile('Q', false)]);
    const entries = ownEntries(h, p);
    item(entries, 'Own Saves').run();
    await pick(1);
    await vi.waitFor(() =>
      expect(edits[0]).toEqual(['set_own_folders', { name: 'P', kind: 'saves', on: false, off: 'merge' }]),
    );
    const to = item(entries, 'Copy Saves To')
      .submenu!.filter((e) => typeof e === 'object')
      .map((e) => e.label);
    expect(to).toEqual(['Q', 'Shared Saves']);
    item(item(entries, 'Copy Saves To').submenu!, 'Shared Saves').run();
    await vi.waitFor(() => expect(edits[1]).toEqual(['copy_saves', { from: 'P', to: null }]));
    expect(ownText(p)).toBe('own saves');
  });

  it('asks before it replaces saves, naming them, and only then', async () => {
    const p = profile('P', true);
    for (const [there, sure, asks, copies] of [
      [[], false, 0, 1],
      [['1.sav'], false, 1, 0],
      [['1.sav', '2.sav'], true, 1, 1],
    ] as [string[], boolean, number, number][]) {
      const { h, edits, questions } = host([p, profile('Q', true)], sure, there);
      item(item(ownEntries(h, p), 'Copy Saves To').submenu!, 'Q').run();
      await new Promise((done) => setTimeout(done));
      expect([questions.length, edits.length]).toEqual([asks, copies]);
      for (const name of there) expect(questions[0]).toContain(name);
    }
  });

  it('opens a settings text here, and shows anything else in File Explorer', () => {
    const p = profile('P', true);
    const { h, edits } = host([p]);
    const row = (kind: 'saves' | 'settings', name: string, folder = false) =>
      ({ kind, item: { name, path: `C:\\S\\${name}`, folder } }) as SaveRow;
    openSave(h, row('settings', 'user.settings'));
    openSave(h, row('settings', 'cache.bin'));
    openSave(h, row('saves', 'notes.json'));
    openSave(h, { kind: 'settings' } as SaveRow); // (the group)
    expect(edits.map(([what]) => what)).toEqual(['open', 'reveal', 'reveal']);
    expect(edits[0][1]).toMatchObject({ profile: 'P', name: 'user.settings' });
    const labels = (r: SaveRow) => saveMenu(h, p, r, () => {}).map((e) => typeof e === 'object' && e.label);
    expect(labels(row('settings', 'user.settings'))[0]).toBe('Open');
    expect(labels(row('settings', 'cache.bin'))).not.toContain('Open');
  });

  it('deletes own ones only once confirmed', async () => {
    const p = profile('P', true);
    for (const sure of [false, true]) {
      const { h, edits } = host([p], sure);
      item(ownEntries(h, p), 'Own Saves').run();
      expect(picks.now!.rows.map((r) => r.id)).toEqual(['keep', 'merge', 'delete']);
      await pick(2);
      expect(edits).toEqual(sure ? [['set_own_folders', { name: 'P', kind: 'saves', on: false, off: 'delete' }]] : []);
    }
  });

  it('lists the saves view’s files under their kinds, with a menu for each', async () => {
    const view = {
      profile: 'P',
      copies: [],
      kinds: [
        {
          kind: 'saves' as const,
          own: true,
          items: [{ name: 'Save1', path: 'C:\\s\\Save1', folder: true, modified: null, size: 2048, parts: [] }],
        },
        { kind: 'settings' as const, own: false, items: [] },
      ],
    };
    const rows = saveRows(view, {});
    expect(rows.map((r) => [r.label, r.description, r.badge, r.aside])).toEqual([
      ['Saves', "P's own", 1, undefined],
      ['Save1', undefined, undefined, '2 KB'],
      ['Settings', 'shared', 0, undefined],
    ]);
    expect(saveRows(view, { 'k:saves': true }).map((r) => r.label)).toEqual(['Saves', 'Settings']);
    const p = profile('P', true);
    const { h, edits } = host([p, profile('Q', false)]);
    const menu = saveMenu(h, p, rows[1], () => {});
    expect(item(item(menu, 'Copy To').submenu!, 'Q').label).toBe('Q');
    item(item(menu, 'Copy To').submenu!, 'Shared Saves').run();
    item(menu, 'Delete').run();
    await new Promise((done) => setTimeout(done));
    expect(edits.toSorted(([a], [b]) => a.localeCompare(b))).toEqual([
      ['copy-to', { game: 'l/G', profile: 'P', files: [{ kind: 'saves', path: 'C:\\s\\Save1' }], to: null }],
      ['delete', { game: 'l/G', profile: 'P', files: [{ kind: 'saves', path: 'C:\\s\\Save1' }], to: undefined }],
    ]);
    expect(
      item(
        saveMenu(h, p, rows[2], () => {}),
        'Own Saves',
      ).checked,
    ).toBe(true);
  });

  it('says what a save needs that would not load, and turns on what is there of it', async () => {
    const save = (name: string) => ({
      name,
      path: `C:\\s\\${name}`,
      folder: false,
      size: 1,
      modified: null,
      parts: [],
    });
    const view: SavesView = {
      profile: 'P',
      copies: [],
      kinds: [{ kind: 'saves', own: true, items: [save('1.ess'), save('2.ess'), save('3.ess')] }],
    };
    const off = { name: 'Off.esp', off: true, ofMod: null };
    const other = { name: 'Other.esp', off: false, ofMod: 'A Mod' };
    const gone = { name: 'Gone.esp', off: false, ofMod: null };
    const rows = saveRows(view, {}, { 'C:\\s\\1.ess': [off, other, gone], 'C:\\s\\2.ess': [gone] });
    expect(rows.map((r) => r.mark?.title)).toEqual([
      undefined,
      "Made with 3 plugins that aren't loaded now. What it has from there is lost when you play on:\n" +
        "Off.esp (off)\nOther.esp (its mod 'A Mod' is off)\nGone.esp (in none of your mods)",
      "Made with a plugin that isn't loaded now. What it has from there is lost when you play on:\n" +
        'Gone.esp (in none of your mods)',
      undefined,
    ]);
    const p = profile('P', true);
    const { h, edits } = host([p]);
    const menu = saveMenu(h, p, rows[1], () => {});
    item(menu, "Turn On the Mod 'A Mod'").run();
    item(menu, "Turn On the Plugin 'Off.esp'").run();
    expect(edits).toEqual([
      ['set_mod_enabled', { names: ['A Mod'], enabled: true }],
      ['set_plugins_enabled', { names: ['Off.esp'], enabled: true }],
    ]);
    // (nothing to turn on for one that is gone)
    expect(saveMenu(h, p, rows[2], () => {})[0]).toMatchObject({ label: 'Reveal in File Explorer' });
  });

  it('says which mods a save was made with, and turns on those that are off', () => {
    const save = (name: string) => ({
      name,
      path: `C:\\s\\${name}`,
      folder: false,
      size: 1,
      modified: null,
      parts: [],
    });
    const view: SavesView = {
      profile: 'P',
      copies: [],
      kinds: [
        { kind: 'saves', own: true, items: [save('1'), save('2'), save('3'), save('4')] },
        { kind: 'settings', own: true, items: [save('a.ini')] },
      ],
    };
    const same = { mods: 0, off: [], gone: [], changed: [], added: [], reordered: false };
    const other = {
      mods: 5,
      off: ['Swords', 'Shields'],
      gone: ['Maps'],
      changed: [{ name: 'Roads', then: '1.0', now: null }],
      added: ['Trees'],
      reordered: true,
    };
    const made = {
      'C:\\s\\1': other,
      'C:\\s\\2': { ...same, mods: 1 },
      'C:\\s\\3': { ...same, off: ['Swords'], mods: 1 },
    };
    const rows = saveRows(view, {}, {}, made);
    expect(rows.slice(1, 5).map((r) => r.description)).toEqual([
      '2 mods off, 1 mod gone, 1 other version',
      undefined,
      '1 mod off',
      undefined,
    ]);
    expect(rows[1].title).toBe(
      'C:\\s\\1\n\nMade with 5 mods.\nOff now:\nSwords\nShields\nGone now:\nMaps\n' +
        'Another version now:\nRoads (1.0, now no version)\nOn now, but not then:\nTrees\nTheir order is another one now.',
    );
    expect(rows[2].title).toBe('C:\\s\\2\n\nMade with 1 mod, the same as now.');
    expect(rows[4].title).toBe("C:\\s\\4\n\nStroma doesn't know which mods it was made with.");
    expect(rows[6].title).toBe('C:\\s\\a.ini');

    const p = profile('P', true);
    const { h, edits } = host([p]);
    item(
      saveMenu(h, p, rows[1], () => {}),
      'Turn On the 2 Mods It Was Made With',
    ).run();
    item(
      saveMenu(h, p, rows[3], () => {}),
      "Turn On the Mod 'Swords'",
    ).run();
    expect(edits).toEqual([
      ['set_mod_enabled', { names: ['Swords', 'Shields'], enabled: true }],
      ['set_mod_enabled', { names: ['Swords'], enabled: true }],
    ]);
    expect(saveMenu(h, p, rows[2], () => {})[0]).toMatchObject({ label: 'Reveal in File Explorer' });
  });

  it('lists the copies Stroma made in a group of their own, to copy anywhere', async () => {
    const save = (path: string) => ({ name: '1.sav', path, folder: false, modified: 60, size: 1, parts: [] });
    const view: SavesView = {
      profile: 'P',
      kinds: [
        { kind: 'saves', own: false, items: [save('C:\\s\\1.sav')] },
        { kind: 'settings', own: false, items: [] },
      ],
      copies: [save('C:\\c\\two\\1.sav'), save('C:\\c\\one\\1.sav')],
    };
    const off = { mods: 1, off: ['A'], gone: [], changed: [], added: [], reordered: false };
    const rows = saveRows(view, {}, {}, { 'C:\\c\\one\\1.sav': off });
    expect(rows.map((r) => r.label)).toEqual(['Saves', '1.sav', 'Copies', '1.sav', '1.sav', 'Settings']);
    expect(new Set(rows.map((r) => r.key)).size).toBe(6);
    expect(rows[4].description).toBe('1 mod off');
    expect(saveGroups(view)).toEqual(['k:saves', 'k:copies', 'k:settings']);
    expect(saveRows(view, { 'k:copies': true }).map((r) => r.label)).toEqual(['Saves', '1.sav', 'Copies', 'Settings']);
    const p = profile('P', false);
    const { h, edits } = host([p, profile('Q', true)]);
    // (a shared save has nowhere to go but Q; a copy may go to the shared ones too)
    const places = (row: number, picked?: number[]) =>
      item(
        saveMenu(
          h,
          p,
          rows[row],
          () => {},
          picked?.map((at) => rows[at]),
        ),
        'Copy To',
      ).submenu!.map((e) => typeof e === 'object' && e.label);
    expect(places(1)).toEqual(['Q']);
    expect(places(3)).toEqual(['Q', false, 'Shared Saves']);
    expect(places(3, [1, 3])).toEqual(['Q']);
    item(
      item(
        saveMenu(h, p, rows[4], () => {}),
        'Copy To',
      ).submenu!,
      'Shared Saves',
    ).run();
    await new Promise((done) => setTimeout(done));
    expect(edits).toEqual([
      ['copy-to', { game: 'l/G', profile: 'P', files: [{ kind: 'saves', path: 'C:\\c\\one\\1.sav' }], to: null }],
    ]);
    expect(saveMenu(h, p, rows[2], () => {})).toHaveLength(1);
  });

  it('acts on several files at once: one question, each deleted or copied', async () => {
    const save = (name: string) => ({
      name,
      path: `C:\\s\\${name}`,
      folder: false,
      size: 1,
      modified: null,
      parts: [],
    });
    const file = {
      name: 'Settings.xml',
      path: 'C:\\s\\Settings.xml',
      folder: false,
      size: 1,
      modified: null,
      parts: [],
    };
    const view: SavesView = {
      profile: 'P',
      copies: [],
      kinds: [
        { kind: 'saves', own: true, items: [save('Save1'), save('Save2')] },
        { kind: 'settings', own: true, items: [file] },
      ],
    };
    const rows = saveRows(view, {});
    const p = profile('P', true);
    const { h, edits, questions } = host([p, profile('Q', true)]);
    const both = saveMenu(h, p, rows[1], () => {}, [rows[1], rows[2]]);
    item(item(both, 'Copy To').submenu!, 'Q').run();
    await new Promise((done) => setTimeout(done));
    const files = ['Save1', 'Save2'].map((name) => ({ kind: 'saves', path: `C:\\s\\${name}` }));
    const of = { game: 'l/G', profile: 'P' };
    expect(edits.splice(0)).toEqual([['copy-to', { ...of, files, to: 'Q' }]]);
    // (a settings file among them: nothing to copy it to)
    expect(
      item(
        saveMenu(h, p, rows[1], () => {}, [rows[1], rows[4]]),
        'Copy To',
      ),
    ).toBeUndefined();
    // (another profile opened while it asks: they are still P's)
    h.confirm = async (message, detail) => {
      questions.push(`${message} ${detail}`);
      Object.assign(h, { target: { game: 'l/G', profile: 'Q' } });
      return true;
    };
    await deleteSaves(h, rows);
    expect(questions).toHaveLength(1);
    expect(questions[0]).toContain('delete the following 3 files?');
    const all = [...files, { kind: 'settings', path: file.path }];
    expect(edits).toEqual([['delete', { ...of, files: all, to: undefined }]]);
  });
});
