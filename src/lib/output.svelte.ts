/**
 * The Output view's state (VS Code's output channel model, outputChannelModel.ts, and its view's filters,
 * outputView.ts): this run's log lines from the core, the filter text and levels, auto scrolling, and where Clear
 * Output left off; and, picked in the channel list, a game's log of its last run (game_log.rs). One instance, shared by the view and its actions in the panel's strip.
 */
import { invoke } from '@tauri-apps/api/core';
import { listen } from '@tauri-apps/api/event';
import { log } from './log';
import { unlisten } from './tauri';
import type { SettingValues } from './types';

/** A log line as the core sends it (logging.rs `LogLine`). */
export interface LogLine {
  /** Milliseconds since 1970; null in a game's log, which has no times. */
  time: number | null;
  level: LogLevel;
  message: string;
}

/** The levels, in the filter menu's order (VS Code's). */
export const LOG_LEVELS = ['trace', 'debug', 'info', 'warning', 'error'] as const;
export type LogLevel = (typeof LOG_LEVELS)[number];

/** How much Stroma writes into its log: from this level on. */
export type Level = SettingValues['log-level'];
/** VS Code's levels and their names (logsActions.ts), for the gear's menu and Set Log Level.... */
export const LEVELS: { id: Level; label: string }[] = [
  { id: 'trace', label: 'Trace' },
  { id: 'debug', label: 'Debug' },
  { id: 'info', label: 'Info' },
  { id: 'warning', label: 'Warning' },
  { id: 'error', label: 'Error' },
  { id: 'off', label: 'Off' },
];

/** The channel of Stroma's own log; every other is a game's id. */
export const STROMA = 'stroma';

/** What the core answers of a game's log (game_log.rs `Part`). */
interface GameLogPart {
  lines: Omit<LogLine, 'time'>[];
  end: number;
  afresh: boolean;
}

/** How many lines are kept (the core's KEEP_LINES): the oldest go first. */
const KEEP = 10_000;

const pad = (n: number, width = 2) => String(n).padStart(width, '0');

/** Lines already written out: each new line filters the whole log again, which wrote every date out each time. */
const formatted = new WeakMap<LogLine, string>();

/** A line as VS Code's log channels write it: "2026-12-12 04:15:05.699 [info] message", in local time;
 *  without one, from the level on. */
export function formatLine(line: LogLine): string {
  let text = formatted.get(line);
  if (text === undefined) {
    text = `[${line.level}] ${line.message}`;
    if (line.time !== null) {
      const d = new Date(line.time);
      const date = `${d.getFullYear()}-${pad(d.getMonth() + 1)}-${pad(d.getDate())}`;
      const time = `${pad(d.getHours())}:${pad(d.getMinutes())}:${pad(d.getSeconds())}.${pad(d.getMilliseconds(), 3)}`;
      text = `${date} ${time} ${text}`;
    }
    formatted.set(line, text);
  }
  return text;
}

/**
 * VS Code's output filter (outputView.ts, FilterOptions): comma-separated terms, any of which a line must contain,
 * and `!term`s it mustn't; case doesn't matter. Answers the terms to highlight and whether `text` passes.
 */
export function parseFilter(filter: string): { includes: string[]; excludes: string[] } {
  const terms = filter
    .split(',')
    .map((t) => t.trim().toLowerCase())
    .filter(Boolean);
  return {
    includes: terms.filter((t) => !t.startsWith('!')),
    excludes: terms
      .filter((t) => t.startsWith('!'))
      .map((t) => t.slice(1))
      .filter(Boolean),
  };
}

/** Whether `text` passes a parsed filter. */
function passes(text: string, filter: ReturnType<typeof parseFilter>): boolean {
  const lower = text.toLowerCase();
  return (
    (!filter.includes.length || filter.includes.some((t) => lower.includes(t))) &&
    !filter.excludes.some((t) => lower.includes(t))
  );
}

/** The Output view's state. */
export class OutputState {
  /** How much is logged now (Set Log Level...). */
  level = $state<Level>('info');

  async setLevel(level: Level) {
    await invoke('set_log_level', { level });
    this.level = level;
  }

  /** What is shown: {@link STROMA}, or a game's id. */
  channel = $state(STROMA);
  /** The games with a log, by id. */
  games = $state.raw<string[]>([]);
  /** The games' logs read so far, by id, and where each goes on. */
  private logs = $state.raw<Record<string, { lines: LogLine[]; end: number }>>({});
  lines = $state.raw<LogLine[]>([]);
  /** The filter box's text. */
  filter = $state('');
  /** The levels shown (all, as VS Code starts). */
  levels = $state<Record<LogLevel, boolean>>({ trace: true, debug: true, info: true, warning: true, error: true });
  /** New lines scroll into view (Turn Auto Scrolling Off / On). */
  autoScroll = $state(true);
  /** Clear Output: lines up to this time stay out of the view (the log file keeps them). */
  clearedAt = $state(0);

  /** Reads this run's lines and follows new ones; answers the cleanup for an effect. */
  follow(): () => void {
    let pending: LogLine[] | null = []; // (lines arriving before the first read: added after it)
    const stop = unlisten(
      listen<LogLine>('log-line', (e) => {
        if (pending) pending.push(e.payload);
        else this.add([e.payload]);
      }),
    );
    invoke<Level>('log_level')
      .then((now) => (this.level = now))
      .catch((e) => log.warn(`log level: ${e}`));
    invoke<LogLine[]>('log_lines')
      .then((lines) => {
        const last = lines.at(-1)?.time ?? 0;
        this.lines = lines;
        this.add((pending ?? []).filter((l) => (l.time ?? 0) > last));
      })
      .catch(() => {})
      .finally(() => (pending = null));
    return stop;
  }

  /** Clear Output: what the channel shows now goes, what comes next stays. */
  clear() {
    const log = this.logs[this.channel];
    if (this.channel === STROMA) this.clearedAt = this.lines.at(-1)?.time ?? this.clearedAt;
    else if (log) this.logs = { ...this.logs, [this.channel]: { ...log, lines: [] } };
  }

  /** Asks which games have a log. */
  async findGames() {
    this.games = await invoke<string[]>('game_logs').catch(() => this.games);
  }

  /** Shows what `game`'s log says with `name` in it, a mod's (a comma would part the filter into two terms, and a "!"
   *  at its start leave the mod's lines out). */
  showOf(game: string, name: string) {
    this.channel = game;
    const terms = name.split(',').map((term) => term.trim().replace(/^!+/, ''));
    this.filter = terms.reduce((a, b) => (b.length > a.length ? b : a));
  }

  /** `game` starts: its log is a new one, read from its start. */
  started(game: string) {
    const { [game]: _, ...others } = this.logs;
    this.logs = others;
  }

  /** Reads on in `game`'s log. */
  async readGame(game: string): Promise<void> {
    const before = this.logs[game];
    const part = await invoke<GameLogPart>('game_log', { game, from: before?.end ?? 0 }).catch(() => null);
    if (!part) return;
    // (cleared, started again or read further meanwhile: this answer is out of date)
    if (this.logs[game] !== before) return this.readGame(game);
    if (before && !part.afresh && part.end === before.end) return;
    const lines = part.lines.map((l) => ({ ...l, time: null }));
    const all = part.afresh || !before ? lines : [...before.lines, ...lines];
    this.logs = { ...this.logs, [game]: { lines: all.slice(-KEEP), end: part.end } };
  }

  private add(lines: LogLine[]) {
    if (!lines.length) return;
    const all = [...this.lines, ...lines];
    this.lines = all.length > KEEP ? all.slice(all.length - KEEP) : all;
  }

  /** The lines the view shows: after Clear Output, of the levels shown, passing the filter. */
  shown = $derived.by(() => {
    const filter = parseFilter(this.filter);
    const lines = this.channel === STROMA ? this.lines : (this.logs[this.channel]?.lines ?? []);
    return lines.filter(
      (l) => (l.time ?? Infinity) > this.clearedAt && this.levels[l.level] && passes(formatLine(l), filter),
    );
  });
}
