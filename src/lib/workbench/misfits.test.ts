import { expect, it, vi } from 'vitest';

vi.mock('@tauri-apps/api/core', () => ({ Channel: class {}, invoke: async () => ({}) }));
vi.mock('#lib/log.ts', () => ({ log: { info: () => {}, warn: () => {} } }));

import { isPutRight, misfitTexts, putMisfitRight, type MisfitsHost } from './misfits';
import type { Place } from './downloads.svelte';
import type { Misfit } from '#lib/types.ts';

const target = { game: 'Skyrim', profile: 'Main' };
const missing = (fix: Misfit['fix']): Misfit => ({
  mod: null,
  file: 'SKSE',
  why: "isn't among the mods",
  taken: false,
  fix,
});
const get = (replace: string | null = null) => missing({ kind: 'get', page: 1, replace });

function setup({
  premium = true,
  file = { fileId: 7 } as object | null,
  installs = true,
  open = true,
  signedIn = true,
} = {}) {
  const log: string[] = [];
  const host: MisfitsHost = {
    premium,
    checkFiles: (game) => log.push(`check ${game}`),
    call: async <T>() => ({ 1: file }) as T,
    edit: async (command, args) => log.push(`${command} ${JSON.stringify(args)}`),
    placeOf: () => (open ? ({ target } as Place) : null),
    signInFor: async () => signedIn,
    getFile: async (modId, fileId, { replace, asked }) => {
      log.push(`get ${modId} ${fileId} for ${replace} ${asked}`);
      return premium && installs ? { installed: [{ name: 'SKSE64', new: true }], failed: [] } : null;
    },
  };
  return { host, log };
}

it('switches on a mod that is there already', async () => {
  const { host, log } = setup();
  expect(await putMisfitRight(host, target, missing({ kind: 'switchOn', mod: 'SKSE64' }))).toBe('on');
  expect(log).toEqual(['set_mod_enabled {"names":["SKSE64"],"enabled":true}']);
});

it('leaves it as it is without a sign-in', async () => {
  const { host, log } = setup({ premium: false, signedIn: false });
  expect(await putMisfitRight(host, target, get())).toBeUndefined();
  expect(log).toEqual([]);
});

it("installs the file for the game's version, in place of the wrong one", async () => {
  const { host, log } = setup();
  expect(await putMisfitRight(host, target, get('Old SKSE'))).toBe('installed');
  expect(log).toEqual(['get 1 7 for Old SKSE true']);
});

it('says how it ended: a page opened, no file for this version yet, or not done', async () => {
  const free = setup({ premium: false });
  expect(await putMisfitRight(free.host, target, get())).toBe('opened');
  expect(free.log).toEqual(['get 1 7 for undefined true']);
  const none = setup({ file: null });
  expect(await putMisfitRight(none.host, target, get())).toBe('none');
  expect(none.log).toEqual([]);
  expect(await putMisfitRight(setup({ installs: false }).host, target, get())).toBeUndefined();
  expect(await putMisfitRight(setup({ open: false }).host, target, get())).toBeUndefined();
  expect(await putMisfitRight(none.host, target, missing(null))).toBeUndefined();
});

it('counts as put right only what was: a page without a file leaves the question as it is', () => {
  const as = (...outcomes: Misfit['outcome'][]) => isPutRight(outcomes.map((outcome) => ({ ...get(), outcome })));
  expect([as(), as(undefined), as('none'), as('working')]).toEqual([false, false, false, false]);
  expect([as('none', 'on'), as('installed'), as('opened')]).toEqual([true, true, true]);
});

it('checks the files of a game whose folder has another in its place', async () => {
  const { host, log } = setup();
  expect(await putMisfitRight(host, target, missing({ kind: 'checkFiles' }))).toBeUndefined();
  expect(log).toEqual(['check Skyrim']);
});

it('sends to the page only for a file that another version may fit', () => {
  const of = (mod: string | null, file: string, taken: boolean): Misfit => ({
    mod,
    file,
    why: 'is old',
    taken,
    fix: null,
  });
  expect(
    misfitTexts([of('A', 'a.dll', false), of('A', 'b.dll', true), of('B', 'c.dll', true), of(null, 'd', false)]),
  ).toEqual({
    A: ['a.dll is old', 'b.dll is old', 'Its page may have a file for your version of the game.'],
    B: ['c.dll is old'],
  });
  expect(misfitTexts()).toEqual({});
});
