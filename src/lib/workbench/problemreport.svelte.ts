/*
 * Help > Report a Problem... (#69, components/ProblemReport.svelte; core: commands/report.rs): what a report holds, which of it
 * the user packs, and the bug form on GitHub the pack goes into. The pack is made of the texts as they are shown.
 */
import { invoke } from '@tauri-apps/api/core';
import { load, READING, there, type Loaded } from '#lib/loaded.ts';
import type { Tab } from '#lib/types.ts';
import { FileText } from './filetext.svelte';

export const REPORT_TAB: Tab = { id: 'problem-report', label: 'Report a Problem', icon: 'report' };

/** One text of the report, as the core hands it over. */
interface PartRead {
  id: string;
  file: string;
  text: string;
}
export interface ReportPart {
  id: string;
  /** Its name in the pack. */
  file: string;
  /** How long it is, in letters. */
  length: number;
  text: FileText;
}

/** What each part is, by its id. */
export const ABOUT: Record<string, { label: string; description: string }> = {
  setup: { label: 'Stroma and your setup', description: 'Versions, settings you changed, and how the game is set up' },
  log: { label: "Stroma's log", description: 'What Stroma did lately, with the names of games and mods' },
  mods: { label: 'Mod list', description: "The open profile's mods in their order, with versions and pages" },
  plugins: { label: 'Plugins', description: 'Their order, and what is wrong with them' },
  'game-log': { label: "The game's last run", description: 'Which files it opened, and from which mods' },
  crash: { label: 'Crash log', description: 'What the game left when it crashed last' },
};

const BUG_FORM = 'https://github.com/Yorivel/stroma/issues/new?template=bug.yml';
/** The bug form with what Stroma knows filled in. */
export function bugForm(version: string, game?: string): string {
  const known = new URLSearchParams({ version, ...(game && { game }) });
  return `${BUG_FORM}&${known.toString().replaceAll('+', '%20')}`;
}

export class ProblemReport {
  /** The game it is about; '': none. */
  game = $state('');
  parts = $state.raw<Loaded<ReportPart[]>>(READING);
  /** The parts the user leaves out, by id: they stay out when it is read again. */
  left = $state<string[]>([]);
  /** The part that shows. */
  shown = $state('setup');
  /** The pack made of what shows: its name; null: none yet. */
  pack = $state<string | null>(null);
  /** It is being packed. */
  packing = $state(false);
  #asked = 0;
  /** Which of the core's readings shows. */
  #number = 0;

  get chosen(): string[] {
    return this.parts.state === 'there'
      ? this.parts.value.map((p) => p.id).filter((id) => !this.left.includes(id))
      : [];
  }

  /** Whether it was read already, or is being. */
  get isRead(): boolean {
    return this.#asked > 0;
  }

  /** Reads what a report about `game` holds. */
  async read(game = this.game) {
    const asked = ++this.#asked;
    const isOther = game !== this.game;
    this.game = game;
    this.pack = null;
    // (the same game's stay until the answer)
    if (isOther || this.parts.state === 'failed') this.#put(READING);
    const read = await load(
      'the report',
      () => invoke<{ number: number; parts: PartRead[] }>('problem_report', { game: game || null }),
      () => void this.read(),
    );
    if (asked !== this.#asked) return;
    if (read.state !== 'there') return this.#put(read);
    const { number, parts } = read.value;
    this.#number = number;
    this.#put(there(parts.map(partOf)));
    if (!parts.some((p) => p.id === this.shown)) this.shown = 'setup';
  }
  #put(parts: Loaded<ReportPart[]>) {
    const before = this.parts;
    this.parts = parts;
    if (before.state === 'there') for (const { text } of before.value) text.dispose();
  }

  toggle(id: string) {
    this.left = this.left.includes(id) ? this.left.filter((other) => other !== id) : [...this.left, id];
    this.pack = null;
  }

  /** Packs the parts chosen; whether it did. What went wrong is thrown. */
  async make(): Promise<void> {
    const asked = this.#asked;
    this.packing = true;
    try {
      const name = await invoke<string>('save_problem_report', { number: this.#number, ids: this.chosen });
      if (asked === this.#asked) this.pack = name;
    } finally {
      this.packing = false;
    }
  }
}

function partOf({ id, file, text }: PartRead): ReportPart {
  const view = { text, encoding: 'utf-8', output: false, stamp: '' };
  return {
    id,
    file,
    length: text.length,
    text: new FileText({
      name: file,
      readOnly: true,
      read: async () => view,
      readOther: () => undefined,
      readAgain: async () => view,
      write: async () => null,
    }),
  };
}
