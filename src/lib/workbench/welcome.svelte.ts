/**
 * The first start's card (#125, FirstStart.svelte): something of the user's own first. What other mod managers have for
 * the games on this PC, and those games; then, for a setup, what comes along and its copy. Nothing is added or copied
 * before a button says so. The copy is ordinary running work: with the card closed it goes on in its notification.
 */
import type { Candidate, Game } from '#lib/types.ts';
import type { Imported } from '#lib/importreport.ts';
import { canMove, importTask, type ImportPlan, type OtherSetup } from './othermanagers';

export interface WelcomeHost {
  /** Null: it couldn't be read, and why was told. */
  setups(): Promise<OtherSetup[] | null>;
  candidates(): Promise<Candidate[] | null>;
  /** The names of the games Stroma starts with mods. */
  known(): Promise<string[] | null>;
  /** Adds the game and opens its mod list; null: it wasn't added. */
  add(game: Candidate): Promise<Game | null>;
  /** The setup's game, added where it is missing, and what an import into it would copy; null: it can't be told. */
  plan(setup: OtherSetup): Promise<{ game: Game; plan: ImportPlan } | null>;
  /** Copies them; null: it failed, and why was told. */
  bring(setup: OtherSetup, game: Game, profiles: string[]): Promise<Imported | null>;
  /** Asks whether to move them instead, in a card of its own. */
  moveInstead(setup: OtherSetup): void;
  /** Stops the running work with this id. */
  cancel(id: string): void;
}

export interface Bringing {
  setup: OtherSetup;
  game: Game;
  plan: ImportPlan;
  /** The profiles that come along, by name. */
  picked: ReadonlySet<string>;
}

export class Welcome {
  shown = $state(false);
  step = $state<'hello' | 'bring' | 'work'>('hello');
  /** What was found; null: still looked for, or (`failed`) it couldn't be. */
  setups = $state.raw<OtherSetup[] | null>(null);
  games = $state.raw<Candidate[] | null>(null);
  known = $state.raw<string[]>([]);
  /** Some of the games on this PC are in Stroma already. */
  added = $state(false);
  failed = $state(false);
  /** Something picked is being got ready: a second click does nothing. */
  busy = $state(false);
  bringing = $state.raw<Bringing | null>(null);
  #host: WelcomeHost;

  constructor(host: WelcomeHost) {
    this.#host = host;
  }

  open() {
    this.shown = true;
    this.step = 'hello';
    this.bringing = null;
    this.busy = false;
    void this.look();
  }

  close() {
    this.shown = false;
  }

  async look() {
    this.setups = this.games = null;
    this.failed = false;
    const [setups, games, known] = await Promise.all([
      this.#host.setups(),
      this.#host.candidates(),
      this.#host.known(),
    ]);
    this.known = known ?? [];
    this.setups = (setups ?? []).filter((s) => s.appId !== null && s.mods > 0);
    this.games = games?.filter((g) => g.supported && !g.managed) ?? null;
    this.added = !!games?.some((g) => g.managed);
    this.failed = !games;
  }

  async add(game: Candidate) {
    if (this.busy) return;
    this.busy = true;
    const added = await this.#host.add(game);
    this.busy = false;
    if (added) this.close();
  }

  /** Bring My Mods Over: what would come along. Again after room was made: the profiles picked stay picked. */
  async show(setup: OtherSetup) {
    if (this.busy) return;
    this.busy = true;
    const found = await this.#host.plan(setup);
    this.busy = false;
    if (!found || !this.shown) return;
    const left = this.bringing?.setup === setup ? this.bringing : null;
    const names = found.plan.profiles.map((p) => p.name);
    this.bringing = { setup, ...found, picked: new Set(names.filter((name) => left?.picked.has(name) ?? true)) };
    this.step = 'bring';
  }

  toggle(profile: string) {
    const { bringing } = this;
    if (!bringing) return;
    const picked = new Set(bringing.picked);
    if (!picked.delete(profile)) picked.add(profile);
    this.bringing = { ...bringing, picked };
  }

  /** There isn't enough room where the mods would go. */
  get full(): boolean {
    const plan = this.bringing?.plan;
    return !!plan && plan.free !== null && plan.bytes > plan.free;
  }

  /** Not enough room to copy them, but enough to move them. */
  get movesInstead(): boolean {
    const plan = this.bringing?.plan;
    return this.full && !!plan && canMove(plan);
  }

  /** Closes the card, and asks there whether to move them. */
  move() {
    const setup = this.bringing?.setup;
    this.close();
    if (setup) this.#host.moveInstead(setup);
  }

  back() {
    this.step = 'hello';
    this.bringing = null;
    void this.look(); // (its game may have been added)
  }

  async copy() {
    const { bringing } = this;
    if (!bringing || this.step !== 'bring' || this.full) return;
    this.step = 'work';
    const { setup, game, picked } = bringing;
    const done = await this.#host.bring(setup, game, [...picked]);
    if (!this.shown || this.bringing !== bringing) return; // (it went on in its notification)
    if (!done?.stopped) return this.close();
    // (stopped: what is left to copy)
    this.step = 'hello';
    await this.show(setup);
  }

  cancel() {
    if (this.bringing) this.#host.cancel(importTask(this.bringing.game));
  }
}
