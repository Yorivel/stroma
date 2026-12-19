/*
 * The downloads' area (#10, #47): the Downloads view's contents (read while it shows, and for the mod list's update
 * flags), the Nexus Mods pages they show with their files and descriptions, the installed downloads' updates, and
 * the account's tracked and endorsed mods of the game. What a row's menu does with them (installing, updating,
 * tracking) stays in Workbench.svelte for now. Moved out of Workbench.svelte in #66.
 */
import { invoke } from '@tauri-apps/api/core';
import { log } from '$lib/log';
import type { Download, DownloadUpdate, DownloadsView, Entry, ModFile, NexusPage, TrackedMod } from '$lib/types';
import type { Workbench } from './context';

/** What the downloads need of the workbench besides the shared context. */
export interface DownloadsHost extends Workbench {
  /** The pages' requirements went into the game's Mod.toml files: the mod list is read again. */
  requirementsNoted(game: string): void;
}

/** How many pages `readPages` asks for at a time: one request of the core's (nexus/pages.rs `BATCH`). */
const PAGE_STEP = 50;

export class Downloads {
  /** The Downloads view's contents (raw: only ever replaced whole; read without proxies). */
  view = $state.raw<DownloadsView | null>(null);
  /** The game `view` was read for. */
  game = '';
  /** The Nexus pages of the downloads, by page id (kept by the core for the run; Refresh asks Nexus again). */
  pages = $state.raw<Record<number, NexusPage>>({});
  /** How many reads of pages for the view are under way (its rows show skeletons meanwhile). */
  pageReads = $state(0);
  /** The pages' files, by page id (read as a page opens; the core keeps them for the run). */
  files = $state<Record<number, ModFile[]>>({});
  /** The pages' descriptions (BBCode), by page id. */
  descriptions = $state<Record<number, string>>({});
  /** The installed downloads' updates, by download key. */
  updates = $state<Record<string, DownloadUpdate>>({});
  /** The selected row's key (its page shows in the Secondary Side Bar). */
  selected = $state<string | null>(null);
  /** The game's tracked mods (null: no one signed in, or not read). */
  tracked = $state<TrackedMod[] | null>(null);
  /** The game's mods the account endorsed (page ids; null: no one signed in, or not read). */
  endorsed = $state<Set<number> | null>(null);
  #host: DownloadsHost;

  constructor(host: DownloadsHost) {
    this.#host = host;
  }

  trackedIds = $derived(new Set(this.tracked?.map((t) => t.modId) ?? []));
  /** Tracked mods as the view's rows: the same row as in the other sections where the mod is downloaded, else one
   *  without archives (DownloadList offers it from Nexus Mods). */
  trackedRows = $derived.by(() => {
    if (!this.tracked) return null;
    // (looked up by map: a search per tracked mod made each batch of pages cost tracked x downloads)
    const downloadOf = new Map(this.view?.downloads.map((d) => [d.modId, d]));
    const versionOf = new Map(this.#host.current?.entries.flatMap((e) => (e.isSeparator ? [] : [[e.name, e.version]])));
    return this.tracked.map(
      (t): Download => ({
        modId: t.modId,
        name: this.pages[t.modId]?.name ?? `Mod ${t.modId}`,
        archives: [],
        installed: t.installed.map((name) => ({ name, version: versionOf.get(name) ?? null, fileId: null })),
        ...downloadOf.get(t.modId),
        key: `tracked:${t.modId}`,
      }),
    );
  });
  /** The tracked mods that aren't installed, as the mod list's rows ("Tracked, Not Installed"). */
  availableMods = $derived(
    this.trackedRows
      ?.filter((d) => !d.installed.length)
      .map((d): Entry => {
        const page = d.modId === null ? undefined : this.pages[d.modId];
        return {
          name: page?.name ?? d.name,
          isSeparator: false,
          enabled: true,
          priority: null,
          version: page?.version ?? null,
          missing: false,
          parts: null,
          nexusId: d.modId,
          author: page?.author ?? null,
        };
      }) ?? null,
  );
  /** The rows' updates, by key: the downloads', and the tracked rows' of the same mods. */
  rowUpdates = $derived({
    ...this.updates,
    ...Object.fromEntries(
      (this.view?.downloads ?? [])
        .filter((d) => this.updates[d.key] && d.modId !== null)
        .map((d) => [`tracked:${d.modId}`, this.updates[d.key]]),
    ),
  });
  /** The row whose page the Secondary Side Bar shows: the selected one. */
  open = $derived(
    [...(this.view?.downloads ?? []), ...(this.trackedRows ?? [])].find((d) => d.key === this.selected) ?? null,
  );

  /** A tracked mod's row, by the mod list's row for it. */
  trackedRow = (mod: Entry) => this.trackedRows?.find((d) => d.modId === mod.nexusId);
  /** The downloads that hold an installed mod. */
  holding = (name: string) => this.view?.downloads.find((d) => d.installed.some((i) => i.name === name));
  /** An archive in the downloads folder, by its file name. */
  archive = (file: string) => `${this.view?.folder ?? ''}\\${file}`;
  /** A download's (first) archive. */
  archivePath = (d: Download) => this.archive(d.archives[0]?.file ?? '');

  /** Reads the game's downloads, then their Nexus pages (`fresh`: asked again). Nexus out of reach leaves the names
   *  the downloads' notes give, and is only logged. */
  async load(fresh = false) {
    const host = this.#host;
    const game = host.current?.game.id;
    if (!game) return;
    this.game = game;
    if (fresh) {
      this.files = {};
      this.descriptions = {};
    }
    const view = await host.call<DownloadsView>('downloads', { game });
    if (!view || game !== host.current?.game.id) return;
    this.view = view;
    const ids = [...new Set(view.downloads.flatMap((d) => (d.modId === null ? [] : [d.modId])))];
    void this.loadTracked(game, false); // (the account's lists cost requests: only the Tracked section's Refresh reads them again)
    if (!ids.length) return;
    try {
      await this.#readPages(game, ids, fresh);
      const updates = await invoke<DownloadUpdate[]>('download_updates', { game, fresh });
      this.updates = Object.fromEntries(updates.map((u) => [u.key, u]));
      // (the requirements the pages list go into the mods' Mod.toml: the list's warnings show them)
      if ((await invoke<boolean>('note_requirements', { game })) && host.current?.game.id === game)
        host.requirementsNoted(game);
    } catch (e) {
      console.warn(`Nexus Mods: ${e}`);
    }
  }

  /** [`nexus_pages`] for the view, counted in `pageReads`; the pages join `pages` a step at a time, so a long list
   *  fills in as they come instead of all its rows at once (which froze the window). */
  async #readPages(game: string, ids: number[] | undefined, fresh: boolean) {
    this.pageReads += 1;
    try {
      const all = ids ?? [];
      for (let at = 0; at < all.length; at += PAGE_STEP) {
        const pages = await invoke<NexusPage[]>('nexus_pages', { game, ids: all.slice(at, at + PAGE_STEP), fresh });
        if (game !== this.#host.current?.game.id) return;
        this.#keep(pages);
      }
    } finally {
      this.pageReads -= 1;
    }
  }

  #keep(pages: NexusPage[]) {
    this.pages = { ...this.pages, ...Object.fromEntries(pages.map((p) => [p.modId, p])) };
  }

  /** Reads what a mod page says of itself, unless it was read. */
  readPage(id: number) {
    const game = this.#host.current?.game.id;
    if (this.pages[id] || !game) return;
    invoke<NexusPage[]>('nexus_pages', { game, ids: [id], fresh: false })
      .then((pages) => this.#keep(pages))
      .catch((e) => log.warn(`Nexus Mods page ${id}: ${e}`));
  }

  /** Reads a page's files, unless they were read. */
  async readFiles(modId: number) {
    const game = this.#host.current?.game.id;
    if (!game || this.files[modId]) return;
    try {
      const files = await invoke<ModFile[]>('nexus_files', { game, modId });
      this.files = { ...this.files, [modId]: files };
    } catch (e) {
      log.warn(`Nexus Mods files: ${e}`);
    }
  }

  /** Reads a page's description, unless it was read; a failure is told. */
  readDescription(modId: number) {
    const game = this.#host.current?.game.id;
    if (!game || this.descriptions[modId] !== undefined) return;
    invoke<string | null>('nexus_description', { game, modId })
      .then((text) => (this.descriptions = { ...this.descriptions, [modId]: text ?? '' }))
      .catch((e) => this.#host.notify('error', String(e)));
  }

  async loadTracked(game: string, fresh: boolean) {
    try {
      const found = await invoke<TrackedMod[] | null>('nexus_tracked', { game, fresh });
      if (game !== this.#host.current?.game.id) return;
      this.tracked = found;
      const ids = found?.map((t) => t.modId).filter((id) => !this.pages[id]) ?? [];
      if (ids.length || fresh)
        await this.#readPages(
          game,
          found?.map((t) => t.modId),
          fresh,
        );
    } catch (e) {
      this.tracked = null;
      log.warn(`tracked mods: ${e}`);
    }
  }

  async loadEndorsed(game: string, fresh = false) {
    try {
      const found = await invoke<number[] | null>('nexus_endorsed', { game, fresh });
      if (game === this.#host.current?.game.id) this.endorsed = found ? new Set(found) : null;
    } catch (e) {
      this.endorsed = null;
      log.warn(`endorsements: ${e}`);
    }
  }

  /** Endorses a mod page on Nexus Mods (or abstains), then reads the endorsements again. Nexus says why it refuses
   *  (a mod never downloaded from it). */
  async setEndorsed(modId: number, version: string | null, endorse: boolean) {
    const game = this.#host.current?.game.id;
    if (!game) return;
    try {
      await invoke('nexus_endorse', { game, modId, version, endorse });
    } catch (e) {
      return void this.#host.notify('error', `Couldn't ${endorse ? 'endorse' : 'abstain from'} the mod: ${e}`);
    }
    await this.loadEndorsed(game);
  }

  /** Someone signed out: the account's lists go. */
  signedOut() {
    this.tracked = null;
    this.endorsed = null;
  }
}
