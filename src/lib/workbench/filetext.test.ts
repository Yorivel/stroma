import { describe, expect, it, vi } from 'vitest';

/** Monaco's text, as far as a file's goes: each change makes a new version, undo goes back to the one before. */
const made = vi.hoisted(() => [] as { gone: boolean }[]);
vi.mock('#lib/editor/monaco.ts', () => {
  class Model {
    gone = false;
    #version = 1;
    #told = () => {};
    constructor(private text: string) {
      made.push(this);
    }
    getValue = () => this.text;
    setValue = (text: string) => ((this.text = text), (this.#version += 10), this.#told());
    getAlternativeVersionId = () => this.#version;
    undo = () => ((this.#version -= 10), this.#told());
    onDidChangeContent = (told: () => void) => (this.#told = told);
    dispose = () => (this.gone = true);
  }
  return { monaco: { editor: { createModel: (text: string) => new Model(text) }, Uri: { from: () => '' } } };
});

import { FileText, type FileTextHost } from './filetext.svelte.ts';
import type { TextView } from '#lib/types.ts';

const view = (text: string, stamp = 's1') => ({ text, stamp, encoding: 'utf-8' }) as TextView;
function text(more: Partial<FileTextHost> = {}) {
  const written: [string, string][] = [];
  const file = new FileText({
    name: 'a.ini',
    readOnly: false,
    read: vi.fn(async () => view('one')),
    readOther: () => undefined,
    readAgain: async () => view('fresh', 's9'),
    write: async (typed, { stamp }) => (written.push([typed, stamp]), `${stamp}+`),
    ...more,
  });
  return { file, written };
}
const own = (file: FileText) => file.models!.own as unknown as { setValue(t: string): void; undo(): void };

describe("a file's text", () => {
  it('is read once, whichever editors show it', async () => {
    const read = vi.fn(async () => view('one'));
    const { file } = text({ read });
    await Promise.all([file.open(), file.open()]);
    expect([read.mock.calls.length, file.models?.own.getValue(), file.dirty]).toEqual([1, 'one', false]);
  });

  it('is unchanged again once the changes are undone or saved', async () => {
    const { file, written } = text();
    await file.open();
    own(file).setValue('two');
    expect(file.dirty).toBe(true);
    own(file).undo();
    expect(file.dirty).toBe(false);
    own(file).setValue('three');
    expect([await file.save(), file.dirty]).toEqual([true, false]);
    own(file).setValue('four');
    await file.save();
    // (the second one goes by the stamp of the first)
    expect(written).toEqual([
      ['three', 's1'],
      ['four', 's1+'],
    ]);
  });

  it('keeps what was typed while it was being saved, and all of it when that fails', async () => {
    const { file } = text({ write: async () => (own(file).setValue('later'), 's2') });
    await file.open();
    own(file).setValue('two');
    expect([await file.save(), file.dirty]).toEqual([true, true]);
    const refused = text({ write: async () => null }).file;
    await refused.open();
    own(refused).setValue('two');
    expect([await refused.save(), refused.dirty, refused.models?.own.getValue()]).toEqual([false, true, 'two']);
  });

  it('reads the file again for Revert File', async () => {
    const { file } = text();
    await file.open();
    own(file).setValue('two');
    await file.revert();
    expect([file.models?.own.getValue(), file.dirty]).toEqual(['fresh', false]);
  });

  it('says why it cannot be read, and lets its texts go with its tab', async () => {
    const { file } = text({ read: async () => Promise.reject(new Error('no such file')) });
    await file.open();
    expect([file.failed, file.models]).toEqual(['Error: no such file', null]);
    const { file: both } = text({ readOther: async () => view('other') });
    await both.open();
    expect(both.failed).toBe('');
    const open = made.slice(-2);
    both.dispose();
    expect(open.map((m) => m.gone)).toEqual([true, true]);
    const closed = text().file;
    const reading = closed.open();
    closed.dispose();
    await reading;
    expect(closed.models).toBeNull();
  });
});
