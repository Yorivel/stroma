/*
 * A profile's own saves, settings (#74; core: profile_folders.rs) and Game Output (#147; core: own_output.rs): the entries every menu of a profile has (its
 * row's right-click, the Profiles view's "..."), and the questions they ask: how its own start (empty, a copy of the
 * shared ones, the ones it kept), what happens to them when it shares the game's again (kept aside, or moved into the
 * shared ones, or deleted), and a confirm when copying would replace some there, naming them. Also the Saves view's rows and menus
 * (the profile's saves and settings files, its own or the shared ones).
 */
import { picks } from '#lib/picks.svelte.ts';
import { bytes, fullTime, nameLines, plural, shortTime } from '#lib/format.ts';
import { isTextFile } from '#lib/textfiles.ts';
import type { TreeRow } from '#lib/tree.ts';
import type { Target } from './context';
import { fromBin, TO_BIN } from './texts';
import type { GameView, MadeThen, MenuEntry, NeededPlugin, OwnKind, Profile, SaveItem, SavesView } from '#lib/types.ts';

/** What the entries need of the workbench. */
export interface OwnHost {
  /** The shown game's profiles. */
  readonly profiles: Profile[];
  /** The shown game runs: nothing changes meanwhile. */
  readonly running: boolean;
  /** Asks; whether the user went on. */
  confirm(message: string, detail: string, button: string): Promise<boolean>;
  /** The open profile: taken when something is asked for, and kept until it is done. */
  readonly target: Target | null;
  /** A change to a game, answered with its view (Workbench's `edit`). */
  edit(command: string, args: Record<string, unknown>, target: Target | null): Promise<unknown>;
  /** The names of what copying `from`'s `kind` (`paths`: these alone) to another profile (`to`; null: the shared ones)
   *  would replace (core: commands::replaced_saves); null when that can't be told, which was said. */
  replaced(
    target: Target | null,
    kind: OwnKind,
    from: string,
    to: string | null,
    paths?: string[],
  ): Promise<string[] | null>;
  /** Shows a folder in Explorer. */
  reveal(name: string, kind: OwnKind): void;
  /** Opens a settings file, as the profile `target` has it, in an editor tab. */
  openText(target: Target | null, name: string): void;
  /** A Saves view action on files of the profile `target` (core: commands::save_action): shown in Explorer, to the
   *  Recycle Bin, or copied to another profile (`to`; null: the shared saves). */
  act(
    target: Target | null,
    files: SaveFile[],
    action: 'reveal' | 'delete' | 'copy-to',
    to?: string | null,
  ): Promise<void>;
}

/** A save or settings file, as the core takes it. */
export interface SaveFile {
  kind: OwnKind;
  path: string;
}

/** `many`: said of it as of several. */
const WORDS: Record<OwnKind, { title: string; word: string; many: boolean }> = {
  saves: { title: 'Saves', word: 'saves', many: true },
  settings: { title: 'Settings', word: 'settings', many: true },
  output: { title: 'Game Output', word: 'Game Output', many: false },
};

/** What a kind is called in a sentence. */
export const ownWord = (kind: OwnKind) => WORDS[kind].word;
/** Its sign at a profile that has its own. */
export const OWN_ICONS: Record<OwnKind, string> = { saves: 'save', settings: 'settings-gear', output: 'output' };

/** Own Saves / Own Settings / Own Game Output switched, with the question it takes. */
export function toggleOwn(host: OwnHost, profile: Profile, kind: OwnKind) {
  const own = profile.own.find((o) => o.kind === kind);
  if (own) void (own.on ? turnOff : turnOn)(host, profile.name, kind, own.kept);
}

/** The profile's own-folder entries, for the kinds its game names. */
export function ownEntries(host: OwnHost, profile: Profile): MenuEntry[] {
  if (!profile.own.length) return [];
  const toggles: MenuEntry[] = profile.own.map((own) => ({
    label: `Own ${WORDS[own.kind].title}`,
    checked: own.on,
    disabled: host.running,
    run: () => toggleOwn(host, profile, own.kind),
  }));
  const opens: MenuEntry[] = profile.own.map((own) => ({
    label: `Open ${WORDS[own.kind].title} Folder`,
    run: () => host.reveal(profile.name, own.kind),
  }));
  const copy: MenuEntry[] = profile.own.some((o) => o.kind === 'saves')
    ? [copyTo(host, profile, 'Copy Saves To', (to) => void copySaves(host, profile.name, to))]
    : [];
  return [...toggles, 'separator', ...opens, ...copy];
}

const ownSaves = (p: Profile) => !!p.own.find((o) => o.kind === 'saves')?.on;

/** A Copy ... To submenu of profile's saves: the other profiles, and the shared saves when it has its own. Of Stroma's
 *  copies (`profile` null): every profile that has its own, and the shared saves. */
function copyTo(host: OwnHost, profile: Profile | null, label: string, run: (to: string | null) => void): MenuEntry {
  // (shared saves to a profile sharing them too would copy them onto themselves)
  const targets = host.profiles.filter((p) =>
    profile ? p.name !== profile.name && (ownSaves(profile) || ownSaves(p)) : ownSaves(p),
  );
  const shared = !profile || ownSaves(profile);
  return {
    label,
    // (nowhere to copy to: the only profile, sharing the game's saves)
    disabled: host.running || (!targets.length && !shared),
    run: () => {},
    submenu: [
      ...targets.map((p) => ({ label: p.name, run: () => run(p.name) })),
      ...(shared
        ? [...(targets.length ? ['separator' as const] : []), { label: 'Shared Saves', run: () => run(null) }]
        : []),
    ],
  };
}

/** What an own one that starts empty begins with. */
const EMPTY: Record<OwnKind, { label: string; description: string }> = {
  saves: { label: 'Start Empty', description: 'No saves: a new game.' },
  settings: { label: "Start with the Game's Defaults", description: 'The game writes them anew.' },
  output: { label: 'Start Empty', description: 'The game, its mods and tools write anew what they need.' },
};

/** One turned on: how they start (the kept ones offered when there are some). */
async function turnOn(host: OwnHost, name: string, kind: OwnKind, kept: boolean) {
  const { target } = host;
  const { title, word, many } = WORDS[kind];
  const start = await picks.one({
    title: `Own ${title} for ${name}`,
    detail: `How should ${many ? 'they' : 'it'} start? The other profiles' ${word} ${many ? 'stay as they are' : 'stays as it is'}.`,
    rows: [
      { id: 'empty', ...EMPTY[kind] },
      {
        id: 'copy',
        label: `Copy the Current ${title}`,
        description: `The shared ${word}, as ${many ? 'they are' : 'it is'} now.`,
      },
      ...(kept ? [{ id: 'kept', label: `Use the Kept ${title}`, description: `The ${word} it had before.` }] : []),
    ],
    accept: 'Turn On',
  });
  if (start) await host.edit('set_own_folders', { name, kind, on: true, start }, target);
}

/** One turned off: kept aside, moved into the shared ones, or deleted. */
async function turnOff(host: OwnHost, name: string, kind: OwnKind, kept: boolean) {
  const { target } = host;
  const { title, word, many } = WORDS[kind];
  const them = many ? 'Them' : 'It';
  const what = await picks.one({
    title: `Turn Off Own ${title} for ${name}`,
    detail: `It shares the game's ${word} again. What happens to its own?`,
    rows: [
      {
        id: 'keep',
        label: `Keep ${them} Aside`,
        description:
          `To use when Own ${title} is turned on again.` +
          (kept ? ` The ${many ? 'ones' : 'one'} kept before ${many ? 'go' : 'goes'} to the Recycle Bin.` : ''),
      },
      {
        id: 'merge',
        label: `Move ${them} into the Shared ${title}`,
        description:
          'Asks first when some there have the same names.' +
          (kind === 'saves' ? ' Without the mods it was made with, a save may not load, or miss things.' : ''),
      },
      { id: 'delete', label: `Delete ${them}`, description: 'To the Recycle Bin.' },
    ],
    accept: 'Turn Off',
  });
  if (what) await off(host, target, name, kind, what);
}

/** Asks before a copy replaces what is there by the same name, naming it; goes on unasked when there is nothing. */
async function mayReplace(
  host: OwnHost,
  target: Target | null,
  kind: OwnKind,
  from: string,
  to: string | null,
  paths?: string[],
) {
  const { word, many } = WORDS[kind];
  const have = to === null && !many ? 'has' : 'have';
  const there = await host.replaced(target, kind, from, to, paths);
  if (!there?.length) return !!there;
  const where = to === null ? `The shared ${word}` : `${to}'s ${word}`;
  return host.confirm(
    there.length === 1
      ? `${where} already ${have} '${there[0]}'. Do you want to replace it?`
      : `${where} already ${have} ${there.length} of the same names. Do you want to replace them?`,
    (there.length > 1 ? nameLines(there, 'file') + '\n\n' : '') +
      `The ${there.length === 1 ? 'one' : 'ones'} there ${there.length === 1 ? 'goes' : 'go'} to the Recycle Bin.`,
    '&Replace',
  );
}

/** Turns them off as picked (a delete once confirmed, a move when it replaces some). */
async function off(host: OwnHost, target: Target | null, name: string, kind: OwnKind, how: string) {
  const { word } = WORDS[kind];
  if (
    how === 'delete' &&
    !(await host.confirm(`Are you sure you want to delete ${name}'s own ${word}?`, fromBin(2, true), TO_BIN))
  )
    return;
  if (how === 'merge' && !(await mayReplace(host, target, kind, name, null))) return;
  await host.edit('set_own_folders', { name, kind, on: false, off: how }, target);
}

/** Copy Saves To another profile (`to`), or into the shared saves (null). */
export async function copySaves(host: OwnHost, from: string, to: string | null) {
  const { target } = host;
  if (await mayReplace(host, target, 'saves', from, to)) await host.edit('copy_saves', { from, to }, target);
}

/** A copy of a collection's list plays with saves of its own, empty at first (#147), so that the two don't play on in each
 *  other's games, and with a Game Output of its own, which starts as the shared one is: it has the settings of the mods, too.
 *  `view`: the game's view with them; null where nothing was to be done (the original's own came along with the copy).
 *  `saves`: whether it got empty ones, as some games name none. */
export async function ownForCopy(
  edit: (command: string, args: Record<string, unknown>, target: Target) => Promise<GameView | null>,
  made: Profile,
  target: Target,
): Promise<{ view: GameView | null; saves: boolean }> {
  const lacks = (kind: OwnKind) => !!made.basedOn && made.own.find((o) => o.kind === kind)?.on === false;
  const give = (kind: OwnKind, start: string) =>
    edit('set_own_folders', { name: made.name, kind, on: true, start }, target);
  const output = lacks('output') ? await give('output', 'copy') : null;
  const saves = lacks('saves') ? await give('saves', 'empty') : null;
  return { view: saves ?? output, saves: !!saves };
}

/** The profile's own kinds that are on, as a picker names them ("own saves · own settings"). */
export function ownText(profile: Profile): string {
  return profile.own
    .filter((o) => o.on)
    .map((o) => `own ${WORDS[o.kind].word}`)
    .join(' · ');
}

/** A row of the Saves view: a kind's group, or one of its files. */
export interface SaveRow extends TreeRow {
  kind: OwnKind;
  /** One of Stroma's copies, or their group. */
  copy?: boolean;
  item?: SaveItem;
  /** What the save was written with and the game wouldn't load now. */
  needs?: NeededPlugin[];
  /** What is different now from when the save was made; none: that isn't known. */
  made?: MadeThen;
}

/** The key of the group of Stroma's copies. */
const COPIES = 'k:copies';

/** The Saves view's groups, by their keys: each kind the game names, and after the saves Stroma's copies of them, when
 *  there are some (the settings can be hundreds of files). */
export const saveGroups = (view: SavesView): string[] =>
  view.kinds.flatMap(({ kind }) => [`k:${kind}`, ...(kind === 'saves' && view.copies.length ? [COPIES] : [])]);

/** The Saves view's rows: each group with its files (newest first, as the core lists them), and what each
 *  save needs (`needs`) and was made with (`made`), both by its path. */
export function saveRows(
  view: SavesView,
  folded: Record<string, boolean>,
  needs: Record<string, NeededPlugin[]> = {},
  made: Record<string, MadeThen> = {},
): SaveRow[] {
  const rowsOf = (group: SaveRow, items: SaveItem[]): SaveRow[] => {
    const { key, kind, copy } = group;
    if (folded[key]) return [group];
    return [
      group,
      ...items.map((item) => ({
        // (copies of one save have its name)
        key: `${key}/${copy ? item.path : item.name}`,
        depth: 1,
        label: item.name,
        icon: item.folder ? 'folder' : 'file',
        aside: [item.modified === null ? '' : shortTime(item.modified), bytes(item.size)].filter(Boolean).join(' · '),
        description: kind === 'saves' && made[item.path] ? madeShort(made[item.path]) : undefined,
        asideYields: true,
        title: [
          item.path,
          ...(item.modified === null ? [] : [`Written ${fullTime(item.modified)}`]),
          ...(kind === 'saves' ? ['', madeText(made[item.path])] : []),
        ].join('\n'),
        kind,
        copy,
        item,
        needs: needs[item.path],
        made: made[item.path],
        mark: needs[item.path] && { letter: '!', kind: 'warning' as const, title: needsText(needs[item.path]) },
        foldable: false,
      })),
    ];
  };
  const ofKind = ({ kind, own, items }: SavesView['kinds'][number]) =>
    rowsOf(
      {
        key: `k:${kind}`,
        depth: 0,
        label: WORDS[kind].title,
        description: own ? `${view.profile}'s own` : 'shared',
        badge: items.length,
        kind,
        foldable: items.length > 0,
      },
      items,
    );
  const copies: SaveRow = {
    key: COPIES,
    depth: 0,
    label: 'Copies',
    description: 'made by Stroma',
    title:
      'Before the game starts, Stroma copies your newest saves if mods they were made with are off, gone or another ' +
      'version now.\nOne of them plays again once it is copied to your saves: Copy To in its right-click menu.',
    badge: view.copies.length,
    kind: 'saves',
    copy: true,
    foldable: true,
  };
  return view.kinds.flatMap((of) => [
    ...ofKind(of),
    ...(of.kind === 'saves' && view.copies.length ? rowsOf(copies, view.copies) : []),
  ]);
}

/** What a save needs, in words: a line for each plugin, with where it is. */
export function needsText(needs: NeededPlugin[]): string {
  const where = ({ off, ofMod }: NeededPlugin) =>
    off ? 'off' : ofMod === null ? 'in none of your mods' : `its mod '${ofMod}' is off`;
  const lines = nameLines(
    needs.map((need) => `${need.name} (${where(need)})`),
    'plugin',
  );
  const many = needs.length === 1 ? "a plugin that isn't" : `${needs.length} plugins that aren't`;
  return `Made with ${many} loaded now. What it has from there is lost when you play on:\n${lines}`;
}

/** What is missing now of the mods a save was made with, in a few words; nothing when none is. */
function madeShort({ off, gone, changed }: MadeThen): string | undefined {
  const parts = [
    off.length ? `${plural(off.length, 'mod')} off` : '',
    gone.length ? `${plural(gone.length, 'mod')} gone` : '',
    changed.length ? plural(changed.length, 'other version') : '',
  ];
  return parts.filter(Boolean).join(', ') || undefined;
}

/** Which mods a save was made with, and what is different now. */
export function madeText(made: MadeThen | undefined): string {
  if (!made) return "Stroma doesn't know which mods it was made with.";
  const with_ = made.mods ? `Made with ${plural(made.mods, 'mod')}` : 'Made without mods';
  const version = (version: string | null) => version ?? 'no version';
  const parts = [
    [made.off, 'Off now'],
    [made.gone, 'Gone now'],
    [made.changed.map((m) => `${m.name} (${version(m.then)}, now ${version(m.now)})`), 'Another version now'],
    [made.added, 'On now, but not then'],
  ] as const;
  const lines = parts.flatMap(([names, what]) => (names.length ? [`${what}:\n${nameLines([...names], 'mod')}`] : []));
  if (made.reordered) lines.push('Their order is another one now.');
  return lines.length ? `${with_}.\n${lines.join('\n')}` : `${with_}, the same as now.`;
}

/** Turns on what saves need, as far as it is there: the mods that have it, and the plugins that are off; and the mods they
 *  were made with. */
function needsEntries(host: OwnHost, rows: SaveRow[]): MenuEntry[] {
  const { target } = host;
  const needs = rows.flatMap((r) => r.needs ?? []);
  const only = (names: (string | null)[]) => [...new Set(names.flatMap((name) => name ?? []))];
  const mods = only(needs.map((n) => n.ofMod));
  const plugins = only(needs.map((n) => (n.off ? n.name : null)));
  const entry = (names: string[], what: string, command: string): MenuEntry[] => {
    if (!names.length) return [];
    return [
      {
        label: `Turn On ${names.length === 1 ? `the ${what} '${names[0]}'` : `the ${names.length} ${what}s It Needs`}`,
        disabled: host.running,
        run: () => void host.edit(command, { names, enabled: true }, target),
      },
    ];
  };
  const made = only(rows.flatMap((r) => r.made?.off ?? []));
  const more = made.some((name) => !mods.includes(name));
  const entries: MenuEntry[] = [
    ...entry(mods, 'Mod', 'set_mod_enabled'),
    ...entry(plugins, 'Plugin', 'set_plugins_enabled'),
    ...(more
      ? [
          {
            label:
              made.length === 1
                ? `Turn On the Mod '${made[0]}'`
                : `Turn On the ${made.length} Mods ${rows.length === 1 ? 'It Was' : 'They Were'} Made With`,
            disabled: host.running,
            run: () => void host.edit('set_mod_enabled', { names: made, enabled: true }, target),
          },
        ]
      : []),
  ];
  return entries.length ? [...entries, 'separator'] : [];
}

/** Whether a row's file opens in Stroma's editor: a settings file that is a text. */
const isText = ({ kind, item }: SaveRow) => kind === 'settings' && !!item && !item.folder && isTextFile(item.name);

/** Enter, a double click: a text to edit here, else the file in File Explorer. */
export function openSave(host: OwnHost, row: SaveRow) {
  if (!row.item) return;
  if (isText(row)) host.openText(host.target, row.item.name);
  else revealSaves(host, [row]);
}

/** Shows rows' files in File Explorer. */
export function revealSaves(host: OwnHost, rows: SaveRow[]) {
  const files = rows.flatMap(({ kind, item }) => (item ? [{ kind, path: item.path }] : []));
  if (files.length) void host.act(host.target, files, 'reveal');
}

/** A Saves view row's right-click menu: a group's own-folder entries, a file's Reveal, Copy To (a save) and Delete. */
export function saveMenu(
  host: OwnHost,
  profile: Profile,
  row: SaveRow,
  refresh: () => void,
  picked: SaveRow[] = [row],
): MenuEntry[] {
  const { item, kind } = row;
  const files = picked.filter((r) => r.item);
  const saves = files.flatMap((r) => (r.kind === 'saves' && r.item ? [r.item] : []));
  if (!item)
    return [
      ...(row.copy ? [] : [...ownEntries(host, profile), 'separator' as const]),
      { label: 'Refresh', run: refresh },
    ];
  const from = saves.length && files.every((r) => r.copy) ? null : profile;
  return [
    ...(picked.length === 1 && isText(row)
      ? [{ label: 'Open', keybinding: 'Enter', run: () => openSave(host, row) }, 'separator' as const]
      : []),
    ...needsEntries(host, saves.length === files.length ? files : []),
    {
      label: 'Reveal in File Explorer',
      keybinding: 'Shift+Alt+R',
      run: () => revealSaves(host, files),
    },
    ...(saves.length === files.length
      ? [copyTo(host, from, 'Copy To', (to) => void copySome(host, profile.name, saves, to))]
      : []),
    'separator',
    { label: 'Delete', keybinding: 'Del', disabled: host.running, run: () => void deleteSaves(host, files) },
  ];
}

/** Some saves copied to another profile (`to`), or into the shared saves (null), asked once for all of them. */
async function copySome(host: OwnHost, from: string, items: SaveItem[], to: string | null) {
  const { target } = host;
  const files = items.map(({ path }) => ({ kind: 'saves' as const, path }));
  const paths = files.map((f) => f.path);
  if (await mayReplace(host, target, 'saves', from, to, paths)) await host.act(target, files, 'copy-to', to);
}

/** Save and settings files to the Recycle Bin, asked once for all of them (the game writes a settings file's defaults
 *  anew). */
export async function deleteSaves(host: OwnHost, rows: SaveRow[]) {
  const files = rows.flatMap((r) => (r.item ? [{ kind: r.kind, item: r.item }] : []));
  if (!files.length) return;
  const { target } = host; // (another profile may be open by the time it is answered)
  const one = files.length === 1;
  const where = [
    ...(files.some((f) => f.kind === 'settings') ? ["The game writes its settings' defaults anew."] : []),
    fromBin(files.length, true),
  ].join(' ');
  const names = files.map((f) => f.item.name);
  const sure = await host.confirm(
    one
      ? `Are you sure you want to delete '${names[0]}'?`
      : `Are you sure you want to delete the following ${files.length} files?`,
    one ? where : `${nameLines(names, 'file')}\n\n${where}`,
    TO_BIN,
  );
  if (!sure) return;
  await host.act(
    target,
    files.map(({ kind, item }) => ({ kind, path: item.path })),
    'delete',
  );
}
