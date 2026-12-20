/*
 * The mod window's Nexus Mods tab (NexusTab.svelte): the page it shows (the mod's own, or one followed from a link
 * in it, with the way back), its sub-tab, and what a link does: another mod of the game opens in the tab, the rest
 * in the browser. Moved out of Workbench.svelte in #66.
 */
import { untrack } from 'svelte';
import { modPageOf } from '#lib/bbcode.ts';
import type { Download, Entry, ModWindowTab, NexusSubTab } from '#lib/types.ts';
import type { Workbench } from './context';
import type { Downloads } from './downloads.svelte';
import type { ModWindowArea } from './modwindow.svelte';

/** What the tab needs of the workbench besides the shared context. */
export interface NexusTabHost extends Workbench {
  readonly downloads: Downloads;
  readonly modWindow: ModWindowArea;
  /** The open game's name on Nexus Mods (null: not there, or not known yet). */
  readonly nexusDomain: string | null;
  openModWindow(mod: Entry, tab: ModWindowTab): void;
}

/** The sub-tab a page link names (`?tab=`); null: one the tab doesn't have. */
function subTabOf(tab: string | null): NexusSubTab | null {
  if (tab === 'files') return 'files';
  if (tab === 'logs') return 'changelog';
  return !tab || tab === 'description' ? 'description' : null;
}

export class NexusTabArea {
  /** The mod pages followed from links in it, the open one last. */
  trail = $state<number[]>([]);
  subTab = $state<NexusSubTab>('description');
  #host: NexusTabHost;

  constructor(host: NexusTabHost) {
    this.#host = host;
  }

  /** The page that shows: the last followed, else the window's mod's own. */
  pageId = $derived.by(() => this.trail.at(-1) ?? this.#host.modWindow.mod?.nexusId ?? null);
  /** The page's mod as the Downloads view has it, or made up from the installed mods when it isn't there. */
  download = $derived.by((): Download | null => {
    const id = this.pageId;
    if (id === null) return null;
    const { downloads, current } = this.#host;
    const listed = [...(downloads.view?.downloads ?? []), ...(downloads.trackedRows ?? [])].find((d) => d.modId === id);
    if (listed) return listed;
    const installed = current?.entries.filter((e) => !e.isSeparator && e.nexusId === id) ?? [];
    return {
      key: `page:${id}`,
      modId: id,
      name: installed[0]?.name ?? `Mod ${id}`,
      archives: [],
      installed: installed.map((e) => ({ name: e.name, version: e.version, fileId: null })),
    };
  });

  /** The window opened at another mod: its own page, on the description. */
  reset() {
    this.trail = [];
    this.subTab = 'description';
  }

  back = () => (this.trail = this.trail.slice(0, -1));

  /** Reads the shown page, its files and description while the tab shows (each once). */
  read() {
    const { modWindow, downloads, current } = this.#host;
    const id = this.pageId;
    if (!modWindow.shown || modWindow.open.tab !== 'nexus' || id === null || !current) return;
    // (an effect's body: it follows the page and the tab, not what the reads bring)
    untrack(() => {
      downloads.readPage(id);
      void downloads.readFiles(id);
      downloads.readDescription(id);
    });
  }

  /** A link in the tab: another mod of the game opens here, the rest in the browser. */
  follow = (url: string) => {
    const to = this.#pageOf(url);
    if (!to) return void this.#host.call('open_link', { url });
    if (to.modId !== this.pageId) this.trail = [...this.trail, to.modId];
    this.subTab = to.sub;
  };

  /** A link outside the window (a collection's page): an installed mod of the game opens in its window's tab, the
   *  rest in the browser. */
  open = (url: string) => {
    const to = this.#pageOf(url);
    const mod = to && this.#host.current?.entries.find((e) => !e.isSeparator && e.nexusId === to.modId);
    if (!to || !mod) return void this.#host.call('open_link', { url });
    this.#host.openModWindow(mod, 'nexus');
    this.subTab = to.sub;
  };

  #pageOf(url: string) {
    const domain = this.#host.nexusDomain;
    const to = domain ? modPageOf(url, domain) : null;
    const sub = to && subTabOf(to.tab);
    return to && sub ? { modId: to.modId, sub } : null;
  }
}
