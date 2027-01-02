/*
 * The lock on a profile's mod list (#147, core: library/list_lock.rs): a collection's list stays as it was made. A change to it
 * isn't made, and one notification offers the two ways on: unlocking it, or a copy. A change to the files of a mod that a
 * locked list uses, from any profile, asks first.
 */
import { nameLines, plural } from '#lib/format.ts';
import type { NotificationsModel } from '#lib/notifications.svelte.ts';
import { confirm } from '#lib/tauri.ts';
import type { GameView, Profile } from '#lib/types.ts';
import type { Target } from './context';

/** The edits that change a profile's list. The core refuses the same ones. */
const OF_THE_LIST = new Set([
  'set_mod_enabled',
  'choose_parts',
  'move_entries',
  'add_separator',
  'rename_separator',
  'remove_separators',
  'rename_mod',
  'new_mod',
  'set_rule',
  'add_rules',
  'remove_rules',
  'use_tool_order',
  'set_plugins_enabled',
  'move_plugins',
  'move_plugin_below',
  'take_over_plugins',
  'take_over',
]);

/** The edits that change mods' files, with the mods they change. */
const OF_FILES: Record<string, (args: Record<string, unknown>) => unknown[]> = {
  hide_mod_files: (a) => [a.name],
  new_mod_file: (a) => [a.name],
  rename_mod_file: (a) => [a.name],
  delete_mod_files: (a) => [a.name],
  add_to_mod: (a) => [a.name],
  set_mod_tool: (a) => [a.name],
  delete_mods: (a) => a.names as string[],
  // (what is only copied leaves its mod as it is)
  paste_mod_files: ({ name, files }) => {
    const { source, cut } = files as { source: string; cut: boolean };
    return cut ? [name, source] : [name];
  },
};

/** The edits that put files into a mod, which is made for them where `new` says so. */
const INTO_A_MOD = new Set(['output_to_mod', 'take_tool_mod']);

/** A locked list, and those of the mods asked about that it uses (core: library::list_lock::Locked). */
export interface LockedList {
  profile: string;
  mods: string[];
}

export interface ListLockHost {
  call<T>(command: string, args?: Record<string, unknown>): Promise<T | null>;
  /** The game's profiles as they were last read. */
  profiles(game: string): Profile[];
  readonly notifications: Pick<NotificationsModel, 'add' | 'clear'>;
  takeView(view: GameView): Promise<void>;
  /** Makes a copy of the profile, named in place. */
  duplicate(target: Target): void;
}

/** One notification however often a change is tried. */
const NOTICE = 'list-locked';

export class ListLock {
  #host: ListLockHost;

  constructor(host: ListLockHost) {
    this.#host = host;
  }

  isLocked = ({ game, profile }: Target): boolean =>
    this.#host.profiles(game).some((p) => p.name === profile && p.locked);

  /** Whether the target's list may be changed: said when it may not. Asked before anything is typed or picked for it. */
  mayChange(target: Target | null): boolean {
    if (!target || !this.isLocked(target)) return true;
    this.tell(target);
    return false;
  }

  /** Says that the list is locked, with the ways on. `what`: what didn't go in because of it. */
  tell(target: Target, what = '') {
    const { notifications } = this.#host;
    notifications.clear(NOTICE);
    notifications.add({
      id: NOTICE,
      severity: 'info',
      message: `${what && `${what} `}The mod list of '${target.profile}' is locked, so that it stays as it was made.`,
      suggestion: '',
      actions: [
        { label: 'Edit This List', run: () => void this.set(target, false) },
        { label: 'Make a Copy...', run: () => this.#host.duplicate(target) },
      ],
    });
  }

  async set(target: Target, locked: boolean) {
    this.#host.notifications.clear(NOTICE);
    const view = await this.#host.call<GameView>('set_list_locked', { ...target, locked });
    if (view) await this.#host.takeView(view);
  }

  /** The locked lists of the game that use any of `mods`, but for those whose change the user has agreed to. */
  async listsWith(game: string, mods: string[]): Promise<LockedList[] | null> {
    if (!mods.length || !this.#host.profiles(game).some((p) => p.locked)) return [];
    return this.#host.call<LockedList[]>('locked_lists_with', { game, names: mods });
  }

  /** Whether the files of `mods` may be changed: asked when a locked list uses one of them, and kept then. */
  async mayChangeFiles(target: Target, mods: string[]): Promise<boolean> {
    const lists = await this.listsWith(target.game, mods);
    if (!lists?.length) return !!lists;
    const names = [...new Set(lists.flatMap((l) => l.mods))];
    const sure = await confirm(
      names.length === 1
        ? `Do you want to change '${names[0]}' in ${listsNamed(lists)} too?`
        : `Do you want to change these ${plural(names.length, 'mod')} in ${listsNamed(lists)} too?`,
      `${names.length > 1 ? `${nameLines(names, 'mod')}\n\n` : ''}${sharedBy(lists)}`,
      '&Change',
    );
    return sure && this.agree(target, names);
  }

  /** The user agreed to change `mods`, whose locked lists count as edited from now on. */
  async agree(target: Target, mods: string[]): Promise<boolean> {
    const view = await this.#host.call<GameView>('allow_mod_changes', { ...target, names: mods });
    if (view) await this.#host.takeView(view);
    return !!view;
  }

  /** Whether an edit goes on; an answer at once wherever nothing has to be asked, so that edits keep their order. */
  allows(command: string, args: Record<string, unknown>, target: Target): boolean | Promise<boolean> {
    const isNew = INTO_A_MOD.has(command) && args.new;
    if (OF_THE_LIST.has(command) || isNew) return this.mayChange(target);
    const mods = INTO_A_MOD.has(command) ? [args.name] : OF_FILES[command]?.(args);
    if (!mods || !this.#host.profiles(target.game).some((p) => p.locked)) return true;
    return this.mayChangeFiles(target, mods.map(String));
  }
}

/** "the locked list 'Theirs'", or of several. */
export const listsNamed = (lists: LockedList[]): string =>
  `the locked ${lists.length === 1 ? 'list' : 'lists'} ${lists.map((l) => `'${l.profile}'`).join(', ')}`;

/** Why a change here is one there. */
export const sharedBy = (lists: LockedList[]): string =>
  `All profiles share a mod's files, so ${lists.length === 1 ? 'that list changes' : 'those lists change'} as well and ${
    lists.length === 1 ? 'is' : 'are'
  } marked as edited.`;
