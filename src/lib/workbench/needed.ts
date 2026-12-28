/*
 * The mods a new mod needs (#90; core: commands/requirements.rs): asked once before it is installed, all that is missing or
 * off in one list, ticked but for what its author calls optional. OK turns on those that are off and installs the
 * others first, so they come before it in the load order; without ticks only the mod itself is installed.
 */
import { invoke } from '@tauri-apps/api/core';
import { plural } from '#lib/format.ts';
import { log } from '#lib/log.ts';
import type { GameView, ListPlace, ModFile, Needed, PickItem, QuickRequest } from '#lib/types.ts';
import { targetOf, type Target, type Workbench } from './context';
import type { GetOptions, Place } from './downloads.svelte';
import type { Installed } from './installing.svelte';
import { fittingFiles } from './misfits';
import type { Operations } from './operations.svelte';
import { Turns } from './turns';

export interface NeededHost extends Workbench {
  readonly operations: Operations;
  /** Whether the account downloads from Stroma itself (else each mod's page opens). */
  readonly premium: boolean;
  edit(command: string, args: Record<string, unknown>, target: Target): Promise<unknown>;
  getFile(modId: number, fileId: number | undefined, options: GetOptions): Promise<Installed | null>;
}

/** A mod to install: the file of its page, or why there is none. */
interface NeededFile {
  mod: Needed;
  fileId?: number;
  why?: string;
}

/** The mods that are to be installed. */
export interface Wanting {
  /** What they are called: "'SkyUI'", "3 mods". */
  what: string;
  modIds: number[];
  /** The place in the list they go to: those they need go there too, before them. */
  place?: ListPlace;
}

/** What is said of a needed mod in the list: what its page's readers are told, and which mods need it. */
export function about(n: Needed, wanting: number): string {
  const notes = [...new Set(n.by.flatMap((b) => b.notes ?? []))].join('; ').replace(/\s+/g, ' ');
  const by = [...new Set(n.by.map((b) => b.name))];
  // (needed by the only mod there is: that goes without saying)
  const needs =
    n.indirect || wanting > 1 ? `needed by ${by.slice(0, 2).join(', ')}${by.length > 2 ? ', ...' : ''}` : '';
  return [n.installed === null ? '' : `off: ${n.installed}`, needs, notes].filter(Boolean).join(' \u00b7 ');
}

/** The place in the list right before the first of the mods from the pages `modIds`, when `view` is `target`'s and has one. */
export function placeBefore(view: GameView | null, target: Target, modIds: number[]): ListPlace | undefined {
  const open = targetOf(view);
  if (open?.game !== target.game || open.profile !== target.profile) return undefined;
  let group: string | null = null;
  for (const e of view?.entries ?? []) {
    if (e.isSeparator) group = e.name;
    else if (e.nexusId != null && modIds.includes(e.nexusId))
      return { above: { name: e.name, separator: false }, group };
  }
  return undefined;
}

export class NeededMods {
  #host: NeededHost;
  /** One question at a time: two installs can ask at once, and a quick pick takes the place of the one before. */
  #turns = new Turns();

  constructor(host: NeededHost) {
    this.#host = host;
  }

  #pick = (request: Omit<QuickRequest, 'onpick' | 'onaccept' | 'oncancel'>): Promise<PickItem[] | null> =>
    this.#turns.take(
      () =>
        new Promise((resolve) =>
          this.#host.ask({
            ...request,
            // (a link from the browser: Stroma's window hasn't the focus yet)
            ignoreFocusOut: true,
            onpick: (item) => resolve([item]),
            onaccept: resolve,
            oncancel: () => resolve(null),
          }),
        ),
    );

  /** Sees to what `wanting` needs in the profile `into`; whether to go on installing it (false: it was cancelled). */
  async before(into: Place, wanting: Wanting): Promise<boolean> {
    const host = this.#host;
    const { target } = into;
    const open = targetOf(host.current);
    const here = open?.game === target.game && open.profile === target.profile;
    // (a mod that is there already was asked about when it came)
    const there = new Set(here ? host.current?.entries.flatMap((e) => (e.nexusId == null ? [] : [e.nexusId])) : []);
    const modIds = [...new Set(wanting.modIds)].filter((id) => !there.has(id));
    if (!modIds.length) return true;
    let needed: Needed[];
    try {
      needed = await invoke<Needed[]>('needed_mods', { ...target, modIds });
    } catch (e) {
      log.warn(`what ${wanting.what} needs: ${e}`); // (Nexus can't be asked: the mod's page says it later)
      return true;
    }
    const sorted = [...needed.filter((n) => !n.optional), ...needed.filter((n) => n.optional)];
    const must = needed.filter((n) => !n.optional).length;
    if (!must) return true;
    const picked = await this.#pick({
      title: `${wanting.what} ${modIds.length === 1 ? 'needs' : 'need'} ${plural(must, 'other mod')}`,
      placeholder: host.premium
        ? 'Select the mods to install with it'
        : 'Select the mods to get with it (each opens its page on Nexus Mods)',
      accept: 'Install',
      canPickMany: true,
      matchOnDescription: true,
      items: sorted.map((n, i) => ({
        id: `${n.modId}`,
        label: n.name,
        icon: n.installed === null ? 'cloud-download' : 'circle-large-outline',
        description: about(n, modIds.length),
        picked: !n.optional,
        separator: i === 0 ? 'required' : i === must ? 'optional' : undefined,
      })),
    });
    if (!picked) return false;
    const chosen = needed.filter((n) => picked.some((p) => p.id === `${n.modId}`)); // (in the core's order)
    const off = chosen.flatMap((n) => n.installed ?? []);
    if (off.length) await host.edit('set_mod_enabled', { names: off, enabled: true }, target);
    const files = await this.#files(
      into,
      chosen.filter((n) => n.installed === null),
    );
    if (!files) return false;
    if (files.length) await this.#install(into, wanting, files);
    return true;
  }

  /** The file of each of `mods` to install: the one for the game's version where the page has one for each, else its main
   *  one, asked which where it has several. Null: cancelled. */
  async #files(into: Place, mods: Needed[]): Promise<NeededFile[] | null> {
    if (!mods.length) return [];
    const fitting = await fittingFiles(
      into.game.id,
      mods.map((n) => n.modId),
    );
    if (!this.#host.premium) return mods.map((mod) => ({ mod, fileId: fitting[mod.modId]?.fileId }));
    const read = await this.#host.call<Record<number, ModFile[]>>('nexus_files', {
      game: into.game.id,
      modIds: mods.map((n) => n.modId),
    });
    if (!read) return null; // (told)
    const files: NeededFile[] = [];
    for (const mod of mods) {
      const fits = fitting[mod.modId];
      if (fits !== undefined) {
        const why = 'its page has no file for your version of the game yet';
        files.push(fits ? { mod, fileId: fits.fileId } : { mod, why });
        continue;
      }
      const main = (read[mod.modId] ?? []).filter((f) => f.category === 'MAIN');
      let fileId = main[0]?.fileId;
      if (main.length > 1) {
        const picked = await this.#pick({
          title: mod.name,
          placeholder: 'Which file should be installed?',
          matchOnDescription: true,
          items: main.map((f) => ({
            id: `${f.fileId}`,
            label: f.name,
            icon: 'archive',
            description: f.version ?? '',
          })),
        });
        if (!picked) return null;
        fileId = Number(picked[0].id);
      }
      files.push({ mod, fileId });
    }
    return files;
  }

  /** Installs them one after the other as one task; those that don't come in are named, and the others are installed. */
  async #install(into: Place, { what, modIds, place }: Wanting, files: NeededFile[]) {
    const host = this.#host;
    // (once what needs them is in the list, they go before it)
    const before = { above: null, group: null, ...place, before: modIds };
    if (!host.premium) {
      // (they come by link, each when it is downloaded there: what needs them is mostly in the list by then)
      for (const { mod, fileId } of files)
        await host.getFile(mod.modId, fileId, { into, name: mod.name, place: before });
      return;
    }
    const id = `needed:${into.target.game}:${files.map((f) => f.mod.modId).join(',')}`;
    if (host.operations.runs(id)) return;
    const failed: (NeededFile & { why: string })[] = [];
    const title = `Installing what ${what} needs`;
    await host.operations.run(
      { id, title, failed: `Couldn't install what ${what} needs`, cancel: () => {} },
      async (tell) => {
        for (const [i, { mod, fileId, why }] of files.entries()) {
          if (host.operations.stopped(id)) break;
          const show = (share: number) => tell(`${mod.name} (${i + 1} of ${files.length})`, (i + share) / files.length);
          show(0);
          if (fileId === undefined) {
            failed.push({ mod, why: why ?? 'its page has no main file' });
            continue;
          }
          try {
            const within = { id, tell: (_: string, share?: number | null) => show(share ?? 0) };
            const done = await host.getFile(mod.modId, fileId, { into, name: mod.name, place: before, within });
            for (const f of done?.failed ?? []) failed.push({ mod, fileId, why: f.reason });
          } catch (e) {
            failed.push({ mod, fileId, why: String(e) }); // (the others go on)
          }
        }
        return true;
      },
    );
    if (!failed.length) return;
    const again = () => void this.#install(into, { what, modIds, place }, failed);
    host.notify(
      'warning',
      `${what} needs ${failed.length === 1 ? 'a mod' : `${failed.length} mods`} that couldn't be installed. ${failed
        .map((f) => `${f.mod.name}: ${f.why.replace(/\.$/, '')}.`)
        .join(' ')}`,
      '',
      { label: 'Retry', run: again },
    );
  }
}
