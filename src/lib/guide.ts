/*
 * The user guide in Stroma: `guide/`'s own pages, built in, so that what shows is this version's and needs no network. Its
 * tab (GuidePage.svelte), and its search (Help: Search Guide..., and the Command Palette's "guide" rows). GitBook has the
 * same pages on the web. A place in it is a page's path in `guide/`, with `#` and a section's anchor or without:
 * `mods/conflicts.md#see-who-wins`.
 */
import type { Crumb, PickItem } from './types';

/** The guide's first page. */
export const GUIDE_HOME = 'README.md';

/** A page of the guide, or one of its sections. */
export interface GuidePart {
  /** Where it is. */
  place: string;
  /** The page's title, and the section's (none: the page itself, up to its first section). */
  page: string;
  section?: string;
  /** The page's one-line description. */
  about: string;
  /** What it says, in small letters. */
  text: string;
  /** Words it is found by though it doesn't say them. */
  also?: string;
}

/** What things were called in Stroma before, or are called elsewhere, by where the guide has them now. */
const ALSO: Record<string, string> = {
  'mods/mod-list.md#on-and-off': 'enable disable switch on off',
  'mods/fix-files.md': 'fix files choose files',
  'mods/update.md': 'choose nexus page',
  'play/launch.md#without-mods': 'play vanilla',
  'play/outside.md': 'mods outside stroma',
  'play/tools.md#add-one': 'mark as tool',
  'setup/storage.md': 'forget library',
};

/** What GitBook makes of a heading for a link to it (seen in its pages: "id-1.-install-stroma", "ignore-what-doesnt-matter"). */
export function anchorOf(heading: string): string {
  const id = heading
    .toLowerCase()
    .replace(/[^\p{L}\p{N}. -]/gu, '')
    .trim()
    .replace(/\s+/g, '-');
  return /^\d/.test(id) ? `id-${id}` : id;
}

/** A page's text as it reads: without front matter, pictures, GitBook's blocks, tags and marks. */
const plain = (markdown: string) =>
  markdown
    .replace(/\{% content-ref[\s\S]*?endcontent-ref %\}/g, '')
    .replace(/\{%.*?%\}|<[^>]+>|!\[[^\]]*\]\([^)]*\)/g, '')
    .replace(/\[([^\]]*)\]\([^)]*\)/g, '$1')
    .replace(/[*`|]|-{3,}/g, ' ')
    .replace(/\s+/g, ' ')
    .trim()
    .toLowerCase();

/** A page without its front matter. */
const bodyOf = (text: string) => text.replace(/^---\n[\s\S]*?\n---\n/, '');

/** The guide's parts in its own order: `files` by their path in `guide/`, SUMMARY.md among them. */
export function readGuide(files: Record<string, string>): GuidePart[] {
  const listed = [...(files['SUMMARY.md'] ?? '').matchAll(/^\s*[-*] \[(.+?)\]\((.+?\.md)\)/gm)];
  return listed.flatMap(([, page, file]) => {
    const text = files[file];
    if (text === undefined) return [];
    const about = /^description: *(.+)$/m.exec(text)?.[1] ?? '';
    const [first, ...sections] = bodyOf(text).split(/^## /m);
    return [
      { place: file, page, about, text: plain(first) },
      ...sections.map((part) => {
        const section = part.slice(0, part.indexOf('\n')).trim();
        return { place: `${file}#${anchorOf(section)}`, page, section, about, text: plain(part) };
      }),
    ];
  });
}

/** The words of a text. */
const WORDS = /[\p{L}\p{N}]+/gu;

/** How well `part` fits `words` (0: not at all): each has to start a word of it, best in what it is called. */
function fit(part: GuidePart, words: RegExp[]): { sum: number; named: boolean } | null {
  const places: [string, number][] = part.section
    ? [
        [part.section, 8],
        [part.also ?? '', 6],
        [part.page, 2],
        [part.text, 1],
      ]
    : [
        [part.page, 9],
        [part.also ?? '', 6],
        [part.about, 4],
        [part.text, 1],
      ];
  let sum = 0;
  let named = false;
  for (const word of words) {
    const best = places.find(([text]) => word.test(text));
    if (!best) return null;
    if (best[1] > 2) named = true;
    sum += best[1];
  }
  // (a section only its page's title fits says nothing the page's own row doesn't)
  if (part.section && !named && !words.every((w) => w.test(part.text))) return null;
  // (of two that fit as well, the one that says more of it)
  const said = words.reduce((n, w) => n + part.text.split(w).length - 1, 0);
  // (a chapter's own page before those in it: a game's guide before its problems)
  const chapter = named && !part.section && part.place.endsWith(`/${GUIDE_HOME}`) ? 1 : 0;
  // (what is called just that before what only has it in its name: Tools before Skyrim's Tools)
  const name = part.section ?? part.page;
  const exact = words.every((w) => w.test(name)) && words.length === (name.match(WORDS) ?? []).length;
  return { sum: sum + chapter + (exact ? 2 : 0) + Math.min(said, 9) / 10, named };
}

/** The parts that fit what is typed, best first; a page once, by its best part. Nothing typed: every page. `few`: what is
 *  called so, or with none the one that says most of it: for beside other rows. */
export function searchGuide(parts: GuidePart[], typed: string, few = false): GuidePart[] {
  const words = typed.toLowerCase().match(WORDS) ?? [];
  if (!words.length) return typed.trim() ? [] : parts.filter((p) => !p.section);
  const tests = words.map((w) => new RegExp(`(?<![\\p{L}\\p{N}])${w}`, 'iu'));
  const seen = new Set<string>();
  const found = parts
    .flatMap((part) => {
      const fits = fit(part, tests);
      return fits ? [{ part, ...fits }] : [];
    })
    .sort((a, b) => b.sum - a.sum)
    .filter(({ part }) => !seen.has(part.page) && seen.add(part.page));
  const named = found.filter((f) => f.named);
  return (few ? (named.length ? named.slice(0, 3) : found.slice(0, 1)) : found).map((f) => f.part);
}

/** The page and the anchor of a place. */
export function placeParts(place: string): [file: string, anchor: string] {
  const [file, anchor = ''] = place.split('#');
  return [file, anchor];
}

/** Where a link on `file` leads: `../mods/install.md#x` on `play/launch.md` is `mods/install.md#x`. */
export function linkedPlace(file: string, href: string): string {
  const [to, anchor] = placeParts(href);
  const path = to ? file.split('/').slice(0, -1) : file.split('/');
  for (const part of to ? to.split('/') : []) {
    if (part === '..') path.pop();
    else if (part !== '.') path.push(part);
  }
  return path.join('/') + (anchor && `#${anchor}`);
}

/** The id a guide row has in the Command Palette, beside the commands'. */
export const GUIDE_ROW = 'guide:';

/** Stroma's own guide, read as it is first asked for. */
let own: { files: Record<string, string>; parts: GuidePart[] } | undefined;
function guide() {
  if (!own) {
    const built = import.meta.glob<string>('/guide/**/*.md', { eager: true, query: '?raw', import: 'default' });
    const files = Object.fromEntries(
      Object.entries(built).map(([path, text]) => [path.replace('/guide/', ''), text.replace(/\r\n/g, '\n')]),
    );
    own = { files, parts: readGuide(files).map((part) => ({ ...part, also: ALSO[part.place] })) };
  }
  return own;
}
const pictures = import.meta.glob<string>('/guide/.gitbook/assets/*', {
  eager: true,
  query: '?url',
  import: 'default',
});

/** What {@link searchGuide} finds in Stroma's guide, as rows of the quick pick: {@link GUIDE_ROW} and the place. */
export const findInGuide = (typed: string, few = false): PickItem[] =>
  searchGuide(guide().parts, typed, few).map((part) => ({
    id: GUIDE_ROW + part.place,
    label: part.section?.replace(/^\d+\. /, '') ?? part.page,
    description: part.section ? part.page : part.about,
    icon: 'book',
  }));

/** A page of Stroma's guide in Markdown; undefined: there is none (a tab saved by another version). */
export const guidePage = (file: string): string | undefined => {
  const text = file === 'SUMMARY.md' ? undefined : guide().files[file];
  return text && bodyOf(text);
};

/** The address of a picture on a page of the guide. */
export const guidePicture = (file: string, src: string): string | undefined =>
  pictures[`/guide/${linkedPlace(file, src)}`];

/** The way to a page: the guide, its chapter, the page; `open` shows one. */
export function guideCrumbs(file: string, open: (place: string) => void): Crumb[] {
  const { parts } = guide();
  const crumb = (at: string): Crumb[] => {
    const part = parts.find((p) => p.place === at);
    return part ? [{ label: part.page, run: () => open(at) }] : [];
  };
  const chapter = file.replace(/[^/]+$/, GUIDE_HOME);
  const way = [...new Set([chapter, file])].filter((at) => at !== GUIDE_HOME);
  return [{ label: 'Guide', icon: 'book', run: () => open(GUIDE_HOME) }, ...way.flatMap(crumb)];
}
