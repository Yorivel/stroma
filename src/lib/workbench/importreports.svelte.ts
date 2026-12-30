/*
 * The Import Report tabs: one for each game, what its last import from another mod manager brought
 * (components/ImportReport.svelte, importreport.ts). The core keeps it, so it can be read again later.
 */
import { invoke } from '@tauri-apps/api/core';
import type { Imported, MovedSetup } from '#lib/importreport.ts';
import { load, READING, there, type Loaded } from '#lib/loaded.ts';
import type { Tab } from '#lib/types.ts';

export const tabId = (game: string) => `import-report:${game}`;

export class ImportReports {
  /** Each open tab's game, by tab id. */
  tabs = $state<Record<string, string>>({});
  /** The reports, by game; null: it has none. */
  reports = $state.raw<Record<string, Loaded<Imported | null>>>({});
  /** The setups whose mods were moved into a game and can go back, read with its report. */
  canGoBack = $state.raw<Record<string, MovedSetup[]>>({});

  tab(game: { id: string; name: string }): Tab {
    const id = tabId(game.id);
    this.tabs[id] = game.id;
    return { id, label: `Import Report: ${game.name}`, icon: 'checklist' };
  }

  /** The tab that was open when Stroma was closed, from its id; null: no such tab, or its game is gone. */
  restored(id: string, games: { id: string; name: string }[]): Tab | null {
    const game = games.find((g) => tabId(g.id) === id);
    return game ? this.tab(game) : null;
  }

  /** An import into `game` is done. */
  done(game: string, report: Imported) {
    this.reports = { ...this.reports, [game]: there(report) };
    void this.#readMoved(game);
  }

  /** The setup whose mods are being tried out in `game`. */
  trying(game: string): MovedSetup | undefined {
    return this.canGoBack[game]?.find((moved) => moved.state === 'trying');
  }

  /** Looks for games that are being tried out: they say so from the start. */
  async look() {
    for (const { game, state } of await invoke<MovedSetup[]>('moved_setups').catch(() => []))
      if (state === 'trying' && !this.canGoBack[game]) await this.#readMoved(game);
  }

  async #readMoved(game: string) {
    try {
      const moved = await invoke<MovedSetup[]>('moved_setups', { game });
      this.canGoBack = { ...this.canGoBack, [game]: moved };
    } catch (e) {
      // (the report is there without the way back, which says itself why when it is asked for)
      console.warn(`what was moved into ${game} couldn't be read: ${String(e)}`);
    }
  }

  /** The report of `game` may be another now: read again, where it was read. */
  async changed(game: string) {
    const { [game]: report, ...rest } = this.reports;
    if (!report) return void (await this.#readMoved(game));
    this.reports = rest;
    await this.read(game);
  }

  /** Reads the report of `game`, when it wasn't yet. */
  async read(game: string): Promise<Loaded<Imported | null>> {
    const now = this.reports[game];
    if (now?.state === 'there') return now;
    this.reports = { ...this.reports, [game]: READING };
    void this.#readMoved(game);
    const read = await load(
      'the import report',
      () => invoke<Imported | null>('import_report', { game }),
      () => void this.read(game),
    );
    // (an import that ended meanwhile is newer)
    if (this.reports[game]?.state !== 'there') this.reports = { ...this.reports, [game]: read };
    return this.reports[game];
  }

  /** Game `old` goes by another id now (it was moved to another library). */
  moved(old: string, id: string) {
    const { [old]: report, ...rest } = this.reports;
    if (report) this.reports = { ...rest, [id]: report };
    const { [old]: moved, ...others } = this.canGoBack;
    if (moved) this.canGoBack = { ...others, [id]: moved };
    if (!(tabId(old) in this.tabs)) return;
    delete this.tabs[tabId(old)];
    this.tabs[tabId(id)] = id;
  }
}
