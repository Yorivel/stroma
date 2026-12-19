/**
 * The Output view's state (VS Code's output channel model, outputChannelModel.ts, and its view's filters,
 * outputView.ts): this run's log lines from the core, the filter text and levels, auto scrolling, and where Clear
 * Output left off. One instance, shared by the view and its actions in the panel's strip.
 */
import { invoke } from '@tauri-apps/api/core';
import { listen } from '@tauri-apps/api/event';
import { unlisten } from './tauri';

/** A log line as the core sends it (logging.rs `LogLine`). */
export interface LogLine {
  /** Milliseconds since 1970. */
  time: number;
  level: LogLevel;
  message: string;
}

/** The levels, in the filter menu's order (VS Code's). */
export const LOG_LEVELS = ['trace', 'debug', 'info', 'warning', 'error'] as const;
export type LogLevel = (typeof LOG_LEVELS)[number];

/** How many lines are kept (the core's KEEP_LINES): the oldest go first. */
const KEEP = 10_000;

const pad = (n: number, width = 2) => String(n).padStart(width, '0');

/** Lines already written out: each new line filters the whole log again, which wrote every date out each time. */
const formatted = new WeakMap<LogLine, string>();

/** A line as VS Code's log channels write it: "2026-12-12 04:15:05.699 [info] message", in local time. */
export function formatLine(line: LogLine): string {
  let text = formatted.get(line);
  if (text === undefined) {
    const d = new Date(line.time);
    const date = `${d.getFullYear()}-${pad(d.getMonth() + 1)}-${pad(d.getDate())}`;
    const time = `${pad(d.getHours())}:${pad(d.getMinutes())}:${pad(d.getSeconds())}.${pad(d.getMilliseconds(), 3)}`;
    text = `${date} ${time} [${line.level}] ${line.message}`;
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
export function passes(text: string, filter: ReturnType<typeof parseFilter>): boolean {
  const lower = text.toLowerCase();
  return (
    (!filter.includes.length || filter.includes.some((t) => lower.includes(t))) &&
    !filter.excludes.some((t) => lower.includes(t))
  );
}

/** The Output view's state. */
export class OutputState {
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
    invoke<LogLine[]>('log_lines')
      .then((lines) => {
        const last = lines.at(-1)?.time ?? 0;
        this.lines = lines;
        this.add((pending ?? []).filter((l) => l.time > last));
      })
      .catch(() => {})
      .finally(() => (pending = null));
    return stop;
  }

  private add(lines: LogLine[]) {
    if (!lines.length) return;
    const all = [...this.lines, ...lines];
    this.lines = all.length > KEEP ? all.slice(all.length - KEEP) : all;
  }

  /** The lines the view shows: after Clear Output, of the levels shown, passing the filter. */
  shown = $derived.by(() => {
    const filter = parseFilter(this.filter);
    return this.lines.filter((l) => l.time > this.clearedAt && this.levels[l.level] && passes(formatLine(l), filter));
  });
}
