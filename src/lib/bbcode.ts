/**
 * A Nexus Mods description as a tree to draw (components/Description.svelte): BBCode, with `<br />` and HTML entities,
 * as Nexus's API gives it. Pure: no HTML is built, so nothing in the text can become markup. What isn't a known tag
 * stays as it was written.
 */

/** A tag with what is in it. */
export interface Tagged {
  tag: Tag;
  /** What stands after `=` (a web address, a size, a colour); for `img` and `youtube` what is between the tags. */
  value: string;
  children: Part[];
}
export type Part = string | Tagged;

const TAGS = [
  ...(['b', 'i', 'u', 's', 'sub', 'sup', 'size', 'color', 'font', 'url', 'email', 'user', 'img', 'youtube'] as const),
  ...(['list', '*', 'code', 'quote', 'spoiler', 'heading', 'center', 'left', 'right', 'justify', 'line'] as const),
  ...(['table', 'tr', 'td', 'th'] as const),
];
export type Tag = (typeof TAGS)[number];
const KNOWN = new Map<string, Tag>(TAGS.map((t) => [t, t]));
KNOWN.set('strike', 's').set('hr', 'line').set('h', 'heading');

/** Tags that make a block of their own: the line break next to them isn't another one. */
const BLOCKS = new Set<Tag>(TAGS.slice(TAGS.indexOf('list')));
/** Only other tags stand in these, not text. */
const HOLDERS = new Set<Tag>(['list', 'table', 'tr']);
/** Deeper than any page is: tags further in are left out. */
const DEEPEST = 40;

const ENTITIES: Record<string, string> = { amp: '&', lt: '<', gt: '>', quot: '"', apos: "'", nbsp: ' ' };
/** The HTML entities in a text as their characters. */
export const decodeEntities = (text: string): string =>
  text.replace(/&(?:#(\d{1,7})|#x([\da-f]{1,6})|(\w+));/gi, (all, decimal, hex, name) => {
    if (name) return ENTITIES[name.toLowerCase()] ?? all;
    const code = decimal ? Number(decimal) : parseInt(hex, 16);
    return code > 0 && code <= 0x10ffff ? String.fromCodePoint(code) : all;
  });

/** All the text in `parts`. */
export const textOf = (parts: Part[]): string =>
  parts.map((p) => (typeof p === 'string' ? p : textOf(p.children))).join('');

/** The tree of a description. */
export function parseBBCode(source: string): Part[] {
  const text = source.replace(/\r/g, '').replace(/\n?<br\s*\/?>/gi, '\n');
  const root: Part[] = [];
  const open: Tagged[] = [];
  /** A block began or ended just now: a line break here is its own. */
  let atBlock = true;

  const inside = () => open.at(-1)?.children ?? root;
  function add(raw: string) {
    let t = decodeEntities(atBlock && raw.startsWith('\n') ? raw.slice(1) : raw);
    const holder = open.at(-1);
    if (holder && HOLDERS.has(holder.tag)) {
      t = t.trim();
      if (t && holder.tag === 'list') begin('*', ''); // (text before the first bullet: one of its own)
    }
    if (!t) return;
    atBlock = false;
    const parts = inside();
    const last = parts.length - 1;
    if (typeof parts[last] === 'string') parts[last] += t;
    else parts.push(t);
  }
  function begin(tag: Tag, value: string, children: Part[] = []) {
    const made: Tagged = { tag, value, children };
    inside().push(made);
    open.push(made);
    if (BLOCKS.has(tag)) atBlock = true;
  }
  /** Ends the innermost open tag. */
  function end() {
    const { tag, children } = open.pop()!;
    if (!BLOCKS.has(tag)) return;
    const last = children.length - 1;
    const tail = children[last];
    if (typeof tail === 'string' && tag !== 'code') {
      const kept = tail.trimEnd();
      if (kept) children[last] = kept;
      else children.pop();
    }
    atBlock = true;
  }
  /** Where `tag` is open: its place among the open ones, not looking out of the list or table around it. */
  function find(tag: Tag, stops: Tag[] = []): number {
    for (let i = open.length - 1; i >= 0; i--) {
      if (open[i].tag === tag) return i;
      if (stops.includes(open[i].tag)) return -1;
    }
    return -1;
  }
  const endFrom = (at: number) => {
    while (open.length > at) end();
  };

  const tags = /\[(\/?)(\*|[a-z]+)(?:=([^\]]*)|\s[^\]]*)?\]/gi;
  let at = 0;
  for (let m = tags.exec(text); m; m = tags.exec(text)) {
    const tag = KNOWN.get(m[2].toLowerCase());
    if (!tag) continue;
    add(text.slice(at, m.index));
    at = tags.lastIndex;
    const value = decodeEntities(m[3] ?? '')
      .trim()
      .replace(/^(["'])(.*)\1$/, '$2');
    if (m[1]) {
      const from = find(tag, tag === '*' ? ['list'] : HOLDERS.has(tag) ? [] : ['list', 'table']);
      if (from >= 0) endFrom(from);
      continue;
    }
    if (open.length >= DEEPEST) continue;
    if (tag === 'line') {
      begin(tag, '');
      end();
    } else if (tag === 'code' || tag === 'img' || tag === 'youtube') {
      // (nothing in them is a tag)
      const close = text.toLowerCase().indexOf(`[/${m[2].toLowerCase()}]`, at);
      const until = close < 0 ? text.length : close;
      const raw = decodeEntities(text.slice(at, until));
      at = tags.lastIndex = close < 0 ? until : close + m[2].length + 3;
      begin(tag, tag === 'code' ? '' : raw.trim(), tag === 'code' ? [raw.replace(/^\n|\n$/g, '')] : []);
      end();
      if (tag !== 'code') atBlock = false;
    } else if (tag === '*') {
      const list = find('list');
      if (list < 0) add('• ');
      else {
        endFrom(list + 1);
        begin(tag, '');
      }
    } else begin(tag, value);
  }
  add(text.slice(at));
  endFrom(0);
  return root;
}

/** A web address as a page gives it, made whole; null: not one. */
export function webAddress(text: string): string | null {
  const t = text.trim();
  const url = /^https?:\/\//i.test(t) ? t : /^www\.[^\s]+$/i.test(t) ? `https://${t}` : null;
  return url && URL.canParse(url) ? new URL(url).href : null;
}

/** The mod page of `domain`'s game that a web address names, and its tab (`?tab=files`). */
export function modPageOf(url: string, domain: string): { modId: number; tab: string | null } | null {
  if (!URL.canParse(url)) return null;
  const { hostname, pathname, searchParams } = new URL(url);
  const m = /^\/(?:games\/)?([^/]+)\/mods\/(\d+)\/?$/.exec(pathname);
  if (!m || !/^(www\.)?nexusmods\.com$/.test(hostname) || m[1].toLowerCase() !== domain.toLowerCase()) return null;
  return { modId: Number(m[2]), tab: searchParams.get('tab') };
}

/** A YouTube video's id, from what stands in its tag (the id, or an address). */
export const youtubeId = (text: string): string | null =>
  /^(?:https?:\/\/\S*?(?:v=|youtu\.be\/|embed\/))?([\w-]{11})(?:[?&#]\S*)?$/.exec(text.trim())?.[1] ?? null;

/** Markdown as Nexus Mods' collection pages take it, written as BBCode for parseBBCode (one way to draw both):
 *  headings, **bold**, *italics*, pictures, links (a picture may be one), `-` / `*` / `1.` lists and `---`
 *  lines. What isn't one of them stays as it was written. */
export function markdownToBBCode(source: string): string {
  const inline = (line: string) =>
    line
      .replace(/!\[[^\]]*\]\(\s*(\S+?)(?:\s+"[^"]*")?\s*\)/g, '[img]$1[/img]')
      .replace(
        /\[((?:\[img\][^[]*\[\/img\]|[^[\]])*)\]\(\s*(\S+?)\s*\)/g,
        (_, text, url) => `[url=${url}]${text || url}[/url]`,
      )
      .replace(/`([^`]+)`/g, '$1') // (BBCode's code is a block: inline code reads as its text)
      .replace(/(\*\*|__)(?=\S)(.+?)(?<=\S)\1/g, '[b]$2[/b]')
      .replace(/(^|[^*\w])([*_])(?=\S)(.+?)(?<=\S)\2(?![*\w])/g, '$1[i]$3[/i]');
  const out: string[] = [];
  let list = false;
  for (const raw of source.replace(/\r/g, '').split('\n')) {
    const item = /^\s*(?:[-*+]|\d+[.)])\s+(.*)$/.exec(raw);
    if (list && !item) out.push('[/list]');
    if (item && !list) out.push('[list]');
    list = !!item;
    const heading = /^\s*#{1,6}\s+(.*?)\s*#*\s*$/.exec(raw);
    if (item) out.push(`[*]${inline(item[1])}`);
    else if (heading) out.push(`[heading]${inline(heading[1])}[/heading]`);
    else if (/^\s*([-*_])(\s*\1){2,}\s*$/.test(raw)) out.push('[line]');
    else out.push(inline(raw));
  }
  if (list) out.push('[/list]');
  return out.join('\n');
}
