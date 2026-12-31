import { afterEach, beforeEach, expect, it, vi } from 'vitest';

const invoke = vi.hoisted(() => vi.fn());
vi.mock('@tauri-apps/api/core', () => ({ invoke }));
vi.mock('#lib/log.ts', () => ({ log: { info: () => {} } }));
import { modPicture, readPicture } from './modpictures.ts';

const of = (mod: string, installed: string | null = '2026') => ({
  game: 'Alba',
  mod,
  file: 'Mod picture.png',
  installed,
});

beforeEach(() => {
  let n = 0;
  invoke.mockReset().mockImplementation(async (_, { name }) => new ArrayBuffer(name === 'Empty' ? 0 : 8));
  vi.stubGlobal('createImageBitmap', async () => ({ width: 320, height: 180, close: () => {} }));
  vi.stubGlobal(
    'OffscreenCanvas',
    class {
      getContext = () => null;
      convertToBlob = async () => new Blob();
    },
  );
  vi.spyOn(URL, 'createObjectURL').mockImplementation(() => `blob:${++n}`);
  vi.spyOn(URL, 'revokeObjectURL').mockImplementation(() => {});
});
afterEach(() => vi.unstubAllGlobals());

it("reads a mod's picture once, and again once a new version is installed", async () => {
  expect(readPicture(of('A'))).toBeNull();
  const [first, second] = await Promise.all([modPicture(of('A')), modPicture(of('A'))]);
  expect([first, second, readPicture(of('A'))]).toEqual(['blob:1', 'blob:1', 'blob:1']);
  expect(invoke).toHaveBeenCalledTimes(1);
  expect(await modPicture(of('A', '2027'))).toBe('blob:2');
});

it('has none for a mod whose picture is missing or broken', async () => {
  expect(await modPicture(of('Empty'))).toBeNull();
  vi.stubGlobal('createImageBitmap', () => Promise.reject(new Error('not a picture')));
  expect(await modPicture(of('Broken'))).toBeNull();
});

it("loads a page's picture, and asks again a minute after it failed", async () => {
  vi.useFakeTimers();
  const page = { game: 'Alba', page: 7, adult: false };
  invoke.mockRejectedValueOnce('offline');
  expect([await modPicture(page), await modPicture(page)]).toEqual([null, null]);
  expect(invoke.mock.calls).toEqual([['page_picture', { game: 'Alba', id: 7, adult: false }]]);
  await vi.advanceTimersByTimeAsync(60_000);
  expect(await modPicture(page)).toMatch(/^blob:/);
  await modPicture({ ...page, adult: true });
  expect(invoke).toHaveBeenCalledTimes(3);
  vi.useRealTimers();
});

it('lets the oldest go once there are many', async () => {
  await modPicture(of('First'));
  for (let i = 0; i < 400; i++) await modPicture(of(`Mod ${i}`));
  expect([readPicture(of('First')), readPicture(of('Mod 399'))]).toEqual([null, expect.stringMatching(/^blob:/)]);
  expect(URL.revokeObjectURL).toHaveBeenCalled();
});
