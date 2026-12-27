import { describe, expect, it } from 'vitest';
import { partNote, ticked } from './modules';

describe('ticking a mod’s modules', () => {
  const [main, low, high, regen] = [
    { folder: 'Main', required: true },
    { folder: 'cost_25', 'one-of': 'cost' },
    { folder: 'cost_50', 'one-of': 'cost' },
    { folder: 'regen_x2', 'one-of': 'regen' },
  ];
  const list = [main, low, high, regen];
  it('switches one on and off, and keeps a required one', () => {
    expect(ticked(list, ['Main'], regen)).toEqual(['Main', 'regen_x2']);
    expect(ticked(list, ['Main', 'regen_x2'], regen)).toEqual(['Main']);
    expect(ticked(list, ['Main'], main)).toEqual(['Main']);
  });
  it('takes the other of its set off, and only that', () => {
    expect(ticked(list, ['Main', 'cost_25', 'regen_x2'], high)).toEqual(['Main', 'regen_x2', 'cost_50']);
  });
  it('says what holds for it', () => {
    expect([main, low, { folder: 'Plain' }].map(partNote)).toEqual(['always on', 'one of cost', '']);
    expect(partNote({ ...low, 'needs-dlc': true })).toBe('one of cost, needs the DLC');
    expect(partNote({ folder: 'Ship', 'needs-dlc': true })).toBe('needs the DLC');
  });
});
