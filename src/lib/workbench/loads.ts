/*
 * Downloads and installs in one notification (#143). One alone is shown as every running work is (operations.svelte.ts);
 * from the second on they share one, in the first one's place: what all of them come to, and a row for each. A mod that
 * is downloaded and then installed is one row all the way. Once nothing runs any more, one message says what came of
 * them. VS Code has no such notification; it has one progress for many files where it can (fileImportExport.ts).
 *
 * What is gathered is a round: it begins with the first that runs and ends when none does and nobody is being asked
 * about one (`gather`). Paused ones stay for the next. Files that wait for Install are gathered in a notification of
 * their own (`ready`).
 */
import { bytes } from '#lib/format.ts';
import type { NotificationsModel } from '#lib/notifications.svelte.ts';
import { baseName } from '#lib/tree.ts';
import type { GameView, InstalledMod, ListPlace, Notice, NoticeAction, NoticeRow } from '#lib/types.ts';
import type { Target } from './context';
import type { Operation, OperationOptions } from './operations.svelte';

/** What an install brought into a profile. */
export interface Came {
  target: Target;
  installed: InstalledMod[];
  view: GameView;
  place?: ListPlace;
}

/** What didn't come in, and why. */
export interface Missed {
  name: string;
  reason: string;
  retry?: () => void;
  /** Says it by itself, when it is all there is to say. */
  say: () => void;
}

/** The words for all that came into one profile; `enable` turns on the new ones that start off. */
export interface Told {
  message: string;
  show: NoticeAction;
  enable?: NoticeAction;
  mods?: string[];
}

/** A file that was downloaded and waits for Install. */
export interface Ready {
  path: string;
  target: Target;
  /** The game's name, when it isn't the open one. */
  into?: string;
  install: (paths: string[], target: Target) => void;
}

/** runs; between: its download or install ended, and what follows is still to come; arrived: downloaded, and nothing
 *  follows here. */
type Stand = 'runs' | 'between' | 'paused' | 'arrived' | 'installed' | 'failed';

interface Load {
  key: number;
  options: OperationOptions;
  now: Operation;
  stand: Stand;
  /** Its download's bytes, done and in all; they stay counted while it is installed. */
  size?: [number, number];
  /** Its archives' file names. */
  files: string[];
  came?: Came;
  missed: Missed[];
}

export interface LoadsHost {
  readonly notifications: NotificationsModel;
  showDownloads(): void;
  pause(id: string): void;
  resume(id: string): void;
  cancel(id: string): void;
}

/** Whether `o` is a download or an install of its own (not a step of other work). */
export const isLoad = (o: { about?: unknown; within?: unknown; step?: boolean }) => !!o.about && !o.within && !o.step;

const nameOf = (o: OperationOptions) => o.about?.name ?? o.title;
const countOf = (l: Load) => Math.max(1, l.options.about?.files?.length ?? 1);
/** (the core's reasons are phrases in lower case) */
const capital = (text: string) => text.charAt(0).toUpperCase() + text.slice(1);
const sum = (numbers: number[]) => numbers.reduce((a, b) => a + b, 0);
const sameTarget = (a: Target, b: Target) => a.game === b.game && a.profile === b.profile;

/** `list` by target, in the order they came. */
function byTarget<T extends { target: Target }>(list: T[]): T[][] {
  const groups: T[][] = [];
  for (const one of list) {
    const group = groups.find(([first]) => sameTarget(first.target, one.target));
    if (group) group.push(one);
    else groups.push([one]);
  }
  return groups;
}

export class Loads {
  /** The round's notification. */
  id = 'loads-0';
  #count = 0;
  #rows: Load[] = [];
  /** What is being seen through from download to install, questions included. */
  #open = 0;
  #tell: ((came: Came[]) => Told) | null = null;
  #ready: Ready[] = [];
  #readyId = '';
  #host: LoadsHost;

  constructor(host: LoadsHost) {
    this.#host = host;
  }

  /** Runs `work`, a download with all that follows it: until it ends the round goes on, also with nothing running. */
  async gather<T>(work: () => Promise<T>): Promise<T> {
    this.#open++;
    try {
      return await work();
    } finally {
      this.#open--;
      this.settle();
    }
  }

  // --- What Operations says of each

  start(options: OperationOptions, now: Operation) {
    const same = options.goesOn && this.#of(options.id);
    if (same) {
      const { name, files } = same.options.about ?? {};
      Object.assign(same, { options: { ...options, about: { ...options.about, name, files } }, now, stand: 'runs' });
      return this.#show(true);
    }
    const { game, files = [] } = options.about ?? {};
    // (one of several installed together is tried again: the others' row stays)
    for (const l of this.#rows)
      if (l.missed.length && (l.came || l.missed.length > 1)) {
        l.missed = l.missed.filter((m) => !files.includes(m.name));
        if (!l.missed.length) l.stand = 'installed';
      }
    // (the paused one goes on, the failed one is tried again, the downloaded one goes in)
    const before = this.#rows.filter(
      (l) =>
        l.stand !== 'runs' &&
        (l.options.id === options.id ||
          (l.options.about?.game === game &&
            !l.came &&
            l.stand !== 'paused' &&
            l.files.some((f) => files.includes(f)))),
    );
    if (!this.#rows.length) this.id = `loads-${++this.#count}`;
    const load: Load = {
      key: before[0]?.key ?? ++this.#count,
      options,
      now,
      stand: 'runs',
      size: before[0]?.size,
      files,
      missed: [],
    };
    if (before.length) this.#rows = this.#rows.flatMap((l) => (l === before[0] ? load : before.includes(l) ? [] : l));
    else this.#rows = [...this.#rows, load];
    const waiting = this.#ready.filter((r) => r.target.game === game && files.includes(baseName(r.path)));
    if (waiting.length) this.#setReady(this.#ready.filter((r) => !waiting.includes(r)));
    this.#show(true);
  }

  /** How far it is; `told`: by the work itself. */
  change(now: Operation, told: boolean) {
    const load = this.#of(now.id);
    if (!load) return;
    load.now = now;
    load.size = now.size ?? load.size;
    this.#show(told && load.stand === 'runs');
  }

  pause(options: OperationOptions, now: Operation) {
    const load = this.#of(options.id);
    if (load) Object.assign(load, { options, now, stand: 'paused' });
    else {
      if (!this.#rows.length) this.id = `loads-${++this.#count}`;
      this.#rows = [
        ...this.#rows,
        { key: ++this.#count, options, now, stand: 'paused', size: now.size, files: [], missed: [] },
      ];
    }
    // (the last one that ran: the notification now says they are paused, and is seen again)
    if (this.#busy) this.#show(false);
    else this.#pop();
    this.settle();
  }

  /** It ended with `result` (a download: its file's path); what follows is said with `arrived` or `came`. */
  end(id: string, result: unknown) {
    const load = this.#of(id);
    if (!load || load.stand !== 'runs') return;
    load.stand = 'between';
    if (load.size) load.size = [load.size[1], load.size[1]];
    if (typeof result === 'string') load.files = [baseName(result)];
    this.#show(false);
    this.settle();
  }

  /** It was cancelled. */
  gone(id: string) {
    const load = this.#of(id);
    if (load?.stand !== 'failed') this.#remove(load);
    this.settle();
  }

  /** It failed. False when it is the only one: then it is said at once, as any other work's failure. */
  fail(id: string, missed: Missed): boolean {
    const load = this.#of(id);
    if (!load || this.#rows.length === 1) {
      this.#remove(load);
      return false;
    }
    load.stand = 'failed';
    load.missed = [...load.missed, missed];
    this.#show(false);
    return true;
  }

  // --- What comes of them

  /** The download at `path` is all there is to do here (a collection has it, or it waits for Install). */
  arrived(game: string, path: string) {
    const file = baseName(path);
    const load = this.#rows.find(
      (l) => l.stand === 'between' && l.options.about?.game === game && l.files.includes(file),
    );
    if (!load) return;
    load.stand = 'arrived';
    this.#show(false);
  }

  /** What the install `id` came to. False when it is to be said at once, being the only one; else `tell` gives the
   *  words for all of them at the end. */
  came(id: string, came: Came, missed: Missed[], tell: (came: Came[]) => Told): boolean {
    const load = this.#of(id);
    if (!load) return false;
    const some = came.installed.length > 0;
    missed = [...load.missed, ...missed]; // (what failed after its question)
    if (this.#rows.length === 1 && !(some && missed.length)) {
      this.#remove(load);
      return false;
    }
    if (!some && !missed.length) this.#remove(load);
    else Object.assign(load, { stand: missed.length ? 'failed' : 'installed', came: some ? came : undefined, missed });
    this.#tell = tell;
    this.#show(false);
    return true;
  }

  /** Says what came of the round, once it is over. */
  settle() {
    if (this.#open || this.#rows.some((l) => l.stand === 'runs')) return;
    const ended = this.#rows.filter((l) => l.stand !== 'paused');
    if (!ended.length) return;
    this.#rows = this.#rows.filter((l) => l.stand === 'paused');
    if (this.#rows.length) this.#pop();
    else this.#show(false);
    this.#sum(
      ended.flatMap((l) => l.came ?? []),
      ended.flatMap((l) => l.missed),
    );
  }

  #sum(came: Came[], missed: Missed[]) {
    const { notifications } = this.#host;
    const told = this.#tell ? byTarget(came).map(this.#tell) : [];
    if (!missed.length) {
      for (const { message, show, enable, mods } of told)
        notifications.add({
          id: `loads-${++this.#count}`,
          severity: 'info',
          message,
          suggestion: '',
          actions: [...(enable ? [enable] : []), show],
          mods,
        });
      return;
    }
    if (!came.length && missed.length === 1) return missed[0].say();
    const id = `loads-${++this.#count}`;
    const installed = came.flatMap((c) => c.installed.map((m) => m.name));
    let left = missed;
    const content = () => ({
      message: installed.length
        ? `${installed.length} installed, ${left.length} failed`
        : `${left.length} mods couldn't be installed`,
      rows: [
        ...installed.map((name, i): NoticeRow => ({ key: `in-${i}`, name, detail: 'Installed', state: 'done' })),
        ...left.map((m): NoticeRow => {
          const again = () => {
            left = left.filter((other) => other !== m);
            if (left.length) notifications.update(id, content());
            else notifications.clear(id);
            m.retry?.();
          };
          return {
            key: `out-${missed.indexOf(m)}`,
            name: m.name,
            detail: capital(m.reason),
            state: 'failed',
            actions: m.retry && [{ label: 'Retry', icon: 'refresh', run: again }],
          };
        }),
      ],
    });
    const again = () => left.forEach((m) => m.retry?.());
    notifications.add({
      id,
      severity: 'error',
      suggestion: '',
      open: true,
      ...content(),
      actions: [
        ...(missed.some((m) => m.retry) ? [{ label: 'Retry', run: again }] : []),
        ...(told.length === 1 && told[0].enable ? [told[0].enable] : []),
        this.#showDownloads,
      ],
    });
  }

  // --- Files that wait for Install

  /** The file waits for Install: one is named, several share a notification. */
  ready(file: Ready) {
    this.arrived(file.target.game, file.path);
    // (cleared by the user: those are in the Downloads view, and not brought up again)
    const kept = this.#host.notifications.all.some((n) => n.id === this.#readyId) ? this.#ready : [];
    this.#setReady([...kept.filter((r) => r.path !== file.path), file], true);
  }

  #setReady(files: Ready[], pop = false) {
    const { notifications } = this.#host;
    this.#ready = files;
    if (!files.length) return notifications.clear(this.#readyId);
    const [{ path, into, install, target }] = files;
    const content =
      files.length === 1
        ? {
            message: `Downloaded ${baseName(path)}${into ? ` for ${into}` : ''}.`,
            rows: undefined,
            actions: [{ label: 'Install', run: () => install([path], target) }],
          }
        : {
            message: `${files.length} downloads are ready`,
            rows: files.map((r): NoticeRow => ({
              key: r.path,
              name: baseName(r.path),
              detail: r.into ? `For ${r.into}` : '',
              actions: [
                {
                  label: 'Install',
                  icon: 'desktop-download',
                  run: () => {
                    this.#setReady(this.#ready.filter((other) => other !== r));
                    r.install([r.path], r.target);
                  },
                },
              ],
            })),
            actions: [
              {
                label: 'Install All',
                run: () => {
                  for (const group of byTarget(files))
                    group[0].install(
                      group.map((r) => r.path),
                      group[0].target,
                    );
                },
              },
              this.#showDownloads,
            ],
          };
    if (pop && !notifications.toasts.includes(this.#readyId)) {
      notifications.clear(this.#readyId);
      this.#readyId = `ready-${++this.#count}`;
      notifications.add({ id: this.#readyId, severity: 'info', suggestion: '', ...content });
    } else notifications.update(this.#readyId, content);
  }

  // --- The round's notification

  #showDownloads: NoticeAction = { label: 'Show Downloads', keeps: true, run: () => this.#host.showDownloads() };

  #of = (id: string) => this.#rows.find((l) => l.options.id === id);

  get #busy() {
    return this.#rows.some((l) => l.stand !== 'paused');
  }

  #remove(load: Load | undefined) {
    if (!load) return;
    this.#rows = this.#rows.filter((l) => l !== load);
    this.#show(false);
  }

  /** Writes the notification anew; `add`: shown again when it isn't there. */
  #show(add: boolean) {
    const { notifications } = this.#host;
    const content = this.#rows.length === 1 ? this.#one(this.#rows[0]) : this.#rows.length ? this.#all() : null;
    if (!content) notifications.clear(this.id);
    else if (notifications.all.some((n) => n.id === this.id)) notifications.update(this.id, content);
    else if (add) notifications.add({ id: this.id, severity: 'info', suggestion: '', ...content });
  }

  /** As `#show`, seen again when it was hidden. */
  #pop() {
    const { notifications } = this.#host;
    if (!notifications.toasts.includes(this.id)) notifications.clear(this.id);
    this.#show(true);
  }

  /** The only one: as every other running work. Nothing between its download and its install. */
  #one({ options, now, stand }: Load): Pick<Notice, 'message' | 'progress' | 'actions' | 'rows'> | null {
    const { id, title, pause, again, cancel } = options;
    const { detail, progress } = now;
    const stop: NoticeAction = { label: 'Cancel', run: () => this.#host.cancel(id) };
    if (stand === 'paused')
      return {
        message: `Paused: ${title}${detail ? ` (${detail})` : ''}`,
        progress: undefined,
        rows: undefined,
        actions: [{ label: 'Resume', run: () => this.#host.resume(id) }, stop],
      };
    if (stand !== 'runs') return null;
    return {
      message: detail ? `${title}: ${detail}` : `${title}...`,
      progress,
      rows: undefined,
      actions: [
        ...(pause && again ? [{ label: 'Pause', run: () => this.#host.pause(id) }] : []),
        ...(cancel ? [stop] : []),
      ],
    };
  }

  #all(): Pick<Notice, 'message' | 'progress' | 'actions' | 'rows'> {
    const { pause, resume, cancel } = this.#host;
    const of = (...stands: Stand[]) => this.#rows.filter((l) => stands.includes(l.stand));
    const each = (loads: Load[], does: (id: string) => void) => () => loads.forEach((l) => does(l.options.id));
    const [running, paused] = [of('runs'), of('paused')];
    const pausable = running.filter((l) => l.options.pause && l.options.again);
    const stoppable = [...running.filter((l) => l.options.cancel), ...paused];
    const actions: NoticeAction[] = [
      ...(pausable.length
        ? [{ label: 'Pause All', keeps: true, run: each(pausable, pause) }]
        : paused.length
          ? [{ label: 'Resume All', keeps: true, run: each(paused, resume) }]
          : []),
      ...(stoppable.length ? [{ label: 'Cancel All', keeps: true, run: each(stoppable, cancel) }] : []),
      this.#showDownloads,
    ];
    const rows = this.#rows.map((l) => this.#row(l));
    if (!this.#busy) return { message: `${paused.length} downloads are paused`, progress: undefined, rows, actions };

    const sizes = this.#rows.flatMap((l) => (l.size ? [l.size] : []));
    const [have, size] = [sum(sizes.map(([done]) => done)), sum(sizes.map(([, all]) => all))];
    const done = sum(of('arrived', 'installed').map(countOf));
    const failed = of('failed').length;
    const words = [
      `${done} done`,
      ...(failed ? [`${failed} failed`] : []),
      ...(paused.length ? [`${paused.length} paused`] : []),
      ...(size ? [`${bytes(have)} of ${bytes(size)}`] : []),
    ];
    // (all of it is here and the last ones go in: how long that takes isn't known)
    const far = size ? have / size : done / sum(this.#rows.map(countOf));
    return {
      message: `Getting ${sum(this.#rows.map(countOf))} mods: ${words.join(', ')}`,
      progress: size && far >= 1 ? null : far,
      rows,
      actions,
    };
  }

  #row({ key, options, now, stand, missed }: Load): NoticeRow {
    const { pause, resume, cancel } = this.#host;
    const { id } = options;
    const row = { key: `${key}`, name: nameOf(options) };
    const stop = { label: 'Cancel', icon: 'close', run: () => cancel(id) };
    const doing = `${options.about?.doing ?? 'Installing'}...`;
    if (stand === 'runs')
      return {
        ...row,
        detail: now.detail || doing,
        progress: now.progress,
        actions: [
          ...(options.pause && options.again ? [{ label: 'Pause', icon: 'debug-pause', run: () => pause(id) }] : []),
          ...(options.cancel ? [stop] : []),
        ],
      };
    if (stand === 'paused')
      return {
        ...row,
        detail: now.detail ? `Paused, ${now.detail}` : 'Paused',
        progress: now.progress ?? undefined,
        actions: [{ label: 'Resume', icon: 'debug-start', run: () => resume(id) }, stop],
      };
    if (stand === 'failed') {
      const retry = missed.length === 1 ? missed[0].retry : undefined;
      return {
        ...row,
        detail: missed.map((m) => (missed.length > 1 ? `${m.name}: ${m.reason}` : capital(m.reason))).join(' '),
        state: 'failed',
        actions: retry && [{ label: 'Retry', icon: 'refresh', run: retry }],
      };
    }
    if (stand === 'between') return { ...row, detail: options.about?.doing === 'Installing' ? doing : 'Downloaded' };
    return { ...row, detail: stand === 'installed' ? 'Installed' : 'Downloaded', state: 'done' };
  }
}
