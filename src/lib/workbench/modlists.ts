/**
 * The open mod lists as documents (VS Code's text files): a change puts a dot on the profile's tab until it is saved (Save,
 * Save All, a launch), and closing the tab or Stroma asks. The core keeps the list as it was last saved beside the changed
 * one (saved_order.rs), so nothing is lost with a crash: a view says whether there are changes (`unsaved`).
 */
import type { GameView, Tab } from '#lib/types.ts';
import type { UnsavedTexts } from './texts';

interface ModListsHost {
  /** The views read, by tab id. */
  readonly views: Record<string, GameView>;
  /** Sends a change to the core, in its turn, and shows its answer. */
  change(
    command: 'save_mod_list' | 'revert_mod_list',
    target: { game: string; profile: string },
  ): Promise<GameView | null>;
}

export class ModLists {
  #host: ModListsHost;

  constructor(host: ModListsHost) {
    this.#host = host;
  }

  isUnsaved = (id: string): boolean => !!this.#host.views[id]?.unsaved;

  /** Saves the lists among `ids` that have changes, or gives the changes up; whether all of it worked. */
  async #all(command: 'save_mod_list' | 'revert_mod_list', ids: string[]): Promise<boolean> {
    for (const { game } of ids.filter(this.isUnsaved).map((id) => this.#host.views[id]))
      if (!(await this.#host.change(command, { game: game.id, profile: game.profile }))) return false;
    return true;
  }
  save = (ids: string[]) => this.#all('save_mod_list', ids);
  revert = (ids: string[]) => this.#all('revert_mod_list', ids);

  /** Those among `ids` (any tabs) with changes, for the question before they close. */
  unsavedTexts(ids: string[]): UnsavedTexts {
    const unsaved = ids.filter(this.isUnsaved);
    return {
      names: unsaved.map((id) => {
        const { game } = this.#host.views[id];
        return `the mod list of ${game.name} · ${game.profile}`;
      }),
      save: () => this.save(unsaved),
      discard: () => this.revert(unsaved),
    };
  }

  /** `tabs` with each mod list's dot following its changes; the same array when none changed. */
  dotted(tabs: Tab[]): Tab[] {
    const isOff = (t: Tab) => !!this.#host.views[t.id] && !!t.dirty !== this.isUnsaved(t.id);
    return tabs.some(isOff) ? tabs.map((t) => (isOff(t) ? { ...t, dirty: !t.dirty } : t)) : tabs;
  }
}
