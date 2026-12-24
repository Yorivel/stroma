import { expect, it, vi } from 'vitest';

vi.mock('#lib/log.ts', () => ({ log: { warn: () => {} } }));

import { load, READING, there, valueOf } from './loaded';

it('tells nothing there from a failure, which keeps why and the way to read again', async () => {
  let again = 0;
  const empty = await load(
    'mods',
    async () => [] as string[],
    () => {},
  );
  expect(empty).toEqual(there([]));
  const failed = await load(
    'mods',
    () => Promise.reject('offline'),
    () => (again += 1),
  );
  expect(failed).toMatchObject({ state: 'failed', why: 'offline' });
  if (failed.state === 'failed') failed.retry?.();
  expect(again).toBe(1);
  expect([valueOf(empty), valueOf(failed), valueOf(READING)]).toEqual([[], null, null]);
});
