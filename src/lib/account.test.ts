import { describe, expect, it } from 'vitest';
import { accountRows } from './account';

describe('accountRows', () => {
  it("lists a free account's rows, then Premium's extras locked", () => {
    const rows = accountRows(false);
    expect(rows.filter((r) => r.locked).map((r) => r.text)).toEqual(['No download speed cap']);
    expect(rows.at(-1)?.locked).toBe(true);
    expect(rows.some((r) => !r.locked && r.text.includes('about 3 MB/s'))).toBe(true);
  });

  it('lists Premium with nothing locked and each line once', () => {
    const rows = accountRows(true);
    expect(rows.every((r) => !r.locked)).toBe(true);
    expect(new Set(rows.map((r) => r.text)).size).toBe(rows.length);
    expect(rows.map((r) => r.text)).toContain('No download speed cap');
  });
});
