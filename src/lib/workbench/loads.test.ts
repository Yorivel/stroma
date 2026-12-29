import { beforeEach, describe, expect, it, vi } from 'vitest';

vi.mock('@tauri-apps/api/core', () => ({ Channel: class {} }));
vi.mock('#lib/log.ts', () => ({ log: { info: () => {} } }));

import { NotificationsModel } from '#lib/notifications.svelte.ts';
import type { GameView, InstalledMod, Notice } from '#lib/types.ts';
import type { Came, Missed } from './loads';
import { Operations, type OperationOptions, type Tell } from './operations.svelte';

const target = { game: 'Alba', profile: 'Default' };
const MB = 1024 * 1024;

let notifications: NotificationsModel;
let operations: Operations;
let said: string[];
beforeEach(() => {
  notifications = new NotificationsModel();
  said = [];
  operations = new Operations({
    notifications,
    notify: (_severity, message) => void said.push(message),
    showOutput: () => {},
    showDownloads: () => void said.push('downloads shown'),
  });
});

/** The download of the mod called `name`, 100 MB, until the test ends it. */
function download(name: string, more: Partial<OperationOptions> = {}) {
  let [end, fail, tell] = [(_: string | null) => {}, (_: unknown) => {}, (() => {}) as Tell];
  const again = vi.fn();
  const done = operations.run<string>(
    {
      id: `download:${name}`,
      title: `Downloading '${name}'`,
      failed: `Couldn't download '${name}'`,
      about: { game: 'Alba', name, doing: 'Downloading' },
      again,
      pause: () => end(null),
      cancel: () => fail('stopped'),
      ...more,
    },
    (t) =>
      new Promise((resolve, reject) => {
        [end, fail, tell] = [resolve as typeof end, reject, t];
      }),
  );
  return {
    done,
    again,
    end: (path: string | null = `D:\\dl\\${name}.zip`) => (end(path), done),
    fail: (reason: string) => (fail(reason), done),
    tell: (mb: number) => tell(`${mb} of 100 MB`, mb / 100, [mb * MB, 100 * MB]),
  };
}

const words = (came: Came[]) => {
  const names = came.flatMap((c) => c.installed.map((m) => m.name));
  return { message: `Completed installing ${names}.`, show: { label: 'Show in Mod List', run: () => {} } };
};
/** The install that follows the download of `name`; `reasons`: it fails, of these files. */
async function install(name: string, reasons: Record<string, string> = {}, installed = [name], to = target) {
  const files = [`${name}.zip`, ...Object.keys(reasons).filter((f) => f !== `${name}.zip`)];
  const id = `install:${name}`;
  await operations.run(
    { id, title: `Installing '${name}'`, failed: '', about: { game: 'Alba', name, doing: 'Installing', files } },
    async () => 'report',
  );
  const missed = Object.entries(reasons).map(([file, reason]): Missed => ({
    name: file,
    reason,
    retry: () => said.push(`again ${file}`),
    say: () => {},
  }));
  const mods = installed.map((mod) => ({ name: mod, new: true }) as InstalledMod);
  return operations.loads.came(id, { target: to, installed: mods, view: {} as GameView }, missed, words);
}

const only = (): Notice => {
  expect(notifications.all).toHaveLength(1);
  return notifications.all[0];
};
const rows = () => only().rows?.map((r) => `${r.name}: ${r.detail}`);
const press = (label: string, row?: string) => {
  const notice = only();
  const actions = row ? notice.rows?.find((r) => r.name === row)?.actions : notice.actions;
  const action = actions!.find((a) => a.label === label)!;
  if (!row && !action.keeps) notifications.clear(notice.id);
  action.run();
};
const tick = () => new Promise((r) => setTimeout(r));

describe('Downloads and installs in one notification (#143)', () => {
  it('shows one alone as any other work, and turns it into the shared one in its place', async () => {
    const a = download('A');
    a.tell(50);
    const { id, message, rows: none, actions } = only();
    expect([message, none]).toEqual(["Downloading 'A': 50 of 100 MB", undefined]);
    expect(actions?.map((x) => x.label)).toEqual(['Pause', 'Cancel']);
    const b = download('B');
    b.tell(10);
    expect(only().id).toBe(id);
    expect(only()).toMatchObject({ message: 'Getting 2 mods: 0 done, 60.0 MB of 200.0 MB', progress: 0.3 });
    expect(rows()).toEqual(['A: 50 of 100 MB', 'B: 10 of 100 MB']);
    expect(only().actions?.map((x) => x.label)).toEqual(['Pause All', 'Cancel All', 'Show Downloads']);
    press('Cancel', 'B');
    await b.done;
    expect(only()).toMatchObject({ id, message: "Downloading 'A': 50 of 100 MB", rows: undefined });
    await a.end();
    expect([notifications.all, said]).toEqual([[], []]);
  });

  it('keeps a mod in one row from its download to its install, and says all of it once at the end', async () => {
    const a = download('A');
    const b = download('B');
    const whole = Promise.all([
      operations.loads.gather(async () => (await a.done) && install('A')),
      operations.loads.gather(async () => (await b.done) && install('B')),
    ]);
    a.tell(100);
    b.tell(20);
    await a.end();
    await tick();
    expect(rows()).toEqual(['A: Installed', 'B: 20 of 100 MB']);
    expect(only().message).toBe('Getting 2 mods: 1 done, 120.0 MB of 200.0 MB');
    await b.end();
    expect(await whole).toEqual([true, true]);
    expect(only()).toMatchObject({ message: 'Completed installing A,B.', severity: 'info' });
    expect(said).toEqual([]);
  });

  it('waits for what follows a download before it says how it ended', async () => {
    const a = download('A');
    const b = download('B');
    let answer = () => {};
    const whole = operations.loads.gather(async () => {
      await Promise.all([a.done, b.done]);
      await new Promise<void>((r) => (answer = r)); // (an installer's question)
      await install('A');
    });
    await a.end();
    await b.end();
    await tick();
    expect(rows()).toEqual(['A: Downloaded', 'B: Downloaded']);
    answer();
    await whole;
    expect(only().message).toBe('Completed installing A.');
  });

  it('names what failed among several, with why and Retry', async () => {
    const [a, b, c] = [download('A'), download('B'), download('C')];
    const whole = operations.loads.gather(async () => {
      await a.done;
      await install('A');
      await b.done;
      await install('B', { 'B.zip': 'not an archive' }, []);
      await c.done;
    });
    await a.end();
    await b.end();
    await c.fail('no connection');
    await whole;
    expect(said).toEqual([]);
    expect(only()).toMatchObject({ message: '1 installed, 2 failed', severity: 'error', open: true });
    expect(rows()).toEqual(['A: Installed', 'B.zip: Not an archive', 'C: No connection']);
    press('Retry', 'B.zip');
    expect(said).toEqual(['again B.zip']);
    expect(only().message).toBe('1 installed, 1 failed');
    press('Retry');
    expect(c.again).toHaveBeenCalledOnce();
    expect(notifications.all).toEqual([]);
  });

  it('says one failure as before when nothing else came of the round', async () => {
    const [a, b] = [download('A'), download('B')];
    await a.fail('no connection');
    press('Cancel', 'B');
    await b.done;
    expect(said).toEqual(["Couldn't download 'A': no connection"]);
    expect(notifications.all).toEqual([]);
  });

  it('gathers what one install of several archives came to', async () => {
    let together: boolean | undefined;
    await operations.loads.gather(async () => {
      together = await install('A', { 'X.zip': 'broken' }, ['A', 'B']);
    });
    expect(together).toBe(true);
    expect(only().message).toBe('2 installed, 1 failed');
    notifications.clear(only().id);
    // (nothing failed: as before, said by the install itself)
    expect(await operations.loads.gather(() => install('A'))).toBe(false);
    expect(notifications.all).toEqual([]);
  });

  it('keeps an install that asks something in its row, and tells what failed after the question', async () => {
    const about = { game: 'Alba', doing: 'Installing' as const };
    const other = download('Third');
    const id = 'install:1';
    const step = (title: string, more: Partial<OperationOptions>, work = async () => 'report') =>
      operations.run({ id, title, failed: '', about: { ...about, files: ['a.zip', 'b.zip'] }, ...more }, work);
    await operations.loads.gather(async () => {
      await step('Installing 2 mods', { about: { ...about, name: '2 mods', files: ['a.zip', 'b.zip'] } });
      await step('b', { goesOn: true, about: { ...about, files: ['b.zip'] } });
      await step('c', { goesOn: true, about: { ...about, name: 'c', files: ['c.zip'] } }, () => Promise.reject('bad'));
      expect(rows()?.[1]).toBe('2 mods: Bad');
      const mods = ['A', 'B'].map((name) => ({ name, new: true }) as InstalledMod);
      expect(operations.loads.came(id, { target, installed: mods, view: {} as GameView }, [], words)).toBe(true);
    });
    expect(rows()).toHaveLength(2);
    await other.end();
    operations.loads.arrived('Alba', 'D:\\dl\\Third.zip');
    expect(only().message).toBe('2 installed, 1 failed');
  });

  it('pauses and resumes all of them, and keeps the paused ones for the next round', async () => {
    const [a, b] = [download('A'), download('B')];
    a.tell(30);
    press('Pause All');
    await Promise.all([a.done, b.done]);
    expect(only()).toMatchObject({ message: '2 downloads are paused', progress: undefined });
    expect(rows()).toEqual(['A: Paused, 30 of 100 MB', 'B: Paused']);
    press('Resume All');
    expect([a.again.mock.calls.length, b.again.mock.calls.length]).toEqual([1, 1]);
    const again = download('A');
    expect(rows()).toEqual(['A: Downloading...', 'B: Paused']);
    expect(only().message).toBe('Getting 2 mods: 0 done, 1 paused, 30.0 MB of 100.0 MB');
    await again.end();
    expect(only().message).toBe("Paused: Downloading 'B'");
    press('Cancel');
    expect([notifications.all, operations.all]).toEqual([[], []]);
  });

  it('shares one notification for those an earlier run left', () => {
    for (const name of ['A', 'B', 'C', 'D'])
      operations.left(
        { id: name, title: name, failed: '', about: { game: 'Alba', name, doing: 'Downloading' } },
        '1 of 2 MB',
        0.5,
      );
    expect(only().message).toBe('4 downloads are paused');
    press('Cancel All');
    expect([notifications.all, operations.all]).toEqual([[], []]);
  });

  it('goes on in the status bar for all of them once hidden, and is not brought up again by the next', () => {
    download('A');
    notifications.hideToasts();
    const b = download('B');
    b.tell(50);
    expect(notifications.toasts).toEqual([]);
    expect(operations.hidden).toBe('Getting 2 mods: 0 done, 50.0 MB of 100.0 MB');
  });

  it('leaves other work to its own notification', () => {
    download('A');
    download('B');
    void operations.run({ id: 'backup', title: 'Backing up', failed: '' }, () => new Promise(() => {}));
    expect(notifications.all.map((n) => n.message)).toEqual(['Getting 2 mods: 0 done', 'Backing up...']);
  });

  it('gathers the files that wait for Install', async () => {
    const installs: string[] = [];
    const ready = (name: string, game = 'Alba', into?: string) =>
      operations.loads.ready({
        path: `D:\\dl\\${name}.zip`,
        target: { game, profile: 'Default' },
        into,
        install: (paths, to) => void installs.push(`${to.game}: ${paths}`),
      });
    ready('A');
    expect(only().message).toBe('Downloaded A.zip.');
    const { id } = only();
    ready('B', 'Brin', 'Brin');
    ready('C');
    expect(only()).toMatchObject({ id, message: '3 downloads are ready' });
    expect(rows()).toEqual(['A.zip: ', 'B.zip: For Brin', 'C.zip: ']);
    press('Install', 'A.zip');
    expect(only().message).toBe('2 downloads are ready');
    press('Show Downloads');
    expect(only().message).toBe('2 downloads are ready');
    // (installed from the Downloads view meanwhile)
    await operations.loads.gather(() => install('C'));
    expect(only().message).toBe('Downloaded B.zip for Brin.');
    ready('D');
    press('Install All');
    expect(installs).toEqual(['Alba: D:\\dl\\A.zip', 'Brin: D:\\dl\\B.zip', 'Alba: D:\\dl\\D.zip']);
    // (cleared: they aren't brought up again)
    ready('E');
    expect(only().message).toBe('Downloaded E.zip.');
  });
});
