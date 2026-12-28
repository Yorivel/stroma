/*---------------------------------------------------------------------------------------------
 *  Copyright (c) Microsoft Corporation. All rights reserved.
 *  Licensed under the MIT License. See THIRD_PARTY_NOTICES.md.
 *  Ported from VS Code 1.146.0: src/vs/base/common/filters.ts (matchesFuzzy and what it uses) and strings.ts
 *  (convertSimple2RegExpPattern). Logic unchanged; Korean alternate characters left out.
 *--------------------------------------------------------------------------------------------*/

/**
 * VS Code's quick pick matching: `matchesFuzzy` tries the query as a case-insensitive pattern (`*` matches anything),
 * then as a prefix, as camel case initials (`gW` in `getWidget`), and as a contiguous substring. It returns the
 * matched ranges (end exclusive), or null.
 */

/** A matched range of the label, end exclusive. */
export interface Match {
  start: number;
  end: number;
}

type Filter = (word: string, wordToMatchAgainst: string) => Match[] | null;

function or(...filters: Filter[]): Filter {
  return (word, against) => {
    for (const f of filters) {
      const match = f(word, against);
      if (match) return match;
    }
    return null;
  };
}

/** Matches when the label starts with the query, ignoring case. */
function matchesPrefix(word: string, against: string): Match[] | null {
  if (!against || against.length < word.length) return null;
  if (!against.toLowerCase().startsWith(word.toLowerCase())) return null;
  return word.length > 0 ? [{ start: 0, end: word.length }] : [];
}

/** Matches the query anywhere in the label, as one piece, ignoring case. */
function matchesContiguousSubString(word: string, against: string): Match[] | null {
  if (word.length > against.length) return null;
  const index = against.toLowerCase().indexOf(word.toLowerCase());
  if (index === -1) return null;
  return [{ start: index, end: index + word.length }];
}

const isLower = (code: number) => code >= 97 && code <= 122;
const isUpper = (code: number) => code >= 65 && code <= 90;
const isNumber = (code: number) => code >= 48 && code <= 57;
const isWhitespace = (code: number) => code === 32 || code === 9 || code === 10 || code === 13;
const isAlphanumeric = (code: number) => isLower(code) || isUpper(code) || isNumber(code);

function join(head: Match, tail: Match[]): Match[] {
  if (tail.length === 0) tail = [head];
  else if (head.end === tail[0].start) tail[0].start = head.start;
  else tail.unshift(head);
  return tail;
}

function nextAnchor(camelCaseWord: string, start: number): number {
  for (let i = start; i < camelCaseWord.length; i++) {
    const c = camelCaseWord.charCodeAt(i);
    if (isUpper(c) || isNumber(c) || (i > 0 && !isAlphanumeric(camelCaseWord.charCodeAt(i - 1)))) return i;
  }
  return camelCaseWord.length;
}

function matchesCamelCaseFrom(word: string, camelCaseWord: string, i: number, j: number): Match[] | null {
  if (i === word.length) return [];
  if (j === camelCaseWord.length) return null;
  if (word[i] !== camelCaseWord[j].toLowerCase()) return null;
  let result: Match[] | null = matchesCamelCaseFrom(word, camelCaseWord, i + 1, j + 1);
  let nextUpperIndex = j + 1;
  while (!result && (nextUpperIndex = nextAnchor(camelCaseWord, nextUpperIndex)) < camelCaseWord.length) {
    result = matchesCamelCaseFrom(word, camelCaseWord, i + 1, nextUpperIndex);
    nextUpperIndex++;
  }
  return result === null ? null : join({ start: j, end: j + 1 }, result);
}

interface CamelCaseAnalysis {
  upperPercent: number;
  lowerPercent: number;
  alphaPercent: number;
  numericPercent: number;
}

function analyzeCamelCaseWord(word: string): CamelCaseAnalysis {
  let upper = 0;
  let lower = 0;
  let alpha = 0;
  let numeric = 0;
  for (let i = 0; i < word.length; i++) {
    const code = word.charCodeAt(i);
    if (isUpper(code)) upper++;
    if (isLower(code)) lower++;
    if (isAlphanumeric(code)) alpha++;
    if (isNumber(code)) numeric++;
  }
  return {
    upperPercent: upper / word.length,
    lowerPercent: lower / word.length,
    alphaPercent: alpha / word.length,
    numericPercent: numeric / word.length,
  };
}

const isUpperCaseWord = (a: CamelCaseAnalysis) => a.lowerPercent === 0 && a.upperPercent > 0.6;
const isCamelCaseWord = (a: CamelCaseAnalysis) =>
  a.lowerPercent > 0.2 && a.upperPercent < 0.8 && a.alphaPercent > 0.6 && a.numericPercent < 0.2;

function isCamelCasePattern(word: string): boolean {
  let upper = 0;
  let lower = 0;
  let whitespace = 0;
  for (let i = 0; i < word.length; i++) {
    const code = word.charCodeAt(i);
    if (isUpper(code)) upper++;
    if (isLower(code)) lower++;
    if (isWhitespace(code)) whitespace++;
  }
  if ((upper === 0 || lower === 0) && whitespace === 0) return word.length <= 30;
  return upper <= 5;
}

/** Matches the query as the initials of the label's words (`aag` in "Add a Game"). */
function matchesCamelCase(word: string, camelCaseWord: string): Match[] | null {
  if (!camelCaseWord) return null;
  camelCaseWord = camelCaseWord.trim();
  if (camelCaseWord.length === 0 || !isCamelCasePattern(word)) return null;
  if (camelCaseWord.length > 60) camelCaseWord = camelCaseWord.substring(0, 60);
  const analysis = analyzeCamelCaseWord(camelCaseWord);
  if (!isCamelCaseWord(analysis)) {
    if (!isUpperCaseWord(analysis)) return null;
    camelCaseWord = camelCaseWord.toLowerCase();
  }
  let result: Match[] | null = null;
  let i = 0;
  word = word.toLowerCase();
  while (i < camelCaseWord.length && (result = matchesCamelCaseFrom(word, camelCaseWord, 0, i)) === null) {
    i = nextAnchor(camelCaseWord, i + 1);
  }
  return result;
}

/** The query as a pattern: everything literal except `*` (strings.ts convertSimple2RegExpPattern). */
function convertSimple2RegExpPattern(pattern: string): string {
  return pattern.replace(/[-\\{}+?|^$.,[\]()#\s]/g, '\\$&').replace(/[*]/g, '.*');
}

const fuzzyContiguousFilter = or(matchesPrefix, matchesCamelCase, matchesContiguousSubString);
const regExpCache = new Map<string, RegExp>();

/** VS Code's quick pick matcher (see the module comment). */
export function matchesFuzzy(word: string, against: string): Match[] | null {
  let regexp = regExpCache.get(word);
  if (!regexp) {
    regexp = new RegExp(convertSimple2RegExpPattern(word), 'i');
    if (regExpCache.size > 1000) regExpCache.clear();
    regExpCache.set(word, regexp);
  }
  const match = regexp.exec(against);
  if (match) return [{ start: match.index, end: match.index + match[0].length }];
  return fuzzyContiguousFilter(word, against);
}

/** The `items` whose label matches what is typed, an earlier match first (a request that finds its rows itself orders
 *  them as the quick pick does its own); then those only their other words (`also`) match. */
export const bestFirst = <T extends { label: string; also?: string }>(typed: string, items: T[]): T[] => {
  const by = (list: T[], text: (item: T) => string | undefined) =>
    list
      .flatMap(
        (item) =>
          matchesFuzzy(typed, text(item) ?? '')
            ?.map(({ start }) => ({ item, start }))
            .slice(0, 1) ?? [],
      )
      .sort((a, b) => a.start - b.start)
      .map((m) => m.item);
  const named = by(items, (item) => item.label);
  return [
    ...named,
    ...by(
      items.filter((item) => item.also && !named.includes(item)),
      (item) => item.also,
    ),
  ];
};
