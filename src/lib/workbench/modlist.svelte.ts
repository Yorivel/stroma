/*
 * The mod list's menu and its actions (#42: the Explorer's menu, groups and keys, checked live): turning mods on and
 * off, tools (#65), Nexus Mods entries (#47) and updates (#46), requirements, separators, moving, renaming, deleting
 * and Clean Up Unused Mods. Moved out of Workbench.svelte in #66.
 */
import { copyText } from '#lib/dom.ts';
import { nameLines, nameProblem, plural, shortDate } from '#lib/format.ts';
import { entryOf, grouped } from '#lib/commands.ts';
import { picks } from '#lib/picks.svelte.ts';
import { confirm } from '#lib/tauri.ts';
import { CHOOSE_PLACES, fromBin, pastBin, TO_BIN } from './texts';
import {
  openAsks,
  unmet,
  type Ask,
  type Download,
  type Entry,
  type GameView,
  type MenuEntry,
  type ModConflicts,
  type ModFile,
  type ModUpdates,
  type ModWindowTab,
  type PickItem,
  type Requirement,
  type RequirementAction,
  type ListPlace,
} from '#lib/types.ts';
import type ModList from '#lib/components/ModList.svelte';
import { rulesChanged } from '#lib/rules.ts';
import type { PageGroup } from '#lib/pagegroups.ts';
import { changedBetween, entryRef, indexAt, keyOf, movedEnd, movedTogether, nudgeTarget, turnedBy } from '#lib/tree.ts';
import { targetOf, type Target, type Workbench } from './context';
import type { Downloads } from './downloads.svelte';
import type { GameMods } from './gamemods.ts';
import type { Installed, Installing } from './installing.svelte';
import { makerOf } from './outdated';
import { listsNamed, sharedBy, type ListLock } from './listlock.ts';
import type { Tools } from './tools.svelte';

/** What the mod list's actions need of the workbench besides the shared context. */
/** Whether it is a mod with a folder to show: not a separator, nor one whose folder is gone. */
const hasFolder = (e: Entry) => !e.isSeparator && !e.missing;

export interface ModListHost extends Workbench {
  readonly downloads: Downloads;
  readonly installing: Installing;
  /** The mods of the game's own folder, where some of the list's came from. */
  readonly gameMods: GameMods;
  /** The Tools view's list: a mod marked as a tool puts its program there (#56). */
  readonly tools: Tools;
  /** The open game runs: what changes its mods' files waits. */
  readonly running: boolean;
  readonly premium: boolean;
  /** Shows the open game's mods that wait for their files. */
  showRestore(): void;
  /** The shown game's name on Nexus Mods (null: not there, or not known yet). */
  readonly nexusDomain: string | null;
  /** The list, once shown (renaming and new separators happen in its rows). */
  readonly modList: ModList | undefined;
  readonly lock: ListLock;
  /** An edit of the open profile's list (its command, with the game and profile added). */
  edit(command: string, args: Record<string, unknown>, target?: Target | null): Promise<GameView | null>;
  /** Says that much changed in `target`, with Undo, until its next change. */
  offerUndo(message: string, target: Target): void;
  /** A command's menu entry, with its key. */
  command(id: string): MenuEntry;
  /** Fold All / Unfold All. */
  foldEntries(): MenuEntry[];
  openMod(mod: Entry, tab?: ModWindowTab): void;
  /** Shows a mod beside the list. */
  openLarge(mod: Entry): void;
  /** The open profile's conflicts, once they are read (null: they couldn't be, or another profile is open by then). */
  conflicts(target: Target): Promise<ModConflicts[] | null>;
  /** A mod's conflict entries: Show Conflicts, and (`one`: a single mod) its packed files' winners. */
  conflictEntries(mod: Entry): MenuEntry[];
  /** Whether a tool made the mod with other mods than there are now. */
  isOutdated(mod: string): boolean;
  /** Its note goes: what the tool made still does. */
  dismissOutdated(mod: string): void;
  /** "Show in Game Log": what the game's last run did with a mod; empty when the game has no log. */
  logEntries(mod: Entry): MenuEntry[];
  /** Asks which page of Nexus Mods a mod is from. */
  choosePage(mod: Entry): void;
  /** "Update to ..." of a mod with an update; empty without one. */
  modUpdate(name: string): MenuEntry[];
  /** The open files of these mods with changes not saved, by name. */
  unsavedIn(mods: string[]): string[];
  /** A mod's Mod.toml in an editor tab: one with a mistake is corrected there. */
  openRecord(mod: Entry): void;
}

/** Where an entry is in `list`: by its kind and name. */
const indexOf = (list: Entry[], of: Entry) =>
  list.findIndex((e) => e.isSeparator === of.isSeparator && e.name === of.name);

/** A profile's list as a move left it. */
interface Moved {
  target: Target;
  entries: Entry[];
}
const sameTarget = (a: Target, b: Target) => a.game === b.game && a.profile === b.profile;

/** A menu entry that does something; also a button's. */
type Action = { label: string; disabled: boolean; run: () => void };

/** A version to install in a mod's place; `checked`: the one it has. */
type Version = PickItem & { install: () => Promise<Installed | null> };
const item = (label: string, version: string | null, date: number, isInstalled: boolean) => ({
  label: version ?? label,
  description: [version && label, shortDate(date), isInstalled && 'installed'].filter(Boolean).join(', '),
  checked: isInstalled,
});

/** From how many mods on a change has a notification with Undo. */
const MANY = 10;

export class ModListActions {
  #host: ModListHost;

  constructor(host: ModListHost) {
    this.#host = host;
  }

  /** What the list's menu and the mod's window both offer of a mod. */
  readonly commands = {
    chooseParts: { label: 'Choose Parts...', run: (mod: Entry) => this.#host.installing.configureParts(mod) },
    rename: { label: 'Rename...', run: (mod: Entry) => void this.#host.modList?.rename(mod) },
    // (off for one whose folder is gone)
    reveal: {
      label: 'Reveal in File Explorer',
      enabled: (mods: Entry[]) => mods.some(hasFolder),
      run: (mods: Entry[]) => this.reveal(mods),
    },
    // (mods stay while the game reads them; a separator has no files)
    delete: {
      label: 'Delete',
      enabled: (mods: Entry[]) => !this.#host.running || mods.every((m) => m.isSeparator),
      run: (mods: Entry[]) => void this.delete(mods),
    },
  };

  /** The list's right-click menu: on `at` with `selected` (null: the empty area). */
  menu(at: Entry | null, selected: Entry[]): MenuEntry[] {
    const host = this.#host;
    // (on a separator a new mod comes first under it, so not above it)
    const newMod = {
      label: at && !at.isSeparator ? 'New Mod Above...' : 'New Mod...',
      disabled: host.running,
      run: () => this.newMod(at),
    };
    const addSeparator = {
      label: at ? 'New Separator Above...' : 'New Separator...',
      run: () => this.#newSeparator(at),
    };
    if (!at)
      return [
        host.command('install-mod'),
        host.command('clean-up-unused'),
        'separator',
        newMod,
        addSeparator,
        'separator',
        host.command('filter-mods'),
        'separator',
        ...host.foldEntries(),
        'separator',
        {
          label: 'Reveal in File Explorer',
          run: () => void host.call('reveal_mods', { game: host.current?.game.id, names: [] }),
        },
      ];
    const shown = this.#modsOf(selected);
    // (a separator with nothing but hidden mods: said so)
    const hidden = shown.length ? [] : selected.flatMap((e) => (e.isSeparator ? this.#group(e.name) : []));
    const mods = shown.length ? shown : hidden;
    const allOn = mods.length > 0 && mods.every((m) => m.enabled);
    const one = selected.length === 1;
    const several = !one || at.isSeparator;
    const turn = {
      label: hidden.length
        ? `Turn On ${plural(hidden.length, 'Hidden Mod')}`
        : `Turn ${allOn ? 'Off' : 'On'}${several ? ' All' : ''}`,
      keybinding: at.isSeparator ? undefined : 'Space',
      disabled: !mods.length,
      run: () => this.setEnabled(mods, !allOn),
    };
    const moveTo = { label: 'Move To', run: () => {}, submenu: this.#moveToEntries(selected) };
    const copyNames = {
      label: `Copy Name${one ? '' : 's'}`,
      keybinding: 'Ctrl+C',
      run: () => void copyText(selected.map((e) => e.name).join('\r\n')),
    };
    const renaming = [entryOf(this.commands.rename, at, 'F2'), ...host.installing.renameEntries(at)];
    const deleting = entryOf(this.commands.delete, selected, 'Del');
    if (!one) {
      const updates = this.#updatesOf(mods);
      const update = { label: `Update ${plural(updates.length, 'Mod')}`, run: () => this.updateFiles(mods) };
      const picked = selected.filter((e) => !e.isSeparator);
      return grouped(
        [...(updates.length ? [update] : []), turn, moveTo],
        mods.length ? this.#nexusOfSeveral(mods) : [],
        [newMod, addSeparator],
        at.isSeparator ? host.foldEntries() : [],
        [
          copyNames,
          ...(picked.length ? [entryOf(this.commands.reveal, picked, 'Shift+Alt+R')] : []),
          ...(picked.length === selected.length ? host.gameMods.backEntries(selected) : []),
          deleting,
        ],
      );
    }
    if (at.isSeparator)
      return grouped([turn, moveTo], [newMod, addSeparator], host.foldEntries(), [copyNames, ...renaming, deleting]);
    return grouped(
      [
        { label: 'Open', keybinding: 'Enter', run: () => host.openMod(at) },
        { label: 'Open Large', keybinding: 'Ctrl+Enter', run: () => host.openLarge(at) },
        ...(at.brokenRecord ? [{ label: 'Open Mod.toml', run: () => host.openRecord(at) }] : []),
      ],
      [...host.modUpdate(at.name), turn, moveTo, ...this.#togetherEntry(at)],
      // (what a mod needs now is never inside a submenu)
      [...this.#requirementEntries(at), ...this.#noteEntries(at)],
      [
        ...host.conflictEntries(at),
        ...host.logEntries(at),
        { label: 'Edit Notes', run: () => host.openMod(at, 'notes') },
        ...this.filesEntry(at),
        ...this.nexusEntry(at),
        ...host.gameMods.pageEntries(at),
      ],
      [newMod, addSeparator],
      [
        copyNames,
        entryOf(this.commands.reveal, selected, 'Shift+Alt+R'),
        ...renaming,
        ...host.gameMods.backEntries(selected),
        deleting,
      ],
    );
  }

  /** The menu of a page's files next to each other (#146): what is done with them together. */
  filesMenu({ id, files }: PageGroup): MenuEntry[] {
    const host = this.#host;
    const { downloads } = host;
    const [first] = files;
    const updates = this.#updatesOf(files);
    const allOn = files.every((e) => e.enabled);
    const update = { label: `Update ${plural(updates.length, 'File')}`, run: () => this.updateFiles(files) };
    return grouped(
      [
        { label: 'Open', keybinding: 'Enter', run: () => host.openMod(first) },
        { label: 'Open Large', keybinding: 'Ctrl+Enter', run: () => host.openLarge(first) },
      ],
      [
        ...(updates.length ? [update] : []),
        { label: `Turn ${allOn ? 'Off' : 'On'} All`, run: () => this.setEnabled(files, !allOn) },
        { label: 'Move To', run: () => {}, submenu: this.#moveToEntries(files) },
        ...this.#togetherEntry(first),
      ],
      host.nexusDomain ? [downloads.nexusMenu(downloads.pageEntries([{ id, version: first.version }]))] : [],
      [
        { label: 'New Mod Above...', disabled: host.running, run: () => this.newMod(first) },
        { label: 'New Separator Above...', run: () => this.#newSeparator(first) },
      ],
      [
        {
          label: 'Copy Names',
          keybinding: 'Ctrl+C',
          run: () => void copyText(files.map((e) => e.name).join('\r\n')),
        },
        entryOf(this.commands.reveal, files, 'Shift+Alt+R'),
        entryOf(this.commands.delete, files, 'Del'),
      ],
    );
  }

  /** Bring Together: a page's files that lie apart come to where `mod` is, as a group. */
  #togetherEntry(mod: Entry): MenuEntry[] {
    const list = this.#host.current?.entries ?? [];
    const files = mod.nexusId == null ? [] : list.filter((e) => !e.isSeparator && e.nexusId === mod.nexusId);
    const first = list.indexOf(files[0]);
    if (files.length < 2 || files.every((e, i) => list[first + i] === e)) return [];
    return [{ label: "Bring Page's Files Together", run: () => void this.#bringTogether(mod, files) }];
  }
  /** (asked first when mods win over others then that didn't before) */
  async #bringTogether(mod: Entry, files: Entry[]) {
    const target = targetOf(this.#host.current);
    if (!target || this.#bringing) return;
    this.#bringing = true;
    try {
      const conflicts = await this.#host.conflicts(target);
      if (this.#isOpen(target)) await this.#askTogether(mod, files, conflicts, target);
    } finally {
      this.#bringing = false;
    }
  }
  /** (reading the conflicts can take a while: the menu's entry chosen again meanwhile asks no second time) */
  #bringing = false;
  async #askTogether(mod: Entry, files: Entry[], conflicts: ModConflicts[] | null, target: Target) {
    const entries = this.#host.current?.entries ?? [];
    const place = (list: Entry[]) => indexOf(list, mod);
    const after = movedTogether(entries, files, place(entries));
    if (!after) return;
    const turned = turnedBy(entries, after, conflicts ?? []);
    const lines = turned.map((t) => `'${t.winner}' wins over '${t.loser}' (${plural(t.files, 'file')})`);
    const others = files.filter((e) => e !== mod).map((e) => e.name);
    const goOn =
      (conflicts && !lines.length) ||
      (await confirm(
        `Do you want to bring the ${files.length} files of its page together at '${mod.name}'?`,
        `${nameLines(others, 'file')}\n\n${
          conflicts
            ? `The lower mod wins, so after this:\n${nameLines(lines, 'change')}`
            : "This may change which mods win: the conflicts couldn't be read."
        }`,
        '&Bring Together',
      ));
    if (goOn && this.#isOpen(target)) await this.#moveMods(files, place, target);
  }

  /** The files of a page that were on when all of them were turned off, by game, profile and page. */
  #wereOn = new Map<string, string[]>();
  /** The checkbox of a page's group: turns all its files off, and on again those that were on. */
  toggleFiles = (files: Entry[]) => {
    const target = targetOf(this.#host.current);
    if (!target) return;
    const key = JSON.stringify([target.game, target.profile, files[0].nexusId]);
    const on = files.filter((e) => e.enabled);
    if (on.length) {
      const names = on.map((e) => e.name);
      this.#wereOn.set(key, names);
      return this.setEnabled(files, false);
    }
    const were = files.filter((e) => this.#wereOn.get(key)?.includes(e.name));
    this.setEnabled(were.length ? were : files, true);
  };

  #updatesOf = (files: Entry[]) =>
    this.#host.downloads.updatable.filter((u) => files.some((e) => e.name === u.modName));
  /** Updates those of these mods that have an update. */
  updateFiles = (files: Entry[]) => void this.#host.downloads.updateAll(this.#updatesOf(files));

  /** The Files submenu: what is done with a mod's own files, wherever a mod has a menu. */
  filesEntry(mod: Entry): MenuEntry[] {
    if (mod.missing) return [];
    const { installing, running } = this.#host;
    return [
      {
        label: 'Files',
        run: () => {},
        submenu: [
          mod.trouble?.kind === 'to-restore'
            ? { label: 'Get Its Files...', run: () => this.#host.showRestore() }
            : {
                label: CHOOSE_PLACES,
                disabled: running,
                run: () => void installing.sortFiles({ name: mod.name }),
              },
          ...(mod.parts ? [entryOf(this.commands.chooseParts, mod)] : []),
          ...installing.optionsEntries(mod),
          ...this.reinstallEntry(mod),
          ...this.versionEntry(mod),
          this.#toolEntry(mod),
        ],
      },
    ];
  }

  /** Installs a mod again from the archive it came from, if that is still there. */
  reinstallEntry(mod: Entry): Action[] {
    const { downloads, installing, running } = this.#host;
    const own = downloads.holding(mod.name)?.archives.find((a) => a.installed.includes(mod.name));
    if (!own) return [];
    const run = async () => {
      const target = targetOf(this.#host.current);
      if (target && (await this.#host.lock.mayChangeFiles(target, [mod.name])))
        await installing.install([downloads.archive(own.file)], { replace: mod.name, target });
    };
    return [{ label: 'Reinstall', disabled: running, run: () => void run() }];
  }

  /** Another version of a mod in its place (VS Code's Install Specific Version..., extensionsActions.ts:1462): the way
   *  back after an update that went wrong. */
  versionEntry(mod: Entry): Action[] {
    const { downloads, nexusDomain, running } = this.#host;
    const others = downloads.holding(mod.name)?.archives.some((a) => !a.installed.includes(mod.name));
    if (!others && !(mod.nexusId != null && nexusDomain)) return [];
    return [{ label: 'Install Another Version...', disabled: running, run: () => void this.#chooseVersion(mod) }];
  }

  /** The versions of a mod to install in its place: its archives, then its page's other files, the same file's first. */
  async #chooseVersion(mod: Entry) {
    const host = this.#host;
    const { downloads, installing } = host;
    const into = downloads.openPlace();
    const target = targetOf(host.current);
    if (!target) return;
    const download = downloads.holding(mod.name);
    const id = mod.nexusId ?? null;
    if (id !== null && into) await downloads.readFiles(id);
    const files = (id !== null && into && downloads.files[id]) || [];
    const archives = [...(download?.archives ?? [])].sort((a, b) => b.modified - a.modified);
    const fileOf = (fileId: number | null) => files.find((f) => f.fileId === fileId);
    const own = archives.find((a) => a.installed.includes(mod.name));
    const installed = own?.fileId ?? download?.installed.find((i) => i.name === mod.name)?.fileId ?? null;
    const group = fileOf(installed)?.groupId ?? null;
    const isSame = (f: ModFile) => group !== null && f.groupId === group;
    const here: Version[] = archives.map((a) => ({
      ...item(a.title, a.version, fileOf(a.fileId)?.date ?? a.modified, a === own),
      id: a.file,
      install: () => installing.install([downloads.archive(a.file)], { replace: mod.name, target }),
    }));
    const there: Version[] = files
      .filter((f) => !archives.some((a) => a.fileId === f.fileId) && !['REMOVED', 'DELETED'].includes(f.category))
      .sort((a, b) => Number(isSame(b)) - Number(isSame(a)) || b.date - a.date)
      .map((f) => ({
        ...item(f.name, f.version, f.date, f.fileId === installed),
        id: `${f.fileId}`,
        install: () => downloads.getFile(id!, f.fileId, { replace: mod.name, into: into!, name: mod.name }),
      }));
    if (here[0]) here[0].separator = 'downloaded';
    if (there[0]) there[0].separator = host.premium ? 'on Nexus Mods' : 'on Nexus Mods, from its page';
    const read = id === null ? null : downloads.filesOf(id);
    if (read?.state === 'failed')
      host.notify('warning', `Couldn't read ${mod.name}'s files on Nexus Mods: ${read.why}`);
    const items = [...here, ...there];
    if (!items.length) return;
    host.ask({
      placeholder: `Select the version of ${mod.name} to install`,
      noMatches: 'No matching versions',
      matchOnDescription: true,
      items,
      onpick: (picked) =>
        void this.#installVersion(
          mod,
          target,
          items.find((v) => v.id === picked.id)!,
        ),
    });
  }
  /** (extensionsWorkbenchService.ts: a version that was picked isn't updated by itself) */
  async #installVersion(mod: Entry, target: Target, version: Version) {
    const done = await version.install();
    if (!done?.installed.length || mod.updates !== 'auto' || version.checked) return;
    await this.#host.edit('set_mod_updates', { names: [mod.name], updates: null }, target);
    this.#host.notify('info', `Auto Update is off for '${mod.name}', so that this version stays.`);
  }

  // A mod's updates (#46): VS Code's Auto Update (its extension menu's "0_update" group; Premium only here, as a
  // free account's update needs the file's page) and Ignore Updates (the update isn't shown; the row says so).
  // Mod.toml keeps the choice, and an update keeps it.
  updateEntries(mods: { name: string; updates?: ModUpdates | null }[]): MenuEntry[] {
    const { downloads } = this.#host;
    /** Ticked when it is so for all of them; those that aren't yet follow. */
    const choice = (label: string, to: ModUpdates) => {
      const checked = mods.every((m) => m.updates === to);
      const names = mods.filter((m) => checked || m.updates !== to).map((m) => m.name);
      const run = async () => {
        await this.#host.edit('set_mod_updates', { names, updates: checked ? null : to });
        await downloads.load();
      };
      return { label, checked, run };
    };
    const [{ name }] = mods;
    const again = async () => {
      await this.#host.edit('ask_update_again', { name });
      await downloads.load();
    };
    return [
      ...(this.#host.premium ? [choice('Auto Update', 'auto')] : []),
      choice('Ignore Updates', 'ignore'),
      ...(mods.length === 1 && downloads.updateOf(name)?.answered ? [{ label: 'Ask Again', run: again }] : []),
    ];
  }

  /** A mod's Nexus Mods submenu (#47): its page; tracking and endorsing it while someone is signed in; its updates. */
  nexusEntry(mod: Entry): MenuEntry[] {
    const { downloads, nexusDomain } = this.#host;
    if (!nexusDomain) return [];
    const id = mod.nexusId ?? null;
    const choose = {
      label: `${id === null ? 'Choose' : 'Change'} Its Page...`,
      disabled: mod.missing || !!mod.brokenRecord,
      run: () => this.#host.choosePage(mod),
    };
    if (id === null) return [downloads.nexusMenu([choose])];
    return [
      downloads.nexusMenu(downloads.pageEntries([{ id, version: mod.version }]), this.updateEntries([mod]), [choose]),
    ];
  }
  /** The same of several mods: those that have a page. */
  #nexusOfSeveral(mods: Entry[]): MenuEntry[] {
    const { downloads, nexusDomain } = this.#host;
    const there = mods.filter((m) => m.nexusId != null);
    if (!nexusDomain || !there.length) return [];
    const pages = there.map((m) => ({ id: m.nexusId!, version: m.version }));
    return [downloads.nexusMenu(downloads.pageEntries(pages), this.updateEntries(there))];
  }

  /** Does something about a requirement of mod `name`'s (the mod page's buttons, the mod list's menu). */
  runRequirement(name: string, r: Requirement, action: RequirementAction) {
    const host = this.#host;
    const installed = host.current?.entries.find((e) => !e.isSeparator && e.name === r.installed);
    if (action === 'switch-on' && installed) this.setEnabled([installed], true);
    else if (action === 'get' && r.nexusId != null) void host.downloads.getMod(r.nexusId);
    else if (action === 'open' && r.url) void host.call('open_link', { url: r.url });
    else if (action === 'ignore' || action === 'warn') void this.#ignoreRequirement(name, r, action === 'ignore');
  }

  async #ignoreRequirement(name: string, { nexusId }: Requirement, ignore: boolean) {
    if (nexusId != null) await this.#host.edit('ignore_requirement', { name, nexusId, ignore });
  }

  /** A download's installed mod in the open profile (its page's requirements stand as they do for it). */
  profileModOf(d: Download): Entry | undefined {
    return this.#host.current?.entries.find((e) => !e.isSeparator && d.installed.some((i) => i.name === e.name));
  }

  /** The mods among `entries`, those that show under a separator counted in, each once. */
  #modsOf = (entries: Entry[]) => [
    ...new Set(entries.flatMap((e) => (e.isSeparator ? this.#shownUnder(e) : [e])).filter((e) => !e.isSeparator)),
  ];
  /** (what the list hides isn't changed with the rest: nobody would see it) */
  #shownUnder = (separator: Entry) => this.#group(separator.name).filter((e) => !this.#host.modList?.isHidden(e));
  /** Turns all of them on, or off when they all are on. */
  turn(entries: Entry[]) {
    const mods = this.#modsOf(entries);
    if (mods.length) this.setEnabled(mods, !mods.every((m) => m.enabled));
  }

  setEnabled(mods: Entry[], enabled: boolean) {
    const names = mods.filter((m) => m.enabled !== enabled).map((m) => m.name);
    if (names.length) void this.#setEnabled(names, enabled);
  }
  async #setEnabled(names: string[], enabled: boolean, target = targetOf(this.#host.current)) {
    if (!target || !(await this.#host.edit('set_mod_enabled', { names, enabled }, target))) return;
    if (names.length >= MANY) this.#host.offerUndo(`Turned ${enabled ? 'on' : 'off'} ${names.length} mods.`, target);
  }

  /** Whether the open profile's last change can be undone, or with `redo` made again. */
  canUndo(redo: boolean): boolean {
    const { current, running } = this.#host;
    return !running && !!(redo ? current?.canRedo : current?.canUndo);
  }

  /** Undoes the last change to `target`'s list, or with `redo` makes it again (the core keeps the last 50 until Stroma
   *  closes); what it changed is selected and shown. `rulesShow`: the tab shows the rules, so nothing is said of them. */
  async undo(redo = false, target = targetOf(this.#host.current), rulesShow = false) {
    if (!target || this.#host.running) return;
    const before = this.#isOpen(target) ? this.#host.current : undefined;
    const view = await this.#host.edit('undo', { redo }, target);
    if (!view || !before || !this.#isOpen(target)) return;
    // (rules move nothing in the list: said in words)
    const rules = !rulesShow && rulesChanged(before.rules, view.rules, redo);
    if (rules) this.#host.notify('info', rules);
    const changed = changedBetween(before.entries, view.entries);
    if (changed.length) await this.#host.modList?.showMoved(changed, redo ? 'Redone' : 'Undone');
  }

  reveal(mods: Entry[]) {
    const names = mods.filter(hasFolder).map((m) => m.name);
    if (names.length) void this.#host.call('reveal_mods', { game: this.#host.current?.game.id, names });
  }

  rename(entry: Entry, name: string) {
    void this.#host.edit(entry.isSeparator ? 'rename_separator' : 'rename_mod', { old: entry.name, new: name });
  }

  /** Delete: separators go at once (their mods stay); mods are asked about first, as the Explorer asks
   *  (fileActions.ts getMoveToTrashMessage), and go to the Recycle Bin. */
  async delete(list: Entry[]) {
    const target = targetOf(this.#host.current);
    if (!target) return;
    const entries = list.filter((e) => !e.isSeparator);
    const mods = entries.map((e) => e.name);
    if (mods.length && this.#waitsForGame(target)) return;
    // (a mod that is off in a locked list is none of it)
    const { lock } = this.#host;
    if (list.some((e) => e.isSeparator || e.enabled) && !lock.mayChange(target)) return;
    if (mods.length) {
      const lists = await lock.listsWith(target.game, mods);
      if (!lists) return;
      const held = [...new Set(lists.flatMap((l) => l.mods))];
      const said = held.map((name) => `'${name}'`).join(', ');
      const why = held.length ? `${listsNamed(lists)} ${lists.length === 1 ? 'uses' : 'use'} ${said}. ` : '';
      const detail = why && `${why[0].toUpperCase()}${why.slice(1)}${sharedBy(lists)}`;
      const areGone = entries.every((e) => e.missing);
      if (!(await this.#sureToDelete(mods, detail, areGone))) return;
      if (held.length && !(await lock.agree(target, held))) return;
    }
    const labels = list.filter((e) => e.isSeparator).map((e) => e.name);
    if (labels.length) await this.#host.edit('remove_separators', { labels }, target);
    if (mods.length) await this.#host.edit('delete_mods', { names: mods }, target);
  }

  /** Whether deleting mods waits for the game to end, which is said then (the Del key has no greyed entry). */
  #waitsForGame(target: Target): boolean {
    const { running, current } = this.#host;
    if (!running || !current || current.game.id !== target.game) return false;
    this.#host.notify('info', `${current.game.name} is running: its mods can be deleted once it is closed.`);
    return true;
  }

  /** Clean Up Unused Mods: the mods no profile has on, to tick on a card. A tick deletes: those an
   *  update left behind (`outdated`: name, why) come first, ticked and said so, the others aren't ticked. The ticked go
   *  to the Recycle Bin, after the question. After a collection's update (`outdated` given) it shows only when one of those
   *  is unused. */
  async cleanUpUnused(outdated?: Record<string, string>, target = targetOf(this.#host.current)) {
    const host = this.#host;
    if (!target) return;
    const names = await host.call<string[]>('unused_mods', { game: target.game });
    if (!names) return;
    const old = (n: string) => outdated?.[n];
    if (outdated && !names.some(old)) return;
    if (!names.length) return host.notify('info', 'Every mod is on in a profile: none to clean up.');
    if (this.#waitsForGame(target)) return;
    const sorted = [...names.filter(old), ...names.filter((n) => !old(n))];
    const these = names.length === 1 ? "This mod isn't" : `These ${names.length} mods aren't`;
    const gone = await picks.many({
      title: 'Clean Up Unused Mods',
      detail: `${these} on in any profile. The ones you tick go to the Recycle Bin.${pastBin()}`,
      rows: sorted.map((n) => ({
        id: n,
        label: n,
        icon: old(n) ? 'history' : 'package',
        description: old(n),
        picked: !!old(n),
      })),
      accept: (n) => (n ? `Delete ${plural(n, 'Mod')}` : 'Delete'),
    });
    // (the card named them: only what it can't know is asked, and the game may have started meanwhile)
    if (!gone || this.#waitsForGame(target)) return;
    if (host.unsavedIn(gone).length && !(await this.#sureToDelete(gone, 'No profile has these mods on.'))) return;
    await host.edit('delete_mods', { names: gone }, target);
  }

  /** Rename Mods to Their Nexus Pages: the mods Stroma named after their files (Main File, Triss...) with their
   *  pages' names, on a card, all ticked; the ticked ones are renamed. Names the user gave never
   *  show. `once`: the offer after the pages were first read, silent when there is nothing to rename. Answers whether
   *  the question was settled (false: the names couldn't be read). */
  async renameToPages(once = false): Promise<boolean> {
    const host = this.#host;
    const target = targetOf(host.current);
    if (!target) return false;
    const renames = await host.call<[string, string][]>('page_renames', { game: target.game });
    if (!renames) return false;
    if (!renames.length) {
      if (!once) host.notify('info', "Every mod Stroma named after its file already has its Nexus page's name.");
      return true;
    }
    const picked = await picks.many({
      title: 'Rename Mods to Their Nexus Pages',
      detail: `${plural(renames.length, 'mod')} still ${renames.length === 1 ? 'has its' : 'have their'} file's name. Names you gave are never offered.`,
      rows: renames.map(([old, now]) => ({
        id: old,
        label: now,
        icon: 'package',
        description: `now ${old}`,
        picked: true,
      })),
      accept: (n) => (n ? `Rename ${plural(n, 'Mod')}` : 'Rename'),
    });
    for (const [old, now] of renames)
      if (picked?.includes(old)) await host.edit('rename_mod', { old, new: now }, target);
    return true;
  }

  /** The mods under a separator, up to the next one. */
  #group(label: string): Entry[] {
    const list = this.#host.current?.entries ?? [];
    const at = list.findIndex((e) => e.isSeparator && e.name === label);
    const next = list.findIndex((e, i) => i > at && e.isSeparator);
    return at < 0 ? [] : list.slice(at + 1, next < 0 ? undefined : next);
  }

  /** Use as a Tool (#65): where a mod's files go when it is a program to run, and its program joins the tools (#56);
   *  Not a Tool takes its programs out again. */
  #toolEntry(mod: Entry): MenuEntry {
    const host = this.#host;
    const marked = () => host.current?.entries.find((e) => !e.isSeparator && e.name === mod.name)?.tool;
    const mark = async (tool: 'own' | 'game') => {
      if (mod.tool === tool) return;
      const target = targetOf(host.current);
      await host.edit('set_mod_tool', { name: mod.name, tool });
      if (tool === 'own' && marked() === 'own') await host.installing.asToolFiles(mod.name, target);
      if (!mod.tool && marked()) await host.tools.addModTool(mod.name);
    };
    const unmark = async () => {
      await host.edit('set_mod_tool', { name: mod.name, tool: null });
      if (!marked()) await host.tools.removeModTools(mod.name);
    };
    return {
      label: 'Use as a Tool',
      disabled: host.running,
      run: () => {},
      submenu: [
        // (the game gets none of its files; or it gets them, for a tool that has to sit beside the game)
        { label: 'Run from Its Own Folder', checked: mod.tool === 'own', run: () => void mark('own') },
        { label: "Run from the Game's Folder", checked: mod.tool === 'game', run: () => void mark('game') },
        ...(mod.tool ? ['separator' as const, { label: 'Not a Tool', run: () => void unmark() }] : []),
      ],
    };
  }

  /** What puts right something a mod's author asks for: switching the other mod on or off, or a move beside it. */
  #askFix(mod: Entry, { kind, with: other, left }: Ask): MenuEntry[] {
    const entry = this.#host.current?.entries.find((e) => !e.isSeparator && e.name === other);
    if (!entry || (kind === 'needs' && left)) return []; // (it isn't installed, or it is on and left out itself)
    if (kind === 'needs') return [{ label: `Turn On ${entry.name}`, run: () => this.setEnabled([entry], true) }];
    if (kind === 'conflicts') return [{ label: `Turn Off ${entry.name}`, run: () => this.setEnabled([entry], false) }];
    return kind === 'below'
      ? [{ label: `Move Below ${entry.name}`, run: () => void this.moveBelow(mod.name, entry.name) }]
      : [{ label: `Move Above ${entry.name}`, run: () => void this.move([mod], entry) }];
  }

  /** What says something of a mod until it is dismissed: made with other mods, changed by its update. */
  #noteEntries = (mod: Entry): MenuEntry[] => [
    ...this.#outdatedEntries(mod),
    ...(mod.updateNote
      ? [{ label: 'Dismiss Update Note', run: () => void this.#host.edit('dismiss_update_note', { name: mod.name }) }]
      : []),
  ];

  /** The menu entries of a mod that a tool made with other mods than there are now: the tool again, or no more note. */
  #outdatedEntries({ name }: Entry): MenuEntry[] {
    const { tools } = this.#host;
    if (!this.#host.isOutdated(name)) return [];
    const maker = makerOf(tools.list, name);
    const again = {
      label: `Run ${tools.name(maker)} Again`,
      disabled: !!tools.problem(maker),
      run: () => void tools.run(maker),
    };
    return [
      ...(maker >= 0 ? [again] : []),
      { label: 'Dismiss Outdated Note', run: () => this.#host.dismissOutdated(name) },
    ];
  }

  /** A mod's menu entries for its requirements that are turned off, and for what its author asks for: Turn On, or a
   *  move, for each, and Ignore Requirements (ticked: not warned about). None when it has none. */
  #requirementEntries(mod: Entry): MenuEntry[] {
    const off = (mod.requirements ?? []).filter((r) => (r.state === 'off' && !r.optional) || r.state === 'ignored');
    const asks = mod.enabled ? (mod.asks ?? []) : [];
    if (!off.length && !asks.length) return [];
    const fixes = unmet(mod).map((r) => ({
      label: `Turn On ${r.name}`,
      run: () => this.runRequirement(mod.name, r, 'switch-on'),
    }));
    const ignoreAsk = ({ name }: Ask, ignore: boolean) =>
      this.#host.edit('ignore_relation', { name: mod.name, other: name, ignore });
    const isNamed = (name: string) => (one: { name: string }) => one.name.toLowerCase() === name.toLowerCase();
    // (one its page and its files both ask for is one entry, which sees to both)
    const ignore = off.map((r) => {
      const ask = asks.find(isNamed(r.name));
      const checked = r.state === 'ignored' && (ask?.ignored ?? true);
      const run = async () => {
        if ((r.state === 'ignored') === checked) await this.#ignoreRequirement(mod.name, r, !checked);
        if (ask && ask.ignored === checked) await ignoreAsk(ask, !checked);
      };
      return { label: r.name, checked, run: () => void run() };
    });
    for (const ask of asks) {
      if (ignore.some((one) => one.label.toLowerCase() === ask.name.toLowerCase())) continue;
      ignore.push({ label: ask.name, checked: ask.ignored, run: () => void ignoreAsk(ask, !ask.ignored) });
    }
    return [
      ...openAsks(mod).flatMap((ask) => this.#askFix(mod, ask)),
      ...fixes,
      { label: 'Ignore Requirements', run: () => {}, submenu: ignore },
    ];
  }

  /** New Mod...: an empty one, for files of the user's own or what a tool writes, named in place: above the row it was asked
   *  on, or first under a separator (the end of the list from anywhere else). */
  newMod(at: Entry | null) {
    const { current, modList } = this.#host;
    if (!current) return;
    const below = at?.isSeparator && current.entries[indexOf(current.entries, at) + 1];
    void modList?.newRow('mod', at?.isSeparator ? below || null : at);
  }
  /** Makes it, once it has its name. */
  makeMod = (name: string, above: Entry | null) =>
    void this.#host.edit('new_mod', { name, above: above && entryRef(above) });

  /** New Separator...: a new row above the row it was asked on (the end of the list from the empty area), named in
   *  place (#42). */
  #newSeparator(above: Entry | null) {
    if (this.#host.current) void this.#host.modList?.newRow('separator', above);
  }

  /** The moves by key so far: each starts from the list the one before it left. */
  #nudges: Promise<Moved | null> = Promise.resolve(null);
  /** Alt+Up and Alt+Down: the entries one row up (`by` -1) or down (1), together; at the list's end they stay. */
  async nudge(entries: Entry[], by: -1 | 1): Promise<void> {
    const { current, modList } = this.#host;
    const target = targetOf(current);
    if (!current || !target) return;
    const folded = new Set(
      current.entries.flatMap((e) => (e.isSeparator && modList?.isFolded(e.name) ? [e.name] : [])),
    );
    const place = (list: Entry[]) => {
      const at = entries.map((e) => indexOf(list, e)).filter((i) => i >= 0);
      return at.length ? nudgeTarget(list, at, by, folded, (e) => !!modList?.isHidden(e)) : null;
    };
    // (its turn may come with another profile open: it goes on in its own, from what the move before it left)
    this.#nudges = this.#nudges.then((before) => {
      const left = before && sameTarget(before.target, target) ? before.entries : current.entries;
      const open = this.#isOpen(target) ? this.#host.current?.entries : undefined;
      return this.#moveMods(entries, place, target, open ?? left);
    });
    await this.#nudges;
  }

  #isOpen(target: Target): boolean {
    const open = targetOf(this.#host.current);
    return !!open && sameTarget(open, target);
  }

  /** Moves entries together above `above` (null: to the end): what a drag in the list does. */
  move(entries: Entry[], above: Entry | null): Promise<unknown> {
    return this.#moveMods(entries, (list) => (above ? indexOf(list, above) : list.length));
  }

  /** Moves mods, by name, to a place in the open profile's list. */
  moveTo(names: string[], place: ListPlace): Promise<unknown> {
    const mods = this.#host.current?.entries.filter((e) => !e.isSeparator && names.includes(e.name)) ?? [];
    return this.#moveMods(mods, (list) => indexAt(list, place));
  }

  /** Moves the open profile's mod `name` right below `other`, which it wins over then. */
  async moveBelow(name: string, other: string): Promise<void> {
    const mods = this.#host.current?.entries.filter((e) => !e.isSeparator && e.name === name) ?? [];
    if (!mods.length) return; // (gone since the conflicts were read)
    await this.#moveMods(mods, (list) => {
      const at = list.findIndex((e) => !e.isSeparator && e.name === other);
      return at < 0 ? null : at + 1;
    });
  }

  /** Moves entries together, in the order the list has them, to where `place` says in the list as it is (the index they go before; null: they
   *  stay); the mods moved are selected and shown. Answers the list as it is then. */
  async #moveMods(
    mods: Entry[],
    place: (list: Entry[]) => number | null,
    target = targetOf(this.#host.current),
    now = this.#host.current?.entries ?? [],
  ): Promise<Moved | null> {
    if (!target) return null;
    const to = place(now);
    if (to !== null && movedTogether(now, mods, to)) {
      const view = await this.#host.edit(
        'move_entries',
        { entries: mods.map(entryRef), above: now[to] ? entryRef(now[to]) : null },
        target,
      );
      if (!view) return null;
      now = view.entries;
    }
    if (this.#isOpen(target)) await this.#host.modList?.showMoved(mods);
    return { target, entries: now };
  }

  /** Move To's submenu: the top (first in the first separator's group), the bottom, or after a mod or separator. A separator
   *  takes its mods along, so it goes between groups only. */
  #moveToEntries(mods: Entry[]): MenuEntry[] {
    const groups = mods.some((m) => m.isSeparator);
    const top = (list: Entry[]) => (groups ? list.findIndex((e) => e.isSeparator) : list[0]?.isSeparator ? 1 : 0);
    return [
      { label: 'Up', keybinding: 'Alt+UpArrow', run: () => void this.nudge(mods, -1) },
      { label: 'Down', keybinding: 'Alt+DownArrow', run: () => void this.nudge(mods, 1) },
      'separator',
      { label: 'Top', run: () => void this.#moveMods(mods, top) },
      { label: 'Bottom', run: () => void this.#moveMods(mods, (list) => list.length) },
      'separator',
      { label: groups ? 'Separator...' : 'Mod or Separator...', run: () => this.#moveAfter(mods, groups) },
    ];
  }

  /** Move To > Mod or Separator...: the mods go right after the one picked (first in a separator's group; `groups`: after that
   *  group). */
  #moveAfter(mods: Entry[], groups: boolean) {
    const list = this.#host.current?.entries ?? [];
    const moving = new Set(mods.map(keyOf));
    let group = '';
    const items = list.flatMap((e) => {
      if (e.isSeparator) group = e.name;
      if (moving.has(keyOf(e)) || (groups && !e.isSeparator)) return [];
      return [
        e.isSeparator
          ? { id: `s:${e.name}`, label: e.name, icon: 'symbol-namespace' }
          : { id: `m:${e.name}`, label: e.name, description: group },
      ];
    });
    this.#host.ask({
      placeholder: groups
        ? `Move ${mods.length === 1 ? mods[0].name : `these ${mods.length} rows`} after which separator's mods?`
        : `Move ${mods.length === 1 ? mods[0].name : `${mods.length} mods`} after which mod or separator?`,
      items,
      onpick: (item) =>
        this.#moveMods(mods, (now) => {
          const separator = item.id.startsWith('s:');
          const at = now.findIndex((e) => e.isSeparator === separator && e.name === item.id.slice(2));
          return groups && at >= 0 ? movedEnd(now, at) : at + 1;
        }),
    });
  }

  /** The question before mods go to the Recycle Bin (`why`: a line on why these, first). */
  #sureToDelete(mods: string[], why = '', areGone = false) {
    const unsaved = this.#host.unsavedIn(mods);
    return confirm(
      mods.length === 1
        ? `Are you sure you want to delete '${mods[0]}'?`
        : `Are you sure you want to delete the following ${mods.length} mods?`,
      `${why ? why + '\n\n' : ''}${mods.length > 1 ? nameLines(mods, 'mod') + '\n\n' : ''}${
        mods.length === 1 ? 'It leaves' : 'They leave'
      } every profile. ${areGone ? 'Nothing goes to the Recycle Bin, as no files are left.' : fromBin(mods.length)}${
        unsaved.length ? `\n\nYour changes to ${unsaved.join(', ')} aren't saved and will be lost.` : ''
      }`,
      areGone ? '&Delete' : TO_BIN,
    );
  }
}
