import { describe, expect, it, vi } from 'vitest';

vi.mock('@tauri-apps/api/core', () => ({ Channel: class {} }));
vi.mock('#lib/log.ts', () => ({ log: { info: () => {} } }));

import { NotificationsModel } from '#lib/notifications.svelte.ts';
import { Operations, type About, type OperationOptions } from './operations.svelte';

const operations = () =>
  new Operations({
    notifications: new NotificationsModel(),
    notify: () => {},
    showOutput: () => {},
    showDownloads: () => {},
  });
const download = (about: Partial<About> = {}, more: Partial<OperationOptions> = {}): OperationOptions => ({
  id: 'download:70',
  title: "Downloading 'Alpha'",
  failed: "Couldn't download 'Alpha'",
  about: {
    game: 'Alba',
    name: 'Alpha',
    doing: 'Downloading',
    modIds: [7],
    fileIds: [70],
    profile: 'Default',
    ...about,
  },
  ...more,
});
const fails = async () => {
  throw 'no answer';
};

describe('Failures (#125)', () => {
  it('keeps what failed on its way into a list, with why, until the same file is tried again', async () => {
    const o = operations();
    const again = vi.fn();
    await o.run(download({}, { again }), fails);
    expect(o.failures.all).toMatchObject([
      {
        target: { game: 'Alba', profile: 'Default' },
        name: 'Alpha',
        why: "Couldn't download: no answer",
        retry: again,
      },
    ]);
    await o.run(download({ fileIds: [71] }, { id: 'download:71' }), async () => 'other file');
    await o.run(download({ game: 'Brin' }, { id: 'download:b' }), async () => 'other game');
    expect(o.failures.all).toHaveLength(1);
    await o.run(download(), fails);
    expect(o.failures.all).toHaveLength(1); // (one row, for the last attempt)
    await o.run(download(), async () => 'D:\\dl\\a.zip');
    expect(o.failures.all).toEqual([]);
  });

  it('has none for an update, nor for what was cancelled', async () => {
    const o = operations();
    await o.run(download({ profile: undefined }), fails);
    let fail = (_: unknown) => {};
    const running = o.run(download({}, { cancel: () => fail('stopped') }), () => new Promise((_, no) => (fail = no)));
    o.cancel('download:70');
    await running;
    expect(o.failures.all).toEqual([]);
  });

  it('forgets those of a profile or game that is called something else now', async () => {
    const o = operations();
    await o.run(download(), fails);
    await o.run(download({ profile: 'Test', fileIds: [71] }, { id: 'download:71' }), fails);
    o.failures.forget('Alba', 'Test');
    expect(o.failures.all.map((f) => f.target.profile)).toEqual(['Default']);
    o.failures.forget('Alba');
    expect(o.failures.all).toEqual([]);
  });
});
