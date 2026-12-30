/*
 * The user's own themes (#141): the files in User\Themes as the core reads them, and the one that shows. It lies as a style
 * sheet over the built-in theme it is based on, whose name stays on the page: rules for light or high contrast ask that one.
 */
import { themeFrom, sheetOf, type OwnTheme, type Values } from '#lib/themes.ts';
import type { ColorTheme, PickItem, SettingInfo, SettingValues } from '#lib/types.ts';

/** A file as the core gives it (its `ThemeFile`). */
export type ThemeFile = { id: string; content: unknown; problem: string | null };
/** One that can be used. */
export type Known = { id: string; theme: OwnTheme };

export interface ThemesHost {
  read: () => Promise<ThemeFile[] | null>;
  notify: (kind: 'warning', message: string, detail: string) => void;
}

/** What starts the value of the Color Theme's list for one's own theme, before its id. */
export const OWN = 'own:';

export class OwnThemes {
  #host: ThemesHost;
  /** What was said of a file already: once each, until it is another fault. */
  #said = new Map<string, string>();
  known = $state.raw<Known[]>([]);
  /** The files were read once: what isn't there is gone. */
  isRead = $state(false);

  constructor(host: ThemesHost) {
    this.#host = host;
  }

  /** The reading at work: they take turns, so that what was read last is what counts. */
  #reading: Promise<void> = Promise.resolve();

  /** Reads the files again, and says what is wrong in them. */
  load(): Promise<void> {
    this.#reading = this.#reading.then(() => this.#read());
    return this.#reading;
  }
  async #read() {
    const files = await this.#host.read();
    if (!files) return;
    const known: Known[] = [];
    for (const { id, content, problem } of files) {
      const { theme, wrong } = problem ? { theme: null, wrong: [problem] } : themeFrom(content, id);
      if (theme) known.push({ id, theme });
      else {
        // (being edited, perhaps: it stays as it was)
        const was = this.known.find((it) => it.id === id);
        if (was) known.push(was);
      }
      const said = wrong.join('\n');
      if (said && said !== this.#said.get(id)) {
        const more = wrong.length > 1 ? ` And ${wrong.length - 1} more.` : '';
        const rest = theme ? 'The rest of it counts.' : 'It stays as it was until that is fixed.';
        this.#host.notify('warning', `The theme ${id}.toml isn't right: ${wrong[0]}.${more}`, rest);
      }
      this.#said.set(id, said);
    }
    this.known = known;
    this.isRead = true;
  }

  /** The user's own theme the settings name; none: a built-in one shows. */
  of(settings: Pick<SettingValues, 'own-theme'>): Known | undefined {
    return this.known.find((it) => it.id === settings['own-theme']);
  }

  /** The rows of the Color Theme's list, after the built-in ones. */
  rows(): PickItem[] {
    return this.known.map(({ id, theme }, i) => ({
      id: OWN + id,
      label: theme.name,
      ...(i ? {} : { separator: 'your themes' }),
    }));
  }

  /** The settings as the Settings page lists them: one's own themes are in the Color Theme's list. */
  listed(list: SettingInfo[]): SettingInfo[] {
    const own = this.known.map(({ id, theme }) => ({ value: OWN + id, label: theme.name, description: 'Your theme' }));
    return list
      .filter((setting) => setting.key !== 'own-theme')
      .map((setting) =>
        setting.key === 'color-theme' && setting.kind.type === 'choice'
          ? { ...setting, kind: { ...setting.kind, choices: [...setting.kind.choices, ...own] } }
          : setting,
      );
  }

  /** What is picked in the Color Theme's list. */
  picked(settings: Pick<SettingValues, 'own-theme' | 'color-theme'>): string {
    const own = this.of(settings);
    return own ? OWN + own.id : settings['color-theme'];
  }

  /** The two settings a row of that list stands for; null: that theme is gone. */
  settingsFor(row: string): Pick<SettingValues, 'own-theme' | 'color-theme'> | null {
    if (!row.startsWith(OWN)) return { 'own-theme': '', 'color-theme': row as ColorTheme };
    const own = this.known.find((it) => OWN + it.id === row);
    return own ? { 'own-theme': own.id, 'color-theme': own.theme.basedOn } : null;
  }
}

/** The built-in themes' names. */
export const BUILT_IN: Record<ColorTheme, string> = {
  'dark-plus': 'Dark+',
  'light-plus': 'Light+',
  'dark-hc': 'Dark High Contrast',
  'light-hc': 'Light High Contrast',
};

/** A built-in theme's values, out of the page's own style sheets: Dark+ is app.css's `:root`, the others are over it. */
export function valuesOfBuiltIn(theme: ColorTheme): Values {
  const values = new Map<string, string>();
  const wanted = [':root', `:root[data-theme="${theme}"]`];
  for (const selector of wanted)
    for (const sheet of document.styleSheets)
      for (const rule of sheet.cssRules)
        if (rule instanceof CSSStyleRule && rule.selectorText === selector)
          for (const name of rule.style)
            if (name.startsWith('--')) values.set(name.slice(2), rule.style.getPropertyValue(name).trim());
  return values;
}

/** Shows the built-in theme, with one's own over it. */
export function showTheme(builtIn: ColorTheme, own?: OwnTheme) {
  const root = document.documentElement;
  const id = 'own-theme';
  let sheet = document.getElementById(id);
  if (!own) sheet?.remove();
  else {
    if (!sheet) {
      sheet = document.createElement('style');
      sheet.id = id;
      document.head.append(sheet);
    }
    sheet.textContent = sheetOf(own, valuesOfBuiltIn(builtIn));
  }
  if (builtIn === 'dark-plus') delete root.dataset.theme;
  else root.dataset.theme = builtIn;
  // (the text editor draws its own colours: it is told that they are others now)
  if (own) root.dataset.ownTheme = String(Number(root.dataset.ownTheme ?? 0) + 1);
  else delete root.dataset.ownTheme;
}
