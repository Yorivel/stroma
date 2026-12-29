/*
 * Developer: Show Test Downloads (dev builds only): made-up downloads through the real operations, for looking at the
 * notification they share (#143) without Nexus Mods.
 */
import type { GameView, InstalledMod } from '#lib/types.ts';
import { bytes } from '#lib/format.ts';
import type { Target } from './context';
import type { Operations } from './operations.svelte';

const MODS: [name: string, megabytes: number][] = [
  ['Frost Roads', 840],
  ['Better Inventory', 42],
  ['Lanterns of the North', 610],
  ['Quiet Footsteps and Other Small Sounds of the Forest at Night', 18],
  ['Wild Herbs Retextured', 1290],
];
const MB = 1024 * 1024;
const STEP_MS = 200;

/** Downloads and installs `count` of them; `failing`: the one with that number is cut off half-way. */
export function testDownloads(operations: Operations, target: Target, count = MODS.length, failing = -1) {
  const get = async (i: number, from = 0) => {
    const [name, megabytes] = MODS[i];
    const size = megabytes * MB;
    let at = from;
    let stop: ((e?: string) => void) | undefined;
    const ended = await operations.run<string>(
      {
        id: `test:${i}`,
        title: `Downloading '${name}'`,
        failed: `Couldn't download '${name}'`,
        about: { game: target.game, name, doing: 'Downloading' },
        again: () => void operations.loads.gather(() => get(i, at)),
        pause: () => stop?.(),
        cancel: () => stop?.('cancelled'),
      },
      (tell) =>
        new Promise((resolve, reject) => {
          const timer = setInterval(() => {
            at = Math.min(size, at + 30 * MB);
            tell(`${bytes(at)} of ${bytes(size)}`, at / size, [at, size]);
            if (i === failing && !from && at > size / 2) stop?.('the connection was cut off');
            else if (at === size) (clearInterval(timer), resolve(`${name}.zip`));
          }, STEP_MS);
          stop = (e) => {
            clearInterval(timer);
            if (e) reject(e);
            else resolve(null as never);
          };
        }),
    );
    if (!ended) return;
    const id = `test-install:${i}`;
    const about = { game: target.game, name, doing: 'Installing' as const, files: [ended] };
    await operations.run({ id, title: `Installing '${name}'`, failed: '', about }, async () => {
      await new Promise((r) => setTimeout(r, 1500));
      return true;
    });
    operations.loads.came(
      id,
      { target, installed: [{ name, new: false } as InstalledMod], view: {} as GameView },
      [],
      (came) => ({
        message: `Completed installing ${came.length} mods.`,
        show: { label: 'Show in Mod List', run: () => {} },
        mods: came.flatMap((c) => c.installed.map((m) => m.name)),
      }),
    );
  };
  for (let i = 0; i < Math.min(count, MODS.length); i++)
    if (!operations.runs(`test:${i}`)) void operations.loads.gather(() => get(i));
}

/** `count` files that wait for Install. */
export function testReady(operations: Operations, target: Target, count = 3) {
  for (const [name] of MODS.slice(0, count))
    operations.loads.ready({ path: `D:\\${name}.zip`, target, install: () => {} });
}
