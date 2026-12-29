/*
 * What is said of the mods a Lite backup left out (#133; core: commands/restore.rs), as blocks to draw (Markdown.svelte): in
 * the card before it is restored (components/RestoreCard.svelte), and on the game's page of mods that still wait for
 * their files (components/RestorePage.svelte).
 */
import { byName, bytes, plural } from '#lib/format.ts';
import type { Block, Inline, Item } from '#lib/markdown.ts';

/** A mod whose archive isn't on this PC. */
export interface Wanted {
  name: string;
  nexusId: number;
  nexusFileId: number;
  file: string;
  size: number;
  /** Its page on Nexus Mods. */
  page: string;
}

export interface RestoreCheck {
  /** How many mods wait for their archive, and those whose archive is on this PC or in the backup. */
  mods: number;
  here: string[];
  /** Those Nexus Mods offers, and those nobody has. */
  download: Wanted[];
  missing: Wanted[];
  /** Those that aren't here while Nexus Mods couldn't be asked, and why it couldn't. */
  unknown: Wanted[];
  unasked: string | null;
  /** The files the user gave that are none of those wanted. */
  refused: string[];
}

/** What came of making the mods again. */
export interface Restored {
  made: number;
  left: number;
  failed: [name: string, why: string][];
  /** The files the user gave that are none of those wanted. */
  refused: string[];
}

/** Where a link of the page goes. */
export type RestoreLink = { to: 'get'; file: number } | { to: 'mod'; name: string } | { to: 'all' | 'files' | 'look' };

const address = (link: RestoreLink) => JSON.stringify(link);
export const linkOf = (href: string) => JSON.parse(href) as RestoreLink;

const text = (text: string): Inline => ({ kind: 'text', text });
const link = (label: string, to: RestoreLink): Inline => ({ kind: 'page', text: label, href: address(to) });
const says = (...runs: (Inline | string)[]): Block => ({
  kind: 'paragraph',
  text: runs.map((run) => (typeof run === 'string' ? text(run) : run)),
});
const listed = (items: Inline[][]): Block => ({
  kind: 'list',
  items: items.map((text): Item => ({ text, items: [] })),
});
const sorted = (mods: Wanted[]) => mods.toSorted((a, b) => byName(a.name, b.name));
const fileOf = (m: Wanted): Inline[] => [
  text(`: ${m.file} (${bytes(m.size)}), `),
  { kind: 'link', text: 'Page', href: m.page },
];
const sizeOf = (mods: Wanted[]) =>
  bytes(new Map(mods.map((m) => [m.nexusFileId, m.size])).values().reduce((a, n) => a + n, 0));
const nameOf = (path: string) => path.slice(path.lastIndexOf('\\') + 1);

/** Why files the user gave weren't used; empty: they were. */
export const refusedText = (refused: string[]): string =>
  refused.length
    ? `Not used, as ${refused.length === 1 ? "it isn't one of the files" : "they aren't any of the files"} it needs: ${refused.map(nameOf).join(', ')}.`
    : '';
const refusedBlocks = ({ refused }: RestoreCheck): Block[] => (refused.length ? [says(refusedText(refused))] : []);

/** Whether something is to be known before a restore: a file has to be downloaded, or can't be had. */
export const toAsk = ({ download, missing, unknown }: RestoreCheck) =>
  download.length + missing.length + unknown.length > 0;

/** The card before `game` is restored: its question, what is said under it, and the mods whose file can't be had. */
export function restoreCard(
  game: string,
  check: RestoreCheck,
  premium: boolean,
): { title: string; detail: Block[]; list: Block[] } {
  const { here, download, unasked } = check;
  const lacking = [...check.missing, ...check.unknown];
  const one = lacking.length === 1;
  const comes = [
    here.length && `${plural(here.length, 'mod')} ${here.length === 1 ? 'is' : 'are'} restored from files on this PC.`,
    download.length &&
      `${plural(download.length, 'mod')} ${download.length === 1 ? 'is' : 'are'} downloaded from Nexus Mods (${sizeOf(download)})${premium ? '' : ', with a free account each on its own page'}.`,
  ].filter((part) => typeof part === 'string');
  if (!lacking.length)
    return {
      title: `Restore ${game} from this backup?`,
      detail: [says(comes.join(' ')), ...refusedBlocks(check)],
      list: [],
    };
  return {
    title: unasked
      ? `Stroma couldn't ask Nexus Mods about ${plural(lacking.length, 'mod')} of ${game}.`
      : `${plural(lacking.length, 'mod')} of ${game} can't be restored.`,
    detail: [
      says(
        unasked
          ? `${one ? "Its file isn't" : "Their files aren't"} in your downloads. ${unasked}. Look Again asks once more. If you have ${one ? 'the file' : 'the files'} somewhere, choose ${one ? 'it' : 'them'}.`
          : `Nexus Mods doesn't offer ${one ? 'its file' : 'their files'} any more, and ${one ? "it isn't" : "they aren't"} in your downloads. If you have ${one ? 'it' : 'them'} somewhere, choose ${one ? 'it' : 'them'}: it has to be the very same file, whatever its name.`,
      ),
      says(
        `You can restore the backup anyway, but the result isn't what you backed up: ${one ? 'this mod keeps its place' : 'these mods keep their places'} without files, and launches leave ${one ? 'it' : 'them'} out until you add ${one ? 'its file' : 'their files'}.`,
      ),
      ...refusedBlocks(check),
      ...(comes.length ? [says(`The rest: ${comes.join(' ')}`)] : []),
    ],
    list: [listed(sorted(lacking).map((m) => [text(m.name), ...fileOf(m)]))],
  };
}

/** The page of the mods of a game that still wait; `running`: they are being restored now; `troubles`: why some couldn't be,
 *  the last time. */
export function restorePage(
  check: RestoreCheck,
  premium: boolean,
  running: boolean,
  troubles: ReadonlyMap<string, string> = new Map(),
): Block[] {
  const { mods, here, download, missing, unknown, unasked } = check;
  if (!mods) return [says('Every mod has its files again.')];
  const named = (name: string) => link(name, { to: 'mod', name });
  const mod = (m: Wanted) => named(m.name);
  const why = (name: string) => (troubles.has(name) ? [text(`: ${troubles.get(name)}`)] : []);
  const heading = (label: string): Block => ({ kind: 'heading', level: 2, text: [text(label)] });
  const blocks: Block[] = [
    says(
      `${plural(mods, 'mod')} ${mods === 1 ? 'waits for its files' : 'wait for their files'}. Launches leave ${mods === 1 ? 'it' : 'them'} out until then. `,
      ...(running
        ? ['Stroma is restoring now.']
        : [
            link('Choose Files...', { to: 'files' }),
            ' or ',
            link('Look Again', { to: 'look' }),
            ' in your downloads.',
          ]),
    ),
  ];
  if (here.length)
    blocks.push(
      heading('On This PC'),
      says(
        `${here.length === 1 ? 'Its download is' : 'Their downloads are'} here. `,
        ...(running ? [] : [link('Restore Now', { to: 'look' })]),
      ),
      listed(here.toSorted(byName).map((name) => [named(name), ...why(name)])),
    );
  if (unknown.length)
    blocks.push(
      heading('Not Known Yet'),
      says(`Stroma couldn't ask about these (${unasked}). Look Again asks once more.`),
      listed(sorted(unknown).map((m) => [mod(m), ...fileOf(m)])),
    );
  if (download.length)
    blocks.push(
      heading('On Nexus Mods'),
      premium
        ? says(`${sizeOf(download)} in all. `, ...(running ? [] : [link('Download All', { to: 'all' })]))
        : says(
            'With a free account, Download opens the page of the file. Click Mod Manager Download there, and the mod is restored when it arrives.',
          ),
      listed(
        sorted(download).map((m) => [
          mod(m),
          text(': '),
          link('Download', { to: 'get', file: m.nexusFileId }),
          text(` ${m.file} (${bytes(m.size)})`),
        ]),
      ),
    );
  if (missing.length)
    blocks.push(
      heading("Can't Be Found"),
      says(
        "Nexus Mods doesn't offer these any more. If you have such a file, choose it: it has to be the very same one, whatever its name.",
      ),
      listed(sorted(missing).map((m) => [mod(m), ...fileOf(m)])),
    );
  return blocks;
}
