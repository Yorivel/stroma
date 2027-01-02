/*
 * What can be done with a game and with a profile, each once: its words, when it can be done, and how. The menu bar,
 * the palette, Home, the Storage page, the Profiles list and a profile's tab all take theirs from here (lib/commands.ts
 * `TargetCommand`).
 */
import { entryOf, type TargetCommand } from '#lib/commands.ts';
import type { Game, MenuEntry } from '#lib/types.ts';

export interface GameCommandsHost {
  /** The ids of the games running now. */
  readonly running: string[];
  /** Those of them Steam was asked to start and hasn't yet. */
  readonly starting: string[];
  launchGame(game: Game): void;
  playVanilla(game: Game): void;
  checkGameFiles(game: Game): void;
  findFaultyMod(game: Game): void;
  stopWaiting(game: Game): void;
}

export interface GameCommands {
  /** Launches its profile (`game.profile`). */
  launch: TargetCommand<Game>;
  playVanilla: TargetCommand<Game>;
  /** Its start was cancelled in Steam, which never says so: it can be launched again. The lock's card has it too, but
   *  not everyone keeps the lock on. */
  stopWaiting: TargetCommand<Game>;
  checkFiles: TargetCommand<Game>;
  /** Starts the game with fewer and fewer mods until the one that causes a problem is left. */
  findFaulty: TargetCommand<Game>;
}

export function gameCommands(host: GameCommandsHost): GameCommands {
  const canPlay = (game: Game) => !!game.install && !host.running.includes(game.id);
  return {
    launch: {
      label: (game) => `Launch '${game.profile}'`,
      enabled: canPlay,
      run: (game) => host.launchGame(game),
    },
    playVanilla: { label: 'Play Without Mods', enabled: canPlay, run: (game) => host.playVanilla(game) },
    stopWaiting: {
      label: 'Stop Waiting',
      enabled: (game) => host.starting.includes(game.id),
      run: (game) => host.stopWaiting(game),
    },
    checkFiles: {
      label: 'Check Game Files',
      enabled: (game) => !!game.install,
      run: (game) => host.checkGameFiles(game),
    },
    findFaulty: {
      label: 'Find the Faulty Mod...',
      enabled: canPlay,
      run: (game) => host.findFaultyMod(game),
    },
  };
}

/** What plays a game, for every menu of it: Launch (`key`: its shortcut there), Play Without Mods, and while Steam is starting
 *  it, a way to stop waiting. */
export const playEntries = (c: GameCommands, game: Game, key?: string): MenuEntry[] => [
  entryOf(c.launch, game, key),
  ...vanillaEntries(c, game),
];

/** {@link playEntries} for a menu that has its own Launch. */
export const vanillaEntries = (c: GameCommands, game: Game): MenuEntry[] => [
  entryOf(c.playVanilla, game),
  ...(c.stopWaiting.enabled?.(game) ? [entryOf(c.stopWaiting, game)] : []),
];

/** A profile, with what its commands ask of it. */
export interface ProfileTarget {
  game: Game;
  name: string;
  /** The game's main one. */
  main: boolean;
  /** The game has no other. */
  only: boolean;
  /** Its mod list is locked. */
  locked: boolean;
  /** The profile with a collection it is a copy of. */
  original: string | null;
}

export interface ProfileCommandsHost {
  setMain(profile: ProfileTarget): void;
  duplicate(profile: ProfileTarget): void;
  rename(profile: ProfileTarget): void;
  delete(profile: ProfileTarget): void;
  setLocked(profile: ProfileTarget, locked: boolean): void;
  selectForCompare(profile: ProfileTarget): void;
  /** Whether another profile of its game was chosen with Select for Compare. */
  canCompare(profile: ProfileTarget): boolean;
  compareWithSelected(profile: ProfileTarget): void;
  compareWithOriginal(profile: ProfileTarget): void;
}

export interface ProfileCommands {
  setMain: TargetCommand<ProfileTarget>;
  duplicate: TargetCommand<ProfileTarget>;
  rename: TargetCommand<ProfileTarget>;
  delete: TargetCommand<ProfileTarget>;
  lock: TargetCommand<ProfileTarget>;
  unlock: TargetCommand<ProfileTarget>;
  selectForCompare: TargetCommand<ProfileTarget>;
  compareWithSelected: TargetCommand<ProfileTarget>;
  compareWithOriginal: TargetCommand<ProfileTarget>;
}

export const profileCommands = (host: ProfileCommandsHost): ProfileCommands => ({
  setMain: { label: 'Set as Main Profile', enabled: (p) => !p.main, run: (p) => host.setMain(p) },
  duplicate: { label: 'Duplicate Profile...', run: (p) => host.duplicate(p) },
  rename: { label: 'Rename Profile...', run: (p) => host.rename(p) },
  delete: { label: 'Delete Profile...', enabled: (p) => !p.only, run: (p) => host.delete(p) },
  lock: { label: 'Lock This List', enabled: (p) => !p.locked, run: (p) => host.setLocked(p, true) },
  unlock: { label: 'Edit This List', enabled: (p) => p.locked, run: (p) => host.setLocked(p, false) },
  selectForCompare: { label: 'Select for Compare', enabled: (p) => !p.only, run: (p) => host.selectForCompare(p) },
  compareWithSelected: {
    label: 'Compare with Selected',
    enabled: (p) => host.canCompare(p),
    run: (p) => host.compareWithSelected(p),
  },
  compareWithOriginal: {
    label: 'Compare with Original',
    enabled: (p) => !!p.original,
    run: (p) => host.compareWithOriginal(p),
  },
});

/** Its lock, for a menu: the one of the two that can be done. */
export const lockEntry = (c: ProfileCommands, profile: ProfileTarget): MenuEntry =>
  entryOf(profile.locked ? c.unlock : c.lock, profile);

/** Comparing it with another (#166), for a menu: as for a file in VS Code, the second entry only once one is selected; a
 *  collection's copy has one for its original first (#147). */
export const compareProfileEntries = (c: ProfileCommands, profile: ProfileTarget): MenuEntry[] => [
  ...(profile.original ? [entryOf(c.compareWithOriginal, profile)] : []),
  ...(c.compareWithSelected.enabled?.(profile) ? [entryOf(c.compareWithSelected, profile)] : []),
  entryOf(c.selectForCompare, profile),
];
