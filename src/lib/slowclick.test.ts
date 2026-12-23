// @vitest-environment happy-dom
import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest';

vi.mock('@tauri-apps/api/core', () => ({ invoke: async () => 300 }));

import { readDoubleClickTime, slowClick } from './slowclick';

describe('slowClick', () => {
  beforeEach(() => void vi.useFakeTimers());
  afterEach(() => void vi.useRealTimers());

  it("renames once the double-click time is over, Windows' default until the user's is read", async () => {
    const rename = vi.fn();
    slowClick(rename);
    vi.advanceTimersByTime(499);
    expect(rename).not.toHaveBeenCalled();
    vi.advanceTimersByTime(1);
    expect(rename).toHaveBeenCalledOnce();

    readDoubleClickTime();
    await vi.advanceTimersByTimeAsync(0);
    slowClick(rename);
    vi.advanceTimersByTime(300);
    expect(rename).toHaveBeenCalledTimes(2);
  });

  // (not the window's blur: happy-dom's events don't have the window itself as their target, as a browser's do)
  it.each(['pointerdown', 'keydown', 'wheel'])('is dropped by a %s meanwhile', (event) => {
    const rename = vi.fn();
    slowClick(rename);
    window.dispatchEvent(new Event(event));
    vi.advanceTimersByTime(1000);
    expect(rename).not.toHaveBeenCalled();
  });
});
