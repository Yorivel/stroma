import { describe, expect, it } from 'vitest';
import type { LiteCheck } from '#lib/types.ts';
import { liteQuestion, LITE } from './litebackup';

const check = (change: Partial<LiteCheck> = {}): LiteCheck => ({
  leftOut: 3,
  download: 2048,
  whole: [],
  size: 1024,
  full: 4096,
  ...change,
});

describe('liteQuestion', () => {
  it('says what is saved and what restoring needs', () => {
    const { message, detail, buttons } = liteQuestion('Alba', check());
    expect(message).toBe('A Lite backup of Alba is 1 KB instead of 4 KB.');
    expect(detail).toContain('downloads 3 mods from Nexus Mods (2 KB)');
    expect(detail).not.toContain('whole');
    expect(buttons[0]).toBe(LITE);
  });

  it('names what goes in whole by reason, a few of each, with the game when there are several', () => {
    const lost = Array.from({ length: 8 }, (_, i) => ['Alba', `M${i}`, 'no-archive'] as const);
    const whole = [...lost, ['Bora', 'Own', 'not-offered'] as const] as unknown as LiteCheck['whole'];
    const { detail } = liteQuestion('2 games', check({ whole }));
    expect(detail).toContain('9 mods go in whole:');
    expect(detail).toContain('M4 (Alba), and 3 more');
    expect(detail).toContain('Not on Nexus Mods, or not any more: Own (Bora)');
  });

  it('offers no Lite backup when nothing can be left out', () => {
    const { message, buttons } = liteQuestion('Alba', check({ leftOut: 0, whole: [['Alba', 'Own', 'not-offered']] }));
    expect(message).toBe('No mod of Alba can be left out of a backup.');
    expect(buttons).not.toContain(LITE);
    const small = liteQuestion('Alba', check({ size: 4096 }));
    expect(small.message).toBe("A Lite backup of Alba wouldn't be any smaller.");
    expect(small.buttons).not.toContain(LITE);
  });

  it("doesn't count mods without their files among those that go in whole", () => {
    const { detail } = liteQuestion('Alba', check({ whole: [['Alba', 'W', 'waiting']] }));
    expect(detail).not.toContain('whole');
    expect(detail).toContain('Still waiting for their files, and they go in without them: W');
  });
});
