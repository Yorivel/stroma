/**
 * The report of an import from another mod manager (ImportReport.svelte), as blocks to draw (Markdown.svelte): what needs
 * a look first, then what didn't come along, then what did. VS Code has nothing like it; its look is the release notes'.
 */
import { byName, plural } from '#lib/format.ts';
import type { Block, Inline } from '#lib/markdown.ts';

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
}

/** Where a link of the report goes. */
export type ReportLink =
  | { to: 'mod' | 'profile'; name: string }
  | { to: 'mods'; which: 'to-fix' | 'off' }
  | { to: 'tools' | 'again' | 'guide' };

/** The report's links as addresses (`onpage`), and back. */
const address = (link: ReportLink) => JSON.stringify(link);
export const linkOf = (href: string) => JSON.parse(href) as ReportLink;

/** How many things need a look, and how many didn't come along. */
export const lookAt = (r: Imported) => Number(r.deployed) + r['to-fix'].length + r.unsorted.length + r.off.length;
export const leftOut = (r: Imported) => r.failed.length + r.gone.length + r['tools-left'].length;

/** The profiles made, the one that was in use there first. */
export const profilesOf = (r: Imported): string[] => [...new Set([...(r.main ? [r.main] : []), ...r.profiles])];

/** "2 things need a look, 1 didn't come along."; empty: nothing to say. */
export function inShort(r: Imported): string {
  const [look, left] = [lookAt(r), leftOut(r)];
  const looks = look && `${plural(look, 'thing')} ${look === 1 ? 'needs' : 'need'} a look`;
  const lefts = left && `${looks ? left : plural(left, 'thing')} didn't come along`;
  return [looks, lefts].filter(Boolean).join(', ') + (look || left ? '.' : '');
}

const text = (text: string): Inline => ({ kind: 'text', text });
const link = (label: string, to: ReportLink): Inline => ({ kind: 'page', text: label, href: address(to) });
const says = (...runs: (Inline | string)[]): Block => ({
  kind: 'paragraph',
  text: runs.map((run) => (typeof run === 'string' ? text(run) : run)),
});
const heading = (label: string): Block => ({ kind: 'heading', level: 2, text: [text(label)] });
const strong = (label: string): Inline => ({ kind: 'bold', text: [text(label)] });
const list = (items: Inline[][]): Block => ({ kind: 'list', items: items.map((text) => ({ text, items: [] })) });
/** The items as a list, folded when there are many. */
const listed = (items: Inline[][], noun: string): Block[] =>
  !items.length
    ? []
    : items.length <= 10
      ? [list(items)]
      : [{ kind: 'fold', summary: [text(`Show all ${plural(items.length, noun)}`)], blocks: [list(items)] }];

/** The page for `r`; `has`: whether the game still has the mod, `profile`: whether it still has the profile. */
export function reportBlocks(
  r: Imported,
  game: string,
  has: (mod: string) => boolean,
  hasProfile: (profile: string) => boolean,
): Block[] {
  const mod = (name: string): Inline[] => [has(name) ? link(name, { to: 'mod', name }) : text(name)];
  const one = (names: unknown[], alone: string, many: string) => (names.length === 1 ? alone : many);
  const fix = r['to-fix'];
  const left = r['tools-left'];

  const look: Block[] = [];
  if (r.deployed)
    look.push(
      says(
        `Vortex's mods are still in ${game}'s folder, so the game would get them twice. `,
        strong('Purge Mods'),
        ' in Vortex takes them out; your mods in Stroma stay.',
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

  const intro = `Into ${game}, ${new Date(r.when * 1000).toLocaleString()}. ${r.manager}'s own files are as they were.`;
  const under = (label: string, blocks: Block[]) => (blocks.length ? [heading(label), ...blocks] : []);
  return [
    says(`${intro} This is how it was then. `, link("What comes along, and what doesn't", { to: 'guide' })),
    ...(r.stopped
      ? [says('You stopped it before it was done. ', link('Import Again...', { to: 'again' }), ' goes on from there.')]
      : []),
    ...under('Needs a Look', look),
    ...under("Didn't Come Along", missing),
    ...(came.length ? under('Came Along', came) : [says('Nothing came in.')]),
  ];
}
