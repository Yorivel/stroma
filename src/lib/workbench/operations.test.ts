import { describe, expect, it, vi } from 'vitest';

vi.mock('@tauri-apps/api/core', () => ({ Channel: class {} }));
vi.mock('#lib/log.ts', () => ({ log: { info: () => {} } }));

import { NotificationsModel } from '#lib/notifications.svelte.ts';
import type { NoticeAction } from '#lib/types.ts';
import { Operations, type OperationOptions, type Subject, type Tell } from './operations.svelte';

function made() {
  const notifications = new NotificationsModel();
  const said: { message: string; actions: NoticeAction[] }[] = [];
  const operations = new Operations({
    notifications,
    notify: (_severity, message, _suggestion, actions) => void said.push({ message, actions }),
    showOutput: () => {},
    showDownloads: () => {},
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
  about: { game: 'lib/Alba', doing: 'Downloading', modIds: [7], fileIds: [70], files: ['a.zip'] },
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
    // (its mod's buttons say so: the mod's, that file's and that archive's, not another file's or another game's)
    const on = (game: string, mod: Subject) => operations.on(game, mod)?.label;
    expect(on('lib/Alba', { modId: 7 })).toBe('Downloading');
    expect(on('lib/Alba', { modId: 7, fileId: 70 })).toBe('Downloading');
    expect(on('lib/Alba', { modId: null, files: ['a.zip'] })).toBe('Downloading');
    expect(on('lib/Alba', { modId: 7, fileId: 71, files: ['b.zip'] })).toBeUndefined();
    expect(on('lib/Other', { modId: 7 })).toBeUndefined();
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
    const button = operations.on('lib/Alba', { modId: 7 });
    expect(button?.label).toBe('Resume');
    button?.resume?.(); // (the notification being gone)
    expect(again).toHaveBeenCalledOnce();
    await paused();
    press(notifications, 'Cancel');
    expect(cancel).toHaveBeenCalledOnce();
    expect(operations.all).toEqual([]);
  });

  it('takes one that an earlier run left as paused', async () => {
    const { notifications, operations } = made();
    const [again, cancel] = [vi.fn(), vi.fn()];
    operations.left(options({ again, cancel }), '3 of 4 GB', 0.75);
    operations.left(options(), '0 of 4 GB', 0); // (there already)
    expect(notifications.all.map((n) => n.message)).toEqual(["Paused: Downloading 'Alpha' (3 of 4 GB)"]);
    expect([operations.runs('download:1'), operations.anyPaused]).toEqual([false, true]);
    operations.on('lib/Alba', { fileId: 70 })?.resume?.();
    expect(again).toHaveBeenCalledOnce();
    press(notifications, 'Cancel');
    expect([cancel.mock.calls.length, operations.all]).toEqual([1, []]);
  });

  it('goes on with paused downloads only, when all of them are resumed', async () => {
    const { notifications, operations } = made();
    const [download, move, cancel] = [vi.fn(), vi.fn(), vi.fn()];
    operations.left(options({ id: 'move', about: undefined, again: move, cancel }), '', null);
    expect(operations.anyPaused).toBe(false);
    operations.left(options({ again: download }), '', null);
    expect(operations.anyPaused).toBe(true);
    operations.resumeAll();
    expect([download.mock.calls.length, move.mock.calls.length]).toEqual([1, 0]);
    operations.replaced('move');
    expect([operations.find('move'), cancel.mock.calls.length, notifications.all.length]).toEqual([undefined, 0, 1]);
  });

  it('tells a step of other work there, and leaves its failure to it', async () => {
    const { notifications, operations, said } = made();
    const w = work();
    const told: string[] = [];
    const done = operations.run(
      options({ within: { id: 'all', tell: (detail) => void told.push(detail) } }),
      w.started,
    );
    w.tell('1 of 2 MB', 0.5);
    expect(told).toEqual(['1 of 2 MB']);
    w.fail('no connection');
    await expect(done).rejects.toBe('no connection');
    expect([notifications.all, said, operations.all]).toEqual([[], [], []]);
  });

  it('stops the step that runs with the whole, and starts no other', async () => {
    const { notifications, operations, said } = made();
    const w = work();
    const started = vi.fn(async () => 'more');
    const within = { id: 'all', tell: () => {} };
    let second: string | null = 'not run';
    let hidden: string | null = null;
    const whole = operations.run({ id: 'all', title: 'Installing X', failed: 'x', cancel: () => {} }, async () => {
      setTimeout(() => {
        notifications.hideToasts();
        hidden = operations.hidden; // (the step runs by now, and is the newer one)
        press(notifications, 'Cancel');
      });
      const first = await operations.run(options({ within, cancel: () => w.fail('cancelled') }), w.started);
      expect([first, operations.stopped('all')]).toEqual([null, true]);
      second = await operations.run(options({ id: 'b', within }), started);
      return true;
    });
    await whole;
    expect(hidden).toBe('Installing X...');
    expect(second).toBeNull();
    expect(started).not.toHaveBeenCalled();
    expect([notifications.all, said, operations.all]).toEqual([[], [], []]);
  });
});
