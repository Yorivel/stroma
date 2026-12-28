/*
 * The search for the mod that causes a problem (#116; core: library::fault_search): what its card (FaultSearch.svelte) shows and
 * does. The search itself is kept by the core with the profile, so it goes on after Stroma was closed.
 */
import type { FaultSearchView, Game } from '#lib/types.ts';
import type { Target, Workbench } from './context';

export type SearchStep = 'begin' | 'stillThere' | 'gone' | 'takeBack' | 'end';

export interface FaultSearchHost extends Pick<Workbench, 'call'> {
  edit(command: string, args: Record<string, unknown>, target: Target): Promise<unknown>;
  /** Starts the game with what the search plays next. */
  play(game: Game): void;
  /** Shows these mods in the profile's list. */
  showMods(target: Target, names: string[]): void;
}

export class FaultSearch {
  /** The game, with the profile that is searched, while the card is open. */
  game = $state.raw<Game | null>(null);
  /** Where it is; null while that is being read. */
  view = $state.raw<FaultSearchView | null>(null);
  /** An answer is at work. */
  busy = $state(false);
  #host: FaultSearchHost;

  constructor(host: FaultSearchHost) {
    this.#host = host;
  }

  /** Opens the card: where the profile's search was left, or a new one. */
  async open(game: Game) {
    this.game = game;
    this.view = null;
    const left = await this.#ask(game, null);
    // (one that had an end, or that its mods no longer fit without a single answer, has nothing to go on with)
    const over = !left || !!left.outcome || (left.changed && !left.answered);
    const view = over ? await this.#ask(game, 'begin') : left;
    if (this.game !== game) return;
    this.view = view;
    if (!view) this.game = null; // (why was told)
  }

  /** A start of the search in `game` has ended: its card asks how it went. */
  async ended(game: Game) {
    const view = await this.#ask(game, null);
    if (view) [this.game, this.view] = [game, view];
  }

  async take(step: Exclude<SearchStep, 'end'>) {
    const { game } = this;
    if (!game || this.busy) return;
    this.busy = true;
    const view = await this.#ask(game, step);
    this.busy = false;
    if (view && this.game === game) this.view = view;
  }

  play() {
    if (this.game && !this.busy) this.#host.play(this.game);
  }

  /** Closes the card. The search stays where it is, unless it has no answer yet or is over. */
  close() {
    const { game, view } = this;
    this.game = this.view = null;
    if (game && view && (view.outcome || (!view.answered && !view.played))) void this.#ask(game, 'end');
  }

  /** Ends the search and closes the card. */
  stop() {
    const { game } = this;
    this.game = this.view = null;
    if (game) void this.#ask(game, 'end');
  }

  /** The mods it found, in the list; `off`: turned off first. */
  async showFound(off: boolean) {
    const { game, view } = this;
    if (!game || !view || this.busy) return;
    const target = { game: game.id, profile: game.profile };
    if (off) {
      this.busy = true;
      const done = await this.#host.edit('set_mod_enabled', { names: view.suspects, enabled: false }, target);
      this.busy = false;
      if (!done) return;
    }
    this.close();
    this.#host.showMods(target, view.suspects);
  }

  #ask(game: Game, step: SearchStep | null) {
    return this.#host.call<FaultSearchView>('search_fault', { game: game.id, profile: game.profile, step });
  }
}
