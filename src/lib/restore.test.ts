import { describe, expect, it } from 'vitest';
import type { Block, Inline } from './markdown.ts';
import { linkOf, restoreCard, restorePage, type RestoreCheck, type Wanted } from './restore.ts';

const wanted = (name: string, nexusFileId: number): Wanted => ({
  name,
  nexusId: 7,
  nexusFileId,
  file: `${name}.zip`,
  size: 1024,
  page: 'https://www.nexusmods.com/game/mods/7',
});
const check = (change: Partial<RestoreCheck> = {}): RestoreCheck => ({
  mods: 5,
  here: [],
  download: [],
  missing: [],
  unknown: [],
  unasked: null,
  refused: [],
  ...change,
});

const words = (runs: Inline[]): string =>
  runs.map((run) => (typeof run.text === 'string' ? run.text : words(run.text as Inline[]))).join('');
const said = (blocks: Block[]): string =>
  blocks
    .map((b) => {
      if (b.kind === 'list') return b.items.map((item) => words(item.text)).join('\n');
      return b.kind === 'paragraph' || b.kind === 'heading' ? words(b.text) : '';
    })
    .join('\n');
const links = (blocks: Block[]) =>
  blocks
    .flatMap((b) => (b.kind === 'list' ? b.items.flatMap((item) => item.text) : b.kind === 'paragraph' ? b.text : []))
    .flatMap((run) => (run.kind === 'page' ? [linkOf(run.href)] : []));

describe('restoreCard', () => {
  it('says what comes from where, a file of several mods counted once', () => {
    const { title, detail, list } = restoreCard(
      'Alba',
      check({ here: ['H'], download: [wanted('A', 1), wanted('B', 1), wanted('C', 2)] }),
      true,
    );
    expect(title).toBe('Restore Alba from this backup?');
    expect(said(detail)).toBe('1 mod is restored from files on this PC. 3 mods are downloaded from Nexus Mods (2 KB).');
    expect(list).toEqual([]);
  });

  it("names the mods nobody has, and that it wouldn't be what was backed up", () => {
    const { title, detail, list } = restoreCard(
      'Alba',
      check({ here: ['H', 'I', 'J'], missing: [wanted('Z', 1), wanted('A', 2)], refused: ['C:\\x\\Other.zip'] }),
      false,
    );
    expect(title).toBe("2 mods of Alba can't be restored.");
    expect(said(detail)).toContain("the result isn't what you backed up");
    expect(said(detail)).toContain("Not used, as it isn't one of the files it needs: Other.zip.");
    expect(said(list)).toBe('A: A.zip (1 KB), Page\nZ: Z.zip (1 KB), Page');
  });

  it("says when Nexus Mods couldn't be asked, which isn't that a file is gone", () => {
    const { title, detail, list } = restoreCard(
      'Alba',
      check({ here: ['H'], unknown: [wanted('A', 1)], unasked: 'no answer' }),
      true,
    );
    expect(title).toBe("Stroma couldn't ask Nexus Mods about 1 mod of Alba.");
    expect(said(detail)).toContain("Its file isn't in your downloads. no answer.");
    expect(said(detail)).not.toContain('any more');
    expect(said(list)).toContain('A: A.zip');
  });
});

describe('restorePage', () => {
  it('offers what can be done, and nothing twice while it runs', () => {
    const waits = check({ mods: 2, download: [wanted('A', 1)], missing: [wanted('B', 2)] });
    expect(links(restorePage(waits, true, false)).map((l) => l.to)).toEqual([
      'files',
      'look',
      'all',
      'mod',
      'get',
      'mod',
    ]);
    expect(links(restorePage(waits, false, false)).map((l) => l.to)).not.toContain('all');
    expect(links(restorePage(waits, true, true)).map((l) => l.to)).toEqual(['mod', 'get', 'mod']);
    expect(said(restorePage(check({ mods: 0 }), true, false))).toBe('Every mod has its files again.');
  });

  it('names every mod that waits, also those whose file is here, and why one failed', () => {
    const blocks = restorePage(
      check({ mods: 3, here: ['B', 'A'], unknown: [wanted('C', 1)], unasked: 'no answer' }),
      true,
      false,
      new Map([['A', "it can't be read"]]),
    );
    expect(said(blocks)).toContain("A: it can't be read\nB");
    expect(said(blocks)).toContain('C: C.zip');
    expect(links(blocks).map((l) => l.to)).toEqual(['files', 'look', 'look', 'mod', 'mod', 'mod']);
  });
});
