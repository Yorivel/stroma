/*
 * The Theme Designer's work (#141; its page: ThemeDesigner.svelte): it changes the user's own theme that shows, so that the
 * window itself is the preview. A change shows at once and goes to the theme's file when it is finished (a colour dragged
 * through the picker is one change). Until the file has it, the theme here is a step ahead of it.
 *
 * Changes are lines of the file, also to undo: what was written into the file by hand meanwhile stays.
 */
import { linesBetween, withLines, type Line, type OwnTheme, type Part } from '#lib/themes.ts';
import type { ColorTheme } from '#lib/types.ts';
import { OWN, type Known } from './ownthemes.svelte';

export interface DesignerHost {
  /** The own theme the settings name, as its file has it; none: a built-in one shows. */
  shown: () => Known | undefined;
  /** The built-in theme that shows, or that the own one is based on. */
  builtIn: () => ColorTheme;
  /** The user's themes, as their files have them. */
  known: () => readonly Known[];
  /** Reads the themes' files again. */
  reload: () => Promise<void>;
  /** Makes this row of the Color Theme's list the one that shows. */
  pick: (row: string) => Promise<void>;
  /** Makes a theme's file, a copy of the one `from`: its id; null: it failed, which was said. */
  make: (name: string, basedOn: ColorTheme, from: string | null) => Promise<string | null>;
  /** Changes lines of a theme's file; whether that worked (if not, it was said). */
  write: (id: string, lines: Line[]) => Promise<boolean>;
  /** Asks, then moves a theme's file to the Recycle Bin; whether it did. */
  remove: (known: Known) => Promise<boolean>;
}

/** A main colour of a part, or a single value. */
export type Kind = 'main' | 'value';

/** The lines that set a colour of a part; null: it follows again, or is as in the built-in theme. */
export function colorLines(part: Part, kind: Kind, key: string, to: string | null): Line[] {
  if (kind === 'value') return [{ path: [part.id, 'values', key], to }];
  // (in a file written by hand the same colour may be set as a single value too, which would win)
  return [
    { path: [part.id, key], to },
    { path: [part.id, 'values', part.main[key].is], to: null },
  ];
}

/** A change that can be taken back. */
type Step = { back: Line[]; forth: Line[] };
type Steps = { past: Step[]; future: Step[] };
/** A theme ahead of its file: as it was in the file, and as it is now. */
type Draft = { from: OwnTheme; now: OwnTheme };

export class ThemeDesigner {
  #host: DesignerHost;
  #drafts = $state.raw<Record<string, Draft>>({});
  #steps = $state.raw<Record<string, Steps>>({});
  /** The change still going on (a drag through the picker): what it changes, and the theme before it. */
  #live: { id: string; key: string; before: OwnTheme } | null = null;
  #saving: Promise<void> | null = null;

  constructor(host: DesignerHost) {
    this.#host = host;
  }

  /** The user's own theme that shows, with what was changed here just now. */
  get current(): Known | undefined {
    const known = this.#host.shown();
    const draft = known && this.#drafts[known.id];
    return draft ? { id: known.id, theme: draft.now } : known;
  }
  #stepsOf(id: string | undefined): Steps {
    return (id && this.#steps[id]) || { past: [], future: [] };
  }
  get canUndo() {
    return this.#stepsOf(this.#host.shown()?.id).past.length > 0;
  }
  get canRedo() {
    return this.#stepsOf(this.#host.shown()?.id).future.length > 0;
  }

  /** Shows the theme changed. Changes with the same `key` are one until {@link finish}. */
  change(key: string, how: (theme: OwnTheme) => OwnTheme) {
    const known = this.current;
    if (!known) return;
    const { id, theme } = known;
    const goesOn = this.#live?.id === id && this.#live.key === key;
    const before = goesOn && this.#live ? this.#live.before : theme;
    const now = how(theme);
    if (!goesOn && !linesBetween(theme, now).length) return;
    const { past } = this.#stepsOf(id);
    const step = { back: linesBetween(now, before), forth: linesBetween(before, now) };
    this.#steps = { ...this.#steps, [id]: { past: [...(goesOn ? past.slice(0, -1) : past), step], future: [] } };
    this.#live = { id, key, before };
    this.#show(id, now);
  }

  /** The change is finished: the file gets it. */
  async finish() {
    this.#live = null;
    await this.save();
  }

  /** A change that is finished at once. */
  async set(how: (theme: OwnTheme) => OwnTheme) {
    this.#live = null;
    this.change('', how);
    await this.finish();
  }

  /** Sets a colour ({@link colorLines}), perhaps not for the last time yet. */
  color(part: Part, kind: Kind, key: string, to: string | null) {
    this.change([part.id, kind, key].join('.'), (theme) => withLines(theme, colorLines(part, kind, key, to)));
  }

  async undo(redo = false) {
    this.#live = null;
    const known = this.current;
    if (!known) return;
    const { past, future } = this.#stepsOf(known.id);
    const step = (redo ? future : past).at(-1);
    if (!step) return;
    this.#steps = {
      ...this.#steps,
      [known.id]: redo
        ? { past: [...past, step], future: future.slice(0, -1) }
        : { past: past.slice(0, -1), future: [...future, step] },
    };
    this.#show(known.id, withLines(known.theme, redo ? step.forth : step.back));
    await this.save();
  }

  #show(id: string, now: OwnTheme) {
    const from = this.#drafts[id]?.from ?? this.#host.shown()?.theme;
    if (from) this.#drafts = { ...this.#drafts, [id]: { from, now } };
  }

  /** Writes what the files don't have yet, one after another. */
  save(): Promise<void> {
    this.#saving ??= this.#write();
    return this.#saving;
  }
  async #write() {
    await null; // (`#saving` is set by now)
    const failed = new Set<string>();
    for (;;) {
      const next = Object.entries(this.#drafts).find(([id]) => !failed.has(id) && this.#live?.id !== id);
      if (!next) {
        this.#saving = null;
        return;
      }
      const [id, { from, now }] = next;
      if (!this.#host.known().some((known) => known.id === id)) {
        // (its file was deleted meanwhile, from outside)
        const { [id]: _, ...others } = this.#drafts;
        this.#drafts = others;
        continue;
      }
      const lines = linesBetween(from, now);
      // (it stays ahead of its file when that can't be written: the next change tries again)
      if (lines.length && !(await this.#host.write(id, lines))) {
        failed.add(id);
        continue;
      }
      await this.#host.reload();
      const { [id]: draft, ...others } = this.#drafts;
      // (changed again meanwhile: only that is left to write)
      if (draft && draft.now !== now) this.#drafts = { ...others, [id]: { from: now, now: draft.now } };
      else this.#drafts = others;
    }
  }

  /** A name nobody of the user's themes has: "My Theme", "My Theme 2". */
  #free(name: string): string {
    const taken = new Set(this.#host.known().map(({ theme }) => theme.name.toLowerCase()));
    let free = name;
    for (let n = 2; taken.has(free.toLowerCase()); n++) free = `${name} ${n}`;
    return free;
  }

  /** Makes a theme and shows it: empty, over the built-in one that shows, or a copy of the own one that shows. */
  async create(copy = false): Promise<boolean> {
    await this.finish();
    const from = copy ? this.current : undefined;
    const name = this.#free(from ? `${from.theme.name} Copy` : 'My Theme');
    const id = await this.#host.make(name, this.#host.builtIn(), from?.id ?? null);
    if (id === null) return false;
    await this.#host.reload();
    await this.#host.pick(OWN + id);
    return true;
  }

  /** Deletes the theme that shows; the one it is based on shows then. */
  async remove() {
    const known = this.current;
    if (!known) return;
    await this.finish();
    if (!(await this.#host.remove(known))) return;
    const { [known.id]: _, ...drafts } = this.#drafts;
    const { [known.id]: __, ...steps } = this.#steps;
    [this.#drafts, this.#steps] = [drafts, steps];
    await this.#host.pick(known.theme.basedOn);
    await this.#host.reload();
  }
}
