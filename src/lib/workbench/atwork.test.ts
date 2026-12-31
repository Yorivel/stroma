import { describe, expect, it } from 'vitest';
import { atWork } from './atwork.ts';
import type { Operation } from './operations.svelte';

const one = (more: Partial<Operation> = {}): Operation => ({
  id: 'a',
  title: 'Moving',
  detail: '',
  progress: null,
  paused: false,
  ...more,
});

describe('atWork', () => {
  it('says nothing while nothing runs', () => {
    expect(atWork([], false, [])).toEqual({ awake: false, bar: 'none', unsaved: null });
    // (paused, or still asking what to do: the PC may sleep)
    expect(atWork([one({ paused: true, progress: 0.4 }), one({ asking: true })], false, [])).toEqual({
      awake: false,
      bar: 'none',
      unsaved: null,
    });
  });

  it('stays awake for all work, and shows how far it is altogether', () => {
    expect(atWork([one()], false, [])).toMatchObject({ awake: true, bar: 'working' });
    expect(atWork([one({ progress: 0.459 })], false, []).bar).toEqual({ done: 45 });
    // (one that can't say counts as not begun, a step is part of another's share)
    const several = [one({ progress: 0.8 }), one({ progress: 1, step: true }), one()];
    expect(atWork(several, false, []).bar).toEqual({ done: 40 });
    // (small tasks have the status bar)
    expect(atWork([], true, [])).toMatchObject({ awake: true, bar: 'none' });
  });

  it('names the text that isn’t saved', () => {
    expect(atWork([], false, ['Mod.ini']).unsaved).toBe("Changes to Mod.ini aren't saved.");
    expect(atWork([], false, ['Mod.ini', 'b.txt']).unsaved).toBe("Changes to 2 files aren't saved.");
    expect(atWork([], false, ['x'.repeat(300)]).unsaved!.length).toBeLessThan(256);
  });
});
