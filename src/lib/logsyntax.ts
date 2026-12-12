/**
 * The colours of a log line, as VS Code's Output view gives them: its `log` grammar (extensions/log/syntaxes/
 * log.tmLanguage.json, from emilast/vscode-logfile-highlighter 3.7.0, MIT; THIRD_PARTY_NOTICES.md), its patterns in
 * the same order. As TextMate does, at each place the pattern matching earliest wins, the first listed on a tie.
 * Differences, none visible in Stroma's lines: Oniguruma's `(?i)` becomes the `i` flag, a possessive `+` an ordinary
 * one, and the multi-line exception block (a stack trace's `at ...` lines) is left out.
 */

/** What a piece of a line is; its colour is the theme's for the grammar's scope (app.css `--log-*`). `error` and
 *  `exception` take the string colour, bold and italic: the grammar names their scopes "string.regexp, strong" and
 *  "string.regexp, emphasis", and "string.regexp," (with its comma) matches the theme's `string` rule. */
export type LogToken = 'date' | 'debug' | 'info' | 'warning' | 'error' | 'constant' | 'string' | 'exception';

/** A piece of a line: plain text has no token. */
export interface LogPiece {
  text: string;
  token?: LogToken;
}

const lineStart = String.raw`(?<=^[\s\d\p]*)`;

/** `words` in any case, for a pattern's branch after Oniguruma's `(?i)` (which leaves the branches before it alone). */
const anyCase = (...words: string[]) =>
  words
    .map((w) => [...w].map((c) => (/[a-z]/i.test(c) ? `[${c.toLowerCase()}${c.toUpperCase()}]` : c)).join(''))
    .join('|');

/** The grammar's patterns, in its order: [regex, token]. */
const PATTERNS: [RegExp, LogToken][] = [
  [/\b([Tt]race|TRACE)\b:?/g, 'date'], // (comment log.verbose: the comment colour)
  [/\[(verbose|verb|vrb|vb|v)\]/gi, 'date'],
  [new RegExp(String.raw`${lineStart}\bV\b`, 'g'), 'date'],
  [new RegExp(String.raw`\b(DEBUG|Debug)\b|\b(${anyCase('debug')}):`, 'g'), 'debug'],
  [/\[(debug|dbug|dbg|de|d)\]/gi, 'debug'],
  [new RegExp(String.raw`${lineStart}\bD\b`, 'g'), 'debug'],
  [
    new RegExp(String.raw`\b(HINT|INFO|INFORMATION|Info|NOTICE|II)\b|\b(${anyCase('info', 'information')}):`, 'g'),
    'info',
  ],
  [/\[(information|info|inf|in|i)\]/gi, 'info'],
  [new RegExp(String.raw`${lineStart}\bI\b`, 'g'), 'info'],
  [new RegExp(String.raw`\b(WARNING|WARN|Warn|WW)\b|\b(${anyCase('warning')}):`, 'g'), 'warning'],
  [/\[(warning|warn|wrn|wn|w)\]/gi, 'warning'],
  [new RegExp(String.raw`${lineStart}\bW\b`, 'g'), 'warning'],
  [
    new RegExp(
      String.raw`\b(ALERT|CRITICAL|EMERGENCY|ERROR|FAILURE|FAIL|Fatal|FATAL|Error|EE)\b|\b(${anyCase('error')}):`,
      'g',
    ),
    'error',
  ],
  [/\[(error|eror|err|er|e|fatal|fatl|ftl|fa|f)\]/gi, 'error'],
  [new RegExp(String.raw`${lineStart}\bE\b`, 'g'), 'error'],
  [/\b\d{4}-\d{2}-\d{2}(?=T|\b)/g, 'date'],
  [/(?<=(^|\s))\d{2}[^\w\s]\d{2}[^\w\s]\d{4}\b/g, 'date'],
  [/T?\d{1,2}:\d{2}(:\d{2}([.,]\d{1,})?)?(Z| ?[+-]\d{1,2}:\d{2})?\b/g, 'date'],
  [/T\d{2}\d{2}(\d{2}([.,]\d{1,})?)?(Z| ?[+-]\d{1,2}\d{2})?\b/g, 'date'],
  [/\b([0-9a-fA-F]{64}|[0-9a-fA-F]{40}|[0-9a-fA-F]{10}|[0-9a-fA-F]{7})\b/g, 'constant'],
  [/\b[0-9a-fA-F]{8}[-]?([0-9a-fA-F]{4}[-]?){3}[0-9a-fA-F]{12}\b/g, 'constant'],
  [/\b([0-9a-fA-F]{2,}[:-])+[0-9a-fA-F]{2,}\b/g, 'constant'],
  [/\b([0-9]+|true|false|null)\b/g, 'constant'],
  [/\b(0x[a-fA-F0-9]+)\b/g, 'constant'],
  [/"[^"]*"/g, 'string'],
  [/(?<![\w])'[^']*'/g, 'string'],
  [/\b([a-zA-Z.]*Exception)\b/g, 'exception'],
  [/\b[a-z]+:\/\/\S+\b\/?/g, 'constant'],
  [/(?<![\w/\\])([\w-]+\.)+([\w-])+(?![\w/\\])/g, 'constant'],
];

/** `line` (one line, no line break) in pieces with their tokens. */
export function tokenizeLog(line: string): LogPiece[] {
  const pieces: LogPiece[] = [];
  let at = 0;
  let plain = 0;
  while (at < line.length) {
    let best: { start: number; end: number; token: LogToken } | null = null;
    for (const [pattern, token] of PATTERNS) {
      pattern.lastIndex = at;
      const m = pattern.exec(line);
      if (m && m[0].length && (!best || m.index < best.start))
        best = { start: m.index, end: m.index + m[0].length, token };
    }
    if (!best) break;
    if (best.start > plain) pieces.push({ text: line.slice(plain, best.start) });
    pieces.push({ text: line.slice(best.start, best.end), token: best.token });
    at = plain = best.end;
  }
  if (plain < line.length) pieces.push({ text: line.slice(plain) });
  return pieces;
}
