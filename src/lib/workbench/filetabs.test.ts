import { describe, expect, it, vi } from 'vitest';

const core = vi.hoisted(() => ({
  saved: [] as unknown[],
  answer: 'stamp-2' as string | null,
  choice: 0 as number | null,
}));
vi.mock('@tauri-apps/api/core', () => ({
  invoke: async (command: string, args: unknown) => {
    core.saved.push([command, args]);
    return core.answer;
  },
}));
vi.mock('#lib/tauri.ts', () => ({ choose: async () => core.choice, confirm: async () => false }));

import { FileTabs } from './filetabs.svelte';
import { leaveTexts } from './texts';
import type { Game, Tab, TextView } from '#lib/types.ts';

/** `answers`: the core's, by command. */
function host(answers: Record<string, unknown> = {}, own?: string) {
  const [opened, refreshed] = [[] as Tab[], [] as string[]];
  const files = new FileTabs({
    call: async <T>(command: string) => (answers[command] ?? null) as T,
    notify: () => {},
    current: null,
    ask: () => {},
    openTab: (tab) => void opened.push(tab),
    renameTabs: (to, describe) =>
      opened.splice(0, opened.length, ...opened.map((t) => ({ ...t, id: to(t.id), ...describe(to(t.id)) }))),
    mayChangeFiles: async () => true,
    ownOutput: () => own,
    refresh: async () => void refreshed.push('games'),
  });
  return { files, opened, refreshed };
}
const view = { encoding: 'utf-8', stamp: 'stamp-1' } as TextView;

describe('the file tabs', () => {
  it('opens each file once by its id, the game’s own read only, and lets a closed tab’s file go', () => {
    const { files, opened } = host();
    files.settings();
    files.game({ id: 'l/G', name: 'Night City' } as Game);
    files.inGame('l/G', 'engine\\config.ini', 'config.ini');
    files.settings();
    expect(opened.map((t) => [t.id, t.icon, t.description])).toEqual([
      ['file:settings', 'file', undefined],
      ['file:game:l/G', 'file', 'Night City'],
      ['file:in-game:l/G:engine\\config.ini', 'lock', 'engine'],
      ['file:settings', 'file', undefined],
    ]);
    expect(Object.keys(files.tabs)).toHaveLength(3);
    expect(files.dirty['file:settings']).toBe(false);
    files.keep(new Set(['file:settings']));
    expect(Object.keys(files.tabs)).toEqual(['file:settings']);
    expect('file:game:l/G' in files.dirty).toBe(false);
  });

  it('gives back the tabs of a run before from their ids', () => {
    const { files, opened } = host();
    const games = [{ id: 'l/G', name: 'Night City' } as Game];
    files.settings();
    files.game(games[0]);
    files.inGame('l/G', 'engine\\config.ini', 'config.ini');
    files.inMod('l/G', 'Lights', 'r6\\a.ini', 'a.ini');
    files.ownSettings({ game: 'l/G', profile: 'P' }, 'user.settings');
    files.found('l/G', '2026-12-25', 'bin\\mod.ini');
    files.output('l/G', 'logs\\out.log');
    const next = host().files;
    expect(opened.map((t) => next.restored(t.id, games))).toEqual(opened);
    expect(Object.keys(next.tabs)).toEqual(opened.map((t) => t.id));
    expect(next.restored('file:mod:l/Gone:Lights:a.ini', games)).toBeNull();
    expect(next.restored('file:mod:l/G', games)).toBeNull();
    expect(next.restored('profile:l/G|Default', games)).toBeNull();
  });

  it('keeps a profile’s own Game Output apart from the shared one', () => {
    const { files, opened } = host({}, 'P');
    const shared = 'file:output:l/G:a.ini';
    files.output('l/G', 'a.ini');
    files.output('l/G', 'b.ini');
    files.inMod('l/G', 'Lights', 'a.ini', 'a.ini');
    expect(opened.map((t) => t.id)).toEqual([`${shared}:P`, 'file:output:l/G:b.ini:P', 'file:mod:l/G:Lights:a.ini:P']);
    const games = [{ id: 'l/G', name: 'Night City' } as Game];
    const next = host().files;
    expect(opened.map((t) => next.restored(t.id, games))).toEqual(opened);
    next.restored(shared, games);
    expect(files.outputAt('l/G', [])).toEqual([]);
    expect(files.outputAt('l/G', ['a.ini'], 'P')).toEqual([`${shared}:P`]);

    // (moved into the shared one, where one of them is open already; the mod's file reads the shared copies then)
    expect(next.outputShared('l/G', 'P', true)).toEqual([`${shared}:P`]);
    expect(Object.keys(next.tabs).sort()).toEqual(
      ['file:mod:l/G:Lights:a.ini', shared, `${shared}:P`, 'file:output:l/G:b.ini'].sort(),
    );

    files.renameProfile('l/G', 'P', 'Q');
    expect(opened.map((t) => t.description)).toEqual(['Game Output · Q', 'Game Output · Q', 'Lights · Q']);
    files.tabs[`${shared}:Q`].text.dirty = true;
    expect(files.outputShared('l/G', 'Q', false)).toEqual(['file:output:l/G:b.ini:Q']);
  });

  it('goes on in the mod a file of Game Output went into, with what was typed', () => {
    const { files, opened } = host();
    files.output('l/G', 'logs\\a.log');
    files.output('l/G', 'b.ini');
    files.tabs['file:output:l/G:logs\\a.log'].text.dirty = true;
    expect(files.outputAt('l/G', ['logs'])).toEqual(['file:output:l/G:logs\\a.log']);
    expect(files.outputAt('l/G', [])).toHaveLength(2);
    files.outputToMod('l/G', ['logs'], 'Logs');
    expect(opened.map((t) => [t.id, t.description])).toEqual([
      ['file:mod:l/G:Logs:logs\\a.log', 'Logs'],
      ['file:output:l/G:b.ini', 'Game Output'],
    ]);
    expect(files.dirty['file:mod:l/G:Logs:logs\\a.log']).toBe(true);
  });

  it('takes the tab of an open file whose place it takes, but for changes not saved there', () => {
    const mod = 'file:mod:l/G:Logs:a.log';
    const both = (typed: 'mod' | 'output' | 'none') => {
      const { files } = host();
      files.inMod('l/G', 'Logs', 'a.log', 'a.log');
      files.output('l/G', 'a.log');
      const [of, moved] = [files.tabs[mod].text, files.tabs['file:output:l/G:a.log'].text];
      if (typed !== 'none') (typed === 'mod' ? of : moved).dirty = true;
      files.outputToMod('l/G', ['a.log'], 'Logs');
      expect(Object.keys(files.tabs)).toEqual([mod]);
      return { now: files.tabs[mod].text, of, moved };
    };
    const [none, output, its] = [both('none'), both('output'), both('mod')];
    expect(none.now).toBe(none.moved);
    expect(output.now).toBe(output.moved);
    expect(its.now).toBe(its.of);
  });

  it('follows a renamed profile with its settings files, and knows them', () => {
    const { files, opened } = host();
    files.ownSettings({ game: 'l/G', profile: 'P' }, 'a.ini');
    files.ownSettings({ game: 'l/G', profile: 'Q' }, 'a.ini');
    files.renameProfile('l/G', 'P', 'New');
    expect(opened.map((t) => [t.id, t.description])).toEqual([
      ['file:own-settings:l/G:New:a.ini', 'New'],
      ['file:own-settings:l/G:Q:a.ini', 'Q'],
    ]);
    expect(files.tabs[opened[0].id].note).toContain('New');
    expect(files.settingsOf('l/G', 'New')).toEqual([opened[0].id]);
    expect(files.settingsOf('l/G', 'New', ['b.ini'])).toEqual([]);
  });

  it('follows a renamed mod and a moved game with what was typed', () => {
    const { files, opened } = host();
    files.inMod('l/G', 'Old', 'a.ini', 'a.ini');
    files.inMod('l/G', 'Other', 'b.ini', 'b.ini');
    const id = 'file:mod:l/G:Old:a.ini';
    files.tabs[id].text.dirty = true;
    const { key, text } = files.tabs[id];
    expect(files.unsavedIn('l/G', 'OLD')).toEqual(['a.ini']);
    files.renameMod('l/G', 'Old', 'New');
    const now = 'file:mod:l/G:New:a.ini';
    expect(opened.map((t) => [t.id, t.description])).toEqual([
      [now, 'New'],
      ['file:mod:l/G:Other:b.ini', 'Other'],
    ]);
    expect([files.tabs[now].key, files.tabs[now].text]).toEqual([key, text]);
    expect([files.dirty[now], files.tabs[now].note.startsWith("New's")]).toEqual([true, true]);
    files.keep(new Set(opened.map((t) => t.id)));
    expect([id in files.tabs, id in files.dirty]).toEqual([false, false]);
    files.follow((file) => ('game' in file ? { ...file, game: 'm/G' } : file));
    expect(opened.map((t) => t.id)).toEqual(['file:mod:m/G:New:a.ini', 'file:mod:m/G:Other:b.ini']);
  });

  it("compares two mods' files in a tab of its own, which follows either mod's new name and comes back", async () => {
    const { files, opened } = host({ paths_in_mods: ['r6\\a.ini', 'a.ini'] });
    await files.compare({ game: 'l/G', profile: 'P' }, 'r6\\a.ini', 'New', 'Old');
    const id = 'file:mod:l/G:New:r6\\a.ini:Old:a.ini';
    expect(opened.map((t) => [t.id, t.label, t.description])).toEqual([[id, 'a.ini', 'Old ↔ New']]);
    expect(files.tabs[id].note).toMatch(/^Left: Old's .* Right: New's/);
    await files.other(files.tabs[id]);
    expect(core.saved.pop()).toMatchObject(['mod_text', { name: 'Old', path: 'a.ini' }]);
    const next = host().files;
    expect(next.restored(id, [{ id: 'l/G', name: 'G' } as Game])).toEqual(opened[0]);
    files.renameMod('l/G', 'Old', 'Older');
    expect(opened[0].description).toBe('Older ↔ New');
    files.renameMod('l/G', 'New', 'Newer');
    expect(opened[0].id).toBe('file:mod:l/G:Newer:r6\\a.ini:Older:a.ini');
    files.inMod('l/G', 'Newer', 'r6\\a.ini', 'a.ini');
    expect(files.other(files.tabs['file:mod:l/G:Newer:r6\\a.ini'])).toBeUndefined();
  });

  it('puts the dot on a tab with changes, and gives the same tabs when none changed', () => {
    const { files } = host();
    files.keybindings();
    const tabs: Tab[] = [
      { id: 'home', label: 'Home' },
      { id: 'file:keybindings', label: 'Keybindings.toml' },
    ];
    expect(files.dotted(tabs)).toBe(tabs);
    files.tabs['file:keybindings'].text.dirty = true;
    expect(files.dotted(tabs).map((t) => !!t.dirty)).toEqual([false, true]);
  });

  it('saves a Game.toml and reads the games again; asks before tabs with changes close', async () => {
    const { files, refreshed } = host();
    files.game({ id: 'l/G', name: 'Night City' } as Game);
    const tab = files.tabs['file:game:l/G'];
    expect(await files.write(tab, 'x = 1', view)).toBe('stamp-2');
    expect(core.saved).toEqual([
      ['save_editor_file', { file: { kind: 'game', game: 'l/G' }, text: 'x = 1', encoding: 'utf-8', stamp: 'stamp-1' }],
    ]);
    expect(refreshed).toEqual(['games']);
    expect(await leaveTexts(files.unsavedTexts(Object.keys(files.tabs)))).toBe(true); // (nothing changed)
    tab.text.dirty = true;
    const saves: string[] = [];
    tab.text.save = async () => (saves.push('saved'), true);
    expect(await leaveTexts(files.unsavedTexts(Object.keys(files.tabs)))).toBe(true);
    expect(saves).toEqual(['saved']);
    core.choice = null; // (the question closed)
    expect(await leaveTexts(files.unsavedTexts(['file:game:l/G']))).toBe(false);
    expect(await leaveTexts(files.unsavedTexts(['home']))).toBe(true);
  });
  it('opens a mod’s text file editable, read and saved as its mod window does', async () => {
    const { files, opened } = host();
    files.inMod('l/G', 'Better Lights', 'r6\\config\\lights.ini', 'lights.ini');
    expect(opened.map((t) => [t.id, t.icon, t.description])).toEqual([
      ['file:mod:l/G:Better Lights:r6\\config\\lights.ini', 'file', 'Better Lights'],
    ]);
    const tab = files.tabs['file:mod:l/G:Better Lights:r6\\config\\lights.ini'];
    core.saved = [];
    core.answer = 'stamp-2';
    await files.read(tab);
    expect(await files.write(tab, 'x', view)).toBe('stamp-2');
    const where = { game: 'l/G', profile: undefined, name: 'Better Lights', path: 'r6\\config\\lights.ini' };
    expect(core.saved).toEqual([
      ['mod_text', where],
      ['save_mod_text', { ...where, text: 'x', encoding: 'utf-8', stamp: 'stamp-1' }],
    ]);
  });
});
