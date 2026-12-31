/**
 * The report of an import from another mod manager (ImportReport.svelte), as blocks to draw (Markdown.svelte): what needs
 * a look first, then what didn't come along, then what did. VS Code has nothing like it; its look is the release notes'.
 */
import { byName, plural } from '#lib/format.ts';
import type { Block, Inline, Item } from '#lib/markdown.ts';

/** What an import did (core: other_managers::Imported). */
export interface Imported {
  /** When it ended, in seconds since 1970. */
  when: number;
  manager: string;
  setup: string;
  stopped: boolean;
  /** Vortex's mods are in the game's folder still. */
  deployed: boolean;
  main: string | null;
  already: number;
  mods: string[];
  'to-fix': string[];
  /** What couldn't be copied, and why. */
  failed: [string, string][];
  /** Mods in the other manager's lists whose folders weren't there. */
  gone: string[];
  profiles: string[];
  'own-saves': string[];
  'own-settings': string[];
  /** Those of the profiles whose order of plugins couldn't be found. */
  unsorted: string[];
  /** Mods that were on there, though the game's own list had them off. */
  off: string[];
  tools: string[];
  'tools-left': string[];
  /** How the mods came: moved, the other manager doesn't have them any more; trying, both have the same files. */
  came: 'copied' | 'moved' | 'moved-back' | 'trying' | 'taken-out';
  /** Those of them that are still where they were, and why. */
  stay: [string, string][];
  /** Why a move was stopped, when it wasn't the user. */
  because: string | null;
}

/** Which setup it is; the core's own, passed back as it came. */
export type SetupRef = { manager: 'mo2' | 'vortex'; dir: string; game: string };

/** A setup whose mods were moved into a game, or are being moved (core: commands::MovedSetup). */
export interface MovedSetup {
  game: string;
  gameName: string;
  at: SetupRef;
  manager: string;
  name: string;
  profiles: string[];
  /** How many of its mods are in the game, and of how many. */
  over: number;
  mods: number;
  state: 'moving' | 'done' | 'back' | 'trying';
}

/** How a trial can end (othermanagers.ts), by the names it has everywhere. */
export type TrialEnd = 'only' | 'both' | 'stop';
export const TRIAL_ENDS: { how: TrialEnd; label: string }[] = [
  { how: 'only', label: 'Keep Only in Stroma...' },
  { how: 'both', label: 'Keep in Both...' },
  { how: 'stop', label: 'Stop Trying...' },
];

/** The game's imported mods against the archives they came from (core: commands::ArchiveCheck). */
export interface ArchiveCheck {
  /** How many are as their archives have them. */
  same: number;
  /** Those whose installer's answers couldn't be told from their files. */
  options: string[];
  differs: { name: string; changed: string[]; added: string[]; missing: string[] }[];
  /** How many have no archive on this PC. */
  noArchive: number;
  /** How many weren't compared yet. */
  left: number;
  /** What couldn't be compared, and why. */
  failed: [string, string][];
  stopped: boolean;
}

/** Where a link of the report goes. */
export type ReportLink =
  | { to: 'mod' | 'profile' | 'options'; name: string }
  | { to: 'mods'; which: 'to-fix' | 'off' }
  | { to: 'keep'; names: string[] }
  | { to: 'back'; dir: string }
  | { to: 'trial'; dir: string; how: TrialEnd }
  | { to: 'tools' | 'again' | 'guide' | 'compare' | 'vortex' };

/** The report's links as addresses (`onpage`), and back. */
const address = (link: ReportLink) => JSON.stringify(link);
export const linkOf = (href: string) => JSON.parse(href) as ReportLink;

/** How many things need a look, and how many didn't come along. */
export const lookAt = (r: Imported) =>
  Number(r.deployed) +
  (r.came === 'moved-back' ? 0 : r.stay.length) +
  r['to-fix'].length +
  r.unsorted.length +
  r.off.length;
export const leftOut = (r: Imported) => r.failed.length + r.gone.length + r['tools-left'].length;

/** The profiles made, the one that was in use there first. */
export const profilesOf = (r: Imported): string[] => [...new Set([...(r.main ? [r.main] : []), ...r.profiles])];

/** "2 things need a look, 1 didn't come along."; empty: nothing to say. That the other manager's mods are in the game's
 *  folder is said by itself: it is what matters before the game starts. */
export function inShort(r: Imported): string {
  const [look, left] = [lookAt(r) - Number(r.deployed), leftOut(r)];
  const deployed = r.deployed ? `${r.manager}'s mods are still in the game's folder.` : '';
  const looks = look && `${plural(look, 'thing')} ${look === 1 ? 'needs' : 'need'} a look`;
  const lefts = left && `${looks ? left : plural(left, 'thing')} didn't come along`;
  const counted = [looks, lefts].filter(Boolean).join(', ') + (look || left ? '.' : '');
  return [deployed, counted].filter(Boolean).join(' ');
}

/** "3 have other files, for 2 the installer's choices aren't known."; empty: nothing to say. */
export function checkInShort({ differs, options, failed }: ArchiveCheck): string {
  const parts = [
    differs.length && `${differs.length} ${differs.length === 1 ? 'has' : 'have'} other files`,
    options.length && `for ${options.length} the installer's choices aren't known`,
    failed.length && `${failed.length} couldn't be compared`,
  ].filter((part) => typeof part === 'string');
  const said = parts.join(', ');
  return said && `${said[0].toUpperCase()}${said.slice(1)}.`;
}

const text = (text: string): Inline => ({ kind: 'text', text });
const link = (label: string, to: ReportLink): Inline => ({ kind: 'page', text: label, href: address(to) });
const says = (...runs: (Inline | string)[]): Block => ({
  kind: 'paragraph',
  text: runs.map((run) => (typeof run === 'string' ? text(run) : run)),
});
const heading = (label: string): Block => ({ kind: 'heading', level: 2, text: [text(label)] });
const strong = (label: string): Inline => ({ kind: 'bold', text: [text(label)] });
const item = (text: Inline[], items: Item[] = []): Item => ({ text, items });
/** The items as a list, folded when there are many. */
function itemized(items: Item[], noun: string): Block[] {
  const list: Block = { kind: 'list', items };
  if (items.length <= 10) return items.length ? [list] : [];
  return [{ kind: 'fold', summary: [text(`Show all ${plural(items.length, noun)}`)], blocks: [list] }];
}
const listed = (items: Inline[][], noun: string) =>
  itemized(
    items.map((text) => item(text)),
    noun,
  );

/** How many of a mod's files are named. */
const FILES_NAMED = 8;

/** The part on the archives; `running`: they are being compared. */
function archiveBlocks(check: ArchiveCheck, running: boolean, has: (mod: string) => boolean): Block[] {
  const { same, options, differs, noArchive, left, failed } = check;
  const mod = (name: string) => (has(name) ? link(name, { to: 'mod', name }) : text(name));
  const them = (names: unknown[], alone: string, many: string) => (names.length === 1 ? alone : many);
  const blocks: Block[] = [];
  if (running)
    blocks.push(says('Stroma is comparing them now. You can go on meanwhile; what it finds shows here at the end.'));
  else if (left)
    blocks.push(
      says(
        `${plural(left, 'mod')} ${left === 1 ? "isn't" : "aren't"} compared yet. It shows which files you changed, so that updates don't simply replace them. `,
        link('Compare Now', { to: 'compare' }),
      ),
    );
  if (differs.length) {
    const files = ({ changed, added, missing }: ArchiveCheck['differs'][number]): Item[] => {
      const all = [
        ...changed.map((file) => `${file} (changed)`),
        ...added.map((file) => `${file} (not in the archive)`),
        ...missing.map((file) => `${file} (missing)`),
      ];
      const more = all.length - FILES_NAMED;
      const named = more > 1 ? [...all.slice(0, FILES_NAMED), `and ${more} more`] : all;
      return named.map((file) => item([text(file)]));
    };
    const here = differs.filter((d) => has(d.name)).map((d) => d.name);
    blocks.push(
      says(
        `${plural(differs.length, 'mod')} ${them(differs, "isn't as its archive has it", "aren't as their archives have them")}. Did you change ${them(differs, 'it', 'them')} yourself? Then keep that as your edits, and Stroma asks before an update replaces them. `,
        ...(here.length > 1 ? [link('Keep All as My Edits', { to: 'keep', names: here })] : []),
      ),
      ...itemized(
        differs
          .toSorted((a, b) => byName(a.name, b.name))
          .map((d) =>
            item(
              has(d.name)
                ? [mod(d.name), text(': '), link('Keep as My Edits', { to: 'keep', names: [d.name] })]
                : [text(d.name)],
              files(d),
            ),
          ),
        'mod',
      ),
    );
  }
  if (options.length)
    blocks.push(
      says(
        `For ${plural(options.length, 'mod')} Stroma can't tell what you chose in ${them(options, 'its installer', 'their installers')}. ${them(options, 'It works', 'They work')} as ${them(options, 'it is', 'they are')}; choose again to have updates remember it.`,
      ),
      ...listed(
        options
          .toSorted(byName)
          .map((name) =>
            has(name) ? [mod(name), text(': '), link('Choose Again...', { to: 'options', name })] : [text(name)],
          ),
        'mod',
      ),
    );
  if (failed.length)
    blocks.push(
      says(`${plural(failed.length, 'mod')} couldn't be compared. `, link('Try Again', { to: 'compare' })),
      ...listed(
        failed.map(([name, why]) => [strong(name), text(`: ${why.replace(/\.?$/, '.')}`)]),
        'mod',
      ),
    );
  if (same) blocks.push(says(`${plural(same, 'mod')} ${same === 1 ? 'is' : 'are'} fine.`));
  if (noArchive)
    blocks.push(
      says(
        `${plural(noArchive, 'mod')} can't be compared, as ${noArchive === 1 ? "its archive isn't" : "their archives aren't"} on this PC.`,
      ),
    );
  return blocks;
}

/** The page for `r`; `has`: whether the game still has the mod, `hasProfile`: whether it still has the profile. `check`: its
 *  mods against their archives, once known, and whether that runs now. `moved`: the setups that can have their mods back.
 *  `supported`: Stroma can start the game with mods; else what is in its folder stays. */
export function reportBlocks(
  r: Imported,
  game: string,
  has: (mod: string) => boolean,
  hasProfile: (profile: string) => boolean,
  check: ArchiveCheck | null = null,
  comparing = false,
  moved: MovedSetup[] = [],
  supported = true,
): Block[] {
  const mod = (name: string): Inline[] => [has(name) ? link(name, { to: 'mod', name }) : text(name)];
  const one = (names: unknown[], alone: string, many: string) => (names.length === 1 ? alone : many);
  const fix = r['to-fix'];
  const left = r['tools-left'];

  const look: Block[] = [];
  if (r.deployed && !supported)
    look.push(
      says(
        `Vortex's mods are still in ${game}'s folder. They stay there, as Stroma can't start ${game} with mods yet.`,
      ),
    );
  else if (r.deployed)
    look.push(
      says(
        `Vortex's mods are still in ${game}'s folder, so the game would get them twice. `,
        link("Take Vortex's Mods Out", { to: 'vortex' }),
        '. Your mods in Stroma stay, and Vortex keeps its own copies: ',
        strong('Deploy Mods'),
        ' there puts them back.',
      ),
    );
  if (fix.length)
    look.push(
      says(
        `${plural(fix.length, 'mod')} ${one(fix, 'needs', 'need')} fixing: the game gets nothing from ${one(fix, 'it as it is', 'them as they are')}. `,
        ...(fix.some(has) ? [link('Show in Mod List', { to: 'mods', which: 'to-fix' })] : []),
      ),
      ...listed(fix.toSorted(byName).map(mod), 'mod'),
    );
  if (r.unsorted.length)
    look.push(
      says(
        `${r.manager}'s order of plugins wasn't found for ${r.unsorted.map((p) => `'${p}'`).join(', ')}. The plugins are there, in the order of their mods: check them in the Plugins view, or let a tool such as LOOT sort them.`,
      ),
    );
  if (r.off.length)
    look.push(
      says(
        `${plural(r.off.length, 'mod')} ${one(r.off, 'is', 'are')} off: ${r.manager} showed ${one(r.off, 'it', 'them')} as on, but the game's own list had ${one(r.off, 'it', 'them')} off. Switch ${one(r.off, 'it', 'them')} on in the mod list to try again. `,
        ...(r.off.some(has) ? [link('Show in Mod List', { to: 'mods', which: 'off' })] : []),
      ),
      ...listed(r.off.map(mod), 'mod'),
    );

  if (r.stay.length && r.came !== 'moved-back')
    look.push(
      says(
        `${plural(r.stay.length, 'mod')} came in, but ${one(r.stay, 'is', 'are')} still in ${r.manager} too, and ${one(r.stay, 'takes', 'take')} room there.`,
      ),
      ...listed(
        r.stay.map(([name, why]) => [...mod(name), text(`: ${why.replace(/\.?$/, '.')}`)]),
        'mod',
      ),
    );

  const missing: Block[] = [];
  if (r.failed.length)
    missing.push(
      says(
        `${plural(r.failed.length, 'thing')} couldn't be copied. `,
        link('Import Again...', { to: 'again' }),
        ' copies only what is missing.',
      ),
      ...listed(
        r.failed.map(([name, why]) => [strong(name), text(`: ${why.replace(/\.?$/, '.')}`)]),
        'thing',
      ),
    );
  if (r.gone.length)
    missing.push(
      says(
        `${plural(r.gone.length, 'mod')} ${one(r.gone, 'is', 'are')} in ${r.manager}'s list, but ${one(r.gone, 'its folder is', 'their folders are')} gone.`,
      ),
      ...listed(
        r.gone.map((name) => [text(name)]),
        'mod',
      ),
    );
  if (left.length)
    missing.push(
      says(
        `${plural(left.length, 'program')} didn't become ${one(left, 'a tool', 'tools')}: ${one(left, 'it uses', 'they use')} a folder of ${r.manager}'s that Stroma doesn't have. Add ${one(left, 'it', 'them')} in the `,
        link('Tools view', { to: 'tools' }),
        ' with a folder of your own.',
      ),
      ...listed(
        left.map((name) => [text(name)]),
        'program',
      ),
    );

  const came: Block[] = [];
  if (r.profiles.length) {
    const own = (name: string) => {
      const what = [r['own-saves'].includes(name) && 'saves', r['own-settings'].includes(name) && 'settings'];
      const with_ = what.filter(Boolean).join(' and ');
      return with_ ? `, with its own ${with_}` : '';
    };
    came.push(
      says(`${plural(r.profiles.length, 'profile')}:`),
      ...listed(
        r.profiles.map((name) => [
          hasProfile(name) ? link(name, { to: 'profile', name }) : text(name),
          text(own(name)),
        ]),
        'profile',
      ),
    );
  }
  if (r.mods.length)
    came.push(says(`${plural(r.mods.length, 'mod')}:`), ...listed(r.mods.toSorted(byName).map(mod), 'mod'));
  if (r.already) came.push(says(`${plural(r.already, 'mod')} ${r.already === 1 ? 'was' : 'were'} in already.`));
  if (r.tools.length)
    came.push(
      says(`${plural(r.tools.length, 'program')}, in the `, link('Tools view', { to: 'tools' }), ':'),
      ...listed(
        r.tools.map((name) => [text(name)]),
        'program',
      ),
    );

  const files =
    r.came === 'moved-back'
      ? `The mods were moved back to ${r.manager} since.`
      : r.came === 'moved'
        ? `The mods were moved, so ${r.manager} can't use them any more.`
        : r.came === 'trying'
          ? `The mods share their files with ${r.manager}.`
          : r.came === 'taken-out'
            ? "The mods were taken out of Stroma again since, but for those that weren't the same in both."
            : `${r.manager}'s own files are as they were.`;
  const intro = `Into ${game}, ${new Date(r.when * 1000).toLocaleString()}. ${files}`;
  const under = (label: string, blocks: Block[]) => (blocks.length ? [heading(label), ...blocks] : []);
  return [
    says(`${intro} This is how it was then. `, link("What comes along, and what doesn't", { to: 'guide' })),
    ...moved
      .filter((m) => m.over || m.state === 'back' || m.state === 'trying')
      .map((m) => {
        const whose = m.name === m.manager ? m.manager : `${m.manager} · ${m.name}`;
        if (m.state === 'trying')
          return says(
            `You are trying Stroma out with the mods of ${whose}: both have the same files, so they take almost no room. That is meant for a while only, as a program that changes a mod's file changes it in both. Then: `,
            ...TRIAL_ENDS.flatMap(({ how, label }, n) => [
              ...(n ? [' · '] : []),
              link(label, { to: 'trial', dir: m.at.dir, how }),
            ]),
          );
        const to = { to: 'back', dir: m.at.dir } as const;
        // (also with all mods back: the end of it is still missing)
        if (m.state === 'back')
          return says(
            `Moving the mods back to ${whose} isn't finished${m.over ? `: ${plural(m.over, 'mod')} ${m.over === 1 ? 'is' : 'are'} still in Stroma` : ''}. `,
            link('Finish Moving Back...', to),
          );
        return says(
          `${plural(m.over, 'mod')} of ${whose} ${m.over === 1 ? 'was' : 'were'} moved into Stroma. Do you want to go back to it? `,
          link('Move Back...', to),
        );
      }),
    ...(r.stopped
      ? [
          says(
            r.because
              ? `It stopped before it was done: ${r.because.replace(/\.+$/, '')}. `
              : 'You stopped it before it was done. ',
            // (what came in left Stroma since: there is nothing to go on from)
            ...(r.came === 'moved-back' || r.came === 'taken-out'
              ? []
              : [link('Import Again...', { to: 'again' }), ' goes on from there.']),
          ),
        ]
      : []),
    ...under('Needs a Look', look),
    ...under("Didn't Come Along", missing),
    ...under('Compared with Their Archives', check ? archiveBlocks(check, comparing, has) : []),
    ...(came.length ? under('Came Along', came) : [says('Nothing came in.')]),
  ];
}
