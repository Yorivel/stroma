/*
 * A list the user picks from before something is done to their mods (#129): ticks (which mods to update, to delete), or
 * one of several ways (`one`: which file, where to). One card at a time (components/PickCard.svelte). The quick input at
 * the top is for finding something and going there; what changes something is asked here, where a click beside it doesn't
 * lose the ticks and the button says what it will do.
 */
import { Queue } from './queue.svelte';

export interface PickRow {
  id: string;
  label: string;
  /** Under its name, dimmer. */
  description?: string;
  /** Under its name, as a warning. */
  warning?: string;
  /** Its picture (null: it has none, the package shows), or a codicon. */
  picture?: string | null;
  icon?: string;
  /** The version there is and the one that comes. */
  versions?: [from: string | null, to: string];
  /** Dimmer text at its end. */
  aside?: string;
  /** Starts a group under this heading. */
  group?: string;
  picked?: boolean;
  /** What a link at its end opens under the row; read as it is first opened. */
  more?: { label: string; read: () => Promise<News[]> };
}

/** What is new in a version, a line each (none: its author wrote nothing). */
export interface News {
  version: string;
  lines: string[];
}

/** A way to do what is asked (Copy, Move). */
export interface PickWay {
  id: string;
  label: string;
  /** What it means; for one that isn't possible, why. */
  description: string;
  disabled?: boolean;
}

export interface PickRequest {
  title: string;
  detail?: string;
  rows: PickRow[];
  /** One of them, not any number. */
  one?: boolean;
  /** Its button, by how many are ticked ("Delete 3 Mods"), and the way chosen. */
  accept: string | ((count: number, way?: string) => string);
  /** How it is to be done, above the list: one of these. */
  ways?: PickWay[];
  /** The one it starts with, and what is told of the choice. */
  way?: string;
  onway?: (id: string) => void;
  /** None ticked is an answer too. */
  none?: boolean;
  /** It may come while the user types elsewhere (a link from the browser): the keyboard stays there. */
  arrives?: boolean;
}

export class Picks extends Queue<PickRequest, string[] | null> {
  /** The ids ticked, in the list's order; null: cancelled. */
  many = (request: PickRequest): Promise<string[] | null> => this.ask(request);

  /** The one picked; null: cancelled. */
  one = async (request: Omit<PickRequest, 'one' | 'none'>): Promise<string | null> =>
    (await this.ask({ ...request, one: true }))?.[0] ?? null;
}

/** The window's. */
export const picks = new Picks();

/** The ticks after row `at` was pressed: turned over, and with `from` (Shift) all from that row on as it is then. */
export function tickedAfter(ids: string[], ticked: ReadonlySet<string>, at: number, from: number | null): Set<string> {
  const on = !ticked.has(ids[at]);
  const [first, last] = from === null ? [at, at] : [Math.min(at, from), Math.max(at, from)];
  const now = new Set(ticked);
  for (const id of ids.slice(first, last + 1))
    if (on) now.add(id);
    else now.delete(id);
  return now;
}
