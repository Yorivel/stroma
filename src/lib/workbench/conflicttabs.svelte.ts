/*
 * The Conflicts tabs (#89): one for each game, showing the conflicts and rules of its profile that is shown
 * (components/ConflictsPage.svelte, conflicttab.ts). What is chosen and searched in one stays while another tab shows.
 */
import type { ConflictShow } from '#lib/conflicttab.ts';
import type { Tab } from '#lib/types.ts';

export const tabId = (game: string) => `conflicts:${game}`;

export class ConflictTabs {
  /** Each open tab's game, by tab id. */
  tabs = $state<Record<string, string>>({});
  /** What is searched, by game. */
  searches = $state<Record<string, string>>({});
  /** What shows, by game. */
  shows = $state<Record<string, ConflictShow>>({});

  tab(game: { id: string; name: string }): Tab {
    const id = tabId(game.id);
    this.tabs[id] = game.id;
    return { id, label: `Conflicts: ${game.name}`, icon: 'git-compare' };
  }

  /** The tab that was open when Stroma was closed, from its id; null: no such tab, or its game is gone. */
  restored(id: string, games: { id: string; name: string }[]): Tab | null {
    const game = games.find((g) => tabId(g.id) === id);
    return game ? this.tab(game) : null;
  }

  /** Game `old` goes by another id now (it was moved to another library). */
  moved(old: string, id: string) {
    if (!(tabId(old) in this.tabs)) return;
    delete this.tabs[tabId(old)];
    this.tabs[tabId(id)] = id;
    if (this.searches[old]) this.searches[id] = this.searches[old];
    if (this.shows[old]) this.shows[id] = this.shows[old];
  }
}
