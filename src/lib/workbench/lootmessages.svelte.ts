/*
 * LOOT's messages on the open profile's plugins (loot.ts; core: `plugin_advice`): read when the Plugins view or their tab
 * shows, and again when the plugins change. A tab for each game, of the profile it shows, as its conflicts have.
 */
import { invoke } from '@tauri-apps/api/core';
import { load, READING, valueOf, type Loaded } from '#lib/loaded.ts';
import type { LootAdvice, LootMessage } from '#lib/loot.ts';
import type { GameView, PluginsList, Tab } from '#lib/types.ts';
import type { Target } from './context';

export const tabId = (game: string) => `loot-messages:${game}`;

export class LootMessages {
  /** Each open tab's game, by tab id. */
  tabs = $state<Record<string, string>>({});
  read = $state.raw<Loaded<LootAdvice | null>>(READING);
  /** What the tab of a game shows that isn't the window's (in a group beside), by game, with the plugins it is about. */
  beside = $state.raw<Record<string, Loaded<{ list: PluginsList | null; advice: LootAdvice | null }>>>({});
  /** The list each was read for, by game. */
  #besideFor: Record<string, GameView> = {};
  /** A newer list is being asked for. */
  checking = $state(false);
  /** The plugin its tab goes to once it is there; null: where it was left. */
  to = $state<string | null>(null);
  /** The plugins it was read for. */
  #for: PluginsList | null = null;
  #of: Target | null = null;

  get advice(): LootAdvice | null {
    return valueOf(this.read);
  }

  /** What is said of each plugin, by name. */
  readonly byPlugin: Record<string, LootMessage[]> = $derived(Object.fromEntries(this.advice?.plugins ?? []));

  /** Reads what is said of the plugins `list`, those of `of`; `again`: a newer list is asked for first. */
  async load(of: Target, list: PluginsList, again = false) {
    if (list === this.#for && !again) return;
    // (the same profile's stay until the answer)
    if (of.game !== this.#of?.game || of.profile !== this.#of.profile || this.read.state === 'failed')
      this.read = READING;
    this.#for = list;
    this.#of = of;
    if (again) this.checking = true;
    const read = await load(
      `LOOT's messages of ${of.game}`,
      () => invoke<LootAdvice | null>('plugin_advice', { ...of, again }),
      () => this.#for === list && void this.load(of, list, true),
    );
    if (again) this.checking = false;
    if (this.#for === list) this.read = read;
  }

  /** Reads the plugins of `of` and what is said of them, for its tab beside the window's game. `view`: its list, as it is now.
   *  What the tab shows stays until the answer. */
  async loadBeside(of: Target, view: GameView, again = false) {
    const { game } = of;
    if (this.#besideFor[game] === view && !again) return;
    this.#besideFor[game] = view;
    const read = await load(
      `LOOT's messages of ${game}`,
      async () => {
        const list = await invoke<PluginsList | null>('plugin_files', { ...of });
        return {
          list,
          advice: list?.advised ? await invoke<LootAdvice | null>('plugin_advice', { ...of, again: false }) : null,
        };
      },
      () => void this.loadBeside(of, view, true),
    );
    if (this.#besideFor[game] === view) this.beside = { ...this.beside, [game]: read };
  }

  tab(game: { id: string; name: string }): Tab {
    const id = tabId(game.id);
    this.tabs[id] = game.id;
    return { id, label: `LOOT's Messages: ${game.name}`, icon: 'checklist' };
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
  }
}
