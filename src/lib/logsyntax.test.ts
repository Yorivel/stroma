import { describe, expect, it } from 'vitest';
import { tokenizeLog, type LogToken } from './logsyntax';

const tokens = (line: string) =>
  tokenizeLog(line)
    .filter((p) => p.token)
    .map((p): [string, LogToken | undefined] => [p.text, p.token]);

describe('tokenizeLog', () => {
  it('colours a line as VS Code did (measured live: the Window log, 1.150)', () => {
    expect(
      tokens(
        '2026-12-12 04:15:05.699 [info] [Window] [AgentHost] No signed-in session resolved for resource: https://api.github.com',
      ),
    ).toEqual([
      ['2026-12-12', 'date'],
      ['04:15:05.699', 'date'],
      ['[info]', 'info'],
      ['https://api.github.com', 'constant'],
    ]);
    expect(tokens('false')).toEqual([['false', 'constant']]);
    expect(tokens("Could not read file 'c:\\Program Files' (Error: Unable")).toEqual([
      ["'c:\\Program Files'", 'string'],
      ['Error', 'error'],
    ]);
  });

  it('keeps every piece of the text, in order', () => {
    const line = '2026-12-12 04:15:05.725 [warning] profile copy "x" failed: 3 files';
    expect(
      tokenizeLog(line)
        .map((p) => p.text)
        .join(''),
    ).toBe(line);
  });

  it('matches a mid-pattern (?i) only after it, as Oniguruma does', () => {
    expect(tokens('debug me')).toEqual([]);
    expect(tokens('Debug me')).toEqual([['Debug', 'debug']]);
    expect(tokens('DeBuG: me')).toEqual([['DeBuG:', 'debug']]);
    expect(tokens('[ERROR] x')).toEqual([['[ERROR]', 'error']]);
  });
});
