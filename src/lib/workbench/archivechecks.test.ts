import { expect, it, vi } from 'vitest';

const core = vi.hoisted(() => ({ answer: null as object | null }));
vi.mock('@tauri-apps/api/core', () => ({ invoke: async () => core.answer, Channel: class {} }));

import { ArchiveChecks, compareTask, type ArchiveChecksHost } from './archivechecks.svelte';
import type { ArchiveCheck } from '#lib/importreport.ts';
import type { Game } from '#lib/types.ts';

const game = { id: 'L1/Skyrim', name: 'Skyrim' } as Game;
const none: ArchiveCheck = {
  same: 0,
  options: [],
  differs: [],
  noArchive: 0,
  left: 0,
  failed: [],
  stopped: false,
};

function start(known: ArchiveCheck) {
  const told: string[] = [];
  const ran: string[] = [];
  let running = false;
  const host = {
    call: async () => known,
    notify: (_severity: string, message: string) => void told.push(message),
    operations: {
      runs: () => running,
      run: async (o: { id: string; title: string }, work: (tell: () => void) => unknown) => {
        ran.push(o.id, o.title);
        running = true;
        const done = await work(() => {});
        running = false;
        return done;
      },
    },
    showReport: () => {},
  } as unknown as ArchiveChecksHost;
  return { checks: new ArchiveChecks(host), told, ran };
}

it('compares what is left, and speaks up only when something was found', async () => {
  const { checks, told, ran } = start({ ...none, left: 2 });
  core.answer = { ...none, same: 2 };
  await checks.compare(game);
  expect(ran).toEqual([compareTask(game.id), 'Comparing 2 mods of Skyrim with their archives']);
  expect(told).toEqual([]);
  expect(checks.of[game.id].same).toBe(2);

  core.answer = { ...none, options: ['A'] };
  await checks.compare(game);
  expect(told).toEqual([
    "The mods of Skyrim are compared with their archives. For 1 the installer's choices aren't known.",
  ]);
  core.answer = { ...none, options: ['A'], stopped: true };
  await checks.compare(game);
  expect(told).toHaveLength(1);
});

it("doesn't start with nothing to compare, nor twice", async () => {
  const idle = start(none);
  await idle.checks.compare(game);
  expect(idle.ran).toEqual([]);
  const busy = start({ ...none, left: 1 });
  await Promise.all([busy.checks.compare(game), busy.checks.compare(game)]);
  expect(busy.ran).toHaveLength(2); // (the one run's id and title)
});

it("names what couldn't be compared until it is tried again", async () => {
  const { checks } = start({ ...none, left: 3 });
  core.answer = { ...none, left: 2, failed: [['Broken', 'why']] };
  await checks.compare(game);
  await checks.read(game.id);
  expect(checks.of[game.id]).toMatchObject({ left: 2, failed: [['Broken', 'why']] });
});
