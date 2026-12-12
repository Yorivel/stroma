import { describe, expect, it } from 'vitest';
import { buildRows, dropTarget, groupOf, movesAnything } from './tree';
import type { Entry } from './types';

const mod = (name: string): Entry => ({
  name,
  isSeparator: false,
  enabled: true,
  priority: 1,
  version: null,
  missing: false,
  parts: null,
});
const sep = (name: string): Entry => ({ ...mod(name), isSeparator: true, priority: null });

// Loose, [Core] A B, [Extras] C
const entries = [mod('Loose'), sep('Core'), mod('A'), mod('B'), sep('Extras'), mod('C')];
const shown = (rows: ReturnType<typeof buildRows>) => rows.map((r) => `${r.entry.name}:${r.depth}:${r.groupSize}`);

describe('buildRows', () => {
  it('nests mods under their separator and counts them', () => {
    expect(shown(buildRows(entries, {}, null))).toEqual([
      'Loose:0:0',
      'Core:0:2',
      'A:1:0',
      'B:1:0',
      'Extras:0:1',
      'C:1:0',
    ]);
  });

  it('leaves out folded groups but keeps their size', () => {
    expect(shown(buildRows(entries, { Core: true }, null))).toEqual(['Loose:0:0', 'Core:0:2', 'Extras:0:1', 'C:1:0']);
  });

  it('filters mods and drops the groups left empty', () => {
    expect(shown(buildRows(entries, {}, (n) => n === 'B' || n === 'Loose'))).toEqual([
      'Loose:0:0',
      'Core:0:1',
      'B:1:0',
    ]);
  });

  it("shows an open mod's parts under it, at its position", () => {
    const pack: Entry = {
      ...mod('Pack'),
      parts: {
        kind: 'modules',
        list: [{ folder: 'Main', required: true }, { folder: 'Kliff' }],
        choice: { modules: ['Main'] },
      },
    };
    const list = [sep('Core'), pack, mod('B')];
    expect(shown(buildRows(list, {}, null))).toEqual(['Core:0:2', 'Pack:1:0', 'B:1:0']);
    const open = buildRows(list, {}, null, { Pack: true });
    expect(open.map((r) => `${r.key}:${r.depth}:${r.index}`)).toEqual([
      's:Core:0:0',
      'm:Pack:1:1',
      'p:Pack/Main:2:1',
      'p:Pack/Kliff:2:1',
      'm:B:1:2',
    ]);
  });

  it('keeps positions in the load order', () => {
    expect(buildRows(entries, { Core: true }, null).map((r) => r.index)).toEqual([0, 1, 4, 5]);
  });
});

describe('dropping', () => {
  it('lands before or after a mod by its halves', () => {
    const over = { index: 3, separator: false, name: 'B' };
    expect(dropTarget(over, 0.1)).toEqual({ to: 3, into: null });
    expect(dropTarget(over, 0.6)).toEqual({ to: 4, into: null });
  });

  it("goes into a separator's group from its middle", () => {
    const over = { index: 1, separator: true, name: 'Core' };
    expect(dropTarget(over, 0.1)).toEqual({ to: 1, into: null });
    expect(dropTarget(over, 0.4)).toEqual({ to: 2, into: 'Core' });
    expect(dropTarget(over, 0.9)).toEqual({ to: 2, into: null });
  });

  it("doesn't count a drop next to itself as a move", () => {
    expect(movesAnything(2, 2)).toBe(false);
    expect(movesAnything(2, 3)).toBe(false);
    expect(movesAnything(2, 0)).toBe(true);
    expect(movesAnything(2, -1)).toBe(false);
  });

  it('finds the group a mod is in', () => {
    expect(groupOf(entries, 'B')).toBe('Core');
    expect(groupOf(entries, 'Loose')).toBeNull();
  });
});
