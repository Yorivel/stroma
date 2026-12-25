import { describe, expect, it } from 'vitest';
import { byFolder, foundRows } from './found.svelte.ts';

const folders = [
  {
    folder: '2026-12-25',
    files: [
      { path: '0.paz', size: 1024, steam: true },
      { path: 'bin\\mod.asi', size: 1024, steam: false },
    ],
  },
  { folder: '2026-12-20', files: [{ path: 'x.dll', size: 10, steam: false }] },
];

describe('the Found Files pane', () => {
  it('lists each clean-up with its files, unless folded', () => {
    const rows = foundRows(folders, { '2026-12-20': true });
    expect(rows.map((r) => [r.depth, r.label, r.description])).toEqual([
      [0, '2026-12-25', '2 files · 2 KB'],
      [1, '0.paz', ''],
      [1, 'mod.asi', 'bin'],
      [0, '2026-12-20', '1 file · 1 KB'],
    ]);
    expect(rows[1].aside).toContain('changed');
  });

  it('takes a clean-up whole when its own row is picked, with or without its files', () => {
    const [day, paz, asi, older] = foundRows(folders, { '2026-12-20': true });
    expect([...byFolder([paz, asi])]).toEqual([['2026-12-25', ['0.paz', 'bin\\mod.asi']]]);
    for (const picked of [
      [day, paz, older],
      [paz, day, older],
    ])
      expect([...byFolder(picked)]).toEqual([
        ['2026-12-25', []],
        ['2026-12-20', []],
      ]);
  });
});
