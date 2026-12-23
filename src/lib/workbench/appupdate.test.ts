import { afterEach, describe, expect, it, vi } from 'vitest';

const core = vi.hoisted(() => ({ asked: [] as string[] }));
vi.mock('@tauri-apps/api/core', () => ({ invoke: async (command: string) => void core.asked.push(command) }));

import { AppUpdate, type AppUpdateHost } from './appupdate.svelte';
import type { MenuEntry, UpdateState } from '#lib/types.ts';

const DAY = 86_400_000;
const label = (e: MenuEntry | null) => (e && typeof e === 'object' ? `${e.label}${e.disabled ? ' (off)' : ''}` : null);

function host(answer: { state: UpdateState; enabled: boolean } | null, more: Partial<AppUpdateHost> = {}) {
  const log: string[] = [];
  const h: AppUpdateHost = {
    call: async <T>(command: string) => {
      core.asked.push(command);
      return answer as T;
    },
    notify: (severity, message) => void log.push(`${severity}: ${message}`),
    current: null,
    ask: () => {},
    remind: true,
    builtOn: undefined,
    ...more,
  };
  return { h, log };
}

afterEach(() => vi.useRealTimers());

describe('AppUpdate', () => {
  it("follows the core's state in the menu entry, the badge and the title bar, and presses through it", async () => {
    const u = new AppUpdate(host({ state: { state: 'none' }, enabled: true }).h);
    expect(u.entry).toBeNull();
    await u.load();
    expect(label(u.entry)).toBe('Check for Updates...');
    u.take({ state: 'checking' });
    expect(u.title).toEqual({ state: 'none' }); // (checks stay out of sight)
    expect(u.badge?.kind).toBe('progress');
    u.take({ state: 'available' } as UpdateState);
    expect(label(u.entry)).toBe('Download Update (1)');
    expect(u.badge).toEqual({ kind: 'number', description: 'New Stroma update available.' });
    core.asked = [];
    u.press();
    u.take({ state: 'ready' });
    u.press();
    expect(core.asked).toEqual(['download_update', 'restart_to_update']);
  });

  it('simulates an update without the core, and ignores its events meanwhile', () => {
    vi.useFakeTimers();
    const { h, log } = host(null);
    const u = new AppUpdate(h);
    u.simulate();
    expect(label(u.entry)).toBe('Download Update (1)');
    u.take({ state: 'none' });
    expect(u.state.state).toBe('available');
    core.asked = [];
    u.press();
    vi.advanceTimersByTime(150 * 22);
    expect(u.state.state).toBe('ready');
    u.press();
    vi.advanceTimersByTime(2000);
    expect(u.state.state).toBe('none');
    expect(core.asked).toEqual([]);
    expect(log).toEqual(['info: Simulated update finished: nothing was installed.']);
  });

  it('reminds of a version two months old at most once in 30 days, when the setting allows it', () => {
    const old = Date.now() - 61 * DAY;
    const u = new AppUpdate(host(null, { builtOn: old }).h);
    u.remindIfDue();
    expect(u.reminder).toMatch(/^This version of Stroma is .+ old\./);
    u.reminder = null;
    u.remindIfDue();
    expect(u.reminder).toBeNull();
    u.reminderShown = Date.now() + DAY; // (a time in the future: the clock was changed)
    u.remindIfDue();
    expect(u.reminder).not.toBeNull();

    for (const more of [{ builtOn: Date.now() - 10 * DAY }, { builtOn: old, remind: false }, { builtOn: undefined }]) {
      const quiet = new AppUpdate(host(null, more).h);
      quiet.remindIfDue();
      expect(quiet.reminder).toBeNull();
    }
  });

  it("keeps the reminder's actions through the passing states", async () => {
    const u = new AppUpdate(host({ state: { state: 'available' } as UpdateState, enabled: true }).h);
    await u.load();
    u.followState();
    expect(u.reminderActions.map((a) => a.label)).toEqual(['Download Update']);
    u.take({ state: 'downloading', progress: 5 });
    u.followState();
    expect(u.reminderActions.map((a) => a.label)).toEqual(['Download Update']);
  });
});
