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
import { targetOf, type Target, type Workbench } from './context';
import type { Downloads } from './downloads.svelte';

/** What installing needs of the workbench besides the shared context. */
export interface InstallingHost extends Workbench {
  readonly downloads: Downloads;
  /** Whether the open game runs (Change Options... waits for it). */
  readonly running: boolean;
  /** Takes a profile's view the core gave: into that profile's own tab, whatever is open now. */
  takeView(view: GameView): Promise<void>;
  /** Keeps the profile's tab when it is a preview (an install is a change, as VS Code's first edit). */
  keepProfileTab(target: Target): void;
  /** Reads the games and the shown view again (after a failure: the archives before it may be in). */
  refresh(): Promise<void>;
  /** An edit of the target's list (its command, with the game and profile added). */
  edit(command: string, args: Record<string, unknown>, target: Target): Promise<GameView | null>;
}

/** The install dialog's question (InstallDialog.svelte). */
export type DialogQuestion = Pick<PendingInstall, 'title' | 'version' | 'author' | 'description'> & {
  parts: PartsView;
  verb: 'Install' | 'Save';
  nexus?: 'busy' | NexusFound | null;
};

/** Where `renames` keeps a mod's offered name. */
const renameKey = (game: string, mod: string) => `${game}|${mod}`;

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
  /** The new names offered for mods whose files were renamed upstream (#88), by game and mod, until taken. */
  renames = $state<Record<string, string>>({});
  #host: InstallingHost;

  constructor(host: InstallingHost) {
    this.#host = host;
  }

  /** Installs archives into `target`, the open profile unless given (no archives given: Windows' file picker), then
   *  says so as VS Code's Install from VSIX... does. A failure is notified and the view read again (the archives
   *  before it may be in). One archive that is a mod's update takes that mod's place, whatever its name. */
  async install(
    files?: string[],
    replace?: string,
    answers?: Record<string, FomodAnswer[]>,
    target = targetOf(this.#host.current),
  ) {
    const host = this.#host;
    if (!target) return;
    const { game, profile } = target;
    if (files?.length === 1) replace ??= this.#updatedBy(files[0], game);
    host.keepProfileTab(target);
    const done = await host.call<InstallReport>('install_mods', { game, profile, files, replace, answers });
    if (!done) return host.refresh();
    await host.takeView(done.view);
    let installed = done.installed;
    const changes = { unhidden: { ...done.unhidden }, renames: { ...done.renames } };
    // (those waiting for an answer, one after the other)
    for (const pending of done.pending) {
      const placed = await this.#answer(target, pending);
      if (placed === null) return host.refresh();
      if (!placed) continue;
      installed += placed.installed;
      Object.assign(changes.unhidden, placed.unhidden);
      Object.assign(changes.renames, placed.renames);
    }
    // (another game open by now: said which one they went into)
    const into = host.current?.game.id === game ? '' : ` into ${done.view.game.name}`;
    if (installed) host.notify('info', `Completed installing mod${installed > 1 ? 's' : ''}${into}.`);
    this.#tell(target, changes);
    await host.downloads.changed(game);
  }

  /** Change Options... (#61): a mod's installer asks again, from the answers it was given; the mod is installed anew. */
  async changeOptions(mod: Entry) {
    const host = this.#host;
    const target = targetOf(host.current);
    if (!target) return;
    const pending = await host.call<PendingInstall>('change_options', { game: target.game, name: mod.name });
    if (!pending) return;
    const placed = await this.#answer(target, pending);
    if (placed === null) return host.refresh();
    if (!placed || !placed.installed) return;
    host.notify('info', `The options of ${mod.name} are changed.`);
    this.#tell(target, placed);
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
    const target = targetOf(host.current);
    if (!target) return;
    const pending = await host.call<PendingInstall>('sort_files', { game: target.game, ...of });
    if (!pending) return;
    this.#sortAsked = true;
    const placed = await this.#answer(target, pending).finally(() => (this.#sortAsked = false));
    if (placed === null) return host.refresh();
    if (!placed || !placed.installed) return;
    host.notify('info', 'name' in of ? `The files of ${of.name} are sorted.` : 'Completed installing mod.');
    this.#tell(target, placed);
    await host.downloads.changed(target.game);
  }

  /** The ⚙ on a mod with parts: the dialog again, with this profile's choice, and Save. */
  async configureParts(entry: Entry) {
    const target = targetOf(this.#host.current);
    if (!entry.parts || !target) return;
    const choice = await this.#ask({
      title: entry.name,
      version: entry.version,
      author: null,
      description: null,
      parts: entry.parts,
      verb: 'Save',
    });
    if (choice) await this.#host.edit('choose_parts', { name: entry.name, choice }, target);
  }

  /** The installed mod of `game` that the archive at `path` is the update of. */
  #updatedBy(path: string, game: string): string | undefined {
    const downloads = this.#host.downloads;
    if (downloads.game !== game) return undefined;
    const file = baseName(path);
    const id = downloads.view?.downloads.flatMap((d) => d.archives).find((a) => a.file === file)?.fileId;
    return id == null ? undefined : Object.values(downloads.updates).find((u) => u.file?.fileId === id)?.modName;
  }

  /** What the updates changed: the hidden files they don't have any more, and the new names their files offer. */
  #tell(target: Target, { unhidden, renames }: Pick<InstallReport, 'unhidden' | 'renames'>) {
    for (const [name, files] of Object.entries(unhidden))
      this.#host.notify(
        'info',
        `${name} no longer has ${files.length === 1 ? 'a file' : `${files.length} files`} you had hidden from the game: ${files.join(', ')}.`,
        'The others are still hidden.',
      );
    for (const [name, now] of Object.entries(renames)) {
      this.renames[renameKey(target.game, name)] = now;
      this.#host.notify('info', `The file of ${name} is now called '${now}' on Nexus Mods.`, '', {
        label: `Rename to '${now}'`,
        run: () => void this.takeRename(name, target),
      });
    }
  }

  /** "Rename to '<new name>'" while a mod's renamed file offers one (#88). */
  renameEntries(mod: Entry): MenuEntry[] {
    const now = this.renames[renameKey(this.#host.current?.game.id ?? '', mod.name)];
    return now ? [{ label: `Rename to '${now}'`, run: () => void this.takeRename(mod.name) }] : [];
  }

  /** Takes the name a mod's renamed file offers. */
  async takeRename(name: string, target = targetOf(this.#host.current)) {
    if (!target) return;
    const key = renameKey(target.game, name);
    const now = this.renames[key];
    if (!now) return;
    delete this.renames[key];
    await this.#host.edit('rename_mod', { old: name, new: now }, target);
  }

  /** Asks what an archive waits for, then installs it: how its files are sorted, when the game would get nothing from
   *  them (#55), and which parts to use. False: cancelled (its unpacked files are dropped); null: it failed. */
  async #answer({ game, profile }: Target, pending: PendingInstall): Promise<InstallReport | false | null> {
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
    if (placed) await host.takeView(placed.view);
    return placed;
  }

  /** Opens the install dialog and waits for its answer. */
  #ask(question: DialogQuestion): Promise<Choice | null> {
    return asked<DialogQuestion, Choice | null>((q) => (this.dialog = q), question);
  }
}
