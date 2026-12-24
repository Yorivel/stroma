import { describe, expect, it } from 'vitest';
import { layoutOf, makeFolder, move, setRoot, sortingOf, sortRows, toggle, TOP } from './sortfiles';
import type { FileView, Layout } from './types';

const PATHS = [
  'Sword',
  'Sword\\Black',
  'Sword\\Black\\bin64',
  'Sword\\Black\\bin64\\x.asi',
  'Sword\\Black\\bin64\\x.ini',
  'Sword\\Gold',
  'Sword\\Gold\\bin64',
  'Sword\\Gold\\bin64\\x.asi',
  'Sword\\README.txt',
];
const files: FileView[] = PATHS.map((path) => ({ path, dir: !/\.\w+$/.test(path), hidden: false, size: 1 }));
const layout = (root: string, without: string[] = [], moved: Layout['moved'] = []): Layout => ({
  root,
  without,
  moved,
});
const start = (l = layout('Sword')) => sortingOf('Sword.zip', files, l);

describe('sorting an archive', () => {
  it('takes a folder as the game folder', () => {
    expect(layoutOf(start())).toEqual(layout('Sword'));
    expect(layoutOf(setRoot(start(), 'Sword\\Black'))).toEqual(layout('Sword\\Black'));
    expect(layoutOf(setRoot(start(), TOP))).toEqual(layout(''));
  });

  it('leaves files and whole folders out', () => {
    const s = toggle(start(layout('Sword\\Black')), ['Sword\\Black\\bin64\\x.ini']);
    expect(layoutOf(s)).toEqual(layout('Sword\\Black', ['Sword\\Black\\bin64\\x.ini']));
    expect(layoutOf(toggle(start(), ['Sword\\Gold']))).toEqual(layout('Sword', ['Sword\\Gold']));
    // (a folder partly out comes in whole, then goes out whole)
    const all = toggle(s, ['Sword\\Black\\bin64']);
    expect(layoutOf(all)).toEqual(layout('Sword\\Black'));
    expect(layoutOf(toggle(all, ['Sword\\Black\\bin64']))).toEqual(layout('Sword\\Black', ['Sword\\Black\\bin64']));
  });

  it('moves files, into the mod and out of it', () => {
    const s = start(layout('Sword\\Black'));
    const into = move(s, ['Sword\\README.txt'], 'Sword\\Black\\bin64')!;
    expect(layoutOf(into).moved).toEqual([{ from: 'Sword\\README.txt', to: 'bin64\\README.txt' }]);
    expect(layoutOf(move(s, ['Sword\\Black\\bin64\\x.ini'], 'Sword')!)).toEqual(
      layout('Sword\\Black', ['Sword\\Black\\bin64\\x.ini']),
    );
    const { sorting, id } = makeFolder(s, 'Sword\\Black', 'ui');
    expect(layoutOf(sorting), 'an empty folder is nothing').toEqual(layout('Sword\\Black'));
    expect(layoutOf(move(sorting, ['Sword\\Gold\\bin64'], id)!).moved).toEqual([
      { from: 'Sword\\Gold\\bin64', to: 'ui\\bin64' },
    ]);
  });

  it('knows where nothing can go', () => {
    const s = start();
    expect(move(s, ['Sword'], 'Sword\\Black')).toBeNull();
    expect(move(s, ['Sword\\Gold\\bin64'], 'Sword\\Black')).toBeNull(); // (there is a bin64 already)
    expect(move(s, ['Sword\\README.txt'], 'Sword')).toBeNull();
    expect(move(s, ['Sword\\README.txt'], 'Sword\\Black\\bin64\\x.asi')).toBeNull();
    expect(move(s, ['Sword\\README.txt'], TOP)).not.toBeNull();
  });

  it('moves and leaves out several at once', () => {
    const s = start();
    // (a folder takes what is in it along, also when that is picked too)
    const both = move(s, ['Sword\\Gold', 'Sword\\Gold\\bin64', 'Sword\\README.txt'], TOP)!;
    expect([...both.items.values()].filter((i) => i.parent === TOP && i.id !== TOP).map((i) => i.id)).toEqual([
      'Sword',
      'Sword\\Gold',
      'Sword\\README.txt',
    ]);
    expect(both.items.get('Sword\\Gold\\bin64')!.parent).toBe('Sword\\Gold');
    // (one that can't go keeps them all)
    expect(move(s, ['Sword\\README.txt', 'Sword\\Gold\\bin64'], 'Sword\\Black')).toBeNull();
    const off = toggle(s, ['Sword\\README.txt', 'Sword\\Gold']);
    expect(off.off.has('Sword\\README.txt')).toBe(true);
    expect(toggle(off, ['Sword\\README.txt', 'Sword\\Black']).off.has('Sword\\README.txt')).toBe(false);
  });

  it('shows a layout as it was left', () => {
    const l = layout(
      'Sword\\Black',
      ['Sword\\Black\\bin64\\x.ini'],
      [{ from: 'Sword\\README.txt', to: 'docs\\README.txt' }],
    );
    const s = sortingOf('Sword.zip', files, l);
    expect(layoutOf(s)).toEqual(l);
    const rows = Object.fromEntries(sortRows(s, {}).map((r) => [r.key, r]));
    expect(rows['Sword\\Black'].tag).toBe('game folder');
    expect(rows['Sword\\Black\\bin64'].check).toBe('mixed');
    expect(rows['Sword\\Black\\bin64\\x.ini']).toMatchObject({ check: 'off', dim: true });
    expect(rows['Sword\\README.txt']).toMatchObject({ check: 'on', dim: false, depth: 4 });
    expect(rows['Sword\\Gold']).toMatchObject({ check: 'none', dim: true });
    // (one in a folder left out that was put elsewhere stays in)
    const inner = layout('Sword', ['Sword\\Black'], [{ from: 'Sword\\Black\\bin64\\x.asi', to: 'x.asi' }]);
    expect(layoutOf(sortingOf('Sword.zip', files, inner))).toEqual(inner);
  });
});
