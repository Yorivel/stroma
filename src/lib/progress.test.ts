import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest';
import { PROGRESS_DELAY, WindowProgress, type ProgressTask } from './progress.svelte';

const task = (id: string, message: string | null = null): ProgressTask => ({ id, title: `Doing ${id}`, message });

describe('WindowProgress (VS Code progressService.ts withWindowProgress)', () => {
  beforeEach(() => vi.useFakeTimers());
  afterEach(() => vi.useRealTimers());

  it('shows a task after 150 ms, as "<title>: <message>", for at least 150 ms', () => {
    const p = new WindowProgress();
    p.set([task('a', 'Downloading')]);
    expect(p.text).toBeNull();
    vi.advanceTimersByTime(PROGRESS_DELAY);
    expect(p.text).toBe('Doing a: Downloading');
    p.set([task('a', 'Downloading (45%)')]);
    expect(p.text).toBe('Doing a: Downloading (45%)');
    vi.advanceTimersByTime(50);
    p.set([]);
    expect(p.text).toBe('Doing a: Downloading (45%)');
    vi.advanceTimersByTime(100);
    expect(p.text).toBeNull();
  });

  it('never shows a task done within 150 ms', () => {
    const p = new WindowProgress();
    p.set([task('a')]);
    vi.advanceTimersByTime(100);
    p.set([]);
    vi.advanceTimersByTime(PROGRESS_DELAY);
    expect(p.text).toBeNull();
    expect(p.showing).toEqual([]);
  });

  it('shows the newest task', () => {
    const p = new WindowProgress();
    p.set([task('a')]);
    vi.advanceTimersByTime(PROGRESS_DELAY);
    p.set([task('b'), task('a')]);
    expect(p.text).toBe('Doing a');
    vi.advanceTimersByTime(PROGRESS_DELAY);
    expect(p.text).toBe('Doing b');
    p.set([task('a')]);
    vi.advanceTimersByTime(PROGRESS_DELAY);
    expect(p.text).toBe('Doing a');
  });
});
