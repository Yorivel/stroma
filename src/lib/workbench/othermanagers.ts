/*
 * Import from Another Mod Manager... (core: other_managers.rs): Mod Organizer 2's instances and Vortex's games found on
 * this PC, or an instance's folder picked; then its profiles, as a card to tick them on that says what is copied and how
 * much; then the copy, as any long work, and a report of it (importreport.ts). A game Stroma doesn't have yet is added first. The other manager's own files
 * are only read, unless its mods are moved (#132: other_managers/moving.rs): then each mod leaves it as soon as it is in,
 * the work can be paused and goes on after a restart, and Move Back undoes it. Tried out, both have the same files until the
 * user ends that (moving/trial.rs): a sign in the status bar and the report say so. (VS Code's nearest: importing a profile, File > Preferences > Profiles.)
 */
import { picks, type PickWay } from '#lib/picks.svelte.ts';
import { invoke } from '@tauri-apps/api/core';
import { bytes, plural } from '#lib/format.ts';
import { confirm } from '#lib/tauri.ts';
import {
  inShort,
  profilesOf,
  TRIAL_ENDS,
  type Imported,
  type MovedSetup,
  type SetupRef,
  type TrialEnd,
} from '#lib/importreport.ts';
import type { Game, GameView, NoticeAction, PickItem } from '#lib/types.ts';
import type { Workbench } from './context';
import { bytesTold, modsTold, type Operations, type Tell } from './operations.svelte';

/** A setup found (core: commands::OtherSetup). */
export interface OtherSetup {
  at: SetupRef;
  manager: string;
  name: string;
  game: string;
  appId: number | null;
  mods: number;
  profiles: number;
}

/** What an import would do (core: commands::ImportPlan). */
export interface ImportPlan {
  profiles: { name: string; enabled: number; main: boolean }[];
  mods: number;
  bytes: number;
  already: number;
  free: number | null;
  dir: string;
  /** Why the mods can only be copied; null: they can be moved too. */
  onlyCopy: string | null;
  /** What moving them needs meanwhile, and the mod it is for (between two drives). */
  moveBytes: number;
  moveLargest: string | null;
  /** A move of it isn't over yet. */
  isMoving: boolean;
  /** Why they can't be tried out; null: they can. */
  noTrial: string | null;
  /** They are being tried out. */
  isTrying: boolean;
}

/** How the mods come in (core: commands::Way). */
export type Way = 'copy' | 'move' | 'try';

/** What ending a trial did (core: moving::Ended). */
export interface TrialEnded {
  /** The mods that left Stroma. */
  mods: string[];
  /** Those that stay, or that couldn't be dealt with, and why. */
  left: [string, string][];
  /** It isn't over yet. */
  open: boolean;
  /** Why it was stopped, when it wasn't the user. */
  because: string | null;
}

/** What Move Back did (core: moving::Back). */
export interface MovedBack {
  mods: string[];
  /** Those that are still in Stroma, or not back whole, and why. */
  left: [string, string][];
  /** Those that were deleted in Stroma since. */
  gone: string[];
  stopped: boolean;
  /** Why, when it wasn't the user. */
  because: string | null;
  /** The folders with the lists of profiles that aren't in the other manager any more. */
  lists: string[];
}

export interface OtherManagersHost extends Workbench {
  /** The games Stroma has. */
  readonly games: Game[];
  readonly operations: Operations;
  /** Adds the game; null: it wasn't. */
  addGame(appId: number): Promise<Game | null>;
  /** The games, and the open one's profiles and mods, read again. */
  refresh(): Promise<void>;
  openProfile(game: string, profile: string): void;
  setMainProfile(game: string, profile: string): Promise<void>;
  /** An import into the game is done: its report is there, and its tools may be new. */
  imported(game: Game, report: Imported): void;
  showReport(game: string): void;
  /** The game's report may say something else now. */
  reportChanged(game: string): Promise<void>;
  /** Compares the mods that came in with their archives, in the background. */
  compareArchives(game: Game): Promise<void>;
}

/** A setup in a few words: "Mod Organizer 2 · Night City". */
export const whose = (s: OtherSetup) => (s.name === s.manager ? s.manager : `${s.manager} · ${s.name}`);
/** What of the mods in `stay` is in two places, for a message that says something else first. */
const alsoThere = (stay: [string, string][]) =>
  stay.length
    ? `${stay[0][0]}: ${stay[0][1].replace(/\.+$/, '')}.${stay.length > 1 ? ` The Output has ${stay.length - 1} more.` : ''}`
    : '';
/** The running work of an import into `game`. */
export const importTask = (game: { id: string }) => `import-setup:${game.id}`;
const backTask = (game: { id: string }) => `move-back:${game.id}`;
const trialTask = (game: { id: string }) => `end-trial:${game.id}`;

/** Whether its mods can be moved into the game, as far as room goes too. */
export const canMove = (plan: ImportPlan) =>
  !plan.onlyCopy && plan.mods > 0 && (plan.free === null || plan.moveBytes <= plan.free);

/** Copy, Move and Try Out, what each means and needs; one that isn't possible says why. */
export function waysOf(plan: ImportPlan, manager: string): PickWay[] {
  const { free, onlyCopy, moveBytes, moveLargest, noTrial } = plan;
  const lacks = (needs: number) => free !== null && needs > free;
  const has = `there are ${bytes(free ?? 0)} free on that drive`;
  const forOne = moveLargest ? `, for '${moveLargest}'` : '';
  const moveNeeds = moveLargest
    ? `${bytes(moveBytes)} free meanwhile`
    : moveBytes < 1 << 20
      ? 'no room'
      : bytes(moveBytes);
  return [
    {
      id: 'copy',
      label: 'Copy',
      description: lacks(plan.bytes)
        ? `Not enough room: it needs ${bytes(plan.bytes)}, and ${has}`
        : `${manager} stays as it is. Needs ${bytes(plan.bytes)}`,
      disabled: lacks(plan.bytes),
    },
    {
      id: 'move',
      label: 'Move',
      description: onlyCopy
        ? `Not possible: ${onlyCopy}`
        : lacks(moveBytes)
          ? `Not enough room: it needs ${bytes(moveBytes)}${forOne}, and ${has}`
          : `The mods leave ${manager}, which can't use them any more. Needs ${moveNeeds}. You can move them back later`,
      disabled: !canMove(plan),
    },
    {
      id: 'try',
      label: 'Try Out',
      description: noTrial
        ? `Not possible: ${noTrial}`
        : lacks(moveBytes)
          ? `Not enough room: it needs ${bytes(moveBytes)}, and ${has}`
          : `For a while only: ${manager} and Stroma share the mods' files, so a program that changes one changes it in both. Needs ${moveBytes < 1 << 20 ? 'almost no room' : bytes(moveBytes)}`,
      disabled: !!noTrial || lacks(moveBytes),
    },
  ];
}

export class OtherManagers {
  #host: OtherManagersHost;

  constructor(host: OtherManagersHost) {
    this.#host = host;
  }

  /** The setups found, and Choose Folder...; `of`: only those of that game's. */
  async start(of?: Game): Promise<void> {
    const host = this.#host;
    const all = await host.call<OtherSetup[]>('other_setups');
    if (!all) return;
    const found = of ? all.filter((s) => s.appId === of.appId) : all;
    const items: PickItem[] = found.map((s, i) => ({
      id: `${i}`,
      label: s.game,
      icon: 'package',
      description: [
        whose(s),
        plural(s.mods, 'mod'),
        plural(s.profiles, 'profile'),
        s.appId === null && 'Not installed through Steam',
      ]
        .filter(Boolean)
        .join(' · '),
      disabled: s.appId === null,
    }));
    items.push({
      id: 'folder',
      label: 'Choose Folder...',
      icon: 'folder-opened',
      description: 'Where Mod Organizer 2 or its instance is',
      separator: found.length ? '' : undefined,
    });
    host.ask({
      title: of ? `Import Mods into ${of.name}` : 'Import from Another Mod Manager',
      placeholder: found.length ? 'Pick the setup to bring in' : 'No setup of Mod Organizer 2 or Vortex found',
      items,
      matchOnDescription: true,
      onpick: (item) => void (item.id === 'folder' ? this.#pickFolder(of) : this.into(found[Number(item.id)])),
    });
  }

  async #pickFolder(of?: Game) {
    const host = this.#host;
    const setup = await host.call<OtherSetup | null>('pick_other_setup');
    if (!setup) return;
    if (setup.appId === null || (of && setup.appId !== of.appId)) {
      const why = of && setup.appId !== null ? `not for ${of.name}` : "and that game isn't installed through Steam";
      return host.notify('warning', `The setup in ${setup.at.dir} is for ${setup.game}, ${why}.`);
    }
    await this.into(setup);
  }

  /** The game it is for, added first when Stroma doesn't have it, and what an import into it would copy. */
  async plan(setup: OtherSetup): Promise<{ game: Game; plan: ImportPlan } | null> {
    const host = this.#host;
    const game = host.games.find((g) => g.appId === setup.appId) ?? (await host.addGame(setup.appId!));
    const plan = game && (await host.call<ImportPlan>('plan_import', { game: game.id, at: setup.at }));
    return plan ? { game, plan } : null;
  }

  /** Copy or move, and the profiles to bring in, all ticked. */
  async into(setup: OtherSetup) {
    const host = this.#host;
    const found = await this.plan(setup);
    if (!found) return;
    const { game, plan } = found;
    // (while they are tried out, what is new there comes the same way)
    const ways = plan.mods && !plan.isTrying ? waysOf(plan, setup.manager) : undefined;
    if (ways?.every((way) => way.disabled))
      return host.notify(
        'error',
        `${setup.manager}'s mods for ${game.name} take ${bytes(plan.bytes)}, and there are ${bytes(plan.free ?? 0)} free where they would go (${plan.dir}).`,
        'Move the game to a library on another drive in Storage, or free some room.',
      );
    const all = plan.mods ? `${plural(plan.mods, 'mod')} (${bytes(plan.bytes)})` : 'Every mod is in already';
    const already = plan.mods && plan.already ? `. ${plan.already} are in already` : '';
    // (one that was interrupted goes on, also when only the end of its last mod is missing)
    const goesOn = plan.isMoving && !plan.onlyCopy && (!plan.mods || canMove(plan));
    let way: Way = plan.isTrying
      ? 'try'
      : goesOn
        ? 'move'
        : ((ways?.find((w) => !w.disabled)?.id as Way | undefined) ?? 'copy');
    const picked = await picks.many({
      title: `Import Profiles into ${game.name}`,
      detail: `${plan.isMoving ? 'Moving them was interrupted, and goes on from there. ' : plan.isTrying ? 'You are trying these mods out. What is new comes the same way. ' : ''}From ${whose(setup)}: ${all}${already}.`,
      ways,
      way,
      onway: (id) => (way = id as Way),
      rows: plan.profiles.map((p) => ({
        id: p.name,
        label: p.name,
        icon: 'layers',
        aside: [p.main && 'In use', `${plural(p.enabled, 'mod')} on`].filter(Boolean).join(' · '),
        picked: true,
      })),
      accept: (n, way) =>
        way === 'move'
          ? plan.mods
            ? 'Move'
            : 'Finish'
          : way === 'try' && !plan.isTrying
            ? 'Try Out'
            : n
              ? `Import ${plural(n, 'Profile')}`
              : 'Import',
    });
    if (picked) await this.bring(setup, game, picked, undefined, way);
  }

  /** How a move runs, is paused, goes on and ends. */
  #moving(setup: OtherSetup, game: Game, profiles: string[]) {
    const host = this.#host;
    const id = importTask(game);
    return {
      id,
      title: `Moving ${game.name}'s mods from ${setup.manager}`,
      failed: `Not all of ${game.name}'s mods are moved yet`,
      kept: 'Nothing is lost: each mod is whole, here or there.',
      again: () => void this.bring(setup, game, profiles, undefined, 'move'),
      pause: () => void host.call('cancel_task', { id }),
      cancel: () => void (host.operations.runs(id) ? host.call('cancel_task', { id }) : this.#stopMoving(setup, game)),
    };
  }

  /** A move is stopped for good: what is over stays in Stroma. */
  async #stopMoving(setup: OtherSetup, game: Game) {
    const host = this.#host;
    const stay = await host.call<[string, string][]>('stop_move', { game: game.id, at: setup.at });
    const moved = (await host.call<MovedSetup[]>('moved_setups', { game: game.id }))?.find(
      (m) => m.at.dir === setup.at.dir,
    );
    await host.refresh();
    // (it is still open: paused again, to end it later)
    if (!stay) return this.showLeft();
    void host.reportChanged(game.id);
    if (!moved) return;
    const rest = moved.mods - moved.over;
    host.notify(
      stay.length ? 'warning' : 'info',
      `Stopped: ${plural(moved.over, 'mod')} of ${setup.manager} ${moved.over === 1 ? 'is' : 'are'} in ${game.name}${rest ? `, ${rest} ${rest === 1 ? 'is' : 'are'} still there` : ''}.`,
      [alsoThere(stay), 'Importing again brings the rest and your profiles.'].filter(Boolean).join(' '),
      [
        { label: 'Import Again...', run: () => void this.into(setup) },
        ...(moved.over ? [{ label: 'Move Back...', run: () => void this.moveBack(game, moved) }] : []),
      ],
    );
  }

  /** A way back is stopped for good: what isn't back stays in Stroma. */
  async #stopBack(game: Game, { at, manager }: MovedSetup) {
    const host = this.#host;
    const stay = await host.call<[string, string][]>('stop_move', { game: game.id, at });
    const all = await host.call<MovedSetup[]>('moved_setups', { game: game.id });
    await host.refresh();
    if (!stay) return this.showLeft();
    void host.reportChanged(game.id);
    const moved = all?.find((m) => m.at.dir === at.dir);
    if (!moved) return;
    host.notify(
      stay.length ? 'warning' : 'info',
      `Stopped: ${plural(moved.over, 'mod')} of ${manager} ${moved.over === 1 ? 'stays' : 'stay'} in ${game.name}.`,
      alsoThere(stay),
      moved.over ? [{ label: 'Move Back...', run: () => void this.moveBack(game, moved) }] : [],
    );
  }

  /** The moves that an earlier run of Stroma didn't finish: paused, with Resume and Cancel. */
  async showLeft() {
    const host = this.#host;
    for (const moved of (await host.call<MovedSetup[]>('moved_setups')) ?? []) {
      const game = host.games.find((g) => g.id === moved.game);
      if (!game || moved.state === 'trying') continue;
      const { over, mods, profiles } = moved;
      const setup = this.#setupOf(game, moved);
      if (moved.state === 'back') host.operations.left(this.#movingBack(game, moved), '', null);
      else
        host.operations.left(this.#moving(setup, game, profiles), `${over} of ${mods} mods`, mods ? over / mods : null);
    }
  }

  #setupOf(game: Game, { at, manager, name, mods, profiles }: MovedSetup): OtherSetup {
    return { at, manager, name, game: game.name, appId: game.appId, mods, profiles: profiles.length };
  }

  /** The ways to end a trial, from the status bar. */
  pickEnd(game: Game, moved: MovedSetup) {
    this.#host.ask({
      title: `Trying Out ${game.name}`,
      placeholder: `Its mods share their files with ${moved.manager}. How do you want to go on?`,
      items: [
        ...TRIAL_ENDS.map(({ how, label }) => ({
          id: how,
          label,
          description: {
            only: `${moved.manager}'s files of them are deleted`,
            both: 'Stroma gets files of its own',
            stop: `They leave Stroma, and ${moved.manager} keeps them`,
          }[how],
        })),
        { id: 'report', label: 'Show Import Report', separator: '' },
      ],
      onpick: (item) =>
        void (item.id === 'report' ? this.#host.showReport(game.id) : this.endTrial(game, moved, item.id as TrialEnd)),
    });
  }

  /** Ends the trial of `was` in the way the user chose, once they agreed. */
  async endTrial(game: Game, was: MovedSetup, how: TrialEnd): Promise<void> {
    const host = this.#host;
    const all = await host.call<MovedSetup[]>('moved_setups', { game: game.id });
    const moved = all?.find((m) => m.at.dir === was.at.dir && m.state === 'trying');
    if (!moved) return void (all && host.reportChanged(game.id)); // (it ended meanwhile)
    const { manager } = moved;
    if (how === 'only') {
      const agreed = await confirm(
        'Keep these mods only in Stroma?',
        `${manager}'s files of the mods you try out are deleted, so it can't use them any more. Stroma's stay, and nothing has to be copied. You can move the mods back later.

What you don't have in Stroma stays in ${manager}, and so does a mod that isn't the same in both any more.`,
        'Keep Only in Stroma',
      );
      if (agreed) await this.#end(game, moved, how);
      return;
    }
    if (how === 'both') {
      const needs = await host.call<{ shared: number; free: number | null }>('trial_needs', {
        game: game.id,
        at: moved.at,
      });
      if (!needs) return;
      const { shared, free } = needs;
      if (free !== null && shared > free)
        return host.notify(
          'error',
          `Files of its own would take ${bytes(shared)} for ${game.name}, and there are ${bytes(free)} free on that drive.`,
          'Free some room, or keep the mods only in Stroma, which needs none.',
        );
      const agreed = await confirm(
        'Keep these mods in both?',
        `Stroma gets files of its own, so what changes in one stays out of the other. Needs ${bytes(shared)}. ${manager} stays as it is.`,
        'Keep in Both',
      );
      if (agreed) await this.#end(game, moved, how);
      return;
    }
    const agreed = await confirm(
      `Stop trying Stroma out with ${game.name}?`,
      `The mods leave Stroma, with what you noted on them here. ${manager} keeps its files.

A mod that ${manager} doesn't have in full any more, or that you changed in Stroma, stays here with files of its own, and you are told. Your profiles here stay, without the mods that left.`,
      'Stop Trying',
    );
    if (agreed) await this.#end(game, moved, how);
  }

  async #end(game: Game, moved: MovedSetup, how: TrialEnd): Promise<void> {
    const host = this.#host;
    const { manager } = moved;
    const id = trialTask(game);
    const again = () => void this.#end(game, moved, how);
    const said = {
      only: [`Taking ${game.name}'s mods out of ${manager}`, `Not all of ${game.name}'s mods are only in Stroma yet`],
      both: [`Copying ${game.name}'s mods for Stroma`, `Not all of ${game.name}'s mods have files of their own`],
      stop: [`Taking ${game.name}'s mods out of Stroma`, `Not all of ${game.name}'s mods could be taken out`],
    }[how];
    const about = {
      id,
      title: said[0],
      failed: said[1],
      again,
      cancel: () => void host.call('cancel_task', { id }),
    };
    const done = await host.operations.run(about, async (tell: Tell) => {
      const progress = how === 'both' ? bytesTold(tell) : modsTold(tell);
      const done = await invoke<TrialEnded>('end_trial', { game: game.id, at: moved.at, how, progress });
      if (done.because) throw done.because;
      return done;
    });
    await host.refresh();
    await host.reportChanged(game.id);
    if (!done) return;
    const { mods, left, open } = done;
    const why = left.length ? `${left[0][0]}: ${left[0][1].replace(/\.+$/, '')}.` : '';
    const more = left.length > 1 ? `${why} The Output has the others.` : why;
    const stay = left.length ? `, ${left.length} ${left.length === 1 ? 'is' : 'are'} still here` : '';
    const over = {
      only: left.length
        ? `${game.name}'s mods are out of ${manager}, but not all of ${plural(left.length, 'mod')}.`
        : `${game.name}'s mods are only in Stroma now.`,
      both: `${game.name}'s mods in Stroma have files of their own now.`,
      stop: `${plural(mods.length, 'mod')} left Stroma${stay}. ${manager} keeps its files.`,
    }[how];
    host.notify(
      left.length ? 'warning' : 'info',
      open ? `${said[1]}. The rest is still being tried out.` : over,
      more,
      open ? [{ label: 'Go On', run: again }] : [],
    );
  }

  #movingBack(game: Game, moved: MovedSetup) {
    const host = this.#host;
    const id = backTask(game);
    return {
      id,
      title: `Moving ${game.name}'s mods back to ${moved.manager}`,
      failed: `Not all of ${game.name}'s mods are back in ${moved.manager}`,
      kept: 'Nothing is lost: each mod is whole, here or there.',
      again: () => void this.#back(game, moved),
      pause: () => void host.call('cancel_task', { id }),
      cancel: () => void (host.operations.runs(id) ? host.call('cancel_task', { id }) : this.#stopBack(game, moved)),
    };
  }

  /** Move Back...: the mods of `moved` leave the game, and go back to where they were. */
  async moveBack(game: Game, moved: MovedSetup) {
    const { manager, at } = moved;
    // (begun already: nothing new to agree to)
    if (moved.state === 'back') return this.#back(game, moved);
    const agreed = await confirm(
      `Move ${game.name}'s mods back to ${manager}?`,
      `They leave Stroma and go back to ${at.dir} as they are now, with what you changed in them, and get their places in ${manager}'s lists again.

If Stroma can't tell where a file you added belongs there, that mod stays here, and you are told. Your profiles here stay, without the mods that left.`,
      'Move Back',
    );
    if (agreed) await this.#back(game, moved);
  }

  async #back(game: Game, moved: MovedSetup) {
    const host = this.#host;
    const about = this.#movingBack(game, moved);
    // (its Resume would take the mods out of there again)
    if (moved.state === 'moving') host.operations.replaced(importTask(game));
    const done = await host.operations.run(about, async (tell: Tell) => {
      const done = await invoke<MovedBack>('move_back', { game: game.id, at: moved.at, progress: bytesTold(tell) });
      if (done.because) throw done.because;
      return done.stopped && host.operations.find(about.id)?.paused ? null : done;
    });
    await host.refresh();
    if (done?.stopped) return this.#stopBack(game, moved);
    await host.reportChanged(game.id);
    if (!done) {
      // (it didn't even begin: the move is still the one to go on with)
      const all = moved.state === 'moving' ? await host.call<MovedSetup[]>('moved_setups', { game: game.id }) : null;
      if (all?.some((m) => m.at.dir === moved.at.dir && m.state === 'moving')) await this.showLeft();
      return;
    }
    const { mods, left, gone, lists } = done;
    const deleted = gone.length
      ? `${plural(gone.length, 'mod')} you deleted in Stroma ${gone.length === 1 ? "isn't" : "aren't"} there: ${gone.slice(0, 3).join(', ')}${gone.length > 3 ? '...' : ''}.`
      : '';
    const kept = lists.length
      ? `${lists.length === 1 ? 'A profile' : `${lists.length} profiles`} of ${moved.manager} had these mods and ${lists.length === 1 ? "isn't" : "aren't"} there any more, or ${lists.length === 1 ? 'has' : 'have'} another name: the order is kept in ${lists.join(', ')}.`
      : '';
    const why = left.length ? `${left[0][0]}: ${left[0][1].replace(/\.+$/, '')}.` : '';
    const back = `${plural(mods.length, 'mod')} ${mods.length === 1 ? 'is' : 'are'} back in ${moved.manager}`;
    host.notify(
      left.length || lists.length ? 'warning' : 'info',
      left.length ? `${back}, ${left.length} ${left.length === 1 ? 'is' : 'are'} still in Stroma.` : `${back}.`,
      [left.length > 1 ? `${why} The Output has the others.` : why, kept, deleted].filter(Boolean).join(' '),
    );
  }

  /** Brings them in, in the `way` chosen; null: it failed, or is paused. `quiet`: whether nothing is said of one that was
   *  stopped. */
  async bring(
    setup: OtherSetup,
    game: Game,
    profiles: string[],
    quiet = () => false,
    way: Way = 'copy',
  ): Promise<Imported | null> {
    const host = this.#host;
    const moves = way === 'move';
    const again = () => void this.bring(setup, game, profiles, undefined, way);
    const copying = {
      id: importTask(game),
      title: `Importing ${game.name} from ${setup.manager}`,
      failed: `Couldn't import ${game.name} from ${setup.manager}`,
      again,
      cancel: () => void host.call('cancel_task', { id: importTask(game) }),
    };
    const done = await host.operations.run(moves ? this.#moving(setup, game, profiles) : copying, async (tell) => {
      const args = { game: game.id, at: setup.at, profiles, way, progress: bytesTold(tell) };
      const done = await invoke<Imported>('import_setup', args);
      if (done.because) throw done.because;
      return moves && done.stopped && host.operations.find(importTask(game))?.paused ? null : done;
    });
    // (what came in before it failed is there too)
    await host.refresh();
    if (done && !done.stopped) await this.#play(game, done);
    if (done?.stopped && moves) await this.#stopMoving(setup, game);
    else if (done && !(done.stopped && quiet())) this.#tell(setup, game, done, again);
    // (what came in is there all the same: a trial that has begun shows in the status bar)
    if (!done) await host.reportChanged(game.id);
    if (done && !done.stopped) void host.compareArchives(game);
    return done ?? null;
  }

  /** In a game that had no mods, the profile in use there is the one played from here on. Else Launch on Home and a start
   *  outside Stroma would play the profile the game was added with: empty, or one of the setup's own that has its name.
   *  With mods on in a profile that was there before, or with one of the setup's made the main one after an import that was
   *  stopped, it is the user's own choice. */
  async #play(game: Game, done: Imported) {
    const host = this.#host;
    const [brought] = profilesOf(done);
    const view = brought && (await host.call<GameView>('game_view', { game: game.id, profile: brought }));
    if (!view) return;
    const before = view.profiles.filter((p) => !done.profiles.includes(p.name));
    const main = view.profiles.find((p) => p.main);
    const chosen = !!done.already && before.every((p) => !p.main);
    if (main && main.name !== brought && !chosen && before.every((p) => p.enabledCount === 0))
      await host.setMainProfile(game.id, brought);
  }

  /** One message; the report has the rest. */
  #tell(setup: OtherSetup, game: Game, done: Imported, again: () => void) {
    const host = this.#host;
    host.imported(game, done);
    const show: NoticeAction = { label: 'Show Report', run: () => host.showReport(game.id) };
    const short = inShort(done);
    if (done.stopped)
      return host.notify(
        'info',
        `The import into ${game.name} was stopped. ${done.mods.length ? `${plural(done.mods.length, 'mod')} came in and ${done.mods.length === 1 ? 'is' : 'are'} in the mod list, off.` : 'Nothing came in.'}`,
        ['Importing again goes on from there.', short].filter(Boolean).join(' '),
        [{ label: 'Import Again', run: again }, ...(short ? [show] : [])],
      );
    const [profile] = profilesOf(done);
    const open: NoticeAction[] = profile
      ? [{ label: `Open '${profile}'`, run: () => host.openProfile(game.id, profile) }]
      : [];
    const profiles = plural(done.profiles.length, 'profile');
    const none = !done.mods.length && !done.failed.length;
    host.notify(
      done.failed.length || done.deployed || done.unsorted.length ? 'warning' : 'info',
      none
        ? `${profiles} of ${setup.manager} came into ${game.name}. ${done.already ? 'The mods were in already.' : 'There were no mods to copy.'}`
        : `${plural(done.mods.length + (done.came === 'moved' ? done.already : 0), 'mod')}${done.profiles.length ? ` and ${profiles}` : ''} of ${setup.manager} ${done.came === 'moved' ? 'were moved' : 'came'} into ${game.name}${done.came === 'trying' ? ' to try out' : ''}.`,
      [done.came === 'trying' && 'Click Try Out in the status bar to keep them, or to stop.', short]
        .filter(Boolean)
        .join(' '),
      short ? [show, ...open] : [...open, show],
    );
  }
}
