/*
 * The status bar's progress item, as VS Code's window progress (services/progress/browser/progressService.ts
 * withWindowProgress, updateWindowProgress): the core's tasks in the background (progress.rs), newest first; a task
 * shows 150 ms after it starts (one done sooner never shows) and stays at least 150 ms; the item shows the newest
 * showing task as "<title>: <message>" (or the one it has) behind a spinning `loading` icon.
 */

/** A task in the background, as the core sends it (`progress` events, `progress_tasks`). */
export interface ProgressTask {
  id: string;
  title: string;
  message: string | null;
}

/** VS Code's delay before a task shows, and the least it shows for. */
export const PROGRESS_DELAY = 150;

export class WindowProgress {
  /** The tasks showing, newest first. */
  showing = $state<ProgressTask[]>([]);
  /** The core's tasks now, newest first. */
  private tasks: ProgressTask[] = [];
  /** When each showing task began to show (also those ended, for their last 150 ms). */
  private since = new Map<string, { at: number; task: ProgressTask }>();
  private waiting = new Set<string>();

  /** The core's tasks as last told, and the interface's own ({@link during}). */
  private core: ProgressTask[] = [];
  private own: ProgressTask[] = [];

  /** The core's tasks changed. */
  set(tasks: ProgressTask[]) {
    this.core = tasks;
    this.follow([...this.own, ...tasks]);
  }

  /** Shows `title` while `work` goes on. */
  async during<T>(title: string, work: Promise<T>): Promise<T> {
    const task = { id: `own-${++this.count}`, title, message: null };
    this.own = [task, ...this.own];
    this.follow([...this.own, ...this.core]);
    try {
      return await work;
    } finally {
      this.own = this.own.filter((t) => t !== task);
      this.follow([...this.own, ...this.core]);
    }
  }
  private count = 0;

  /** What the interface's own tasks do, in words. */
  get doing(): string {
    return this.own.map((t) => t.title).join(', ');
  }

  private follow(tasks: ProgressTask[]) {
    this.tasks = tasks;
    for (const t of tasks) {
      if (this.since.has(t.id)) this.since.set(t.id, { at: this.since.get(t.id)!.at, task: t });
      else if (!this.waiting.has(t.id)) {
        this.waiting.add(t.id);
        setTimeout(() => {
          this.waiting.delete(t.id);
          const now = this.tasks.find((n) => n.id === t.id);
          if (now) this.since.set(t.id, { at: Date.now(), task: now });
          this.update();
        }, PROGRESS_DELAY);
      }
    }
    this.update();
  }

  /** The item's text, or null when nothing shows. */
  get text(): string | null {
    const t = this.showing[0];
    if (!t) return null;
    return t.title && t.message ? `${t.title}: ${t.message}` : t.title || t.message;
  }

  private update() {
    const now = Date.now();
    for (const [id, { at }] of this.since) {
      if (this.tasks.some((t) => t.id === id)) continue;
      const left = at + PROGRESS_DELAY - now;
      if (left > 0) setTimeout(() => this.update(), left);
      else this.since.delete(id);
    }
    const order = [...this.tasks.map((t) => t.id), ...this.since.keys()];
    this.showing = [...new Set(order)].filter((id) => this.since.has(id)).map((id) => this.since.get(id)!.task);
  }
}
