import { describe, expect, it } from 'vitest';

import { Picks, tickedAfter, type PickRequest } from './picks.svelte';

const request = (title: string): PickRequest => ({ title, rows: [{ id: 'a', label: 'A' }], accept: 'Go' });

describe('picks', () => {
  it('shows one card at a time, and gives each its own answer', async () => {
    const picks = new Picks();
    const [many, one] = [request('many'), request('one')];
    const answers = [picks.many(many), picks.one(one)];
    expect(picks.now).toBe(many);
    await picks.answer(many, ['a']);
    expect(picks.now).toMatchObject({ title: 'one', one: true });
    await picks.answer(many, null); // (a second press on what is gone)
    await picks.answer(picks.now!, ['a']);
    expect(await Promise.all(answers)).toEqual([['a'], 'a']);
    const cancelled = picks.one(one);
    await picks.answer(picks.now!, null);
    expect([await cancelled, picks.now]).toEqual([null, null]);
  });

  it('turns a tick over, and with Shift all from the row pressed before, either way', () => {
    const ids = ['a', 'b', 'c', 'd'];
    const ticks = (ticked: string[], at: number, from: number | null) =>
      [...tickedAfter(ids, new Set(ticked), at, from)].sort().join('');
    expect(ticks(['a'], 0, null)).toBe('');
    expect(ticks(['a'], 2, 0)).toBe('abc');
    expect(ticks(['b', 'd'], 1, 3)).toBe('');
    expect(ticks([], 1, 1)).toBe('b');
  });
});
