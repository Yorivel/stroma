// The shapes the core sends (src-tauri/src/commands.rs and games/mod.rs, camelCase), and the interface's own types.

/** A managed game (core: games::Game). */
export interface Game {
  /** Its folder in Stroma\Library, also its display name. */
  name: string;
  /** Where it comes from (core: games::Store). */
  store: 'steam';
  /** The store's id for it. */
  appId: number;
  /** The active profile. */
  profile: string;
  /** Where it is installed on this PC (null when not found). */
  install: string | null;
  /** The installed build, when the store says (it changes with every update). */
  buildId: string | null;
  /** Stroma has a definition for it. */
  supported: boolean;
}

/** An installed game that could be added (core: games::Candidate). */
export interface Candidate {
  name: string;
  appId: number;
  supported: boolean;
  managed: boolean;
}

/** A profile, with how many mods it has on (core: commands::ProfileView). */
export interface Profile {
  name: string;
  /** How many mods it has on; null when its load order can't be read (the core logs why). */
  enabledCount: number | null;
}

/** One line of a profile's load order (core: commands::EntryView). */
export interface Entry {
  /** The mod's folder name, or the separator's label. */
  name: string;
  isSeparator: boolean;
  enabled: boolean;
  /** 1 = loaded first; separators have none. */
  priority: number | null;
  version: string | null;
  /** The mod's folder is gone. */
  missing: boolean;
}

/** Everything the mod list shows for a game (core: commands::GameView). */
export interface GameView {
  game: Game;
  profiles: Profile[];
  entries: Entry[];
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
  /** An error from a command: shown with an error icon and no "Don't Show Again". */
  error?: boolean;
  /** Just information (an info icon; it goes after 10 s). */
  info?: boolean;
}

/** A choice in the quick pick. */
export interface PickItem {
  id: string;
  label: string;
  /** Dimmer text after the label. */
  description?: string;
  /** Shown but not choosable. */
  disabled?: boolean;
}
