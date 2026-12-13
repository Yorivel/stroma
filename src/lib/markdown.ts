/**
 * The Markdown CHANGELOG.md is written in, as pieces to draw (the release notes tab): headings, bullet lists (an item
 * may run over several indented lines, and hold a nested list), paragraphs; inside them `code`, **bold** and
 * [links](https://...). Pure: no HTML is built, so nothing in the text can become markup.
 */

/** A run of text inside a block. */
export type Inline =
  | { kind: 'text'; text: string }
  | { kind: 'code'; text: string }
  | { kind: 'bold'; text: string }
  | { kind: 'link'; text: string; href: string };

/** A list item: its text and any list nested in it. */
export interface Item {
  text: Inline[];
  items: Item[];
}

/** A block of the page. */
export type Block =
  | { kind: 'heading'; level: number; text: Inline[] }
  | { kind: 'list'; items: Item[] }
  | { kind: 'paragraph'; text: Inline[] };

/** `text` split into its runs. Links keep only http(s) addresses (VS Code's release notes allow those only). */
export function inline(text: string): Inline[] {
  const out: Inline[] = [];
  const pattern = /`([^`]+)`|\*\*([^*]+)\*\*|\[([^\]]+)\]\(([^)\s]+)\)/g;
  let at = 0;
  for (const m of text.matchAll(pattern)) {
    if (m.index > at) out.push({ kind: 'text', text: text.slice(at, m.index) });
    if (m[1] !== undefined) out.push({ kind: 'code', text: m[1] });
    else if (m[2] !== undefined) out.push({ kind: 'bold', text: m[2] });
    else if (/^https?:\/\//.test(m[4])) out.push({ kind: 'link', text: m[3], href: m[4] });
    else out.push({ kind: 'text', text: m[3] });
    at = m.index + m[0].length;
  }
  if (at < text.length) out.push({ kind: 'text', text: text.slice(at) });
  return out;
}

const indentOf = (line: string) => line.length - line.trimStart().length;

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
      const bullet = /^(\s*)[-*] (.*)$/.exec(line);
      if (!line.trim()) {
        // (a blank line ends the list unless an item of it, or deeper, follows)
        const next = lines.slice(i + 1).find((l) => l.trim());
        if (!next || indentOf(next) < indent || !/^\s*[-*] /.test(next)) break;
        i++;
      } else if (bullet && bullet[1].length === indent) {
        items.push({ text: bullet[2].trim(), items: [] });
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

  while (i < lines.length) {
    const line = lines[i];
    const heading = /^(#{1,6}) (.*)$/.exec(line);
    if (!line.trim()) i++;
    else if (heading) {
      blocks.push({ kind: 'heading', level: heading[1].length, text: inline(heading[2].trim()) });
      i++;
    } else if (/^\s*[-*] /.test(line)) blocks.push({ kind: 'list', items: list(indentOf(line)) });
    else {
      const text: string[] = [];
      while (i < lines.length && lines[i].trim() && !/^(#{1,6} |\s*[-*] )/.test(lines[i])) text.push(lines[i++].trim());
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
