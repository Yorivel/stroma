import { describe, expect, it, vi } from 'vitest';

vi.mock('@tauri-apps/api/core', () => ({ Channel: class {} }));
vi.mock('#lib/log.ts', () => ({ log: { info: () => {} } }));

import { NotificationsModel } from '#lib/notifications.svelte.ts';
import type { NoticeAction } from '#lib/types.ts';
import { Operations, type OperationOptions, type Tell } from './operations.svelte';

function made() {
  const notifications = new NotificationsModel();
  const said: { message: string; actions: NoticeAction[] }[] = [];
  const operations = new Operations({
    notifications,
    notify: (_severity, message, _suggestion, actions) => void said.push({ message, actions }),
    showOutput: () => {},
  });
  return { notifications, operations, said };
}

/** Work that goes on until the test ends it. */
function work() {
  let end: (value: string | null) => void = () => {};
  let fail: (e: unknown) => void = () => {};
  let tell: Tell = () => {};
  const started = (t: Tell) =>
    new Promise<string | null>((resolve, reject) => {
      [tell, end, fail] = [t, resolve, reject];
    });
  return {
    started,
    tell: (...a: Parameters<Tell>) => tell(...a),
    end: (v: string | null) => end(v),
    fail: (e: unknown) => fail(e),
  };
}

const options = (more: Partial<OperationOptions> = {}): OperationOptions => ({
  id: 'download:1',
  title: "Downloading 'Alpha'",
  failed: "Couldn't download 'Alpha'",
  about: { game: 'lib/Alba', modId: 7 },
  ...more,
});
const press = (n: NotificationsModel, label: string) => {
  const notice = n.all.find((x) => x.actions?.some((a) => a.label === label));
  n.clear(notice!.id);
  notice!.actions!.find((a) => a.label === label)!.run();
};

describe('Operations (progressService.ts)', () => {
  it('shows work at once, by name, until it ends', async () => {
    const { notifications, operations } = made();
    const w = work();
    const done = operations.run(options(), w.started);
    expect(notifications.all.map((n) => n.message)).toEqual(["Downloading 'Alpha'..."]);
    w.tell('1 of 2 MB', 0.5);
    expect(notifications.all[0]).toMatchObject({ message: "Downloading 'Alpha': 1 of 2 MB", progress: 0.5 });
    expect(operations.on('lib/Alba', { modId: 7, files: [] })?.id).toBe('download:1');
    expect(operations.on('lib/Other', { modId: 7, files: [] })).toBeUndefined();
    w.end('got.zip');
    expect(await done).toBe('got.zip');
    w.tell('2 of 2 MB', 1); // (a last message after the answer)
    expect([notifications.all, operations.all]).toEqual([[], []]);
  });

  it('goes on in the status bar once its notification is hidden, and stays through Clear All', async () => {
    const { notifications, operations } = made();
    const w = work();
    const done = operations.run(options(), w.started);
    expect(operations.hidden).toBeNull();
    notifications.hideToasts();
    expect(operations.hidden).toBe("Downloading 'Alpha'...");
    notifications.show();
    expect(operations.hidden).toBeNull();
    notifications.clearAll();
    expect(notifications.all).toHaveLength(1);
    w.end(null);
    await done;
    expect(operations.hidden).toBeNull();
  });

  it('names what failed, with Retry and the log; not what the user stopped', async () => {
    const { notifications, operations, said } = made();
    const again = vi.fn();
    const w = work();
    let done = operations.run(options({ again, cancel: () => {} }), w.started);
    w.fail('no connection');
    expect(await done).toBeNull();
    expect(said[0].message).toBe("Couldn't download 'Alpha': no connection");
    expect(said[0].actions.map((a) => a.label)).toEqual(['Retry', 'Show Output']);
    said[0].actions[0].run();
    expect(again).toHaveBeenCalledOnce();
    done = operations.run(options({ again, cancel: () => w.fail('stopped') }), w.started);
    press(notifications, 'Cancel');
    await done;
    expect(said).toHaveLength(1);
  });

  it('keeps a paused one until it is resumed or cancelled', async () => {
    const { notifications, operations } = made();
    const w = work();
    const again = vi.fn();
    const cancel = vi.fn();
    const paused = async () => {
      const done = operations.run(options({ again, cancel, pause: () => w.end(null) }), w.started);
      w.tell('3 of 4 GB', 0.75);
      press(notifications, 'Pause');
      expect(operations.runs('download:1')).toBe(true); // (until it has stopped)
      await done;
    };
    await paused();
    expect(operations.runs('download:1')).toBe(false);
    expect(operations.find('download:1')?.paused).toBe(true);
    expect(notifications.all.map((n) => n.message)).toEqual(["Paused: Downloading 'Alpha' (3 of 4 GB)"]);
    notifications.clear(notifications.all[0].id);
    operations.resume('download:1'); // (from its row, the notification being gone)
    expect(again).toHaveBeenCalledOnce();
    await paused();
    press(notifications, 'Cancel');
    expect(cancel).toHaveBeenCalledOnce();
    expect(operations.all).toEqual([]);
  });

  it('tells a step of other work there, and leaves its failure to it', async () => {
    const { notifications, operations, said } = made();
    const w = work();
    const told: string[] = [];
    const done = operations.run(options({ within: (detail) => void told.push(detail) }), w.started);
    w.tell('1 of 2 MB', 0.5);
    expect(told).toEqual(['1 of 2 MB']);
    w.fail('no connection');
    await expect(done).rejects.toBe('no connection');
    expect([notifications.all, said, operations.all]).toEqual([[], [], []]);
  });
});
