/*
 * Installing mods (#5): archives into the open profile, and the questions an archive waits for: how its files are
 * sorted (#55), a FOMOD installer's steps (#61) and which parts to use; Change Options..., Fix Files... and Choose
 * Parts... on an installed mod. Moved out of Workbench.svelte in #66.
 */
import { baseName } from '#lib/tree.ts';
import type {
  Choice,
  Entry,
  FomodAnswer,
  FomodQuestion,
  GameView,
  InstallReport,
  MenuEntry,
  NexusFound,
  PartsView,
  PendingInstall,
} from '#lib/types.ts';
import type { Workbench } from './context';
import type { Downloads } from './downloads.svelte';

/** What installing needs of the workbench besides the shared context. */
export interface InstallingHost extends Workbench {
  readonly downloads: Downloads;
  /** Whether the open game runs (Change Options... waits for it). */
  readonly running: boolean;
  /** Shows the open profile's view the core gave (`showView`). */
  showView(view: GameView): Promise<void>;
  /** Keeps the profile's tab when it is a preview (an install is a change, as VS Code's first edit). */
  keepProfileTab(): void;
  /** Reads the games and the shown view again (after a failure: the archives before it may be in). */
  refresh(): Promise<void>;
  /** An edit of the open profile's list (its command, with the game and profile added). */
  edit(command: string, args: Record<string, unknown>): Promise<void>;
}

/** The install dialog's question (InstallDialog.svelte). */
export type DialogQuestion = Pick<PendingInstall, 'title' | 'version' | 'author' | 'description'> & {
  parts: PartsView;
  verb: 'Install' | 'Save';
  nexus?: 'busy' | NexusFound | null;
};

/** A question shown until it is answered: `answer` closes it. */
function asked<Q extends object, A>(show: (q: (Q & { answer: (a: A) => void }) | null) => void, question: Q) {
  return new Promise<A>((resolve) =>
    show({
      ...question,
      answer: (a: A) => {
        show(null);
        resolve(a);
      },
    }),
  );
}

export class Installing {
  /** The install dialog's question, while it is open. */
  dialog = $state<(DialogQuestion & { answer: (c: Choice | null) => void }) | null>(null);
  /** A FOMOD installer's questions (FomodDialog.svelte), while they are asked. */
  fomod = $state<{
    pending: PendingInstall;
    question: FomodQuestion;
    answer: (answers: FomodAnswer[] | null) => void;
  } | null>(null);
  /** The window that sorts an archive's files (SortFiles.svelte), while it is open; `asked`: opened by the user,
   *  not by an archive Stroma can't place. */
  sorting = $state<{
    game: string;
    pending: PendingInstall;
    asked: boolean;
    answer: (laid: { parts: PartsView | null } | null) => void;
  } | null>(null);
  #sortAsked = false;
  /** The new names offered for mods whose files were renamed upstream (#88), by mod, until taken. */
  renames = $state<Record<string, string>>({});
  #host: InstallingHost;

  constructor(host: InstallingHost) {
    this.#host = host;
  }

  /** Installs archives into the open game (none given: Windows' file picker), then says so as VS Code's Install from
   *  VSIX... does. A failure is notified and the view read again (the archives before it may be in). One archive
   *  that is a mod's update takes that mod's place, whatever its name. */
  async install(files?: string[], replace?: string, answers?: Record<string, FomodAnswer[]>) {
    const host = this.#host;
    if (!host.current) return;
    if (files?.length === 1) replace ??= this.#updatedBy(files[0]);
    const { id: game, profile } = host.current.game;
    host.keepProfileTab();
    const done = await host.call<InstallReport>('install_mods', { game, profile, files, replace, answers });
    if (!done) return host.refresh();
    await host.showView(done.view);
    let installed = done.installed;
    const changes = { unhidden: { ...done.unhidden }, renames: { ...done.renames } };
    // (those waiting for an answer, one after the other)
    for (const pending of done.pending) {
      const placed = await this.#answer(game, profile, pending);
      if (placed === null) return host.refresh();
      if (!placed) continue;
      installed += placed.installed;
      Object.assign(changes.unhidden, placed.unhidden);
      Object.assign(changes.renames, placed.renames);
    }
    if (installed) host.notify('info', `Completed installing mod${installed > 1 ? 's' : ''}.`);
    this.#tell(changes);
    await host.downloads.load();
  }

  /** Change Options... (#61): a mod's installer asks again, from the answers it was given; the mod is installed anew. */
  async changeOptions(mod: Entry) {
    const host = this.#host;
    if (!host.current) return;
    const { id: game, profile } = host.current.game;
    const pending = await host.call<PendingInstall>('change_options', { game, name: mod.name });
    if (!pending) return;
    const placed = await this.#answer(game, profile, pending);
    if (placed === null) return host.refresh();
    if (!placed || !placed.installed) return;
    host.notify('info', `The options of ${mod.name} are changed.`);
    this.#tell(placed);
  }

  /** A mod's Change Options... (#61), when it has an installer: greyed out once its archive is gone. */
  optionsEntries(mod: Entry): MenuEntry[] {
    if (mod.options == null) return [];
    return [
      {
        label: mod.options ? 'Change Options...' : 'Change Options... (Archive Gone)',
        disabled: !mod.options || this.#host.running,
        run: () => void this.changeOptions(mod),
      },
    ];
  }

  /** "Fix Files..." on an installed mod (`name`), "Choose Files..." on a downloaded `archive`: its files to sort. */
  async sortFiles(of: { name: string } | { archive: string }) {
    const host = this.#host;
    if (!host.current) return;
    const { id: game, profile } = host.current.game;
    const pending = await host.call<PendingInstall>('sort_files', { game, ...of });
    if (!pending) return;
    this.#sortAsked = true;
    const placed = await this.#answer(game, profile, pending).finally(() => (this.#sortAsked = false));
    if (placed === null) return host.refresh();
    if (!placed || !placed.installed) return;
    host.notify('info', 'name' in of ? `The files of ${of.name} are sorted.` : 'Completed installing mod.');
    this.#tell(placed);
    await host.downloads.load();
  }

  /** The ⚙ on a mod with parts: the dialog again, with this profile's choice, and Save. */
  async configureParts(entry: Entry) {
    if (!entry.parts) return;
    const choice = await this.#ask({
      title: entry.name,
      version: entry.version,
      author: null,
      description: null,
      parts: entry.parts,
      verb: 'Save',
    });
    if (choice) await this.#host.edit('choose_parts', { name: entry.name, choice });
  }

  /** The installed mod that the archive at `path` is the update of. */
  #updatedBy(path: string): string | undefined {
    const downloads = this.#host.downloads;
    const file = baseName(path);
    const id = downloads.view?.downloads.flatMap((d) => d.archives).find((a) => a.file === file)?.fileId;
    return id == null ? undefined : Object.values(downloads.updates).find((u) => u.file?.fileId === id)?.modName;
  }

  /** What the updates changed: the hidden files they don't have any more, and the new names their files offer. */
  #tell({ unhidden, renames }: Pick<InstallReport, 'unhidden' | 'renames'>) {
    for (const [name, files] of Object.entries(unhidden))
      this.#host.notify(
        'info',
        `${name} no longer has ${files.length === 1 ? 'a file' : `${files.length} files`} you had hidden from the game: ${files.join(', ')}.`,
        'The others are still hidden.',
      );
    Object.assign(this.renames, renames);
    for (const [name, now] of Object.entries(renames))
      this.#host.notify('info', `The file of ${name} is now called '${now}' on Nexus Mods.`, '', {
        label: `Rename to '${now}'`,
        run: () => void this.takeRename(name),
      });
  }

  /** "Rename to '<new name>'" while a mod's renamed file offers one (#88). */
  renameEntries(mod: Entry): MenuEntry[] {
    const now = this.renames[mod.name];
    return now ? [{ label: `Rename to '${now}'`, run: () => void this.takeRename(mod.name) }] : [];
  }

  /** Takes the name a mod's renamed file offers. */
  async takeRename(name: string) {
    const now = this.renames[name];
    if (!now) return;
    delete this.renames[name];
    await this.#host.edit('rename_mod', { old: name, new: now });
  }

  /** Asks what an archive waits for, then installs it: how its files are sorted, when the game would get nothing from
   *  them (#55), and which parts to use. False: cancelled (its unpacked files are dropped); null: it failed. */
  async #answer(game: string, profile: string, pending: PendingInstall): Promise<InstallReport | false | null> {
    const host = this.#host;
    const { id, title, replaces } = pending;
    // (a dialog opens at once; Nexus answers into it while it is open. A mod installed already is known)
    if (!replaces)
      void host.call<NexusFound | null>('nexus_lookup', { game, id }).then((found) => {
        if (this.dialog?.title === title) this.dialog.nexus = found ?? null;
      });
    const answered = await (async (): Promise<{ choice: Choice | null; answers?: FomodAnswer[] } | null> => {
      if (pending.fomod) {
        const answers = await asked<{ pending: PendingInstall; question: FomodQuestion }, FomodAnswer[] | null>(
          (q) => (this.fomod = q),
          { pending, question: pending.fomod },
        );
        return answers && { choice: null, answers };
      }
      let parts = pending.parts;
      if (pending.sort) {
        const sorted = await asked<
          { game: string; pending: PendingInstall; asked: boolean },
          { parts: PartsView | null } | null
        >((q) => (this.sorting = q), { game, pending, asked: this.#sortAsked });
        if (!sorted) return null;
        parts = sorted.parts;
      }
      // (a mod that is replaced keeps its profiles' choices)
      if (!parts || replaces) return { choice: null };
      const choice = await this.#ask({ ...pending, parts, verb: 'Install', nexus: 'busy' });
      return choice && { choice };
    })();
    if (!answered) {
      await host.call('cancel_install', { id });
      return false;
    }
    const { choice, answers } = answered;
    const placed = await host.call<InstallReport>('finish_install', { game, profile, id, choice, answers });
    if (placed) await host.showView(placed.view);
    return placed;
  }

  /** Opens the install dialog and waits for its answer. */
  #ask(question: DialogQuestion): Promise<Choice | null> {
    return asked<DialogQuestion, Choice | null>((q) => (this.dialog = q), question);
  }
}
