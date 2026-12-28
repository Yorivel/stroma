/*
 * Import from Another Mod Manager... (core: other_managers.rs): Mod Organizer 2's instances and Vortex's games found on
 * this PC, or an instance's folder picked; then its profiles, as a multi-select pick that says what is copied and how
 * much; then the copy, as any long work. A game Stroma doesn't have yet is added first. The other manager's own files
 * are only read. (VS Code's nearest: importing a profile, File > Preferences > Profiles.)
 */
import { invoke } from '@tauri-apps/api/core';
import { bytes, plural } from '#lib/format.ts';
import type { Game, NoticeAction, PickItem } from '#lib/types.ts';
import type { Workbench } from './context';
import { bytesTold, type Operations } from './operations.svelte';
import type { Tools } from './tools.svelte';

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
interface ImportPlan {
  profiles: { name: string; enabled: number; main: boolean }[];
  mods: number;
  bytes: number;
  already: number;
  free: number | null;
  dir: string;
}

/** What it did (core: commands::ImportDone). */
export interface ImportDone {
  mods: string[];
  already: number;
  toFix: string[];
  failed: [string, string][];
  profiles: string[];
  /** Those of the profiles whose order of plugins couldn't be found. */
  unsorted: string[];
  /** Mods that were on there, though the game's own list had them off. */
  off: string[];
  /** The programs there that are among the game's tools now, and those that couldn't be. */
  tools: string[];
  toolsLeft: string[];
  main: string | null;
  stopped: boolean;
  deployed: boolean;
}

export interface OtherManagersHost extends Workbench {
  /** The games Stroma has. */
  readonly games: Game[];
  readonly operations: Operations;
  readonly tools: Tools;
  /** Adds the game (asking where its mods live), then goes on with it. */
  addGame(appId: number, name: string, then: (game: Game) => void): Promise<void>;
  /** The games, and the open one's profiles and mods, read again. */
  refresh(): Promise<void>;
  openProfile(game: string, profile: string): void;
}

/** A setup in a few words: "Mod Organizer 2 · Night City". */
const whose = (s: OtherSetup) => (s.name === s.manager ? s.manager : `${s.manager} · ${s.name}`);
const task = (game: Game) => `import-setup:${game.id}`;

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

  /** The game it is for, added first when Stroma doesn't have it. */
  async #into(setup: OtherSetup) {
    const game = this.#host.games.find((g) => g.appId === setup.appId);
    if (game) return this.#pickProfiles(setup, game);
    await this.#host.addGame(setup.appId!, setup.game, (added) => void this.#pickProfiles(setup, added));
  }

  /** The profiles to bring in, all ticked; the title says what is copied where. */
  async #pickProfiles(setup: OtherSetup, game: Game) {
    const host = this.#host;
    const plan = await host.call<ImportPlan>('plan_import', { game: game.id, at: setup.at });
    if (!plan) return;
    if (plan.free !== null && plan.bytes > plan.free)
      return host.notify(
        'error',
        `${setup.manager}'s mods for ${game.name} take ${bytes(plan.bytes)}, and there are ${bytes(plan.free)} free where they would go (${plan.dir}).`,
        'Move the game to a library on another drive in Storage, or free some room.',
      );
    const copied = plan.mods ? `Copies ${plural(plan.mods, 'mod')} (${bytes(plan.bytes)})` : 'Every mod is in already';
    host.ask({
      title: `${copied}${plan.mods && plan.already ? `, ${plan.already} are in already` : ''}. ${setup.manager} stays as it is.`,
      placeholder: `Tick the profiles to bring into ${game.name}`,
      items: plan.profiles.map((p) => ({
        id: p.name,
        label: p.name,
        icon: 'layers',
        description: [p.main && 'In use', `${plural(p.enabled, 'mod')} on`].filter(Boolean).join(' · '),
        picked: true,
      })),
      canPickMany: true,
      onaccept: (picked) => {
        if (picked.length)
          void this.#run(
            setup,
            game,
            picked.map((p) => p.id),
          );
      },
    });
  }

  async #run(setup: OtherSetup, game: Game, profiles: string[]) {
    const host = this.#host;
    const again = () => void this.#run(setup, game, profiles);
    const done = await host.operations.run(
      {
        id: task(game),
        title: `Importing ${game.name} from ${setup.manager}`,
        failed: `Couldn't import ${game.name} from ${setup.manager}`,
        again,
        cancel: () => void host.call('cancel_task', { id: task(game) }),
      },
      (tell) =>
        invoke<ImportDone>('import_setup', { game: game.id, at: setup.at, profiles, progress: bytesTold(tell) }),
    );
    // (what came in before it failed is there too)
    await host.refresh();
    if (done) this.#tell(setup, game, done, again);
  }

  #tell(setup: OtherSetup, game: Game, done: ImportDone, again: () => void) {
    const host = this.#host;
    const toFix = done.toFix.length
      ? `${plural(done.toFix.length, 'mod')} ${done.toFix.length === 1 ? 'needs' : 'need'} fixing: Filter Mods > Needs Fixing shows them.`
      : '';
    if (done.stopped)
      return host.notify(
        'info',
        `The import into ${game.name} was stopped. ${done.mods.length ? `${plural(done.mods.length, 'mod')} came in and ${done.mods.length === 1 ? 'is' : 'are'} in the mod list, off.` : 'Nothing came in.'}`,
        ['Importing again goes on from there.', toFix].filter(Boolean).join(' '),
        { label: 'Import Again', run: again },
      );
    const profile = done.main ?? done.profiles[0];
    const open: NoticeAction[] = profile
      ? [{ label: `Open '${profile}'`, run: () => host.openProfile(game.id, profile) }]
      : [];
    const profiles = plural(done.profiles.length, 'profile');
    const none = !done.mods.length && !done.failed.length;
    host.notify(
      done.failed.length ? 'warning' : 'info',
      none
        ? `${profiles} of ${setup.manager} came into ${game.name}. ${done.already ? 'The mods were in already.' : 'There were no mods to copy.'}`
        : `${plural(done.mods.length, 'mod')} and ${profiles} of ${setup.manager} came into ${game.name}.`,
      toFix,
      open,
    );
    if (done.failed.length) {
      const [[name, why], ...more] = done.failed;
      const rest = more.length ? `, and ${plural(more.length, 'other mod')}` : '';
      host.notify(
        'error',
        `Couldn't copy '${name}'${rest} from ${setup.manager}: ${why.replace(/\.?$/, '.')}`,
        more.length ? 'The log names each one. Importing again copies only what is missing.' : '',
        { label: 'Import Again', run: again },
      );
    }
    if (done.tools.length) host.tools.added(game.id, done.tools);
    if (done.toolsLeft.length)
      host.notify(
        'info',
        `${done.toolsLeft.map((t) => `'${t}'`).join(', ')} didn't come along to the Tools view.`,
        `${done.toolsLeft.length === 1 ? 'Its' : 'Their'} program or arguments are in a folder of ${setup.manager} that Stroma doesn't have. Add ${done.toolsLeft.length === 1 ? 'it' : 'them'} there with a folder of your own.`,
      );
    if (done.unsorted.length)
      host.notify(
        'warning',
        `${setup.manager}'s order of plugins for ${done.unsorted.map((p) => `'${p}'`).join(', ')} wasn't found.`,
        'Your plugins are there, in the order of their mods. Check it in the Plugins view, or let a tool such as LOOT sort them.',
        open[0],
      );
    if (done.off.length) {
      const [one] = done.off;
      const alone = done.off.length === 1;
      host.notify(
        'info',
        alone
          ? `'${one}' is off in ${game.name}'s new profiles: the game's own list had it off.`
          : `${plural(done.off.length, 'mod')} are off in ${game.name}'s new profiles: the game's own list had them off.`,
        `${alone ? '' : `${done.off.slice(0, 5).join(', ')}${done.off.length > 5 ? ` and ${done.off.length - 5} more` : ''}. `}${setup.manager} showed ${alone ? 'it' : 'them'} as on. Switch ${alone ? 'it' : 'them'} on in the mod list to try again.`,
        open[0],
      );
    }
    if (done.deployed)
      host.notify(
        'warning',
        `Vortex's mods are still in ${game.name}'s folder, so the game would get them twice.`,
        'Purge Mods in Vortex takes them out; your mods in Stroma stay.',
      );
  }
}
