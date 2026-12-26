import { afterEach, describe, expect, it } from 'vitest';
import { askForGood, fromBin } from './texts.ts';

describe('what a deletion says of the Recycle Bin', () => {
  afterEach(() => askForGood(true));

  it('only names the bin while what it refuses is asked about', () => {
    expect(fromBin(1)).toBe('You can restore it from the Recycle Bin.');
    expect(fromBin(2)).toBe('You can restore them from the Recycle Bin.');
  });

  it('says what goes for good once that is no longer asked, but not of saves', () => {
    askForGood(false);
    expect(fromBin(2)).toContain('is deleted for good');
    expect(fromBin(2, true)).toBe('You can restore them from the Recycle Bin.');
  });
});
