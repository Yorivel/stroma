import { describe, expect, it } from 'vitest';
import { bytes } from './format';

describe('bytes', () => {
  it('picks the largest unit that fits', () => {
    expect(bytes(500)).toBe('1 KB');
    expect(bytes(840 * 1024)).toBe('840 KB');
    expect(bytes(12.4 * 1024 ** 2)).toBe('12.4 MB');
    expect(bytes(412 * 1024 ** 3)).toBe('412.0 GB');
    expect(bytes(1.8 * 1024 ** 4)).toBe('1.8 TB');
  });
});
