/*
 * The tabs that compare two profiles of a game (#166, components/ComparePage.svelte): which two each one shows, what was read of
 * them, and the profile chosen by Select for Compare. The right side is the one the window shows beside the tab, as the diff
 * editor's right side is the file that is edited.
 */
import { compareLists, type Compared, type ComparedLists } from '#lib/comparelines.ts';
import { READING, there, type Loaded } from '#lib/loaded.ts';
import type { GameView, PluginFile, Tab } from '#lib/types.ts';

const COMPARE_TAB = 'compare:';

export interface ComparedPair {
  game: string;
  left: string;
  right: string;
}
/** A tab's id (`|` can't be in a folder's name). */
export const tabId = ({ game, left, right }: ComparedPair) => `${COMPARE_TAB}${game}|${left}|${right}`;
/** The profiles a tab compares; null: it is another kind of tab. */
export function pairOf(id: string): ComparedPair | null {
  if (!id.startsWith(COMPARE_TAB)) return null;
  const [game, left, right] = id.slice(COMPARE_TAB.length).split('|');
  return game && left && right ? { game, left, right } : null;
}
/** A tab's id once profile `old` of `game` is called `name`, or the game goes by another id (`to`). */
export function renamed(id: string, game: string, { old, name, to }: { old?: string; name?: string; to?: string }) {
  const pair = pairOf(id);
  if (pair?.game !== game) return id;
  const now = (profile: string) => (profile === old && name ? name : profile);
  return tabId({ game: to ?? game, left: now(pair.left), right: now(pair.right) });
}
const isSame = (a: string, b: string) => a.toLowerCase() === b.toLowerCase();

export interface CompareTabsHost {
  readView(game: string, profile: string): Promise<GameView>;
  readPlugins(game: string, profile: string): Promise<PluginFile[] | null>;
}

interface SideRead {
  compared: Compared;
  locked: boolean;
}
export interface Shown {
  lists: ComparedLists;
  left: { name: string; locked: boolean };
  right: { name: string; locked: boolean };
}

export class CompareTabs {
  #host: CompareTabsHost;
  /** What each tab shows, by its id. */
  read = $state.raw<Record<string, Loaded<Shown>>>({});
  /** The folds opened in each tab, by its id. */
  open = $state<Record<string, string[]>>({});
  /** The profile chosen to be compared with the next one. */
  selected = $state.raw<{ game: string; profile: string } | null>(null);
  #asked = new Map<string, number>();

  constructor(host: CompareTabsHost) {
    this.#host = host;
  }

  tab(pair: ComparedPair, games: { id: string; name: string }[]): Tab {
    const { game, left, right } = pair;
    const name = games.find((g) => g.id === game)?.name ?? '';
    const label = `${left} ↔ ${right}`;
    return { id: tabId(pair), label, icon: 'diff', description: name, title: `${name} · ${label}` };
  }

  /** The tab that was open when Stroma was closed, from its id; null: no such tab, or its game is gone. */
  restored(id: string, games: { id: string; name: string }[]): Tab | null {
    const pair = pairOf(id);
    return pair && games.some((g) => g.id === pair.game) ? this.tab(pair, games) : null;
  }

  /** Whether `profile` can be compared with the one chosen: another one of the same game. */
  canCompare(game: string, profile: string): boolean {
    return this.selected?.game === game && !isSame(this.selected.profile, profile);
  }

  /** Reads both profiles of tab `id` (again: one of them may have changed). What it showed stays until then. */
  async load(id: string) {
    const pair = pairOf(id);
    if (!pair) return;
    const asked = (this.#asked.get(id) ?? 0) + 1;
    this.#asked.set(id, asked);
    if (this.read[id]?.state !== 'there') this.#put(id, READING);
    let now: Loaded<Shown>;
    try {
      // (one after the other: the core takes a game's work in turns)
      const left = await this.#side(pair.game, pair.left);
      const right = await this.#side(pair.game, pair.right);
      now = there({
        lists: compareLists(left.compared, right.compared),
        left: { name: pair.left, locked: left.locked },
        right: { name: pair.right, locked: right.locked },
      });
    } catch (e) {
      now = { state: 'failed', why: String(e), retry: () => void this.load(id) };
    }
    if (this.#asked.get(id) === asked) this.#put(id, now);
  }

  async #side(game: string, profile: string): Promise<SideRead> {
    const view = await this.#host.readView(game, profile);
    return {
      compared: {
        side: { entries: view.entries, rules: view.rules },
        plugins: await this.#host.readPlugins(game, profile),
      },
      locked: view.profiles.some((p) => p.locked && isSame(p.name, profile)),
    };
  }
  #put(id: string, now: Loaded<Shown>) {
    this.read = { ...this.read, [id]: now };
  }

  /** What is kept by a tab's id goes along with a new one (`to`: a tab's new id, or its own). */
  follow(to: (id: string) => string) {
    const keys = <T>(of: Record<string, T>) => Object.fromEntries(Object.entries(of).map(([id, v]) => [to(id), v]));
    // (what was read names the profiles: read again)
    this.read = Object.fromEntries(Object.entries(this.read).filter(([id]) => to(id) === id));
    this.open = keys(this.open);
  }
  /** Profile `old` has another name now, or is gone (`name` undefined). */
  profileChanged(game: string, old: string, name?: string) {
    if (this.selected?.game === game && isSame(this.selected.profile, old))
      this.selected = name ? { game, profile: name } : null;
  }
  gameMoved(old: string, id: string) {
    if (this.selected?.game === old) this.selected = { ...this.selected, game: id };
  }
}
