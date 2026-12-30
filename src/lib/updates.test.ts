import { describe, expect, it } from 'vitest';
import { byDownload, differentFile, isPossible, isWaiting, leading, newVersion, updateLabel } from './updates';
import { shortDate } from './format';
import type { DownloadUpdate, ModFile } from './types';

const file = (version: string | null, category = 'MAIN', groupId: number | null = 3) =>
  ({ fileId: 7, name: 'Mod', version, category, date: 86_400 * 400, groupId, changelogText: [] }) as ModFile;
const update = (kind: string, more: Partial<DownloadUpdate> = {}) =>
  ({ key: 'a', modName: 'Mod', updates: null, update: { kind, fileId: 7 }, ...more }) as DownloadUpdate;

describe("an installed file's update", () => {
  it('shows the date where the author did not raise the version', () => {
    expect(newVersion({ file: file('1.1'), mine: file('1.0') })).toBe('1.1');
    expect(newVersion({ file: file('1.0'), mine: file(' 1.0') })).toBe(`1.0 of ${shortDate(86_400 * 400)}`);
    expect(updateLabel(newVersion({ file: file(null), mine: file(null) }))).toBe('Update to the newest file');
  });

  it('leads a row of several files with the one that waits', () => {
    const [current, ignored, waits] = [
      update('current'),
      update('available', { updates: 'ignore' }),
      update('available'),
    ];
    expect(leading([current, ignored, waits])).toBe(waits);
    expect(leading([current, ignored])).toBe(ignored);
    expect(leading()).toBeUndefined();
    expect(byDownload([current, waits, update('current', { key: 'b' })]).a).toEqual([current, waits]);
  });

  it('is only possible where the user has to tell, and quiet when ignored', () => {
    expect([isWaiting(update('possible')), isPossible(update('possible'))]).toEqual([false, true]);
    expect(isPossible(update('possible', { updates: 'ignore' }))).toBe(false);
  });

  it('keeps of a different file what tells when to ask again', () => {
    const asked = update('possible', { file: file('1.0'), mine: file('1.0', 'OLD_VERSION') });
    expect(differentFile(asked)).toEqual({ file: 7, group: 3, date: 86_400 * 400, 'installed-offered': false });
    expect(differentFile({ ...asked, file: file('1.0', 'MAIN', null) })).not.toHaveProperty('group');
    expect(differentFile(update('retired', { file: null }))).toBeNull();
  });
});
