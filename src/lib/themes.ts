/*
 * One's own themes (#141): a built-in theme with some colours of one's own on it. The colours are in parts, each a part of the
 * window, and a colour changes the part it is named after and nothing else. VS Code's names are shared between parts (the
 * text's, the borders'), so each part sets the shared ones for itself: CSS hands them on to what is in it, and lists, buttons
 * and icons take on the part they are in.
 *
 * A part has a few main colours. Its other values follow one of them: they keep the distance to it that they have in the theme
 * it is based on. Each can also be set by itself.
 */
import { colorFrom, contrast, follow, hexOf, over, READABLE, readableOn, type Color } from './colors';
import type { ColorTheme } from './types';

/** A main colour of a part: its label, and the value of the built-in themes it is. */
export type Main = { label: string; is: string };
export type Part = {
  id: string;
  label: string;
  about: string;
  /** Its elements, its sample in the designer (ThemeSample.svelte) included: they get the shared values. None: its values
   *  are the same everywhere. */
  at: string | null;
  main: Record<string, Main>;
  /** The values only it has, by the main colour they follow. */
  own: Record<string, readonly string[]>;
  /** The shared values that show in it, for one that has few of them; the others can be set in the file all the same. */
  shows?: readonly string[];
  /** What is read on what: values. */
  reads: readonly (readonly [text: string, background: string])[];
};

/** The values every part has for itself, by the main colour they follow. */
export const SHARED = {
  background: ['editor-bg', 'surface', 'widget-bg'],
  text: ['fg', 'editor-fg', 'fg-description', 'fg-disabled', 'fg-icon', 'fg-deemphasized'],
  border: ['surface-border', 'widget-border', 'section-border', 'panel-section-border', 'contrast-border'],
} as const;

const main = (background: string, text: string, border: string): Record<string, Main> => ({
  background: { label: 'Background', is: background },
  text: { label: 'Text', is: text },
  border: { label: 'Lines', is: border },
});

export const PARTS: readonly Part[] = [
  {
    id: 'window-frame',
    label: 'Window Frame',
    about: 'The title bar and the gaps between the parts',
    at: '.titlebar, .part.banner',
    shows: ['surface', 'fg', 'fg-disabled', 'surface-border', 'contrast-border'],
    main: main('shell', 'title-fg', 'cc-border'),
    own: {
      background: ['window-button-hover', 'window-button-pressed'],
      text: ['cc-fg'],
      border: ['title-border'],
      '': ['close-hover', 'close-pressed', 'close-hover-fg'],
    },
    reads: [['title-fg', 'shell']],
  },
  {
    id: 'activity-bar',
    label: 'Activity Bar',
    about: 'The icons at the edge',
    at: 'nav.activity, .sample-activity-bar',
    shows: ['surface-border', 'contrast-border'],
    main: {
      background: { label: 'Background', is: 'activity-bg' },
      text: { label: 'Icons', is: 'activity-active-fg' },
      badge: { label: 'Badges', is: 'activity-badge-bg' },
    },
    own: {
      background: ['activity-active-bg', 'activity-hover-bg'],
      text: ['activity-fg', 'activity-focus-fg', 'activity-drop'],
      badge: [],
      '': ['activity-badge-fg'],
    },
    reads: [
      ['activity-active-fg', 'activity-bg'],
      ['activity-badge-fg', 'activity-badge-bg'],
    ],
  },
  {
    id: 'side-bars',
    label: 'Side Bars and Panel',
    about: 'The views beside and below the middle',
    at: 'aside.sidebar, .panel-place, .secondary-place, .sample-side-bars',
    main: main('surface', 'fg', 'section-border'),
    own: {
      // (the secondary side bar gives its panels its own background)
      background: ['panel-bg'],
      text: ['fg-side-title', 'pane-tab-fg', 'pane-tab-active-fg', 'pane-tab-active-border'],
      border: ['pane-tabs-border', 'tree-indent-guide'],
    },
    reads: [
      ['fg', 'surface'],
      ['fg-side-title', 'surface'],
    ],
  },
  {
    id: 'tabs',
    label: 'Tabs',
    about: 'The tab row and the path below it',
    at: '.editor .title:not(.pane), .breadcrumbs',
    shows: ['editor-bg', 'fg', 'fg-disabled', 'fg-icon', 'widget-border', 'contrast-border'],
    main: {
      background: { label: 'Background', is: 'tabs-strip' },
      active: { label: 'Open Tab', is: 'editor-bg' },
      text: { label: 'Text', is: 'tab-active-fg' },
      border: { label: 'Lines', is: 'tabs-border' },
    },
    own: {
      background: ['tab-hover-bg'],
      active: [],
      text: ['tab-fg', 'tab-drop-border', 'breadcrumb-fg', 'breadcrumb-focus-fg'],
      border: ['tab-divider', 'group-border'],
    },
    reads: [
      ['tab-active-fg', 'editor-bg'],
      ['tab-fg', 'tabs-strip'],
    ],
  },
  {
    id: 'pages',
    label: 'Mod List and Pages',
    about: 'The middle of the window, and the pages in windows of their own',
    at: '.editor, .modal-content',
    main: main('editor-bg', 'fg', 'widget-border'),
    own: {
      background: [
        'keybinding-table-header-bg',
        'keybinding-table-rows-bg',
        'settings-row-hover',
        'settings-row-focus',
        'text-preformat-bg',
      ],
      text: ['settings-header-fg', 'charts-lines'],
      border: ['table-columns-border', 'profiles-sash-border'],
      '': ['text-preformat-fg'],
    },
    reads: [
      ['fg', 'editor-bg'],
      ['fg-description', 'editor-bg'],
    ],
  },
  {
    id: 'menus',
    label: 'Menus and Messages',
    about: 'Menus, tooltips, notifications, questions and the command palette',
    at:
      '.monaco-menu-container, .workbench-hover-container, .monaco-dialog-modal-block, .modal-block, .quick-input-widget, ' +
      '.notifications-center, .notifications-toasts, .monaco-select-box-dropdown-container, .breadcrumbs .picker, ' +
      '.sample-menus',
    main: main('widget-bg', 'fg', 'menu-border'),
    own: {
      background: ['menu-bg', 'title-active-bg', 'notifications-header-bg', 'quick-title-bg', 'breadcrumb-picker-bg'],
      text: ['title-active-fg', 'widget-resize'],
      border: ['menu-separator', 'hover-border', 'notifications-border', 'picker-group-border'],
      '': ['picker-group-fg', 'widget-shadow'],
    },
    reads: [
      ['fg', 'widget-bg'],
      ['fg', 'menu-bg'],
    ],
  },
  {
    id: 'buttons',
    label: 'Buttons and Fields',
    about: 'Buttons, boxes to type or choose in, badges',
    at: null,
    main: {
      button: { label: 'Main Button', is: 'button-bg' },
      other: { label: 'Other Buttons', is: 'button-secondary-bg' },
      field: { label: 'Fields', is: 'input-bg' },
      badge: { label: 'Badges', is: 'badge-bg' },
    },
    own: {
      button: ['button-hover', 'progress', 'toggle-on-bg', 'toggle-on-border'],
      other: ['button-secondary-hover', 'toolbar-hover', 'toolbar-active', 'toolbar-toggled', 'toggle-hover'],
      field: [
        'checkbox-bg',
        'checkbox-border',
        'dropdown-bg',
        'dropdown-border',
        'select-bg',
        'select-border',
        'input-border',
      ],
      badge: ['keybinding-bg', 'keybinding-border', 'keybinding-bottom-border'],
      '': [
        'button-fg',
        'button-separator',
        'button-border',
        'button-secondary-fg',
        'button-secondary-border',
        'input-placeholder',
        'checkbox-fg',
        'dropdown-fg',
        'toggle-on-fg',
        'badge-fg',
        'keybinding-fg',
      ],
    },
    reads: [
      ['button-fg', 'button-bg'],
      ['button-secondary-fg', 'button-secondary-bg'],
      ['checkbox-fg', 'checkbox-bg'],
      ['dropdown-fg', 'dropdown-bg'],
      ['badge-fg', 'badge-bg'],
    ],
  },
  {
    id: 'selection',
    label: 'Selection and Focus',
    about: 'The picked row, the row under the pointer, what the keyboard is on',
    at: null,
    main: {
      selected: { label: 'Picked Row', is: 'list-selected' },
      text: { label: 'Its Text', is: 'list-selected-fg' },
      hover: { label: 'Under the Pointer', is: 'list-hover' },
      focus: { label: 'Focus', is: 'focus' },
    },
    own: {
      selected: ['input-selection', 'editor-selection'],
      text: [],
      hover: [
        'list-selected-inactive',
        'list-drop',
        'pill-active-bg',
        'pill-hover-bg',
        'editor-drop',
        'side-bar-drop',
        'panel-section-drop',
      ],
      focus: ['settings-row-focus-border', 'settings-modified', 'sash-grip'],
      '': [
        'list-highlight',
        'list-focus-highlight',
        'list-drop-between',
        'pill-active-fg',
        'pill-hover-fg',
        'match-bg',
        'match-current-bg',
        'contrast-active-border',
      ],
    },
    reads: [['list-selected-fg', 'list-selected']],
  },
  {
    id: 'status-bar',
    label: 'Status Bar',
    about: "The bar at the bottom, where no game's color shows",
    at: '.status, .sample-status-bar',
    shows: ['contrast-border'],
    main: { background: { label: 'Background', is: 'status-bg' }, text: { label: 'Text', is: 'status-fg' } },
    own: {
      background: [],
      text: ['status-item-hover', 'status-item-active', 'status-focus', 'status-item-focus'],
    },
    reads: [['status-fg', 'status-bg']],
  },
  {
    id: 'signs',
    label: 'Signs',
    about: 'Links, warnings and errors, what wins and what loses',
    at: null,
    main: {
      link: { label: 'Links', is: 'fg-link' },
      wins: { label: 'Wins, New', is: 'git-added' },
      loses: { label: 'Loses, Wrong', is: 'error' },
      warning: { label: 'Warnings', is: 'warning' },
      info: { label: 'Hints', is: 'info' },
    },
    own: {
      link: ['fg-link-active'],
      wins: ['diff-added', 'diff-added-border', 'debug-start'],
      loses: ['fg-error', 'diff-removed', 'diff-removed-border', 'validation-error-bg', 'validation-error-border'],
      warning: ['list-invalid-fg', 'git-modified', 'log-warning'],
      info: ['charts-blue'],
      '': ['charts-purple', 'log-date', 'log-info', 'log-debug', 'log-constant', 'log-string'],
    },
    reads: [],
  },
];

/** Scrollbars lie over every part and are the same everywhere: they aren't a part's, and no theme of one's own sets them. */
export const LEFT_ALONE: readonly string[] = ['scrollbar', 'scrollbar-hover', 'scrollbar-active', 'scrollbar-shadow'];

/** The main colour each value of the part follows, itself for a main one; '': none. */
export function valuesOf(part: Part): Map<string, string> {
  const all = new Map<string, string>();
  if (part.at) {
    // (a part without lines or a background of its own leaves those as they are)
    for (const [main, values] of Object.entries(SHARED))
      for (const value of values) all.set(value, main in part.main ? main : '');
  }
  for (const [main, values] of Object.entries(part.own)) for (const value of values) all.set(value, main);
  for (const [main, { is }] of Object.entries(part.main)) all.set(is, main);
  return all;
}

/** The single values the designer offers for the part: not its main ones, nor those that never show in it. */
export function offered(part: Part): [value: string, follows: string][] {
  const mains = new Set(Object.values(part.main).map(({ is }) => is));
  const shared = new Set<string>(Object.values(SHARED).flat());
  const isIn = (value: string) => !part.at || !part.shows || !shared.has(value) || part.shows.includes(value);
  return [...valuesOf(part)].filter(([value]) => !mains.has(value) && isIn(value));
}

/** A built-in theme's values, by their names. */
export type Values = ReadonlyMap<string, string>;
/** What one set in a part: main colours, and single values. */
export type Chosen = { main: Record<string, string>; values: Record<string, string> };
export type OwnTheme = { name: string; basedOn: ColorTheme; parts: Record<string, Chosen> };

/** The part's values with what one `chose` in it: only those that differ from the theme it is based on. */
export function changed(part: Part, chose: Chosen, base: Values): Map<string, string> {
  const all = new Map<string, string>();
  const baseOf = (value: string) => colorFrom(base.get(value) ?? '');
  for (const [value, by] of valuesOf(part)) {
    const own = chose.values[value];
    if (own) {
      all.set(value, own);
      continue;
    }
    const [to, main] = [colorFrom(chose.main[by] ?? ''), part.main[by]];
    if (!to || !main) continue;
    const [was, from] = [baseOf(value), baseOf(main.is)];
    if (value === main.is) all.set(value, hexOf(to));
    else if (was && from) all.set(value, hexOf(follow(was, from, to)));
  }
  return all;
}

const lines = (values: Iterable<[string, string]>) =>
  [...values].map(([value, to]) => `  --${value}: ${to};\n`).join('');

/** The style sheet for the theme, over the built-in one it is based on. */
export function sheetOf(theme: OwnTheme, base: Values): string {
  const shared = new Set<string>(Object.values(SHARED).flat());
  const everywhere = new Map<string, string>();
  let parts = '';
  for (const part of PARTS) {
    const now = changed(part, theme.parts[part.id] ?? { main: {}, values: {} }, base);
    for (const [value, to] of now) if (!part.at || !shared.has(value)) everywhere.set(value, to);
    if (!part.at) continue;
    // (all of the shared ones, also what stays: the part may lie in another one, which would hand its own on)
    const its = [...shared].flatMap((value): [string, string][] => {
      const to = now.get(value) ?? base.get(value);
      return to ? [[value, to]] : [];
    });
    // (the text's colour is handed on ready-made, so it is said again; in a layer, so that an element's own rule counts)
    parts += `:root :is(${part.at}) {\n${lines(its)}}\n@layer {\n  :root :is(${part.at}) {\n    color: var(--fg);\n  }\n}\n`;
  }
  return `:root:root {\n${lines(everywhere)}}\n${parts}`;
}

/** Text of the part that is hard to read with what one chose, and the nearest colour that isn't. */
export function hardToRead(part: Part, chose: Chosen, base: Values): { text: string; on: string; better: string }[] {
  const now = changed(part, chose, base);
  const color = (value: string) => colorFrom(now.get(value) ?? base.get(value) ?? '');
  return part.reads.flatMap(([text, on]) => {
    if (!now.has(text) && !now.has(on)) return [];
    const [front, back] = [color(text), color(on)];
    if (!front || !back) return [];
    const below = over(back, color('editor-bg') ?? { red: 0, green: 0, blue: 0, alpha: 1 });
    return contrast(front, below) >= READABLE ? [] : [{ text, on, better: hexOf(readableOn(front, below)) }];
  });
}

/** The colours of the notice that shows beside a game (the core draws it: notice.rs `Colors`), out of the theme: solid ones,
 *  as they look on its background. */
export function noticeColors(theme: OwnTheme, base: Values): Record<string, string> {
  const now = new Map(base);
  for (const id of ['buttons', 'menus']) {
    const part = PARTS.find((it) => it.id === id);
    if (part)
      for (const [value, to] of changed(part, theme.parts[id] ?? { main: {}, values: {} }, base)) now.set(value, to);
  }
  const color = (value: string) => colorFrom(now.get(value) ?? '');
  const background = color('widget-bg');
  if (!background) return {};
  const on = (below: Color, value: string) => {
    const it = color(value);
    return it?.alpha ? over(it, below) : below;
  };
  const [main, other] = [on(background, 'button-bg'), on(background, 'button-secondary-bg')];
  // (the high contrast themes frame what the pointer is on; the notice only fills it, so there it gets some of the border)
  const border = on(background, 'widget-border');
  const pointed = (below: Color, value: string) => {
    const fill = on(background, value);
    return hexOf(fill) === hexOf(below) ? over({ ...border, alpha: 0.24 }, below) : fill;
  };
  const all = {
    background,
    border,
    text: on(background, 'fg'),
    description: on(background, 'fg-description'),
    icon: on(background, 'fg-icon'),
    hover: pointed(background, 'toolbar-hover'),
    progress: on(background, 'progress'),
    main,
    'main-hover': on(background, 'button-hover'),
    'main-border': on(main, 'button-border'),
    'main-text': on(main, 'button-fg'),
    other,
    'other-hover': pointed(other, 'button-secondary-hover'),
    'other-border': on(other, 'button-secondary-border'),
    'other-text': on(other, 'button-secondary-fg'),
  };
  return Object.fromEntries(Object.entries(all).map(([name, it]) => [name, hexOf({ ...it, alpha: 1 })]));
}

const BASES: readonly ColorTheme[] = ['dark-plus', 'light-plus', 'dark-hc', 'light-hc'];
const isTable = (it: unknown): it is Record<string, unknown> =>
  typeof it === 'object' && it !== null && !Array.isArray(it);

/** The theme in a file's content, and what in it can't be used and why; the rest counts all the same. */
export function themeFrom(content: unknown, fileName: string): { theme: OwnTheme; wrong: string[] } {
  const wrong: string[] = [];
  const table = isTable(content) ? content : {};
  const { name, 'based-on': based, ...parts } = table;
  const basedOn = BASES.find((it) => it === based);
  if (!basedOn) {
    const known = BASES.join(', ');
    wrong.push(
      `based-on is ${based === undefined ? 'missing' : JSON.stringify(based)}, not one of ${known}: Dark+ is used`,
    );
  }
  const theme: OwnTheme = {
    name: typeof name === 'string' && name.trim() ? name.trim() : fileName,
    basedOn: basedOn ?? 'dark-plus',
    parts: {},
  };
  const colorIn = (where: string, it: unknown): string | null => {
    const color = typeof it === 'string' ? colorFrom(it) : null;
    if (!color) wrong.push(`${where} is no color: ${JSON.stringify(it)}`);
    return color && hexOf(color);
  };
  for (const [id, said] of Object.entries(parts)) {
    const part = PARTS.find((it) => it.id === id);
    if (!part || !isTable(said)) {
      wrong.push(`there is no part ${id}`);
      continue;
    }
    const chose: Chosen = { main: {}, values: {} };
    const values = valuesOf(part);
    for (const [key, it] of Object.entries(said)) {
      if (key === 'values' && isTable(it)) {
        for (const [value, to] of Object.entries(it)) {
          if (!values.has(value)) wrong.push(`${part.label} has no value ${value}`);
          else {
            const color = colorIn(`${id}.values.${value}`, to);
            if (color) chose.values[value] = color;
          }
        }
      } else if (key in part.main) {
        const color = colorIn(`${id}.${key}`, it);
        if (color) chose.main[key] = color;
      } else wrong.push(`${part.label} has no color ${key}`);
    }
    theme.parts[id] = chose;
  }
  return { theme, wrong };
}

/** One line of a theme's file: where it is (`['side-bars', 'values', 'fg-icon']`) and what it says; null: it isn't there. */
export type Line = { path: string[]; to: string | null };

/** Every line the theme's file has. */
function linesOf({ name, basedOn, parts }: OwnTheme): Line[] {
  return [
    { path: ['name'], to: name },
    { path: ['based-on'], to: basedOn },
    ...Object.entries(parts).flatMap(([id, { main, values }]) => [
      ...Object.entries(main).map(([key, to]) => ({ path: [id, key], to })),
      ...Object.entries(values).map(([value, to]) => ({ path: [id, 'values', value], to })),
    ]),
  ];
}

/** The lines that make `now` out of `was`. */
export function linesBetween(was: OwnTheme, now: OwnTheme): Line[] {
  const byPath = (theme: OwnTheme) => new Map(linesOf(theme).map((line) => [line.path.join('.'), line]));
  const [before, after] = [byPath(was), byPath(now)];
  return [
    ...[...after].filter(([at, { to }]) => before.get(at)?.to !== to).map(([, line]) => line),
    ...[...before].filter(([at]) => !after.has(at)).map(([, { path }]) => ({ path, to: null })),
  ];
}

/** The theme with these lines changed, and the rest of it as it is. */
export function withLines(theme: OwnTheme, lines: readonly Line[]): OwnTheme {
  const now: OwnTheme = { ...theme, parts: { ...theme.parts } };
  for (const { path, to } of lines) {
    const [first, ...rest] = path;
    if (!rest.length) {
      if (to !== null && first === 'name') now.name = to;
      if (to !== null && first === 'based-on') now.basedOn = to as ColorTheme;
      continue;
    }
    const was = now.parts[first] ?? { main: {}, values: {} };
    const part: Chosen = { main: { ...was.main }, values: { ...was.values } };
    const [colors, key] = rest.length > 1 ? [part.values, rest[1]] : [part.main, rest[0]];
    if (to === null) delete colors[key];
    else colors[key] = to;
    if (Object.keys(part.main).length + Object.keys(part.values).length) now.parts[first] = part;
    else delete now.parts[first];
  }
  return now;
}
