/**
 * The Home page's plain parts (Home.svelte): the games' order, when one was last played in words, and the pictures
 * from Steam's own cache.
 */
import { invoke } from '@tauri-apps/api/core';
import { byName } from './format';
import type { Game, HomeGame, SettingValues } from './types';

/** The View menu's looks: the setting's value, its name and its icon. */
/** Whether a start from the store or a shortcut plays the mods too (#75): its name in menus and to screen readers. */
export const OUTSIDE = 'Load Mods When Started Outside Stroma';
/** The hover of a game that does: Home's badge, the status bar item. */
export const OUTSIDE_TIP = 'Started from its store or a shortcut, the game loads its mods too';

/** What the plug of a game says while it is on. */
export const outsideTip = (game: Pick<Game, 'steamOptions' | 'throughSteam'>) =>
  game.steamOptions !== 'missing'
    ? OUTSIDE_TIP
    : game.throughSteam
      ? "Started outside Stroma, the game loads its mods once Steam has Stroma's line for it"
      : 'Started from Steam, the game leaves some mods out until its Launch Options are set up';

export const HOME_VIEWS = [
  ['banners', 'Banners', 'layout-centered'],
  ['covers', 'Covers', 'layout'],
  ['list', 'List', 'list-flat'],
] as const satisfies [SettingValues['home-view'], string, string][];

/** The View menu's orders. */
export const HOME_ORDERS = [
  ['recent', 'Recent'],
  ['alphabetical', 'Alphabetical'],
  ['custom', 'Custom'],
] as const satisfies [SettingValues['home-order'], string][];

/** The view `steps` further in the View menu's order (Ctrl+wheel), staying at its ends as File Explorer does. */
export function stepView(view: SettingValues['home-view'], steps: number): SettingValues['home-view'] {
  const at = HOME_VIEWS.findIndex(([id]) => id === view) + steps;
  return HOME_VIEWS[Math.max(0, Math.min(HOME_VIEWS.length - 1, at))][0];
}

/** The games in `order`; `custom` is the user's own (ids; games it doesn't know come after it, by name). */
export function ordered(games: HomeGame[], order: SettingValues['home-order'], custom: string[]): HomeGame[] {
  const names = (a: HomeGame, b: HomeGame) => byName(a.game.name, b.game.name);
  const place = (g: HomeGame) => (custom.includes(g.game.id) ? custom.indexOf(g.game.id) : custom.length);
  const by = {
    recent: (a: HomeGame, b: HomeGame) => (b.lastPlayed ?? 0) - (a.lastPlayed ?? 0) || names(a, b),
    alphabetical: names,
    custom: (a: HomeGame, b: HomeGame) => place(a) - place(b) || names(a, b),
  };
  return [...games].sort(by[order]);
}

/** `ids` with the one at `from` moved into the gap `to` (0: before the first, `ids.length`: after the last). */
export function movedTo(ids: string[], from: number, to: number): string[] {
  const rest = ids.filter((_, i) => i !== from);
  rest.splice(to > from ? to - 1 : to, 0, ids[from]);
  return rest;
}

/** Why a game can't be launched with its mods now, for everywhere Launch is offered; undefined when it can. */
export function launchProblem(
  game: Pick<Game, 'id' | 'name' | 'install' | 'supported'>,
  running: string[],
  starting: string[] = [],
): string | undefined {
  if (starting.includes(game.id))
    return `Steam is starting ${game.name}. Cancelled it there? Choose Stop Waiting in the game's menu`;
  if (running.includes(game.id)) return `${game.name} is running`;
  if (!game.install) return `${game.name} isn't installed on this PC`;
  if (!game.supported)
    return `Stroma doesn't know how to start ${game.name} with mods yet. You can already install and organise its mods here.`;
}

/** When a game was last played (seconds since 1970), counted in calendar days as people do. */
export function playedText(seconds: number | null, now = new Date()): string {
  if (seconds === null) return 'Never played';
  const then = new Date(seconds * 1000);
  const day = (d: Date) => Date.UTC(d.getFullYear(), d.getMonth(), d.getDate()) / 86_400_000;
  const days = day(now) - day(then);
  if (days <= 0) return 'Played today';
  if (days === 1) return 'Played yesterday';
  if (days < 30) return `Played ${days} days ago`;
  return `Played on ${then.toLocaleDateString(undefined, { year: 'numeric', month: 'short', day: 'numeric' })}`;
}

/** A game's pictures (core: games::steam::Art). */
export type Art = 'hero' | 'cover' | 'header';
const pictures = new Map<string, Promise<string | null>>();

/** A game's picture as an address for the page (kept for the run); null when Steam has none on this PC. */
export function gameArt(appId: number, art: Art): Promise<string | null> {
  const key = `${appId}|${art}`;
  let picture = pictures.get(key);
  if (!picture) {
    picture = invoke<ArrayBuffer>('game_art', { appId, art })
      .then((bytes) => (bytes.byteLength ? URL.createObjectURL(new Blob([bytes], { type: 'image/jpeg' })) : null))
      .catch(() => null);
    pictures.set(key, picture);
  }
  return picture;
}

/** The library `game` is in, when another of `games` has its name (one game in two libraries): nothing else tells them
 *  apart. */
export const libraryIfTwo = (game: Pick<Game, 'id' | 'name' | 'library'>, games: Pick<Game, 'id' | 'name'>[]) =>
  games.some((g) => g.id !== game.id && g.name === game.name) ? game.library : undefined;
