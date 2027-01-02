/*
 * ReShade (#80; core: commands/reshade.rs): it is a mod of the game's that Stroma installs and keeps up to date. Its page has a
 * tab of its own (components/ReShadeTab.svelte) with the profile's presets and what they still need. What is new of it shows
 * where the mods' updates do, and is told once.
 */
import { invoke } from '@tauri-apps/api/core';
import { nameLines, nameProblem, plural } from '#lib/format.ts';
import { load, READING, type Loaded } from '#lib/loaded.ts';
import { log } from '#lib/log.ts';
import type { Question, Reply } from '#lib/questions.svelte.ts';
import type {
  Entry,
  Game,
  GameView,
  PickItem,
  ReShadeBuild,
  ReShadeCollection,
  ReShadePreset,
  ReShadeView,
} from '#lib/types.ts';
import { targetOf, type Target, type Workbench } from './context';
import type { ListLock } from './listlock.ts';
import type { Operations } from './operations.svelte.ts';

export interface ReShadeHost extends Workbench {
  /** Calls the core, a failure being the caller's to tell. */
  core<T>(command: string, args?: Record<string, unknown>): Promise<T>;
  question(question: Question): Promise<Reply>;
  readonly lock: Pick<ListLock, 'mayChange' | 'mayChangeFiles'>;
  readonly operations: Pick<Operations, 'run' | 'runs'>;
  readonly games: Game[];
  /** The open game runs. */
  readonly running: boolean;
  /** Any game runs, or is being started. */
  readonly playing: boolean;
  /** Settings' Mods: Check for Updates. */
  readonly looks: boolean;
  takeView(view: GameView): Promise<void>;
  /** Opens its page at its tab, in the profile's list. */
  show(target: Target): Promise<void>;
}

/** Effects to get (core: `Wanted`). */
type Wanted = 'usual' | { collections: string[] } | { effects: string[] };
interface Got {
  putIn: string[];
  failed: [string, string][];
  unknown: string[];
}
interface Several {
  done: string[];
  failed: [string, string][];
}

/** How often it is looked for: reshade.me itself is asked once a day at most. */
const LOOK = 3_600_000;
const FIRST = 25_000;

const KEYS: Record<number, string> = {
  19: 'Pause',
  33: 'Page Up',
  34: 'Page Down',
  35: 'End',
  36: 'Home',
  45: 'Insert',
  46: 'Delete',
  145: 'Scroll Lock',
};
/** The key that opens it in the game, in words; null: one without a name here. */
export function keyInWords([code, ...held]: number[]): string | null {
  const plain = (code >= 48 && code <= 57) || (code >= 65 && code <= 90);
  const key =
    KEYS[code] ?? (code >= 112 && code <= 135 ? `F${code - 111}` : plain ? String.fromCharCode(code) : undefined);
  return key ? [...['Ctrl', 'Shift', 'Alt'].filter((_, i) => held[i]), key].join('+') : null;
}

/** Whether version `a` is older than `b`. */
export function isOlder(a: string, b: string): boolean {
  const [x, y] = [a, b].map((v) => v.split('.').map((part) => Number.parseInt(part) || 0));
  for (let i = 0; i < 3; i++) if ((x[i] ?? 0) !== (y[i] ?? 0)) return (x[i] ?? 0) < (y[i] ?? 0);
  return false;
}

/** All effects that `presets` need and the game doesn't have, each once. */
export const missingOf = (presets: ReShadePreset[]): string[] => [
  ...new Map(presets.flatMap((p) => p.missing.map((effect) => [effect.toLowerCase(), effect]))).values(),
];

/** What is wrong with a ReShade in the game's own folder. */
export const inGameInWords = ({ path, instead }: NonNullable<ReShadeView['inGame']>): string =>
  `The game's own folder has a ReShade too, put there without Stroma: ${path}. ${
    instead ? "The game loads that one, and the mod's isn't used." : 'Both run at once.'
  }`;

/** What is asked before it is installed. */
export function installQuestion(game: string, view: ReShadeView): Question {
  const key = keyInWords(view.key);
  const detail = [
    `ReShade puts effects over the game's picture. It comes from reshade.me and becomes a mod in your list, which Stroma updates with a click.${key ? ` In the game, ${key} opens it.` : ''}`,
    view.antiCheat &&
      `${view.antiCheat[0].toUpperCase()}${view.antiCheat.slice(1)} protects this game online and may ban you for ReShade. The one with add-ons is the greater risk.`,
    view.others.length &&
      `${view.others.map((name) => `'${name}'`).join(', ')} ${view.others.length > 1 ? 'have a ReShade' : 'has a ReShade'} too. Turn ${view.others.length > 1 ? 'them' : 'it'} off, or two may run at once.`,
    view.inGame && `${inGameInWords(view.inGame)} Check Game Files lets you take it out.`,
    view.needsAddon && 'Mods you have on bring add-ons for ReShade, which only the one with add-ons loads.',
  ];
  return {
    kind: view.antiCheat ? 'warning' : 'info',
    message: `Install ReShade ${view.newest} for ${game}?`,
    detail: detail.filter(Boolean).join('\n\n'),
    buttons: ['&Install', 'Install with &Add-Ons'],
    default: view.needsAddon && !view.antiCheat ? 1 : 0,
    cancel: true,
    checkbox: "Hide ReShade's banner at the game's start",
  };
}

export class ReShade {
  /** What the tab shows. */
  view = $state.raw<Loaded<ReShadeView>>(READING);
  /** The newest version, once it was asked for. */
  newest = $state<string | null>(null);
  /** The version the user was told of (State.toml). */
  told = $state<string | undefined>(undefined);
  /** The preset (its path) that was added, renamed or picked last: the tab selects it. */
  landed = $state.raw<string | null>(null);
  /** The effects that none of the collections has, as far as they were looked for (lower case). */
  nowhere = $state.raw<ReadonlySet<string>>(new Set());
  #host: ReShadeHost;
  /** What {@link view} is of. */
  #of = '';
  #asked = 0;
  #ready = false;

  constructor(host: ReShadeHost) {
    this.#host = host;
  }

  // --- What is there

  /** Reads how it stands in the open profile; `again`: reshade.me is asked now. */
  async read(again = false): Promise<void> {
    const target = targetOf(this.#host.current);
    if (!target) return;
    const asked = ++this.#asked;
    const of = `${target.game}|${target.profile}`;
    // (the same one's stays until the answer)
    if (of !== this.#of || this.view.state === 'failed') this.view = READING;
    this.#of = of;
    const view = await load(
      'ReShade',
      () => this.#host.core<ReShadeView>('reshade_view', { ...target, again }),
      () => void this.read(),
    );
    if (asked !== this.#asked) return;
    this.view = view;
    if (view.state === 'there' && view.value.newest) this.newest = view.value.newest;
  }

  /** The newer version there is for the mod, unless its updates are ignored. */
  newerFor(mod: Entry): string | undefined {
    const { newest } = this;
    const waits = mod.reshade && mod.updates !== 'ignore' && newest && mod.version && isOlder(mod.version, newest);
    return waits ? newest : undefined;
  }

  // --- Installing and updating

  /** Install ReShade...: into the open profile; where it is there already, its page. */
  async install(): Promise<void> {
    const host = this.#host;
    const target = targetOf(host.current);
    const name = host.current?.game.name;
    if (!target || !name) return;
    if (host.current!.entries.some((e) => e.reshade)) return host.show(target);
    if (host.running) return host.notify('info', `${name} is running. ReShade can be installed once it is closed.`);
    if (!host.lock.mayChange(target)) return;
    const view = await host.call<ReShadeView>('reshade_view', { ...target, again: false });
    if (!view) return;
    if (view.problem || !view.newest) {
      const why = view.problem ?? view.failed ?? 'reshade.me gave no answer.';
      return host.notify('warning', `ReShade can't be installed for ${name}. ${why.replace(/\.?$/, '.')}`);
    }
    const { chosen, checked } = await host.question(installQuestion(name, view));
    if (chosen !== null) await this.#install(target, name, chosen ? 'addon' : 'standard', checked);
  }

  async #install(target: Target, game: string, build: ReShadeBuild, hideBanner: boolean): Promise<void> {
    const host = this.#host;
    const id = `reshade:${target.game}`;
    if (host.operations.runs(id)) return;
    const view = await host.operations.run(
      {
        id,
        title: `Installing ReShade for ${game}`,
        failed: `Couldn't install ReShade for ${game}`,
        again: () => void this.#install(target, game, build, hideBanner),
      },
      async (tell) => {
        const made = await host.core<GameView>('install_reshade', { ...target, build, hideBanner, above: null });
        await host.takeView(made);
        tell('Effects');
        // (ReShade is in: what goes wrong from here on is the effects' alone)
        await this.#firstEffects(target).catch((e) =>
          host.notify('error', `ReShade is installed for ${game}, but without its effects: ${String(e)}`, '', {
            label: 'Retry',
            run: () => void this.#effectsAgain(target, game),
          }),
        );
        return made;
      },
    );
    if (!view) return;
    await host.show(target);
    await this.read();
  }

  /** What the setup would bring, and what the presets of the mods need: both are there when the game starts. */
  async #firstEffects(target: Target): Promise<void> {
    await this.#get(target, 'usual');
    const { presets } = await this.#host.core<ReShadeView>('reshade_view', { ...target, again: false });
    const missing = missingOf(presets);
    if (missing.length) await this.#get(target, { effects: missing });
  }
  async #effectsAgain(target: Target, game: string): Promise<void> {
    const again = () => void this.#effectsAgain(target, game);
    const id = `reshade:${target.game}`;
    if (this.#host.operations.runs(id)) return;
    await this.#host.operations.run(
      { id, title: `Getting effects for ${game}`, failed: `Couldn't get ReShade's effects for ${game}`, again },
      () => this.#firstEffects(target),
    );
    await this.read();
  }

  /** Update to the newest; `build`: the other one from now on. The mod is the open profile's unless given. */
  async update(target = targetOf(this.#host.current), build?: ReShadeBuild): Promise<void> {
    const host = this.#host;
    const game = host.games.find((g) => g.id === target?.game);
    if (!target || !game) return;
    const mod = targetOf(host.current)?.game === target.game && host.current?.entries.find((e) => e.reshade);
    if (mod && !(await host.lock.mayChangeFiles(target, [mod.name]))) return;
    const id = `reshade:${target.game}`;
    if (host.operations.runs(id)) return;
    const what = build ? "Changing ReShade's build" : 'Updating ReShade';
    const view = await host.operations.run(
      {
        id,
        title: `${what} for ${game.name}`,
        failed: `Couldn't ${build ? "change ReShade's build" : 'update ReShade'} for ${game.name}`,
        again: () => void this.update(target, build),
      },
      () => host.core<GameView>('update_reshade', { ...target, build: build ?? null }),
    );
    if (view) await host.takeView(view);
    await this.read();
  }

  /** The switch for add-ons; asks first where the game's anti-cheat may ban for them. */
  async setBuild(build: ReShadeBuild): Promise<void> {
    const { view } = this;
    const target = targetOf(this.#host.current);
    const risk = view.state === 'there' && view.value.antiCheat;
    if (build === 'addon' && risk) {
      const { chosen } = await this.#host.question({
        kind: 'warning',
        message: 'Use the ReShade that loads add-ons?',
        detail: `${risk[0].toUpperCase()}${risk.slice(1)} protects this game online and may ban you for it.`,
        buttons: ['&Use Add-Ons'],
        default: null,
        cancel: true,
        checkbox: null,
      });
      if (chosen !== 0) return;
    }
    await this.update(target, build);
  }

  async hideBanner(hide: boolean): Promise<void> {
    const host = this.#host;
    const target = targetOf(host.current);
    const mod = host.current?.entries.find((e) => e.reshade);
    if (!target || !mod || !(await host.lock.mayChangeFiles(target, [mod.name]))) return;
    const view = await host.call<GameView>('hide_reshade_banner', { ...target, hide });
    if (view) await host.takeView(view);
    await this.read();
  }

  // --- Presets

  /** ReShade uses it from the next start on. */
  async use(preset: ReShadePreset): Promise<void> {
    if (!preset.used) await this.#preset(preset, 'use');
  }

  /** The one its mod has now, in place of the profile's. */
  async takeNewer(preset: ReShadePreset): Promise<void> {
    const { chosen } = await this.#host.question({
      kind: 'info',
      message: `Replace '${preset.name}' with the newer one of '${preset.from}'?`,
      detail: 'What you changed in it in the game is lost. The one you have goes to the Recycle Bin.',
      buttons: ['&Replace'],
      default: 0,
      cancel: true,
      checkbox: null,
    });
    if (chosen === 0) await this.#preset(preset, 'take-newer');
  }

  rename = (preset: ReShadePreset, name: string) => this.#preset(preset, { rename: name });
  reveal = (preset: ReShadePreset) => this.#preset(preset, 'reveal');

  async #preset(preset: ReShadePreset, action: string | { rename: string }): Promise<void> {
    const target = targetOf(this.#host.current);
    if (!target) return;
    const path = await this.#host.call<string>('reshade_preset', { ...target, path: preset.path, action });
    if (path === null || action === 'reveal') return;
    await this.read();
    this.landed = path;
  }

  /** Deletes presets of the profile's own, after a question. */
  async delete(presets: ReShadePreset[]): Promise<void> {
    const target = targetOf(this.#host.current);
    const own = presets.filter((p) => p.own);
    if (!target || !own.length) return;
    const several = own.length > 1;
    const names = own.map((p) => p.name);
    const { chosen } = await this.#host.question({
      kind: 'info',
      message: `Delete ${several ? `these ${own.length} presets` : `'${names[0]}'`}?`,
      detail: several
        ? `${nameLines(names, 'preset')}\n\nYou can restore them from the Recycle Bin.`
        : 'You can restore it from the Recycle Bin.',
      buttons: ['&Move to Recycle Bin'],
      default: 0,
      cancel: true,
      checkbox: null,
    });
    if (chosen !== 0) return;
    await this.#host.call('delete_reshade_presets', { ...target, paths: own.map((p) => p.path) });
    await this.read(); // (some may be gone before the one that couldn't)
  }

  /** Copies presets from the PC into the profile: those dropped on the list, or picked now. */
  async add(paths?: string[]): Promise<void> {
    const target = targetOf(this.#host.current);
    if (!target) return;
    const files = paths ?? (await this.#host.call<string[]>('pick_reshade_presets')) ?? [];
    if (!files.length) return;
    const came = await this.#host.call<Several>('add_reshade_presets', { ...target, paths: files });
    if (!came) return;
    const [first, ...more] = came.failed;
    if (first) {
      const rest = more.length ? `, and ${plural(more.length, 'more file')}` : '';
      const name = first[0].split('\\').at(-1);
      this.#host.notify('error', `Couldn't add '${name}'${rest}: ${first[1].replace(/\.?$/, '.')}`);
    }
    await this.read();
    this.landed = came.done.at(-1) ?? this.landed;
  }

  /** What is wrong with a preset's new name, or null. */
  nameWrong(preset: ReShadePreset, name: string) {
    const { view } = this;
    const all = view.state === 'there' ? view.value.presets : [];
    return nameProblem(
      'preset',
      name,
      all.filter((p) => p.own && p.path !== preset.path).map((p) => p.name),
    );
  }

  // --- Effects

  /** Gets what the open profile's `presets` need and the game doesn't have. */
  async getMissing(presets: ReShadePreset[]): Promise<void> {
    await this.#getShown({ effects: missingOf(presets) });
  }

  /** Get Effects...: a list of the collections ReShade's own setup offers; each pick gets one. */
  async pickEffects(): Promise<void> {
    const host = this.#host;
    const target = targetOf(host.current);
    if (!target) return;
    const all = await host.call<ReShadeCollection[]>('reshade_collections', { ...target });
    if (!all) return;
    const item = ({ name, about, isIn }: ReShadeCollection): PickItem => ({
      id: name,
      label: name,
      description: about,
      checked: isIn,
      ariaLabel: `${name}, ${about}${isIn ? ', installed' : ''}`,
    });
    host.ask({
      title: 'Get Effects for ReShade',
      placeholder: 'Select a collection of effects to download',
      matchOnDescription: true,
      items: all.map(item),
      onpick: ({ id }) => void this.#getShown({ collections: [id] }, target),
    });
  }

  async #getShown(wanted: Wanted, target = targetOf(this.#host.current)): Promise<void> {
    const host = this.#host;
    const mod = host.current?.entries.find((e) => e.reshade);
    if (!target || (mod && !(await host.lock.mayChangeFiles(target, [mod.name])))) return;
    const id = `reshade-effects:${target.game}`;
    if (host.operations.runs(id)) return;
    await host.operations.run(
      {
        id,
        title: 'Getting effects for ReShade',
        failed: "Couldn't get the effects",
        again: () => void this.#getShown(wanted, target),
      },
      () => this.#get(target, wanted),
    );
    await this.read();
  }

  async #get(target: Target, wanted: Wanted): Promise<Got> {
    const host = this.#host;
    const got = await host.core<Got>('get_reshade_effects', { ...target, wanted });
    const [first, ...more] = got.failed;
    if (first) {
      const rest = more.length ? `, and ${plural(more.length, 'other collection')}` : '';
      host.notify('error', `Couldn't get ${first[0]}${rest}: ${first[1].replace(/\.?$/, '.')}`);
    }
    this.nowhere = new Set([...this.nowhere, ...got.unknown.map((effect) => effect.toLowerCase())]);
    if (got.unknown.length)
      host.notify(
        'warning',
        `${plural(got.unknown.length, 'effect')} ${got.unknown.length === 1 ? 'is' : 'are'} in none of the collections ReShade offers: ${got.unknown.join(', ')}.`,
        "Look on the preset's page for where they come from.",
      );
    return got;
  }

  // --- A newer version

  /** Looks for a newer version from now on; the answer ends it. */
  start(): () => void {
    const first = setTimeout(() => {
      this.#ready = true;
      void this.look();
    }, FIRST);
    const again = setInterval(() => void this.look(), LOOK);
    return () => {
      clearTimeout(first);
      clearInterval(again);
      this.#ready = false;
    };
  }

  /** Finds out the newest version, if a game has ReShade, and tells it once. Nothing is asked or told during a game. `byHand`:
   *  the user asks (Check for Mod Updates), so reshade.me is asked now and it is told again. */
  async look(byHand = false): Promise<void> {
    const host = this.#host;
    if (host.playing || !host.games.length || !(byHand || (this.#ready && host.looks))) return;
    try {
      const games = host.games.map((g) => g.id);
      const old = await invoke<{ newest: string; games: string[] } | null>('outdated_reshades', {
        games,
        again: byHand,
      });
      if (!old) return;
      this.newest = old.newest;
      const which = host.games.filter((g) => old.games.includes(g.id));
      if (!which.length || (this.told === old.newest && !byHand) || host.playing) return;
      this.told = old.newest;
      const all = async () => {
        for (const game of which) await this.update({ game: game.id, profile: game.profile });
      };
      const where = which.length === 1 ? which[0].name : plural(which.length, 'game');
      host.notify('info', `ReShade ${old.newest} is out. You have an older one in ${where}.`, '', {
        label: 'Update',
        run: () => void all(),
      });
    } catch (e) {
      if (byHand) host.notify('warning', `Couldn't look for a newer ReShade: ${e}`);
      else log.warn(`a newer ReShade: ${e}`); // (asked again in an hour)
    }
  }
}
