/*
 * Import from Another Mod Manager... (core: other_managers.rs): Mod Organizer 2's instances and Vortex's games found on
 * this PC, or an instance's folder picked; then its profiles, as a card to tick them on that says what is copied and how
 * much; then the copy, as any long work, and a report of it (importreport.ts). A game Stroma doesn't have yet is added first. The other manager's own files
 * are only read, unless its mods are moved (#132: other_managers/moving.rs): then each mod leaves it as soon as it is in,
 * the work can be paused and goes on after a restart, and Move Back undoes it. (VS Code's nearest: importing a profile, File > Preferences > Profiles.)
 */
import { picks, type PickWay } from '#lib/picks.svelte.ts';
import { invoke } from '@tauri-apps/api/core';
import { bytes, plural } from '#lib/format.ts';
import { confirm } from '#lib/tauri.ts';
import { inShort, profilesOf, type Imported, type MovedSetup, type SetupRef } from '#lib/importreport.ts';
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

/** Whether its mods can be moved into the game, as far as room goes too. */
export const canMove = (plan: ImportPlan) =>
  !plan.onlyCopy && plan.mods > 0 && (plan.free === null || plan.moveBytes <= plan.free);

/** Copy and Move, what each means and needs; one that isn't possible says why. */
export function waysOf(plan: ImportPlan, manager: string): PickWay[] {
  const { free, onlyCopy, moveBytes, moveLargest } = plan;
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
    const ways = plan.mods ? waysOf(plan, setup.manager) : undefined;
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
    let way = goesOn || ways?.[0].disabled ? 'move' : 'copy';
    const picked = await picks.many({
      title: `Import Profiles into ${game.name}`,
      detail: `${plan.isMoving ? 'Moving them was interrupted, and goes on from there. ' : ''}From ${whose(setup)}: ${all}${already}.`,
      ways,
      way,
      onway: (id) => (way = id),
      rows: plan.profiles.map((p) => ({
        id: p.name,
        label: p.name,
        icon: 'layers',
        aside: [p.main && 'In use', `${plural(p.enabled, 'mod')} on`].filter(Boolean).join(' · '),
        picked: true,
      })),
      accept: (n, way) =>
        way === 'move' ? (plan.mods ? 'Move' : 'Finish') : n ? `Import ${plural(n, 'Profile')}` : 'Import',
    });
    if (picked) await this.bring(setup, game, picked, undefined, way === 'move');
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
      again: () => void this.bring(setup, game, profiles, undefined, true),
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
      if (!game) continue;
      const { at, manager, name, over, mods, profiles } = moved;
      const setup = { at, manager, name, game: game.name, appId: game.appId, mods, profiles: profiles.length };
      if (moved.state === 'back') host.operations.left(this.#movingBack(game, moved), '', null);
      else
        host.operations.left(this.#moving(setup, game, profiles), `${over} of ${mods} mods`, mods ? over / mods : null);
    }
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
    const done = await host.operations.run(about, async (tell: Tell) => {
      const done = await invoke<MovedBack>('move_back', { game: game.id, at: moved.at, progress: modsTold(tell) });
      if (done.because) throw done.because;
      return done.stopped && host.operations.find(about.id)?.paused ? null : done;
    });
    await host.refresh();
    if (done?.stopped) return this.#stopBack(game, moved);
    await host.reportChanged(game.id);
    if (!done) return;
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

  /** Copies them in, or `moves` them; null: it failed, or is paused. `quiet`: whether nothing is said of one that was
   *  stopped. */
  async bring(
    setup: OtherSetup,
    game: Game,
    profiles: string[],
    quiet = () => false,
    moves = false,
  ): Promise<Imported | null> {
    const host = this.#host;
    const again = () => void this.bring(setup, game, profiles);
    const copying = {
      id: importTask(game),
      title: `Importing ${game.name} from ${setup.manager}`,
      failed: `Couldn't import ${game.name} from ${setup.manager}`,
      again,
      cancel: () => void host.call('cancel_task', { id: importTask(game) }),
    };
    const done = await host.operations.run(moves ? this.#moving(setup, game, profiles) : copying, async (tell) => {
      const args = { game: game.id, at: setup.at, profiles, moves, progress: bytesTold(tell) };
      const done = await invoke<Imported>('import_setup', args);
      if (done.because) throw done.because;
      return moves && done.stopped && host.operations.find(importTask(game))?.paused ? null : done;
    });
    // (what came in before it failed is there too)
    await host.refresh();
    if (done && !done.stopped) await this.#play(game, done);
    if (done?.stopped && moves) await this.#stopMoving(setup, game);
    else if (done && !(done.stopped && quiet())) this.#tell(setup, game, done, again);
    if (done && !done.stopped) void host.compareArchives(game);
    return done ?? null;
  }

  /** In a game that had no mods, the profile in use there is the one played from here on. Else Launch on Home and a start
   *  outside Stroma would play the empty profile the game was added with. One with mods on is the user's own choice. */
  async #play(game: Game, done: Imported) {
    const host = this.#host;
    const [brought] = profilesOf(done);
    const view = brought && (await host.call<GameView>('game_view', { game: game.id, profile: brought }));
    if (!view) return;
    const before = view.profiles.filter((p) => !done.profiles.includes(p.name));
    if (before.some((p) => p.main) && before.every((p) => p.enabledCount === 0))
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
        : `${plural(done.mods.length + (done.came === 'moved' ? done.already : 0), 'mod')}${done.profiles.length ? ` and ${profiles}` : ''} of ${setup.manager} ${done.came === 'moved' ? 'were moved' : 'came'} into ${game.name}.`,
      short,
      short ? [show, ...open] : [...open, show],
    );
  }
}
