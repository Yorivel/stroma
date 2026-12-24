import { describe, expect, it } from 'vitest';
import { oneButton } from './doubleclick.ts';

/** Stands in for an element: only what `oneButton` asks of one (the tests run without a page). */
class Stub {
  worded: boolean;
  constructor(worded = true) {
    this.worded = worded;
  }
  matches() {
    return this.worded;
  }
  closest() {
    return this;
  }
}
globalThis.Element ??= Stub as unknown as typeof Element;

/** Whether a click goes through. */
function goes(drop: (e: MouseEvent) => void, target: Stub, detail: number): boolean {
  let through = true;
  drop({
    target,
    detail,
    preventDefault() {},
    stopImmediatePropagation: () => (through = false),
  } as unknown as MouseEvent);
  return through;
}

describe('a double click', () => {
  it('acts on the button it began on only', () => {
    const [install, next] = [new Stub(), new Stub()];
    const drop = oneButton();
    expect(goes(drop, install, 1)).toBe(true);
    expect(goes(drop, next, 2)).toBe(false);
    expect(goes(drop, install, 2)).toBe(true);
    expect(goes(drop, next, 1)).toBe(true);
    expect(goes(drop, install, 0)).toBe(true); // (the keyboard's)
  });

  it('goes through on icons: tabs are closed one after the other so', () => {
    const drop = oneButton();
    expect(goes(drop, new Stub(false), 1)).toBe(true);
    expect(goes(drop, new Stub(false), 2)).toBe(true);
  });
});
