/*
 * Installing mods (#5): archives into the open profile, and the questions an archive waits for: how its files are
 * sorted (#55), a FOMOD installer's steps (#61) and which parts to use; Change Options... and Choose
 * Parts... on an installed mod. Moved out of Workbench.svelte in #66.
 */
import { nameLines } from '#lib/format.ts';
import { baseName } from '#lib/tree.ts';
import type {
  Choice,
  DownloadsView,
  DownloadUpdate,
  Entry,
  FailedInstall,
  FomodAnswer,
  FomodQuestion,
  GameView,
  InstallReport,
  MenuEntry,
  NexusFound,
  PartsView,
  PendingInstall,
  ListPlace,
} from '#lib/types.ts';
import { targetOf, type Target, type Workbench } from './context';
import type { Downloads } from './downloads.svelte';
import type { Tools } from './tools.svelte';
import type { NeededMods } from './needed';
import type { Came, Missed, Told } from './loads.ts';
import { stepsTold, type Operations, type Within } from './operations.svelte';
import { listsNamed, type ListLock } from './listlock.ts';
import { Turns } from './turns';

/** What installing needs of the workbench besides the shared context. */
export interface InstallingHost extends Workbench {
  readonly downloads: Downloads;
  readonly needed: NeededMods;
  readonly tools: Tools;
  /** Shows the Tools view. */
  showTools(): void;
  /** Opens the target's profile with the Saves & Settings view. */
  showSaves(target: Target): void;
  readonly operations: Operations;
  /** Calls the core as `call`, but a failure is the caller's to tell. */
  core<T>(command: string, args?: Record<string, unknown>): Promise<T>;
  /** The button that shows the mods just installed in `target`. */
  showInstalled(target: Target, names: string[]): { label: string; run: () => void };
  /** New mods came into the open profile: selected and in view, the keyboard left where it is. */
  newMods(names: string[]): void;
  /** Whether the open game runs (Change Options... waits for it). */
  readonly running: boolean;
  /** Takes a profile's view the core gave: into that profile's own tab, whatever is open now. */
  takeView(view: GameView): Promise<void>;
  /** Keeps the profile's tab when it is a preview (an install is a change, as VS Code's first edit). */
  keepProfileTab(target: Target): void;
  /** Mods came into the target (a collection may wait for them). */
  installed(target: Target): Promise<void>;
  /** Reads the games and the shown view again (after a failure: the archives before it may be in). */
  refresh(): Promise<void>;
  readonly lock: ListLock;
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

const capital = (text: string) => text[0].toUpperCase() + text.slice(1);

/** What an install came to. */
export type Installed = Pick<InstallReport, 'installed' | 'failed'>;

/** The mod and file on Nexus Mods an archive is, and the page's name. */
export interface InstallSubject {
  modId: number | null;
  fileId: number | null;
  name?: string;
}

export interface InstallOptions {
  /** The installed mod the archive takes the place of, without asking. */
  replace?: string;
  /** The installers' answers, by archive. */
  answers?: Record<string, FomodAnswer[]>;
  /** The profile it is for: the open one unless given. */
  target?: Target | null;
  /** Where in the profile's mod list they go: the end unless given. */
  place?: ListPlace;
  /** What the one archive is, when who installs it knows. */
  subject?: InstallSubject;
  /** A step of other work (a collection), which tells what came of it all. */
  within?: Within;
  /** What they need was asked about already. */
  asked?: boolean;
}

/** Numbers the installs: each is running work of its own. */
let count = 0;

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
    answer: (laid: { parts: PartsView | null; tool?: boolean } | null) => void;
  } | null>(null);
  /** The questions, one window at a time (VS Code's dialogs wait their turn too: common/dialogs.ts). */
  #questions = new Turns();
  /** The new names offered for mods whose files were renamed upstream (#88), by game and mod, until taken. */
  renames = $state<Record<string, string>>({});
  #host: InstallingHost;

  constructor(host: InstallingHost) {
    this.#host = host;
  }

  /** Installs archives into `target`, the open profile unless given (no archives given: Windows' file picker), then
   *  names what came in, as VS Code's Install from VSIX... does, and shows it in the mod list. Every archive is tried;
   *  those that failed are told together at the end. One archive that is a mod's update takes that mod's place,
   *  whatever its name. */
  install(files?: string[], options: InstallOptions = {}): Promise<Installed | null> {
    return this.#host.operations.loads.gather(() => this.#install(files, options));
  }

  async #install(files: string[] | undefined, options: InstallOptions): Promise<Installed | null> {
    const host = this.#host;
    const { replace, answers, target = targetOf(host.current), within, place } = options;
    if (!target) return null;
    const { game, profile } = target;
    // (a second click on Install while it goes in)
    files = files?.filter((f) => !this.#going(game, baseName(f)) && !this.#asking.includes(baseName(f)));
    if (files && !files.length) return null;
    const names = files?.map((f) => baseName(f));
    const id = `install:${++count}`;
    const known = names?.flatMap((name) => host.downloads.subjectOf(game, name) ?? []) ?? [];
    const subjects = options.subject ? [options.subject] : known;
    const what = names?.length === 1 ? `'${subjects[0]?.name ?? names[0]}'` : names ? `${names.length} mods` : 'mods';
    const modIds = subjects.flatMap((s) => s.modId ?? []);
    const into =
      within || replace || options.asked || !modIds.length || host.lock.isLocked(target)
        ? null
        : host.downloads.placeOf(target);
    if (into && names) {
      this.#asking = [...this.#asking, ...names];
      try {
        if (!(await host.needed.before(into, { what: capital(what), modIds, place }))) return null;
      } finally {
        this.#asking = this.#asking.filter((name) => !names.includes(name));
      }
    }
    host.keepProfileTab(target);
    const done = await host.operations.run(
      {
        id,
        title: `Installing ${what}`,
        about: {
          game,
          name: names?.length === 1 ? (subjects[0]?.name ?? names[0]) : capital(what),
          doing: 'Installing',
          files: names,
          modIds,
          fileIds: subjects.flatMap((s) => s.fileId ?? []),
          profile: replace ? undefined : profile,
          arriving: place && { profile, name: names?.length === 1 ? (subjects[0]?.name ?? names[0]) : what, place },
        },
        failed: `Couldn't install ${what}`,
        again: () => void this.install(files, { ...options, target, asked: true }),
        cancel: () => void host.call('cancel_task', { id }),
        asksFirst: !files,
        within,
      },
      async (tell) => {
        const old = replace ?? (files?.length === 1 ? await this.#updatedBy(files[0], game) : undefined);
        const progress = stepsTold(tell);
        return host.core<InstallReport>('install_mods', {
          ...target,
          files,
          replace: old,
          answers,
          place,
          task: id,
          progress,
        });
      },
    );
    if (!done) {
      await host.refresh();
      return null;
    }
    await host.takeView(done.view);
    const installed = [...done.installed];
    const failed = [...done.failed];
    let view = done.view;
    const changes = { unhidden: { ...done.unhidden }, renames: { ...done.renames }, tools: [...done.tools] };
    const beside = [...done.beside];
    const locked = [...done.locked];
    // (those waiting for an answer, one after the other)
    for (const pending of done.pending) {
      const placed = await this.#answer(target, pending, { place, install: id });
      if (!placed) continue;
      view = placed.view;
      installed.push(...placed.installed);
      failed.push(...placed.failed);
      Object.assign(changes.unhidden, placed.unhidden);
      Object.assign(changes.renames, placed.renames);
      changes.tools.push(...placed.tools);
      beside.push(...placed.beside);
      locked.push(...placed.locked);
    }
    if (!within) this.#keepFailed(target, failed, { answers, place });
    // (one of several downloads and installs: said with them)
    const together =
      !within &&
      host.operations.loads.came(
        id,
        { target, installed, view, place },
        failed.map((f) => this.#missed(f, { answers, target, place })),
        this.#words,
      );
    if (!within && !together) this.#tellInstalled({ target, installed, view, place });
    this.#tell(target, changes);
    this.#tellBeside(beside);
    if (locked.length) {
      const left =
        locked.length === 1 ? `'${baseName(locked[0])}' wasn't installed.` : `${locked.length} mods weren't installed.`;
      host.lock.tell(target, left);
    }
    if (done.saves.length || done.savesThere.length) this.#tellSaves(target, done);
    if (installed.length) await host.installed(target);
    if (!within && !together)
      this.#tellFailed(failed, async () => {
        const fresh = failed.filter((f) => !f.replaces).map((f) => f.file);
        if (fresh.length) await this.install(fresh, { answers, target, place });
        for (const f of failed)
          if (f.replaces) await this.install([f.file], { replace: f.replaces, answers, target, place });
      });
    await host.downloads.changed(game);
    return { installed, failed };
  }

  /** Says under which name a new version is, where a locked list keeps the old one. */
  #tellBeside(beside: InstallReport['beside']) {
    if (!beside.length) return;
    const [{ name, old, profiles }] = beside;
    const lists = [...new Set(beside.flatMap((b) => b.profiles))].map((profile) => ({ profile, mods: [] }));
    this.#host.notify(
      'info',
      beside.length === 1
        ? `The new version is installed as '${name}', as ${listsNamed([...profiles].map((profile) => ({ profile, mods: [] })))} keeps '${old}'.`
        : `${beside.length} new versions are installed under names of their own, as ${listsNamed(lists)} ${lists.length === 1 ? 'keeps' : 'keep'} the old ones.`,
      '',
      undefined,
      beside.length === 1 ? undefined : beside.map((b) => b.name),
    );
  }

  /** The archives whose mods' needs are being asked about. */
  #asking: string[] = [];

  /** The archive is being installed into the game. */
  #going = (game: string, file: string) =>
    this.#host.operations.all.some(
      (o) => o.id.startsWith('install:') && o.about?.game === game && !!o.about.files?.includes(file),
    );

  /** Those that failed keep a row in the list they were for (an update's mod has one). */
  #keepFailed(target: Target, failed: FailedInstall[], options: InstallOptions) {
    const { downloads, operations } = this.#host;
    for (const { file, reason, replaces } of failed) {
      if (replaces) continue;
      const name = baseName(file);
      const subject = downloads.subjectOf(target.game, name);
      operations.failures.add({
        target,
        name: subject?.name ?? name,
        place: options.place,
        why: `Couldn't install: ${reason}`,
        files: [name],
        modIds: subject?.modId ? [subject.modId] : [],
        fileIds: subject?.fileId ? [subject.fileId] : [],
        retry: () => void this.install([file], { ...options, target }),
      });
    }
  }

  /** One that failed, for the message about several. */
  #missed(failed: FailedInstall, options: InstallOptions): Missed {
    const { file, reason, replaces } = failed;
    const retry = () => void this.install([file], { ...options, replace: replaces ?? undefined });
    return { name: baseName(file), reason, retry, say: () => this.#tellFailed([failed], async () => retry()) };
  }

  /** Names the mods that came in, with the way to them. */
  #tellInstalled(came: Came) {
    if (!came.installed.length) return;
    const { message, show, enable, mods } = this.#words([came]);
    this.#host.notify('info', message, '', [...(enable ? [enable] : []), show], mods);
  }

  /** The words for the mods that came into one profile, by one install or several, and the way to them; the new ones
   *  are selected and in view when their profile is open. Those that start off (the `enable-new-mods` setting) can be
   *  enabled there. */
  #words = (came: Came[]): Told => {
    const host = this.#host;
    const installed = came.flatMap((c) => c.installed);
    const { target, view, place } = came[came.length - 1];
    const names = installed.map((m) => m.name);
    const fresh = installed.filter((m) => m.new).map((m) => m.name);
    const off = view.entries.filter((e) => !e.isSeparator && !e.enabled && fresh.includes(e.name)).map((e) => e.name);
    const open = targetOf(host.current);
    const here = open?.game === target.game && open.profile === target.profile;
    // (another profile open by now: said which one they went into)
    const into = here ? '' : ` in ${view.game.name}, ${target.profile}`;
    // (what it was dropped above is gone by now: it is at its group's end)
    const beside = place?.above;
    const isThere = view.entries.some((e) => e.name === beside?.name && e.isSeparator === beside.separator);
    const moved =
      beside && !isThere
        ? ` '${beside.name}' isn't there any more, so ${names.length === 1 ? 'it is' : 'they are'} at the end of the group.`
        : '';
    const one = names.length === 1;
    const enable = {
      label: off.length === 1 && !one ? `Turn On '${off[0]}'` : one ? 'Turn On' : 'Turn Them On',
      run: () => void host.edit('set_mod_enabled', { names: off, enabled: true }, target),
    };
    const show = host.showInstalled(target, names);
    if (here && fresh.length) host.newMods(fresh);
    return {
      message: `Completed installing ${one ? `'${names[0]}'` : `${names.length} mods`}${into}.${moved}`,
      show,
      enable: off.length ? enable : undefined,
      mods: one || !here ? undefined : names,
    };
  };

  /** Says which archives couldn't be installed and why, with `retry`. */
  #tellFailed(failed: FailedInstall[], retry: () => Promise<void>) {
    if (!failed.length) return;
    const each = failed.map((f) => `${baseName(f.file)}: ${f.reason}`);
    this.#host.notify(
      'error',
      failed.length === 1
        ? `Couldn't install ${each[0]}`
        : `${failed.length} mods couldn't be installed. ${each.join(' ')}`,
      '',
      { label: 'Retry', run: () => void retry() },
    );
  }

  /** Change Options... (#61): a mod's installer asks again, from the answers it was given; the mod is installed anew. */
  async changeOptions(mod: Entry) {
    const host = this.#host;
    const target = targetOf(host.current);
    if (!target) return;
    if (!(await host.lock.mayChangeFiles(target, [mod.name]))) return;
    const pending = await this.#unpack('change_options', target.game, { name: mod.name }, mod.name, () =>
      this.changeOptions(mod),
    );
    if (!pending) return;
    const placed = await this.#answer(target, pending);
    if (!placed) return;
    this.#tellFailed(placed.failed, () => this.changeOptions(mod));
    if (!placed.installed.length) return;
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

  /** "Choose Where Its Files Go..." on an installed mod (`name`) or a downloaded `archive`: its files to sort. */
  async sortFiles(of: { name: string } | { archive: string }) {
    const host = this.#host;
    const target = targetOf(host.current);
    if (!target) return;
    const name = 'name' in of ? of.name : baseName(of.archive);
    if ('name' in of ? !(await host.lock.mayChangeFiles(target, [name])) : !host.lock.mayChange(target)) return;
    const pending = await this.#unpack('sort_files', target.game, of, name, () => this.sortFiles(of));
    if (!pending) return;
    const placed = await this.#answer(target, pending, { sortAsked: true });
    if (!placed) return;
    this.#tellFailed(placed.failed, () => this.sortFiles(of));
    if (!placed.installed.length) return;
    if ('name' in of) host.notify('info', `The files of ${of.name} are sorted.`);
    else this.#tellInstalled({ target, installed: placed.installed, view: placed.view });
    this.#tell(target, placed);
    await host.downloads.changed(target.game);
  }

  /** The files of a mod that runs as a tool from its own folder, as its archive has them: what was put in order for the
   *  game may keep its program from finding them. Nothing happens when they are so already, or the archive is gone. */
  async asToolFiles(name: string, target = targetOf(this.#host.current)) {
    const host = this.#host;
    if (!target) return;
    const again = () => this.asToolFiles(name, target);
    const pending = await this.#unpack('sort_files', target.game, { name, asTool: true }, name, again);
    if (!pending) return;
    const placed = await host.operations.run(
      { id: `install:${++count}`, title: `Installing '${name}'`, failed: `Couldn't install '${name}'` },
      () => host.core<InstallReport>('finish_install', { ...target, id: pending.id, choice: null, asTool: true }),
    );
    if (placed) await host.takeView(placed.view);
    else return host.refresh();
    this.#tellFailed(placed.failed, again);
    this.#tell(target, placed);
  }

  /** Unpacks a mod's archive for a question about it. */
  #unpack(
    command: 'change_options' | 'sort_files',
    game: string,
    of: Record<string, string | boolean>,
    name: string,
    again: () => Promise<void>,
  ): Promise<PendingInstall | null> {
    const { operations, core, call } = this.#host;
    const id = `unpack:${game}:${name}`;
    if (operations.runs(id)) return Promise.resolve(null);
    return operations.run(
      {
        id,
        title: `Unpacking '${name}'`,
        failed: `Couldn't unpack '${name}'`,
        again: () => void again(),
        cancel: () => void call('cancel_task', { id }),
      },
      (tell) => core<PendingInstall | null>(command, { game, ...of, task: id, progress: stepsTold(tell) }),
    );
  }

  /** The ⚙ on a mod with parts: the dialog again, with this profile's choice, and Save. */
  async configureParts(entry: Entry) {
    const target = targetOf(this.#host.current);
    if (!entry.parts || !target) return;
    const { name: title, version, parts } = entry;
    const choice = await this.#questions.take(() =>
      this.#ask({ title, version, author: null, description: null, parts, verb: 'Save' }),
    );
    if (choice) await this.#host.edit('choose_parts', { name: entry.name, choice }, target);
  }

  /** The installed mod of `game` that the archive at `path` is the update of (asked of the core unless that game is
   *  the one shown and its updates are known). */
  async #updatedBy(path: string, game: string): Promise<string | undefined> {
    const { downloads } = this.#host;
    const shown = downloads.updatesGame === game;
    const view = shown ? downloads.view : await this.#host.call<DownloadsView>('downloads', { game });
    const file = baseName(path);
    const id = view?.downloads.flatMap((d) => d.archives).find((a) => a.file === file)?.fileId;
    if (id == null) return undefined;
    const updates = shown
      ? downloads.updates
      : await this.#host.call<DownloadUpdate[]>('download_updates', { game, fresh: false });
    return updates?.find((u) => u.file?.fileId === id)?.modName;
  }

  /** What the installs changed besides: the hidden files updates don't have any more, the new names their files offer,
   *  and the tools that joined the game's. */
  #tell(target: Target, { unhidden, renames, tools }: Pick<InstallReport, 'unhidden' | 'renames' | 'tools'>) {
    if (tools.length) this.#host.tools.added(target.game, tools);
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

  /** Names the saved games that went into the profile's own saves (#91), with the way to them. */
  #tellSaves(target: Target, { saves, savesThere }: Pick<InstallReport, 'saves' | 'savesThere'>) {
    const host = this.#host;
    const named = (names: string[]) => (names.length === 1 ? `'${names[0]}'` : `${names.length} saved games`);
    const own = `${target.profile}'s own saves`;
    const [message, others] = saves.length
      ? [`Added ${named(saves)} to ${own}.`, savesThere.length ? `${capital(named(savesThere))} already there.` : '']
      : [`${capital(named(savesThere))} ${savesThere.length === 1 ? 'is' : 'are'} already in ${own}.`, ''];
    host.notify(
      'info',
      message,
      [saves.length > 1 ? nameLines(saves, 'save') : '', others].filter(Boolean).join('\n\n'),
      {
        label: 'Show Saves',
        run: () => host.showSaves(target),
      },
    );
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
   *  them (#55), and which parts to use. `sortAsked`: the user asked to sort them; `install`: the install that found it waiting. Null: cancelled (its unpacked files
   *  are dropped), or the game or profile is gone (told). */
  async #answer(
    target: Target,
    pending: PendingInstall,
    { sortAsked = false, place, install }: { sortAsked?: boolean; place?: ListPlace; install?: string } = {},
  ): Promise<InstallReport | null> {
    const host = this.#host;
    const { id } = pending;
    const answered = await this.#questions.take(() => this.#question(target.game, pending, sortAsked));
    if (!answered) {
      await host.call('cancel_install', { id });
      return null;
    }
    const { title } = pending;
    const placed = await host.operations.run(
      {
        id: install ?? `install:${++count}`,
        goesOn: !!install,
        title: `Installing '${title}'`,
        about: {
          game: target.game,
          doing: 'Installing',
          files: [baseName(pending.archive)],
          profile: pending.replaces ? undefined : target.profile,
          arriving: place && { profile: target.profile, name: title, place },
        },
        failed: `Couldn't install '${title}'`,
        again: pending.replaces ? undefined : () => void this.install([pending.archive], { target, place }),
      },
      () => host.core<InstallReport>('finish_install', { ...target, id, ...answered, place }),
    );
    if (placed) await host.takeView(placed.view);
    else await host.refresh();
    // (a tool that isn't known: its program, or the one picked, joins the tools as Use as a Tool does)
    const [mod] = placed?.installed ?? [];
    if (answered.asTool && mod && !placed!.tools.length && host.current?.game.id === target.game)
      await host.tools.addModTool(mod.name);
    return placed;
  }

  /** The windows an archive needs, one after the other, and what they were answered; null: cancelled. */
  async #question(
    game: string,
    pending: PendingInstall,
    sortAsked: boolean,
  ): Promise<{ choice: Choice | null; answers?: FomodAnswer[]; asTool?: boolean } | null> {
    const host = this.#host;
    const { id, title, replaces } = pending;
    // (a dialog opens at once; Nexus answers into it while it is open. A mod installed already is known)
    if (!replaces)
      void host.call<NexusFound | null>('nexus_lookup', { game, id }).then((found) => {
        if (this.dialog?.title === title) this.dialog.nexus = found ?? null;
      });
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
        { parts: PartsView | null; tool?: boolean } | null
      >((q) => (this.sorting = q), { game, pending, asked: sortAsked });
      if (!sorted) return null;
      if (sorted.tool) return { choice: null, asTool: true };
      parts = sorted.parts;
    }
    // (a mod that is replaced keeps its profiles' choices, when it had parts to choose from)
    if (!parts || pending.hadParts) return { choice: null };
    const choice = await this.#ask({ ...pending, parts, verb: 'Install', ...(!replaces && { nexus: 'busy' }) });
    return choice && { choice };
  }

  /** Opens the install dialog and waits for its answer. */
  #ask(question: DialogQuestion): Promise<Choice | null> {
    return asked<DialogQuestion, Choice | null>((q) => (this.dialog = q), question);
  }
}
