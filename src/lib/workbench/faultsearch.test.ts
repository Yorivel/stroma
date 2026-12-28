import { expect, it } from 'vitest';
import type { FaultSearchView, Game } from '#lib/types.ts';
import { FaultSearch } from './faultsearch.svelte';

const alba = { id: 'l/Alba', name: 'Alba', profile: 'Main' } as unknown as Game;
const at = (more: Partial<FaultSearchView> = {}): FaultSearchView => ({
  ...{ answered: 0, left: 3, played: false, suspects: ['A', 'B'], out: ['A', 'B'], outcome: null, changed: false },
  ...more,
});

/** A search whose core gives `answers`, one for each step it is asked. */
function setup(...answers: (FaultSearchView | null)[]) {
  const log: string[] = [];
  const search = new FaultSearch({
    call: async <T>(_: string, args?: Record<string, unknown>) => {
      log.push(`${args?.step}`);
      return (answers.shift() ?? null) as T;
    },
    edit: async (command, args) => log.push(`${command} ${JSON.stringify(args)}`),
    play: (game) => log.push(`play ${game.profile}`),
    showMods: ({ profile }, names) => log.push(`show ${names} of ${profile}`),
  });
  return { search, log };
}

it('begins where there is none, or one that has nothing to go on with', async () => {
  for (const left of [null, at({ outcome: 'found' }), at({ changed: true })]) {
    const { search, log } = setup(left, at());
    await search.open(alba);
    expect(log).toEqual(['null', 'begin']);
    expect(search.view?.answered).toBe(0);
  }
});

it('goes on where it was left, also when its mods were changed', async () => {
  for (const changed of [false, true]) {
    const { search, log } = setup(at({ answered: 2, changed }));
    await search.open(alba);
    expect(log).toEqual(['null']);
    expect(search.view?.answered).toBe(2);
  }
});

it('is kept when its card is closed, unless nothing is answered or it is over', async () => {
  const closed = async (left: FaultSearchView) => {
    const { search, log } = setup();
    [search.game, search.view] = [alba, left];
    search.close();
    expect(search.game).toBeNull();
    return log;
  };
  expect(await closed(at({ answered: 1 }))).toEqual([]);
  expect(await closed(at({ played: true }))).toEqual([]);
  expect(await closed(at())).toEqual(['end']);
  expect(await closed(at({ answered: 3, outcome: 'found' }))).toEqual(['end']);
});

it('turns the mod it found off in the profile it searched, and shows it there', async () => {
  const { search, log } = setup();
  [search.game, search.view] = [alba, at({ answered: 3, outcome: 'found', suspects: ['B'] })];
  await search.showFound(true);
  expect(log).toEqual(['set_mod_enabled {"names":["B"],"enabled":false}', 'end', 'show B of Main']);
});

it('stays on the answers it has when one could not be kept', async () => {
  const { search } = setup(null);
  [search.game, search.view] = [alba, at({ played: true })];
  await search.take('gone');
  expect([search.view.played, search.busy]).toEqual([true, false]);
});
