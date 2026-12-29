import { describe, expect, it, vi } from 'vitest';

const core = vi.hoisted(() => ({
  needed: [] as unknown[],
  fails: false,
  asked: [] as unknown[],
  fitting: {} as object,
}));
vi.mock('@tauri-apps/api/core', () => ({
  Channel: class {},
  invoke: async (command: string, args: unknown) => {
    if (command === 'fitting_files') return core.fitting;
    core.asked.push(args);
    if (core.fails) throw 'no connection';
    return core.needed;
  },
}));
vi.mock('#lib/log.ts', () => ({ log: { info: () => {}, warn: () => {} } }));

import { about, NeededMods, type NeededHost } from './needed';
import type { Place } from './downloads.svelte';
import { Operations } from './operations.svelte';
import { NotificationsModel } from '#lib/notifications.svelte.ts';
import { picks, type PickRequest } from '#lib/picks.svelte.ts';
import type { GameView, Needed } from '#lib/types.ts';

const need = (modId: number, name: string, more: Partial<Needed> = {}): Needed => ({
  modId,
  name,
  by: [{ name: 'SkyUI', notes: null }],
  indirect: false,
  optional: false,
  installed: null,
  ...more,
});
let retry = () => {};
const into = { game: { id: 'Alba' }, target: { game: 'Alba', profile: 'Default' }, domain: 'alba' } as Place;
const wanting = { what: "'SkyUI'", modIds: [1] };

/** Alba's Default profile open, mod page 5 in it; each question is answered by `answer` (null: Escape). */
function setup(
  needed: Needed[],
  answer: (q: PickRequest) => string[] | null,
  { premium = true, fails = '', file = 20 as number | null } = {},
) {
  Object.assign(core, { needed, fails: false, asked: [], fitting: {} });
  const [log, questions] = [[] as string[], [] as PickRequest[]];
  const which: [string, number[]][] = [];
  vi.spyOn(picks, 'ask').mockImplementation(async (q) => (questions.push(q), answer(q)));
  const entries: object[] = [{ name: 'Five', nexusId: 5 }];
  const files = [
    { fileId: 20, name: 'Two', category: 'MAIN', version: '1' },
    { fileId: 21, name: 'Two AE', category: 'MAIN', version: '2' },
  ];
  const h: NeededHost = {
    call: async <T>() =>
      ({
        2: files,
        3: [{ fileId: 30, name: 'Three', category: 'MAIN' }],
        4: [{ fileId: 40, category: 'OLD_VERSION' }],
      }) as T,
    ask: () => {},
    notify: (severity, message, _source, action) => {
      log.push(`${severity}: ${message}`);
      retry = () => [action].flat()[0]?.run();
    },
    current: {
      game: { id: 'Alba', profile: 'Default' },
      entries,
    } as unknown as GameView,
    whichFile: async (title, all) => (which.push([title, all.map((f) => f.fileId)]), file),
    operations: new Operations({
      notifications: new NotificationsModel(),
      notify: () => {},
      showOutput: () => {},
      showDownloads: () => {},
    }),
    premium,
    edit: async (command, args) => log.push(`${command} ${JSON.stringify(args)}`),
    getFile: async (modId, fileId, { place }) => {
      const { before } = place!;
      const where = place?.above ? ` before ${place.above.name}` : before ? ` before page ${before}` : '';
      log.push(`get ${modId} ${fileId}${where}`);
      if (fails) throw fails;
      return { installed: [], failed: [] };
    },
  };
  return { mods: new NeededMods(h), log, questions, which, entries };
}
const ticked = (q: PickRequest) => q.rows.filter((r) => r.picked).map((r) => r.id);

describe('What a new mod needs', () => {
  it('is asked once, ticked but for what is optional, and goes in first in the order it loads', async () => {
    const all = [
      need(3, 'Three', { indirect: true, by: [{ name: 'Two', notes: null }] }),
      need(4, 'Four', { optional: true, by: [{ name: 'SkyUI', notes: 'Pick one' }] }),
      need(2, 'Two'),
      need(6, 'Six', { installed: 'Six (off)' }),
    ];
    const { mods, log, questions, which } = setup(all, ticked, { file: 21 });
    expect(await mods.before(into, wanting)).toBe(true);
    expect(questions[0].title).toBe("'SkyUI' needs 3 other mods");
    expect(questions[0].rows.map((r) => [r.label, r.picked, r.group])).toEqual([
      ['Three', true, 'Required'],
      ['Two', true, undefined],
      ['Six', true, undefined],
      ['Four', false, 'Optional'],
    ]);
    expect(which).toEqual([['Two', [20, 21]]]);
    expect(log).toEqual([
      'set_mod_enabled {"names":["Six (off)"],"enabled":true}',
      'get 3 30 before page 1',
      'get 2 21 before page 1',
    ]);
  });

  it('is left out where nothing is ticked, and Escape installs nothing at all', async () => {
    const none = setup([need(2, 'Two')], () => []);
    expect(await none.mods.before(into, wanting)).toBe(true);
    const escape = setup([need(2, 'Two')], () => null);
    expect(await escape.mods.before(into, wanting)).toBe(false);
    const which = setup([need(2, 'Two')], ticked, { file: null });
    expect(await which.mods.before(into, wanting)).toBe(false);
    expect([...none.log, ...escape.log, ...which.log]).toEqual([]);
  });

  it("isn't asked about for optional ones only, a mod that is there already, or without Nexus Mods", async () => {
    const optional = setup([need(2, 'Two', { optional: true })], () => null);
    expect(await optional.mods.before(into, wanting)).toBe(true);
    const there = setup([need(2, 'Two')], () => null);
    expect(await there.mods.before(into, { what: "'Five'", modIds: [5] })).toBe(true);
    expect(core.asked).toEqual([]);
    core.fails = true;
    expect(await there.mods.before(into, wanting)).toBe(true);
    expect([...optional.questions, ...there.questions]).toEqual([]);
  });

  it('names those that failed and goes on', async () => {
    const { mods, log, entries } = setup([need(4, 'Four'), need(3, 'Three')], ticked, { fails: 'refused.' });
    expect(await mods.before(into, wanting)).toBe(true);
    expect(log.at(-1)).toBe(
      "warning: 'SkyUI' needs 2 mods that couldn't be installed. Four: its page has no main file. Three: refused.",
    );
    // (SkyUI is installed by now)
    entries.push({ name: 'Tools', isSeparator: true }, { name: 'SkyUI', nexusId: 1 });
    retry();
    await vi.waitFor(() => expect(log).toContain('get 3 30 before page 1'));
  });

  it('opens the pages for a free account', async () => {
    const { mods, log } = setup([need(3, 'Three'), need(2, 'Two')], ticked, { premium: false });
    expect(await mods.before(into, wanting)).toBe(true);
    expect(log).toEqual(['get 3 undefined before page 1', 'get 2 undefined before page 1']);
  });

  it("takes the file for the game's version where a page has one for each", async () => {
    const all = [need(2, 'Two'), need(3, 'Three')];
    const { mods, log, questions } = setup(all, ticked);
    core.fitting = { 2: { fileId: 22 }, 3: null };
    expect(await mods.before(into, wanting)).toBe(true);
    expect(questions).toHaveLength(1);
    expect(log[0]).toBe('get 2 22 before page 1');
    expect(log[1]).toContain('Three: its page has no file for your version of the game yet.');
    const free = setup([need(2, 'Two')], ticked, { premium: false });
    core.fitting = { 2: { fileId: 22 } };
    await free.mods.before(into, wanting);
    expect(free.log).toEqual(['get 2 22 before page 1']);
  });

  it('says why each is there', () => {
    expect(about(need(2, 'Two', { by: [{ name: 'SkyUI', notes: 'v2  or\nlater' }] }), 1)).toBe('v2 or later');
    const by = [{ name: 'A', notes: null }, { name: 'B', notes: 'x' }, { name: 'C', notes: 'x' }]; // prettier-ignore
    expect(about(need(2, 'Two', { by, installed: 'Two' }), 2)).toBe('off: Two \u00b7 needed by A, B, ... \u00b7 x');
  });
});
