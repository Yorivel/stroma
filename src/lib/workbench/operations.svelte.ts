/*
 * The work that is running, in one place (as VS Code's progress service, services/progress/browser/progressService.ts):
 * downloads, installs, backups, moves, a collection. Each is named, says how far it is, can be stopped where the core
 * can stop it, and when it fails says what failed and offers to do it again. Whoever shows running work reads this
 * list: the notifications, the status bar (for one whose notification is hidden), a mod's button, the question before
 * Stroma closes. The core's small tasks (7-Zip being set up) are the status bar's own (lib/progress.svelte.ts).
 */
import { Channel } from '@tauri-apps/api/core';
import { bytes } from '#lib/format.ts';
import type { ListPlace } from '#lib/types.ts';
import { log } from '#lib/log.ts';
import type { NotificationsModel } from '#lib/notifications.svelte.ts';
import type { InstallStep, Notice, NoticeAction } from '#lib/types.ts';
import { Failures } from './failures.svelte';
import { isLoad, Loads } from './loads.ts';

/** How far it is: words ("3.8 MB of 9.5 MB"), 0 to 1 when it can say, and a download's bytes, done and in all. */
export type Tell = (detail: string, progress?: number | null, size?: [number, number]) => void;

/** What it is done to, for the rows and cards that show it. */
export interface About {
  game: string;
  /** What it is called, for its row among several. */
  name?: string;
  /** What the mod's button says meanwhile. */
  doing: 'Downloading' | 'Installing';
  /** The Nexus pages and files it is about, as far as they are known. */
  modIds?: number[];
  fileIds?: number[];
  /** The archives' file names. */
  files?: string[];
  /** The profile it is to be a new mod in: its row stays there when it fails (failures.svelte.ts). */
  profile?: string;
  /** Where in a profile's mod list it goes, when that was asked for. */
  arriving?: { profile: string; name: string; place: ListPlace };
}

/** A mod, or one file of it (`fileId`), as its row or card knows it. */
export interface Subject {
  modId?: number | null;
  fileId?: number | null;
  files?: string[];
}

/** What a mod's button says while something runs on it; `resume`: it is paused, and the button goes on with it. */
export interface Work {
  label: string;
  resume?: () => void;
}

/** The work another one is a step of: told how far the step is (the notification is the whole's). */
export interface Within {
  id: string;
  tell: Tell;
}

export interface Operation {
  /** One of each at a time; the core's task id where it has one (`cancel_task`). */
  id: string;
  /** "Downloading 'Alpha'". */
  title: string;
  detail: string;
  progress: number | null;
  /** Its bytes, done and in all, once known. */
  size?: [number, number];
  /** Paused: it stopped and what is there stays, until it is resumed or cancelled. */
  paused: boolean;
  about?: About;
  /** It has a question of its own first, which is open: nothing is done yet. */
  asking?: boolean;
  /** A step of other work, which is in the list itself. */
  step?: boolean;
}

export interface OperationOptions {
  id: string;
  title: string;
  about?: About;
  /** What is said when it fails, before the reason: "Couldn't download 'Alpha'". */
  failed: string;
  /** Does it again: Retry, and Resume of one that can be paused. */
  again?: () => void;
  /** Stops it; missing: it can't be stopped. */
  cancel?: () => void;
  /** Stops it and keeps what is there. */
  pause?: () => void;
  /** What is said of one that is paused, under its name. */
  kept?: string;
  /** It has a question of its own first (a file picker): shown from its first word on. */
  asksFirst?: boolean;
  /** The install `id` goes on with it, after a question: the same row among several, not another. */
  goesOn?: boolean;
  /** A step of other work: its progress is told there, with no notification of its own, and it stops with it. */
  within?: Within;
}

/** What the operations need of the workbench. */
export interface OperationsHost {
  readonly notifications: NotificationsModel;
  notify(severity: 'error', message: string, suggestion: string, actions: NoticeAction[]): void;
  showOutput(): void;
  showDownloads(): void;
}

/** A core command's `progress` channel of bytes done and in all, told as words. */
export function bytesTold(tell: Tell): Channel<[number, number]> {
  const channel = new Channel<[number, number]>();
  channel.onmessage = ([done, total]) =>
    tell(`${bytes(done)} of ${bytes(total)}`, total ? done / total : null, total ? [done, total] : undefined);
  return channel;
}

/** A `progress` channel of files done and in all, told as words. */
export function filesTold(tell: Tell): Channel<[number, number]> {
  const channel = new Channel<[number, number]>();
  channel.onmessage = ([done, total]) => tell(`${done} of ${total} files`, total ? done / total : null);
  return channel;
}

/** A `progress` channel of mods done and in all, told as words. */
export function modsTold(tell: Tell): Channel<[number, number]> {
  const channel = new Channel<[number, number]>();
  channel.onmessage = ([done, total]) => tell(`${done} of ${total} mods`, total ? done / total : null);
  return channel;
}

/** A `progress` channel whose numbers mean nothing to the user: how much of it is done, no more. */
export function shareTold(tell: Tell): Channel<[number, number]> {
  const channel = new Channel<[number, number]>();
  channel.onmessage = ([done, total]) => tell('', total ? done / total : null);
  return channel;
}

/** An install's `progress` channel: the archive when it is one of several, and how much of all of them is done. */
export function stepsTold(tell: Tell): Channel<InstallStep> {
  const channel = new Channel<InstallStep>();
  channel.onmessage = ({ file, at, of, done }) =>
    tell(of > 1 ? `${file} (${at} of ${of})` : '', of > 1 || done !== null ? (at - 1 + (done ?? 0)) / of : null);
  return channel;
}

const noticeOf = (id: string) => `task-${id}`;

export class Operations {
  /** What is running or paused, newest first. */
  all = $state.raw<Operation[]>([]);
  #host: OperationsHost;
  /** Those told to stop or pause, until their work has ended. */
  #stopping = new Set<string>();
  /** How those running can be stopped. */
  #running = new Map<string, OperationOptions>();
  /** The paused ones. */
  #kept = new Map<string, OperationOptions>();
  /** Shows the downloads and installs, several in one notification. */
  readonly loads: Loads;
  /** Those that failed on their way into a list. */
  readonly failures = new Failures();

  constructor(host: OperationsHost) {
    this.#host = host;
    this.loads = new Loads({
      notifications: host.notifications,
      showDownloads: () => host.showDownloads(),
      pause: (id) => this.#pause(id),
      resume: (id) => this.resume(id),
      cancel: (id) => this.cancel(id),
    });
  }

  /** The notification that shows it. */
  #noticeId = (o: Operation) => (isLoad(o) ? this.loads.id : noticeOf(o.id));

  find = (id: string): Operation | undefined => this.all.find((o) => o.id === id);

  /** Whether `id` runs (a paused one doesn't, once it has stopped). */
  runs = (id: string): boolean => this.find(id)?.paused === false || this.#stopping.has(id);

  /** Whether `id` was told to stop and hasn't ended yet. */
  stopped = (id: string): boolean => this.#stopping.has(id);

  /** What the button of a game's mod says while something runs on it. */
  on(game: string, { modId, fileId, files }: Subject): Work | undefined {
    const one = this.all.find(({ about }) => {
      if (about?.game !== game) return false;
      if (about.files?.some((f) => files?.includes(f))) return true;
      return fileId != null ? !!about.fileIds?.includes(fileId) : modId != null && !!about.modIds?.includes(modId);
    });
    if (!one?.about) return undefined;
    return one.paused ? { label: 'Resume', resume: () => this.resume(one.id) } : { label: one.about.doing };
  }

  /** The status bar's words for the newest running work whose notification doesn't show: hidden, or Do Not Disturb
   *  (progressService.ts: a notification progress that is hidden goes on in the status bar). */
  get hidden(): string | null {
    const { toasts, centreVisible } = this.#host.notifications;
    if (centreVisible) return null;
    // (a step of other work has no notification: the whole's words name it)
    const told = new Set(this.#host.notifications.all.map((n) => n.id));
    const one = this.all.find((o) => {
      const notice = this.#noticeId(o);
      return !o.paused && told.has(notice) && !toasts.includes(notice);
    });
    if (!one) return null;
    // (several downloads: the words for all of them)
    return (isLoad(one) && this.#host.notifications.all.find((n) => n.id === this.loads.id)?.message) || words(one);
  }

  /** Runs `work`, shown until it ends. Null when it failed (told), was cancelled or paused. */
  async run<T>(o: OperationOptions, work: (tell: Tell) => Promise<T>): Promise<T | null> {
    const { notifications } = this.#host;
    const notice = noticeOf(o.id);
    if (o.within && this.stopped(o.within.id)) return null;
    this.#running.set(o.id, o);
    this.#drop(o.id); // (a paused one goes on)
    if (o.about) this.failures.begun(o.about);
    this.all = [
      {
        ...{ id: o.id, title: o.title, detail: '', progress: null, paused: false, about: o.about },
        ...{ step: !!o.within, asking: !!o.asksFirst },
      },
      ...this.all,
    ];
    let ended = false; // (a channel's last messages can come after the command's answer)
    const load = isLoad(o);
    let shown = false;
    const shows = () => {
      shown = true;
      if (load) this.loads.start(o, this.find(o.id)!);
      else if (!o.within) notifications.add({ ...this.#notice(o), id: notice, severity: 'info', suggestion: '' });
    };
    const tell: Tell = (detail, progress = null, size) => {
      if (ended || this.#stopping.has(o.id)) return;
      if (load ? !shown : !notifications.all.some((n) => n.id === notice)) shows();
      this.#change(o.id, { detail, progress, size, asking: false }, true);
      o.within?.tell(detail, progress);
    };
    if (!o.asksFirst) shows();
    let paused = false;
    let result: T | null = null;
    try {
      result = await work(tell);
      paused = result === null && this.#stopping.has(o.id) && !!this.find(o.id)?.paused;
      return result;
    } catch (e) {
      this.#change(o.id, { paused: false });
      if (this.#stopping.has(o.id)) log.info(`${o.title}, stopped: ${e}`);
      else this.#fail(o, String(e));
      return null;
    } finally {
      ended = true;
      this.#running.delete(o.id);
      this.#stopping.delete(o.id);
      if (paused) this.#paused(o);
      else {
        this.#drop(o.id);
        if (load && result === null) this.loads.gone(o.id);
        else if (load) this.loads.end(o.id, result);
      }
    }
  }

  /** One that an earlier run of Stroma left, `detail` of it done: paused, as if it had been here. */
  left(o: OperationOptions, detail: string, progress: number | null, size?: [number, number]) {
    if (this.find(o.id)) return;
    this.all = [...this.all, { id: o.id, title: o.title, detail, progress, size, paused: true, about: o.about }];
    this.#paused(o);
  }

  #stop(step: OperationOptions) {
    this.#stopping.add(step.id);
    step.cancel?.();
  }

  /** Stops one running, with its steps; `paused`: what is there is kept. */
  #halt(o: OperationOptions, paused: boolean) {
    this.#stopping.add(o.id);
    this.#change(o.id, { paused });
    (paused ? o.pause : o.cancel)?.();
    for (const step of this.#running.values()) if (step.within?.id === o.id) this.#stop(step);
  }

  /** Cancels `id`, running or paused. */
  cancel(id: string) {
    const o = this.#running.get(id);
    if (o?.cancel) this.#halt(o, false);
    else if (!o) this.#letGo(id);
  }

  #pause(id: string) {
    const o = this.#running.get(id);
    if (o?.pause) this.#halt(o, true);
  }

  /** Lets go of the paused `id`: the core drops what it kept. */
  #letGo(id: string) {
    this.#kept.get(id)?.cancel?.();
    this.#drop(id);
    this.loads.gone(id);
  }

  /** The buttons of one running. */
  #notice(o: OperationOptions): Pick<Notice, 'message' | 'progress' | 'actions'> {
    return {
      message: `${o.title}...`,
      progress: null,
      actions: [
        ...(o.pause && o.again ? [{ label: 'Pause', run: () => this.#halt(o, true) }] : []),
        ...(o.cancel ? [{ label: 'Cancel', run: () => this.#halt(o, false) }] : []),
      ],
    };
  }

  /** It stopped with what is there kept: Resume goes on, Cancel lets go of it (the core drops what it kept). */
  #paused(o: OperationOptions) {
    const { notifications } = this.#host;
    this.#kept.set(o.id, o);
    if (isLoad(o)) return this.loads.pause(o, this.find(o.id)!);
    notifications.clear(noticeOf(o.id));
    const detail = this.find(o.id)?.detail;
    notifications.add({
      id: noticeOf(o.id),
      severity: 'info',
      message: `Paused: ${o.title}${detail ? ` (${detail})` : ''}`,
      suggestion: o.kept ?? '',
      actions: [
        { label: 'Resume', run: () => this.resume(o.id) },
        ...(o.cancel ? [{ label: 'Cancel', run: () => this.#letGo(o.id) }] : []),
      ],
    });
  }

  /** Whether a download is paused. */
  get anyPaused(): boolean {
    return this.all.some((o) => o.paused && isLoad(o) && this.#kept.has(o.id));
  }
  /** Resumes all downloads that are paused (one whose notification was cleared has no other way back). Not a paused move:
   *  that deletes files elsewhere, and is only gone on with by name. */
  resumeAll = () => this.all.filter((o) => o.paused && isLoad(o)).forEach((o) => this.resume(o.id));

  /** Takes the paused `id` away without its Cancel: something else has taken its place. */
  replaced(id: string) {
    if (this.#kept.has(id)) this.#drop(id);
  }

  /** Resumes the paused `id`. */
  resume(id: string) {
    if (this.find(id)?.paused) this.#kept.get(id)?.again?.();
  }

  #fail(o: OperationOptions, reason: string) {
    if (o.within) throw reason; // (the work it is a step of says it)
    const say = () =>
      this.#host.notify('error', `${o.failed}: ${reason}`, '', [
        ...(o.again ? [{ label: 'Retry', run: o.again }] : []),
        { label: 'Show Output', run: this.#host.showOutput },
      ]);
    const name = o.about?.name ?? o.title;
    if (o.about?.profile) {
      const { game, profile, doing, arriving, files = [], modIds = [], fileIds = [] } = o.about;
      this.failures.add({
        target: { game, profile },
        name,
        place: arriving?.place,
        why: `Couldn't ${doing === 'Downloading' ? 'download' : 'install'}: ${reason}`,
        ...{ files, modIds, fileIds },
        retry: o.again,
      });
    }
    if (!isLoad(o) || !this.loads.fail(o.id, { name, reason, retry: o.again, say })) say();
  }

  /** `told`: by the work itself, which brings its notification back when it was cleared. */
  #change(id: string, change: Partial<Operation>, told = false) {
    this.all = this.all.map((o) => (o.id === id ? { ...o, ...change } : o));
    const now = this.find(id);
    if (!now) return;
    if (isLoad(now)) this.loads.change(now, told);
    else this.#host.notifications.update(noticeOf(id), { message: words(now), progress: now.progress });
  }

  #drop(id: string) {
    this.#kept.delete(id);
    this.all = this.all.filter((o) => o.id !== id);
    this.#host.notifications.clear(noticeOf(id));
  }
}

const words = (o: Operation) => (o.detail ? `${o.title}: ${o.detail}` : `${o.title}...`);
