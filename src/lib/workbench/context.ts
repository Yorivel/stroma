/*
 * What every area of the workbench takes from it (#66): the core, notifications, the open game and the quick input.
 * An area (lib/workbench/<area>.svelte.ts) keeps its own state and actions and gets this from Workbench.svelte, so
 * each can be read, changed and tested on its own.
 */
import type { GameView, NoticeAction, QuickRequest, Severity } from '#lib/types.ts';

/** A game's profile that something is done to. Work that waits (a download, a question, several steps) takes it when it
 *  is asked for and keeps it: another game may be open by the time it is done. */
export interface Target {
  game: string;
  profile: string;
}

/** The open profile, as a target. */
export function targetOf(view: GameView | null): Target | null {
  return view && { game: view.game.id, profile: view.game.profile };
}

export interface Workbench {
  /** Calls the core; an error is told as a notification and gives null. */
  call<T>(command: string, args?: Record<string, unknown>): Promise<T | null>;
  /** `mods`: the mods it is about (the notification lists them). */
  notify(
    severity: Severity,
    message: string,
    suggestion?: string,
    action?: NoticeAction | NoticeAction[],
    mods?: string[],
  ): void;
  /** The open profile's view: its game and mods. */
  readonly current: GameView | null;
  /** Shows the quick input (a pick or a typed value). */
  ask(request: QuickRequest): void;
}
