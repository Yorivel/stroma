/**
 * Text search for the find box (VS Code's Ctrl+F): builds a matcher from the query and its options, finds the
 * matches in a text, and splits a text into plain and matched pieces for highlighting (also the quick input's). No UI
 * here.
 */
import type { Match } from './filters';

/** The find box's toggles. */
export interface FindOptions {
  /** Aa: upper and lower case must match. */
  matchCase: boolean;
  /** ab: only whole words match. */
  wholeWord: boolean;
  /** .*: the query is a regular expression. */
  regex: boolean;
}

/** What a query compiles to: nothing to search for, a regular expression, or an error message. */
export type Matcher = { kind: 'empty' } | { kind: 'ok'; regex: RegExp } | { kind: 'invalid'; message: string };

const escape = (text: string) => text.replace(/[.*+?^${}()|[\]\\]/g, '\\$&');

/** Compiles the query; an empty query matches nothing, a broken regular expression gives `invalid`. */
export function matcher(query: string, options: FindOptions): Matcher {
  if (query === '') return { kind: 'empty' };
  let source = options.regex ? query : escape(query);
  if (options.wholeWord) source = `\\b(?:${source})\\b`;
  try {
    return { kind: 'ok', regex: new RegExp(source, options.matchCase ? 'gu' : 'giu') };
  } catch (e) {
    return { kind: 'invalid', message: e instanceof Error ? e.message : String(e) };
  }
}

/** Where the regular expression matches in the text, in order. Empty matches are skipped. */
export function ranges(text: string, regex: RegExp): Match[] {
  const out: Match[] = [];
  regex.lastIndex = 0;
  for (const m of text.matchAll(regex)) {
    if (m[0].length > 0) out.push({ start: m.index, end: m.index + m[0].length });
  }
  return out;
}

/** The web addresses in a text (VS Code's links), without the punctuation after them. */
export const LINKS = /https?:\/\/[^\s<>"']*[^\s<>"'.,;:!?)\]}]/g;

/** A piece of a text for display: plain or matched. */
export interface Piece {
  text: string;
  match: boolean;
}

/** Splits the text at the matched ranges (in order, not overlapping). */
export function pieces(text: string, matched: Match[]): Piece[] {
  const out: Piece[] = [];
  let at = 0;
  for (const { start, end } of matched) {
    if (start > at) out.push({ text: text.slice(at, start), match: false });
    out.push({ text: text.slice(start, end), match: true });
    at = end;
  }
  if (at < text.length) out.push({ text: text.slice(at), match: false });
  return out;
}
