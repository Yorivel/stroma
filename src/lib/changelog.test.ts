import { describe, expect, it } from 'vitest';

import { lineKind, linesOf, newerThan, withChangelog } from './changelog';
import type { ModFile } from './types';

const file = (fileId: number, version: string, changelogText: string[]) =>
  ({ fileId, name: `File ${fileId}`, version, date: fileId, changelogText }) as ModFile;

describe('changelog', () => {
  const files = [file(4, '3', ['New']), file(3, '2', ['Fixed']), file(2, '2', ['Fixed']), file(1, '1', [' '])];

  it('has each version once, and only those that say something', () => {
    expect(withChangelog(files).map((f) => f.fileId)).toEqual([4, 3]);
  });

  it('is what came after the installed file; nothing where that is not known', () => {
    expect(newerThan(files, 1).map((f) => f.version)).toEqual(['3', '2']);
    expect(newerThan(files, 3).map((f) => f.version)).toEqual(['3']);
    expect([newerThan(files, 9), newerThan(files, undefined)]).toEqual([[], []]);
  });

  it('leaves out empty and drawn lines, and tells items, headings and text apart', () => {
    expect(linesOf(file(1, '1', ['', '=====', '- Fixed &amp; tidied', 'Notes']))).toEqual([
      '- Fixed & tidied',
      'Notes',
    ]);
    expect(['- Fixed it', 'Notes', 'It works again.'].map(lineKind)).toEqual([
      { kind: 'li', text: 'Fixed it' },
      { kind: 'h3', text: 'Notes' },
      { kind: 'p', text: 'It works again.' },
    ]);
  });
});
