/*
 * The mods in a game's own folder (core: library/from_game.rs): installed by the game's own mod browser, or put there by
 * hand. The mod list shows them above Stroma's, which all win over them, and leaves them alone: the game, or the user,
 * takes care of them. One can be moved into Stroma, where the mod list and the profiles decide about it, and back.
 */
import { Channel } from '@tauri-apps/api/core';
import { copyText } from '#lib/dom.ts';
import { nameLines, plural } from '#lib/format.ts';
import type { Entry, GameModsMoved, ListPlace, MenuEntry, MoveStep, NoticeAction } from '#lib/types.ts';
import { targetOf, type Target, type Workbench } from './context';
import type { ListLock } from './listlock.ts';
import type { Operations, Tell } from './operations.svelte.ts';

export interface GameModsHost extends Pick<Workbench, 'call' | 'notify' | 'current'> {
  /** Calls the core, a failure being the caller's to tell. */
  core<T>(command: string, args?: Record<string, unknown>): Promise<T>;
  confirm(message: string, detail: string, button: string): Promise<boolean>;
  readonly lock: Pick<ListLock, 'mayChange' | 'mayChangeFiles'>;
  readonly operations: Operations;
  /** The open game runs: its files stay where they are. */
  readonly running: boolean;
  /** The name of this game while it runs, open or not (a notification's "Move Back" can come later). */
  runs(game: string): string | undefined;
  /** Says what was moved, instead of what was said of the move before. */
  told(message: string, action?: NoticeAction): void;
  /** What was asked for shows: the view, and the mods selected in it. `gone`: those no longer in Stroma, by the names they had. */
  took(moved: GameModsMoved, target: Target, gone: string[]): Promise<void>;
  /** "Show Conflicts" of a mod that has some. */
  conflictEntries(mod: Entry): MenuEntry[];
  foldEntries(): MenuEntry[];
  /** The open files of these mods of a game's with changes not saved, by name. */
  unsavedIn(game: string, mods: string[]): string[];
}

/** The name of the page a mod's `page` is on. */
const siteOf = (page: string) => (/^https?:\/\/(www\.)?curseforge\.com\//i.test(page) ? 'CurseForge' : 'Its Web Page');

/** A move's `progress` channel in words. */
function movesTold(tell: Tell): Channel<MoveStep> {
  const channel = new Channel<MoveStep>();
  channel.onmessage = ({ name, at, of, files }) =>
    tell([of > 1 && `${name} (${at} of ${of})`, plural(files, 'file')].filter(Boolean).join(', '), (at - 1) / of);
  return channel;
}

export class GameMods {
  #host: GameModsHost;

  constructor(host: GameModsHost) {
    this.#host = host;
  }

  /** "Open on CurseForge" for a mod with a page of its own that isn't on Nexus Mods. */
  pageEntries({ page }: { page?: string | null }, keybinding?: string): MenuEntry[] {
    if (!page) return [];
    const site = siteOf(page);
    const label = site === 'CurseForge' ? `Open on ${site}` : `Open ${site}`;
    return [{ label, keybinding, run: () => void this.#host.call('open_link', { url: page }) }];
  }

  /** Enter or a double click on one: its page, or its files. */
  open(mod: Entry) {
    if (mod.there?.page) void this.#host.call('open_link', { url: mod.there.page });
    else this.reveal([mod.name]);
  }

  /** Some of the open game's in File Explorer, by their names. */
  reveal(names: string[]) {
    const { current, call } = this.#host;
    const paths = current?.there?.flatMap((m) => (names.includes(m.name) ? [m.paths[0]] : [])) ?? [];
    if (current && paths.length) void call('reveal_game_mods', { game: current.game.id, paths });
  }

  /** Whether `name` is one of the open game's. */
  has = (name: string): boolean => !!this.#host.current?.there?.some((m) => m.name === name);

  /** The right-click menu of those selected, or of their heading (`all`). */
  menu(mods: Entry[], all = false): MenuEntry[] {
    const [one] = mods;
    if (all) return [this.#moveEntry(mods, 'Move All to Stroma...'), 'separator', ...this.#host.foldEntries()];
    const copy = {
      label: `Copy Name${mods.length > 1 ? 's' : ''}`,
      keybinding: 'Ctrl+C',
      run: () => void copyText(mods.map((m) => m.name).join('\r\n')),
    };
    const reveal = (keybinding: string) => ({
      label: 'Reveal in File Explorer',
      keybinding,
      run: () => this.reveal(mods.map((m) => m.name)),
    });
    if (mods.length > 1) return [this.#moveEntry(mods), 'separator', copy, reveal('Shift+Alt+R')];
    const page = this.pageEntries(one.there!, 'Enter');
    return [
      ...page,
      ...(page.length ? ['separator' as const] : []),
      this.#moveEntry(mods),
      'separator',
      ...this.#host.conflictEntries(one),
      copy,
      reveal(page.length ? 'Shift+Alt+R' : 'Enter'),
    ];
  }

  #moveEntry = (mods: Entry[], label = `Move ${mods.length > 1 ? `${mods.length} Mods ` : ''}to Stroma...`) => ({
    label,
    disabled: this.#host.running || !mods.length,
    run: () => void this.moveIn(mods.map((m) => m.name)),
  });
  /** "Move 'Alpha' to Stroma...", where a conflict's row names one of them; empty for a mod of Stroma's. */
  moveEntries = (names: string[]): MenuEntry[] =>
    names.filter(this.has).map((name) => ({
      label: `Move '${name}' to Stroma...`,
      disabled: this.#host.running,
      run: () => void this.moveIn([name]),
    }));
  /** "Move Back to the Game..." for mods that all came from there; else empty. */
  backEntries(mods: Entry[]): MenuEntry[] {
    if (!mods.length || !mods.every((m) => m.fromGame && !m.missing)) return [];
    const run = () => void this.moveBack(mods.map((m) => m.name));
    return [{ label: 'Move Back to the Game...', disabled: this.#host.running, run }];
  }

  /** Moves mods from the game's folder into Stroma, after a question: to `place` in the list, or above all others. */
  async moveIn(names: string[], place: ListPlace | null = null): Promise<void> {
    const host = this.#host;
    const target = targetOf(host.current);
    const mods = host.current?.there?.filter((m) => names.includes(m.name)) ?? [];
    if (!target || !mods.length || host.running || !host.lock.mayChange(target)) return;
    const several = mods.length > 1;
    const [its, it] = several ? ['Their', 'them'] : ['Its', 'it'];
    const sources = [...new Set(mods.flatMap((m) => m.from ?? []))];
    const detail = [
      several &&
        nameLines(
          mods.map((m) => m.name),
          'mod',
        ),
      `${its} files leave the game's folder for Stroma's. The mod list then decides about ${it}: the place there, and whether a profile has ${it} on. Started without Stroma, the game doesn't have ${it}.`,
      ...sources.map((from) => `${from}'s updates in the game no longer reach ${it}.`),
      `'Move Back to the Game' in ${several ? 'their' : 'its'} menu undoes this.`,
    ];
    const question = `Move ${several ? `these ${mods.length} mods` : `'${mods[0].name}'`} to Stroma?`;
    if (await host.confirm(question, detail.filter(Boolean).join('\n\n'), '&Move to Stroma'))
      await this.#move(target, names, false, place);
  }

  /** Moves mods that came from the game's folder back there, after a question. */
  async moveBack(names: string[], target = targetOf(this.#host.current)): Promise<void> {
    const host = this.#host;
    if (!target || !names.length) return;
    const runs = host.runs(target.game);
    if (runs) return host.notify('info', `${runs} is running. Its mods can be moved once it is closed.`);
    const several = names.length > 1;
    const [its, it] = several ? ['Their', 'them'] : ['Its', 'it'];
    const unsaved = host.unsavedIn(target.game, names);
    const detail = [
      several && nameLines(names, 'mod'),
      `${its} files go back into the game's folder, and the game has ${it} in every profile, and without Stroma too. ${its} places in the lists and notes go.`,
      unsaved.length && `Your changes to ${unsaved.join(', ')} aren't saved and will be lost.`,
    ];
    const question = `Move ${several ? `these ${names.length} mods` : `'${names[0]}'`} back into the game's folder?`;
    if (!(await host.confirm(question, detail.filter(Boolean).join('\n\n'), '&Move Back'))) return;
    if (await host.lock.mayChangeFiles(target, names)) await this.#move(target, names, true, null);
  }

  async #move(target: Target, names: string[], back: boolean, place: ListPlace | null): Promise<void> {
    const host = this.#host;
    const id = `game-mods:${target.game}`;
    if (host.operations.runs(id)) return host.notify('info', "Mods of this game's folder are being moved already.");
    const where = back ? "back into the game's folder" : 'to Stroma';
    const what = names.length > 1 ? plural(names.length, 'mod') : `'${names[0]}'`;
    const done = await host.operations.run(
      {
        id,
        title: `Moving ${what} ${where}`,
        failed: `Couldn't move ${what} ${where}`,
        again: () => void this.#move(target, names, back, place),
      },
      (tell) =>
        host.core<GameModsMoved>('move_game_mods', { ...target, names, back, place, progress: movesTold(tell) }),
    );
    if (!done) return;
    const { moved, failed } = done;
    const stays = new Set(failed.map(([name]) => name));
    await host.took(done, target, back ? names.filter((name) => !stays.has(name)) : []);
    if (moved.length)
      host.told(
        `Moved ${moved.length > 1 ? plural(moved.length, 'mod') : `'${moved[0]}'`} ${where}.`,
        back ? undefined : { label: 'Move Back', run: () => void this.moveBack(moved, target) },
      );
    if (failed.length) {
      const [[name, why], ...more] = failed;
      const rest = more.length ? `, and ${plural(more.length, 'other mod')}` : '';
      host.notify(
        'error',
        `Couldn't move '${name}'${rest}: ${why.replace(/\.?$/, '.')}`,
        more.length
          ? nameLines(
              more.map(([other, reason]) => `${other}: ${reason}`),
              'mod',
            )
          : '',
      );
    }
  }
}
