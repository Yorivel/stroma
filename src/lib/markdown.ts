/**
 * The Markdown CHANGELOG.md and the guide (`guide/`) are written in, as pieces to draw (Markdown.svelte): headings, lists
 * (an item may run over several indented lines, and hold a nested list), paragraphs, tables, code and pictures, and
 * GitBook's hints, folds and page links; inside them `code`, **bold**, _slanted_ and [links](https://...). Pure: no HTML is
 * built, so nothing in the text can become markup.
 */

/** A run of text inside a block. */
export type Inline =
  | { kind: 'text'; text: string }
  | { kind: 'code'; text: string }
  | { kind: 'bold' | 'slanted'; text: Inline[] }
  | { kind: 'link'; text: string; href: string }
  /** To a page beside this one: `conflicts.md`, `../mods/install.md#from-a-file`. */
  | { kind: 'page'; text: string; href: string };

/** A list item: its text and any list nested in it. */
export interface Item {
  text: Inline[];
  items: Item[];
}

/** A block of the page. */
export type Block =
  | { kind: 'heading'; level: number; text: Inline[] }
  | { kind: 'list'; ordered?: boolean; items: Item[] }
  | { kind: 'paragraph'; text: Inline[] }
  | { kind: 'code'; text: string }
  | { kind: 'table'; head: Inline[][]; rows: Inline[][][] }
  | { kind: 'picture'; alt: string; src: string }
  | { kind: 'hint'; style: string; blocks: Block[] }
  | { kind: 'fold'; summary: Inline[]; blocks: Block[] }
  | { kind: 'pages'; links: { text: string; href: string }[] };

/** What the runs say, without their looks. */
export const plainText = (runs: Inline[]): string =>
  runs.map((run) => (typeof run.text === 'string' ? run.text : plainText(run.text))).join('');

/** `text` split into its runs. Links keep only http(s) addresses (VS Code's release notes allow those only). */
export function inline(text: string): Inline[] {
  const out: Inline[] = [];
  const pattern = /`([^`]+)`|\*\*([^*]+)\*\*|\[([^\]]+)\]\(([^)\s]+)\)|(?<![\p{L}\p{N}])_([^_`]+)_(?![\p{L}\p{N}])/gu;
  let at = 0;
  for (const m of text.matchAll(pattern)) {
    if (m.index > at) out.push({ kind: 'text', text: text.slice(at, m.index) });
    if (m[1] !== undefined) out.push({ kind: 'code', text: m[1] });
    else if (m[2] !== undefined) out.push({ kind: 'bold', text: inline(m[2]) });
    else if (m[5] !== undefined) out.push({ kind: 'slanted', text: inline(m[5]) });
    else if (/^https?:\/\//.test(m[4])) out.push({ kind: 'link', text: m[3], href: m[4] });
    else if (/^(?:[\w./-]+\.md)?(?:#[^#]+)?$/.test(m[4])) out.push({ kind: 'page', text: m[3], href: m[4] });
    else out.push({ kind: 'text', text: m[3] });
    at = m.index + m[0].length;
  }
  if (at < text.length) out.push({ kind: 'text', text: text.slice(at) });
  return out;
}

const indentOf = (line: string) => line.length - line.trimStart().length;

const BULLET = /^(\s*)(?:[-*]|(\d+)\.) (.*)$/;
/** What a paragraph ends at, besides an empty line. */
const STARTS = /^(#{1,6} |\s*[-*] |\s*1\. |```|\||!\[|\{% |<\/?details>)/;
const cells = (row: string) =>
  row
    .trim()
    .replace(/^\||\|$/g, '')
    .split('|')
    .map((cell) => inline(cell.trim()));

/** The page's blocks from `source`. */
export function parse(source: string): Block[] {
  const blocks: Block[] = [];
  const lines = source.replace(/\r\n/g, '\n').split('\n');
  let i = 0;

  /** The list starting at line `i`, its bullets at `indent`: items and their continuation and nested lines. */
  function list(indent: number): Item[] {
    const items: { text: string; items: Item[] }[] = [];
    while (i < lines.length) {
      const line = lines[i];
      const bullet = BULLET.exec(line);
      if (!line.trim()) {
        // (a blank line ends the list unless an item of it, or deeper, follows)
        const next = lines.slice(i + 1).find((l) => l.trim());
        if (!next || indentOf(next) < indent || !BULLET.test(next)) break;
        i++;
      } else if (bullet && bullet[1].length === indent) {
        items.push({ text: bullet[3].trim(), items: [] });
        i++;
      } else if (bullet && bullet[1].length > indent && items.length) {
        items.at(-1)!.items.push(...list(bullet[1].length));
      } else if (indentOf(line) > indent && items.length) {
        items.at(-1)!.text += ' ' + line.trim();
        i++;
      } else break;
    }
    return items.map((it) => ({ text: inline(it.text), items: it.items }));
  }

  /** The lines up to the one that is `end`, which is passed too. */
  function until(end: string): string[] {
    const from = i;
    while (i < lines.length && lines[i].trim() !== end) i++;
    return lines.slice(from, i++);
  }

  while (i < lines.length) {
    const line = lines[i];
    const heading = /^(#{1,6}) (.*)$/.exec(line);
    const picture = /^!\[([^\]]*)\]\(([^)]+)\)$/.exec(line.trim());
    const hint = /^\{% hint style="(\w+)" %\}$/.exec(line.trim());
    const first = BULLET.exec(line);
    if (!line.trim()) i++;
    else if (heading) {
      blocks.push({ kind: 'heading', level: heading[1].length, text: inline(heading[2].trim()) });
      i++;
    } else if (picture) {
      blocks.push({ kind: 'picture', alt: picture[1], src: picture[2] });
      i++;
    } else if (hint) {
      i++;
      blocks.push({ kind: 'hint', style: hint[1], blocks: parse(until('{% endhint %}').join('\n')) });
    } else if (line.startsWith('{% content-ref ')) {
      i++;
      const link = until('{% endcontent-ref %}')
        .flatMap((l) => inline(l.trim()))
        .find((run) => run.kind === 'page');
      const before = blocks.at(-1);
      if (link && before?.kind === 'pages') before.links.push({ text: link.text, href: link.href });
      else if (link) blocks.push({ kind: 'pages', links: [{ text: link.text, href: link.href }] });
    } else if (line.trim() === '<details>') {
      i++;
      const inside = until('</details>').join('\n');
      const summary = /<summary>(.*?)<\/summary>/.exec(inside);
      const rest = inside.slice(summary ? summary.index + summary[0].length : 0);
      blocks.push({ kind: 'fold', summary: inline(summary?.[1] ?? 'More'), blocks: parse(rest) });
    } else if (line.startsWith('```')) {
      i++;
      blocks.push({ kind: 'code', text: until('```').join('\n') });
    } else if (line.startsWith('|') && /^\|[\s|:-]+$/.test(lines[i + 1] ?? '')) {
      i += 2;
      const rows: Inline[][][] = [];
      while (lines[i]?.startsWith('|')) rows.push(cells(lines[i++]));
      blocks.push({ kind: 'table', head: cells(line), rows });
    } else if (first && (first[2] === undefined || first[2] === '1'))
      blocks.push({ kind: 'list', ...(first[2] ? { ordered: true } : {}), items: list(indentOf(line)) });
    else {
      const text = [lines[i++].trim()];
      while (i < lines.length && lines[i].trim() && !STARTS.test(lines[i])) text.push(lines[i++].trim());
      blocks.push({ kind: 'paragraph', text: inline(text.join(' ')) });
    }
  }
  return blocks;
}

/** The section of a Keep a Changelog file for `version` ("## [0.2.0] - date"), without its own heading; null if none. */
export function changelogSection(changelog: string, version: string): string | null {
  const lines = changelog.replace(/\r\n/g, '\n').split('\n');
  const start = lines.findIndex((l) => l.startsWith(`## [${version}]`));
  if (start < 0) return null;
  const end = lines.findIndex((l, i) => i > start && l.startsWith('## '));
  return lines
    .slice(start + 1, end < 0 ? undefined : end)
    .join('\n')
    .trim();
}

/** The day `version` was released, from its heading in a Keep a Changelog file ("## [0.2.0] - 2026-12-13"), as ms
 *  since 1970 (midnight UTC); undefined for a version without a date (Unreleased: a development build). */
export function releaseDate(changelog: string, version: string): number | undefined {
  const escaped = version.replace(/[.*+?^${}()|[\]\\]/g, '\\$&');
  const found = new RegExp(`^## \\[${escaped}\\] - (\\d{4}-\\d{2}-\\d{2})`, 'm').exec(changelog);
  const date = found ? Date.parse(found[1]) : NaN;
  return Number.isNaN(date) ? undefined : date;
}

/** How long `ms` is, in whole units with full words, as VS Code's `fromNow(date, false, true)` says an age:
 *  "45 seconds", "1 minute", "3 days", "2 weeks", "2 months", "1 year". */
export function age(ms: number): string {
  const units: [number, string][] = [
    [365 * 86_400, 'year'],
    [30 * 86_400, 'month'],
    [7 * 86_400, 'week'],
    [86_400, 'day'],
    [3_600, 'hour'],
    [60, 'minute'],
  ];
  const seconds = Math.max(0, Math.round(ms / 1000));
  const [size, word] = units.find(([size]) => seconds >= size) ?? [1, 'second'];
  const n = Math.floor(seconds / size);
  return `${n} ${word}${n === 1 ? '' : 's'}`;
}

/** Whether `from` -> `to` changes the major or minor number (VS Code opens the release notes then). */
export function isMajorMinorUpdate(from: string, to: string): boolean {
  const parts = (v: string) => v.split('.').map(Number);
  const [a, b] = [parts(from), parts(to)];
  if (a.length < 2 || b.length < 2 || [...a, ...b].some(Number.isNaN)) return false;
  return a[0] !== b[0] || a[1] !== b[1];
}
