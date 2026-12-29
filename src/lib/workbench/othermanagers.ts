/*
 * Import from Another Mod Manager... (core: other_managers.rs): Mod Organizer 2's instances and Vortex's games found on
 * this PC, or an instance's folder picked; then its profiles, as a card to tick them on that says what is copied and how
 * much; then the copy, as any long work, and a report of it (importreport.ts). A game Stroma doesn't have yet is added first. The other manager's own files
 * are only read. (VS Code's nearest: importing a profile, File > Preferences > Profiles.)
 */
import { picks } from '#lib/picks.svelte.ts';
import { invoke } from '@tauri-apps/api/core';
import { bytes, plural } from '#lib/format.ts';
import { inShort, profilesOf, type Imported } from '#lib/importreport.ts';
import type { Game, GameView, NoticeAction, PickItem } from '#lib/types.ts';
import type { Workbench } from './context';
import { bytesTold, type Operations } from './operations.svelte';

/** Which setup it is; the core's own, passed back as it came. */
type SetupRef = { manager: 'mo2' | 'vortex'; dir: string; game: string };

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
  /** Compares the mods that came in with their archives, in the background. */
  compareArchives(game: Game): Promise<void>;
}

/** A setup in a few words: "Mod Organizer 2 · Night City". */
export const whose = (s: OtherSetup) => (s.name === s.manager ? s.manager : `${s.manager} · ${s.name}`);
/** The running work of an import into `game`. */
export const importTask = (game: Game) => `import-setup:${game.id}`;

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
      onpick: (item) => void (item.id === 'folder' ? this.#pickFolder(of) : this.#into(found[Number(item.id)])),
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
    await this.#into(setup);
  }

  /** The game it is for, added first when Stroma doesn't have it, and what an import into it would copy. */
  async plan(setup: OtherSetup): Promise<{ game: Game; plan: ImportPlan } | null> {
    const host = this.#host;
    const game = host.games.find((g) => g.appId === setup.appId) ?? (await host.addGame(setup.appId!));
    const plan = game && (await host.call<ImportPlan>('plan_import', { game: game.id, at: setup.at }));
    return plan ? { game, plan } : null;
  }

  /** The profiles to bring in, all ticked; the title says what is copied where. */
  async #into(setup: OtherSetup) {
    const host = this.#host;
    const found = await this.plan(setup);
    if (!found) return;
    const { game, plan } = found;
    if (plan.free !== null && plan.bytes > plan.free)
      return host.notify(
        'error',
        `${setup.manager}'s mods for ${game.name} take ${bytes(plan.bytes)}, and there are ${bytes(plan.free)} free where they would go (${plan.dir}).`,
        'Move the game to a library on another drive in Storage, or free some room.',
      );
    const copied = plan.mods ? `Copies ${plural(plan.mods, 'mod')} (${bytes(plan.bytes)})` : 'Every mod is in already';
    const picked = await picks.many({
      title: `Import Profiles into ${game.name}`,
      detail: `${copied}${plan.mods && plan.already ? `, ${plan.already} are in already` : ''}. ${setup.manager} stays as it is.`,
      rows: plan.profiles.map((p) => ({
        id: p.name,
        label: p.name,
        icon: 'layers',
        aside: [p.main && 'In use', `${plural(p.enabled, 'mod')} on`].filter(Boolean).join(' · '),
        picked: true,
      })),
      accept: (n) => (n ? `Import ${plural(n, 'Profile')}` : 'Import'),
    });
    if (picked) await this.bring(setup, game, picked);
  }

  /** Copies them in; null: it failed. `quiet`: whether nothing is said of one that was stopped. */
  async bring(setup: OtherSetup, game: Game, profiles: string[], quiet = () => false): Promise<Imported | null> {
    const host = this.#host;
    const again = () => void this.bring(setup, game, profiles);
    const done = await host.operations.run(
      {
        id: importTask(game),
        title: `Importing ${game.name} from ${setup.manager}`,
        failed: `Couldn't import ${game.name} from ${setup.manager}`,
        again,
        cancel: () => void host.call('cancel_task', { id: importTask(game) }),
      },
      (tell) => invoke<Imported>('import_setup', { game: game.id, at: setup.at, profiles, progress: bytesTold(tell) }),
    );
    // (what came in before it failed is there too)
    await host.refresh();
    if (done && !done.stopped) await this.#play(game, done);
    if (done && !(done.stopped && quiet())) this.#tell(setup, game, done, again);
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
        : `${plural(done.mods.length, 'mod')} and ${profiles} of ${setup.manager} came into ${game.name}.`,
      short,
      short ? [show, ...open] : [...open, show],
    );
  }
}
