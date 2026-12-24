/*
 * What can be done with a game and with a profile, each once: its words, when it can be done, and how. The menu bar,
 * the palette, Home, the Storage page, the Profiles list and a profile's tab all take theirs from here (lib/commands.ts
 * `TargetCommand`).
 */
import type { TargetCommand } from '#lib/commands.ts';
import type { Game } from '#lib/types.ts';

export interface GameCommandsHost {
  /** The ids of the games running now. */
  readonly running: string[];
  launchGame(game: Game): void;
  playVanilla(game: Game): void;
  checkGameFiles(game: Game): void;
}

export interface GameCommands {
  /** Launches its profile (`game.profile`). */
  launch: TargetCommand<Game>;
  playVanilla: TargetCommand<Game>;
  checkFiles: TargetCommand<Game>;
}

export function gameCommands(host: GameCommandsHost): GameCommands {
  const canPlay = (game: Game) => !!game.install && !host.running.includes(game.id);
  return {
    launch: {
      label: (game) => `Launch '${game.profile}'`,
      enabled: canPlay,
      run: (game) => host.launchGame(game),
    },
    playVanilla: { label: 'Play Vanilla', enabled: canPlay, run: (game) => host.playVanilla(game) },
    checkFiles: {
      label: 'Check Game Files',
      enabled: (game) => !!game.install,
      run: (game) => host.checkGameFiles(game),
    },
  };
}

/** A profile, with what its commands ask of it. */
export interface ProfileTarget {
  game: Game;
  name: string;
  /** The game's main one. */
  main: boolean;
  /** The game has no other. */
  only: boolean;
}

export interface ProfileCommandsHost {
  setMain(profile: ProfileTarget): void;
  duplicate(profile: ProfileTarget): void;
  rename(profile: ProfileTarget): void;
  delete(profile: ProfileTarget): void;
}

export interface ProfileCommands {
  setMain: TargetCommand<ProfileTarget>;
  duplicate: TargetCommand<ProfileTarget>;
  rename: TargetCommand<ProfileTarget>;
  delete: TargetCommand<ProfileTarget>;
}

export const profileCommands = (host: ProfileCommandsHost): ProfileCommands => ({
  setMain: { label: 'Set as Main Profile', enabled: (p) => !p.main, run: (p) => host.setMain(p) },
  duplicate: { label: 'Duplicate Profile...', run: (p) => host.duplicate(p) },
  rename: { label: 'Rename Profile...', run: (p) => host.rename(p) },
  delete: { label: 'Delete Profile...', enabled: (p) => !p.only, run: (p) => host.delete(p) },
});
