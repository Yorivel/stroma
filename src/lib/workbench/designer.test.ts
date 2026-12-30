import { describe, expect, it, vi } from 'vitest';
import { PARTS, withLines, type Line, type OwnTheme } from '#lib/themes.ts';
import { ThemeDesigner } from './designer.svelte';

const SIGNS = PARTS.find(({ id }) => id === 'signs')!;

/** A designer over one theme's file, which the test can look into and write to. */
function made() {
  const file: { theme: OwnTheme } = { theme: { name: 'Night', basedOn: 'dark-plus', parts: {} } };
  let read = file.theme;
  const gone = { is: false };
  const write = vi.fn(async (_: string, lines: Line[]) => {
    file.theme = withLines(file.theme, lines);
    return true;
  });
  const pick = vi.fn(async () => {});
  const make = vi.fn(async (name: string) => name);
  const designer = new ThemeDesigner({
    shown: () => ({ id: 'night', theme: read }),
    builtIn: () => 'dark-plus',
    known: () =>
      gone.is
        ? []
        : [
            { id: 'night', theme: read },
            ...['My Theme', 'my theme 2'].map((name) => ({ id: name, theme: { ...read, name } })),
          ],
    reload: async () => void (read = file.theme),
    pick,
    make,
    write,
    remove: async () => true,
  });
  const link = () => designer.current?.theme.parts.signs?.main.link;
  return { designer, gone, file, write, pick, make, link };
}

describe('the theme designer', () => {
  it('shows a change at once, and writes a drag through the picker once', async () => {
    const { designer, file, write, link } = made();
    for (const to of ['#111111', '#222222', '#333333']) designer.color(SIGNS, 'main', 'link', to);
    expect(link()).toBe('#333333');
    expect(write).not.toHaveBeenCalled();
    await designer.finish();
    expect(write).toHaveBeenCalledExactlyOnceWith('night', [{ path: ['signs', 'link'], to: '#333333' }]);
    expect(file.theme.parts.signs.main.link).toBe('#333333');
    await designer.undo();
    expect(link()).toBeUndefined();
    expect([designer.canUndo, designer.canRedo]).toEqual([false, true]);
    await designer.undo(true);
    expect(file.theme.parts.signs.main.link).toBe('#333333');
  });

  it('keeps what was written into the file by hand, also when it undoes', async () => {
    const { designer, file } = made();
    designer.color(SIGNS, 'main', 'link', '#111111');
    file.theme = withLines(file.theme, [{ path: ['tabs', 'text'], to: '#abcdef' }]);
    await designer.finish();
    await designer.undo();
    expect(file.theme.parts).toEqual({ tabs: { main: { text: '#abcdef' }, values: {} } });
  });

  it('writes what changed while it was writing', async () => {
    const { designer, file, write } = made();
    designer.color(SIGNS, 'main', 'link', '#111111');
    write.mockImplementationOnce(async (_, lines) => {
      designer.color(SIGNS, 'main', 'wins', '#222222');
      void designer.finish();
      file.theme = withLines(file.theme, lines);
      return true;
    });
    await designer.finish();
    expect(file.theme.parts.signs.main).toEqual({ link: '#111111', wins: '#222222' });
    expect(write).toHaveBeenCalledTimes(2);
  });

  it('goes on showing what could not be written, and tries again with the next change', async () => {
    const { designer, file, write, link } = made();
    write.mockResolvedValueOnce(false);
    designer.color(SIGNS, 'main', 'link', '#111111');
    await designer.finish();
    expect(link()).toBe('#111111');
    expect(file.theme.parts).toEqual({});
    designer.color(SIGNS, 'main', 'wins', '#222222');
    await designer.finish();
    expect(file.theme.parts.signs.main).toEqual({ link: '#111111', wins: '#222222' });
  });

  it('sets a main color also where the file sets the same one as a single value', async () => {
    const { designer, file } = made();
    file.theme = withLines(file.theme, [{ path: ['signs', 'values', 'fg-link'], to: '#111111' }]);
    await designer.create(); // (reads the file)
    designer.color(SIGNS, 'main', 'link', '#222222');
    await designer.finish();
    expect(file.theme.parts.signs).toEqual({ main: { link: '#222222' }, values: {} });
  });

  it('lets go of a theme whose file was deleted meanwhile', async () => {
    const { designer, gone, file, write, link } = made();
    designer.color(SIGNS, 'main', 'link', '#111111');
    gone.is = true;
    await designer.finish();
    expect(write).not.toHaveBeenCalled();
    expect([link(), file.theme.parts]).toEqual([undefined, {}]);
  });

  it('gives a new theme and a copy names of their own', async () => {
    const { designer, make, pick } = made();
    await designer.create();
    expect(make).toHaveBeenLastCalledWith('My Theme 3', 'dark-plus', null);
    expect(pick).toHaveBeenLastCalledWith('own:My Theme 3');
    await designer.create(true);
    expect(make).toHaveBeenLastCalledWith('Night Copy', 'dark-plus', 'night');
  });

  it('shows the theme it was based on once it is deleted', async () => {
    const { designer, pick } = made();
    await designer.remove();
    expect(pick).toHaveBeenLastCalledWith('dark-plus');
  });
});
