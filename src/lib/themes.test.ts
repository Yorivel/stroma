import { readFileSync } from 'node:fs';
import { describe, expect, it } from 'vitest';
import { colorFrom } from './colors';
import { nameOf } from './themenames';
import {
  changed,
  hardToRead,
  LEFT_ALONE,
  linesBetween,
  noticeColors,
  offered,
  PARTS,
  SHARED,
  sheetOf,
  themeFrom,
  valuesOf,
  withLines,
  type OwnTheme,
  type Values,
} from './themes';

const read = (path: string) => readFileSync(new URL(path, import.meta.url), 'utf8');
const valuesIn = (block: string): Values =>
  new Map([...block.matchAll(/^ {2}--([\w-]+):\s*([^;]+);/gm)].map(([, name, to]) => [name, to.replace(/\s+/g, ' ')]));
const block = (css: string, start: string) => css.slice(css.indexOf(start)).split('\n}')[0];
const light = valuesIn(block(read('./themes.generated.css'), ":root[data-theme='light-plus'] {"));
const dark = valuesIn(block(read('../app.css'), ':root {'));
const part = (id: string) => PARTS.find((it) => it.id === id)!;
const none = { main: {}, values: {} };

describe('the parts of a theme', () => {
  it('have every value once, and the shared ones each for itself', () => {
    const shared = Object.values(SHARED).flat() as string[];
    const own = PARTS.flatMap((it) => [...valuesOf(it).keys()].filter((value) => !shared.includes(value)));
    expect([...own, ...shared, ...LEFT_ALONE].sort()).toEqual([...light.keys()].sort());
  });

  it('have a name for each of their colors, and none twice', () => {
    for (const it of PARTS) {
      const values = [...valuesOf(it).keys()];
      const names = values.map((value) => nameOf(it, value));
      expect(names.filter((name, i) => name === values[i])).toEqual([]);
      expect(
        names.filter((name, i) => names.indexOf(name) !== i),
        it.id,
      ).toEqual([]);
    }
  });

  it('offer what shows in them, and the rest can be set in the file', () => {
    const status = part('status-bar');
    expect(offered(status).map(([value]) => value)).not.toContain('widget-bg');
    expect(offered(status).map(([value]) => value)).not.toContain('status-bg');
    expect(valuesOf(status).has('widget-bg')).toBe(true);
    for (const it of PARTS) for (const value of it.shows ?? []) expect(valuesOf(it).has(value), value).toBe(true);
  });

  it('start from colours that are there', () => {
    for (const it of PARTS) {
      for (const { is } of Object.values(it.main)) expect(colorFrom(dark.get(is) ?? ''), is).not.toBeNull();
      for (const value of it.reads.flat()) expect(valuesOf(it).has(value), `${it.id}: ${value}`).toBe(true);
      for (const by of Object.keys(it.own)) expect(by === '' || by in it.main, `${it.id}: ${by}`).toBe(true);
    }
  });

  it('are read well in the built-in themes', () => {
    for (const base of [dark, light]) {
      const same = (it: (typeof PARTS)[number]) =>
        Object.fromEntries(Object.entries(it.main).map(([id, { is }]) => [id, base.get(is)!]));
      for (const it of PARTS) expect(hardToRead(it, { main: same(it), values: {} }, base), it.id).toEqual([]);
    }
  });
});

describe('a theme of ones own', () => {
  it('changes nothing it does not name', () => {
    for (const it of PARTS) expect(changed(it, none, dark).size).toBe(0);
  });

  it('has the other values follow the main colour, but for those set by themselves', () => {
    const now = changed(part('side-bars'), { main: { text: '#ffcc00' }, values: { 'fg-icon': '#00ff00' } }, dark);
    expect(now.get('fg')).toBe('#ffcc00');
    expect(now.get('fg-description')).toBe('#ffcc00b3');
    expect(now.get('fg-icon')).toBe('#00ff00');
    expect(now.has('surface')).toBe(false);
  });

  it('colours the part it names and no other', () => {
    const sheet = sheetOf(
      { name: 'x', basedOn: 'dark-plus', parts: { 'side-bars': { main: { text: '#ffcc00' }, values: {} } } },
      dark,
    );
    const of = (at: string) => block(sheet, `:root :is(${at}) {`);
    expect(of(part('side-bars').at!)).toContain('--fg: #ffcc00;');
    for (const other of ['pages', 'menus', 'tabs']) expect(of(part(other).at!)).toContain('--fg: #cccccc;');
    expect(block(sheet, ':root:root {')).not.toContain('--fg:');
  });

  it('says what is hard to read, and what would do', () => {
    const [found] = hardToRead(part('pages'), { main: { background: '#cccccc' }, values: {} }, dark);
    expect([found.text, found.on]).toEqual(['fg', 'editor-bg']);
    expect(
      hardToRead(part('pages'), { main: { background: '#cccccc', text: found.better }, values: {} }, dark),
    ).toEqual(expect.not.arrayContaining([expect.objectContaining({ text: 'fg' })]));
  });

  it('gives the notice beside a game solid colors, the same as the core has for Dark+', () => {
    const theme: OwnTheme = { name: 'Night', basedOn: 'dark-plus', parts: {} };
    expect(noticeColors(theme, dark)).toMatchObject({
      background: '#252526',
      border: '#303031',
      text: '#cccccc',
      progress: '#0e70c0',
      main: '#0e639c',
      'main-border': '#0e639c',
      other: '#2a2d2e',
      'other-border': '#424546',
    });
    theme.parts.menus = { main: { background: '#ffffff' }, values: {} };
    expect(noticeColors(theme, dark).background).toBe('#ffffff');
    // (a high contrast theme has no fill for what the pointer is on: the notice, which only fills it, gets one)
    const framed = new Map([...dark, ['toolbar-hover', 'transparent'], ['widget-border', '#6fc3df']]);
    expect(noticeColors(theme, framed).hover).toBe('#dcf1f7');
    expect(Object.values(noticeColors(theme, light)).every((it) => /^#[\da-f]{6}$/.test(it))).toBe(true);
  });

  it('is changed by lines, which can be taken back without touching others', () => {
    const was: OwnTheme = {
      name: 'Night',
      basedOn: 'dark-plus',
      parts: { tabs: { main: { text: '#111111' }, values: { 'tab-fg': '#222222' } } },
    };
    const now: OwnTheme = {
      name: 'Day',
      basedOn: 'light-plus',
      parts: {
        tabs: { main: { text: '#111111', active: '#333333' }, values: {} },
        menus: { main: {}, values: { fg: '#444444' } },
      },
    };
    expect(linesBetween(was, was)).toEqual([]);
    const lines = linesBetween(was, now);
    expect(lines).toHaveLength(5);
    expect(lines).toContainEqual({ path: ['tabs', 'values', 'tab-fg'], to: null });
    expect(withLines(was, lines)).toEqual(now);
    expect(withLines(now, linesBetween(now, was))).toEqual(was);
    const other = withLines(now, [{ path: ['signs', 'link'], to: '#555555' }]);
    expect(withLines(other, linesBetween(now, was)).parts.signs.main).toEqual({ link: '#555555' });
  });

  it('is read from its file, and what is wrong in it is said', () => {
    const { theme, wrong } = themeFrom(
      {
        name: ' Night ',
        'based-on': 'light-plus',
        tabs: { text: '#123', background: 'blue', values: { 'tab-fg': '#ffffff', nothing: '#ffffff' }, glow: '#fff' },
        moon: {},
      },
      'night',
    );
    expect(theme).toEqual({
      name: 'Night',
      basedOn: 'light-plus',
      parts: { tabs: { main: { text: '#112233' }, values: { 'tab-fg': '#ffffff' } } },
    });
    expect(wrong).toHaveLength(4);
    expect(themeFrom('nonsense', 'night').theme).toEqual({ name: 'night', basedOn: 'dark-plus', parts: {} });
  });
});
