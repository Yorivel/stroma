/**
 * Get Started (GetStarted.svelte): the three steps to a first modded game, shown after the first start's welcome and from
 * the Help menu. A step is ticked by what is there (a game, a mod, a launch whose mods came in), never by its button.
 */
import { launchProblem } from '#lib/home.ts';
import type { Game, Tab } from '#lib/types.ts';
import type { OtherSetup } from './othermanagers';

export const GET_STARTED: Tab = { id: 'get-started', label: 'Get Started', logo: true };

export interface StepAction {
  label: string;
  run: () => void;
  enabled: boolean;
}

export interface Step {
  id: 'game' | 'mod' | 'play';
  title: string;
  text: string;
  done: boolean;
  /** Its buttons, the main one first. */
  actions: StepAction[];
  /** Where the guide says more. */
  learn: string;
}

interface GetStartedHost {
  /** The game shown, null before one is added. */
  readonly game: Game | null;
  /** How many mods it has. */
  readonly mods: number;
  readonly running: string[];
  /** A game ran with its mods. */
  readonly launched: boolean;
  /** The setups other mod managers have; null when they couldn't be read. */
  setups(): Promise<OtherSetup[] | null>;
  addGame(): void;
  browse(): void;
  installFile(): void;
  importMods(game: Game): void;
  launch(): void;
}

export class GetStarted {
  #host: GetStartedHost;
  /** Whose setups were read, and what other managers have for it. */
  #found = $state.raw<{ game: string; managers: string[] } | null>(null);
  /** The game Start Fresh was pressed for. */
  #fresh = $state<string | null>(null);
  /** The step opened by hand, for as long as as many are done. */
  #picked = $state<{ id: Step['id']; done: number } | null>(null);

  constructor(host: GetStartedHost) {
    this.#host = host;
  }

  /** Looks for another manager's mods of the game shown (once a game, while it has none here). */
  async look(): Promise<void> {
    const { game, mods } = this.#host;
    if (!game || mods || this.#found?.game === game.id) return;
    const setups = (await this.#host.setups()) ?? [];
    if (this.#host.game?.id !== game.id) return;
    const managers = setups.filter((s) => s.appId === game.appId && s.mods).map((s) => s.manager);
    this.#found = { game: game.id, managers: [...new Set(managers)] };
  }

  get steps(): Step[] {
    const host = this.#host;
    const { game } = host;
    const looked = !!game && this.#found?.game === game.id;
    const managers = looked && this.#fresh !== game.id ? this.#found!.managers : [];
    const problem = game && launchProblem(game, host.running);
    return [
      {
        id: 'game',
        title: 'Add your game',
        text: 'Stroma finds the ones you have on Steam.',
        done: !!game,
        actions: [{ label: 'Add a Game...', run: host.addGame, enabled: true }],
        learn: 'start/quick-setup.md#id-3.-add-your-game',
      },
      managers.length && !host.mods
        ? {
            id: 'mod',
            title: 'Bring your mods',
            text: `${managers.join(' and ')} ${managers.length > 1 ? 'have' : 'has'} mods for ${game!.name}. Stroma copies them; the originals stay.`,
            done: false,
            actions: [
              { label: 'Import...', run: () => host.importMods(game!), enabled: true },
              { label: 'Start Fresh', run: () => (this.#fresh = game!.id), enabled: true },
            ],
            learn: 'start/coming-from.md',
          }
        : {
            id: 'mod',
            title: 'Get your first mod',
            text:
              game?.nexusDomain === null
                ? 'Pick a file you downloaded. Stroma puts its files in the right place.'
                : 'Pick one you like. Stroma puts its files in the right place.',
            done: host.mods > 0,
            actions: [
              // (not before it is known whether this step is an import)
              ...(game?.nexusDomain === null
                ? []
                : [{ label: 'Browse Nexus Mods', run: host.browse, enabled: looked || host.mods > 0 }]),
              { label: 'Install Mod from File...', run: host.installFile, enabled: !!game },
            ],
            learn: 'mods/install.md',
          },
      {
        id: 'play',
        title: 'Play',
        text: problem ? `${problem}${/[.!]$/.test(problem) ? '' : '.'}` : 'Your mods load with the game.',
        done: host.launched,
        actions: [{ label: 'Launch Profile', run: host.launch, enabled: !!game && !problem }],
        learn: 'play/launch.md',
      },
    ];
  }

  get done(): number {
    return this.steps.filter((s) => s.done).length;
  }

  /** The step that is open: the one picked, else the first still to do. */
  get open(): Step['id'] {
    const picked = this.#picked;
    if (picked?.done === this.done) return picked.id;
    return this.steps.find((s) => !s.done)?.id ?? 'play';
  }
  set open(id: Step['id']) {
    this.#picked = { id, done: this.done };
  }
}
