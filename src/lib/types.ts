/** One row of a profile's mod list: a mod or a separator (MO2's `<name>_separator` mods). */
export interface ModEntry {
  name: string;
  /** Shown name: a separator's name without the `_separator` suffix. */
  label: string;
  isSeparator: boolean;
  enabled: boolean;
  /** 1 = lowest priority (loaded first); separators don't take a number. */
  priority: number | null;
  version: string;
  category: string;
  /** A short status shown at the row's end, e.g. "merged". */
  note: Note | null;
}

export type Note = { kind: 'merged' } | { kind: 'conflict'; files: number } | { kind: 'update'; version: string };

export interface Profile {
  name: string;
  enabledCount: number;
}

export interface Category {
  name: string;
  count: number;
}

export interface Instance {
  gameName: string;
  gameVersion: string;
  profiles: Profile[];
  activeProfile: string;
  mods: ModEntry[];
  categories: Category[];
}

/** The activity bar's views. */
export type View = 'mods' | 'downloads' | 'conflicts' | 'saves';

/** An editor tab. */
export interface Tab {
  id: string;
  label: string;
  /** A codicon name shown before the label. */
  icon?: string;
  /** A preview tab (italic) is replaced by the next one opened. */
  preview?: boolean;
}

/** One step of the path above the editor; the last one is what the editor shows. */
export interface Crumb {
  label: string;
  /** A codicon name shown before the label. */
  icon?: string;
}

/** A notice from the core (workspace/placement.rs): what's wrong, and what to do. */
export interface Notice {
  /** Stable id, remembered in Settings.toml when dismissed. */
  id: string;
  message: string;
  suggestion: string;
}
