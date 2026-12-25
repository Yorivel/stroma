/*
 * The user guide's search (Help: Search Guide..., and the Command Palette's "guide" rows): `guide/`'s own pages, built into
 * Stroma, so it finds what this version's guide says, without the network. A row opens its page, or its section, on
 * GitBook in the browser.
 */
import type { PickItem } from './types';

/** Where GitBook publishes `guide/`. */
export const GUIDE = 'https://strahlimeier.gitbook.io/stroma/';

/** A page of the guide, or one of its sections. */
export interface GuidePart {
  url: string;
  /** The page's title, and the section's (none: the page itself, up to its first section). */
  page: string;
  section?: string;
  /** The page's one-line description. */
  about: string;
  /** What it says, in small letters. */
  text: string;
}

/** What GitBook makes of a heading for a link to it (seen in its pages: "id-1.-install-stroma", "ignore-what-doesnt-matter"). */
function anchorOf(heading: string): string {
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

/** The guide's parts in its own order: `files` by their path in `guide/`, SUMMARY.md among them. */
export function readGuide(files: Record<string, string>): GuidePart[] {
  const listed = [...(files['SUMMARY.md'] ?? '').matchAll(/^\s*[-*] \[(.+?)\]\((.+?\.md)\)/gm)];
  return listed.flatMap(([, page, file]) => {
    const text = files[file];
    if (text === undefined) return [];
    // (a folder with a page of its own is in the address; one without only sorts the files)
    const [folder, name] = file.includes('/') ? file.split('/') : ['', file];
    const inFolder = folder && files[`${folder}/README.md`] !== undefined ? folder : '';
    const own = name === 'README.md' ? '' : name.replace(/\.md$/, '');
    const url = GUIDE + [inFolder, own].filter(Boolean).join('/');
    const about = /^description: *(.+)$/m.exec(text)?.[1] ?? '';
    const [first, ...sections] = text.replace(/^---\n[\s\S]*?\n---\n/, '').split(/^## /m);
    return [
      { url, page, about, text: plain(first) },
      ...sections.map((part) => {
        const section = part.slice(0, part.indexOf('\n')).trim();
        return { url: `${url}#${anchorOf(section)}`, page, section, about, text: plain(part) };
      }),
    ];
  });
}

/** How well `part` fits `words` (0: not at all): each has to start a word of it, best in what it is called. */
function fit(part: GuidePart, words: RegExp[]): { sum: number; named: boolean } | null {
  const places: [string, number][] = part.section
    ? [
        [part.section, 8],
        [part.page, 2],
        [part.text, 1],
      ]
    : [
        [part.page, 9],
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
  return { sum: sum + Math.min(said, 9) / 10, named };
}

/** The parts that fit what is typed, best first; a page once, by its best part. Nothing typed: every page. `few`: what is
 *  called so, or with none the one that says most of it: for beside other rows. */
export function searchGuide(parts: GuidePart[], typed: string, few = false): GuidePart[] {
  const words = typed.toLowerCase().match(/[\p{L}\p{N}]+/gu) ?? [];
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

/** A part as a row of the quick pick; picked, {@link GuidePart.url} (its id) opens. */
export const guideRow = (part: GuidePart): PickItem => ({
  id: part.url,
  label: part.section?.replace(/^\d+\. /, '') ?? part.page,
  description: part.section ? part.page : part.about,
  icon: 'book',
});

/** Stroma's own guide. */
let guide: GuidePart[] | undefined;
export function findInGuide(typed: string, few = false): PickItem[] {
  guide ??= readGuide(
    Object.fromEntries(
      Object.entries(import.meta.glob<string>('/guide/**/*.md', { eager: true, query: '?raw', import: 'default' })).map(
        ([path, text]) => [path.replace('/guide/', ''), text.replace(/\r\n/g, '\n')],
      ),
    ),
  );
  return searchGuide(guide, typed, few).map(guideRow);
}
