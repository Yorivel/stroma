import { describe, expect, it } from 'vitest';

import { notAPage, pageNumbers, pageOf, paged } from './pages.ts';

describe('a list in pages', () => {
  it('has the items of its page, and the last page when the list got shorter', () => {
    expect(paged(200, 80, 2)).toEqual({ page: 2, pages: 3, from: 80, to: 160 });
    expect(paged(200, 80, 3)).toEqual({ page: 3, pages: 3, from: 160, to: 200 });
    expect(paged(160, 80, 9)).toEqual({ page: 2, pages: 2, from: 80, to: 160 });
    expect(paged(0, 80, 1)).toEqual({ page: 1, pages: 1, from: 0, to: 0 });
    expect(paged(5000, 0, 4)).toEqual({ page: 1, pages: 1, from: 0, to: 5000 });
    expect([pageOf(79, 80), pageOf(80, 80), pageOf(500, 0)]).toEqual([1, 2, 1]);
  });

  it('shows the first, the last and the numbers around the page, always as many', () => {
    expect(pageNumbers(1, 1)).toEqual([1]);
    expect(pageNumbers(3, 7)).toEqual([1, 2, 3, 4, 5, 6, 7]);
    expect(pageNumbers(4, 20)).toEqual([1, 2, 3, 4, 5, null, 20]);
    expect(pageNumbers(10, 20)).toEqual([1, null, 9, 10, 11, null, 20]);
    expect(pageNumbers(17, 20)).toEqual([1, null, 16, 17, 18, 19, 20]);
  });

  it('takes only a page there is', () => {
    expect(['1', ' 20 '].map((t) => notAPage(t, 20))).toEqual([null, null]);
    for (const typed of ['', '0', '21', '-1', '2.5', 'x'])
      expect(notAPage(typed, 20)).toBe('Type a number from 1 to 20.');
  });
});
