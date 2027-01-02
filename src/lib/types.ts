// The shapes the core sends (src-tauri/src/commands/ and games/mod.rs, camelCase), and the interface's own types.

import type { ToolOrder } from './toolorder.ts';

// --- From the core

/** A managed game (core: games::Game). */
export interface Game {
  /** How it is known: its library's id and its folder there (core: games::GameId). */
  id: string;
  /** Its folder in its library, also its display name. */
  name: string;
  /** Its library's folder. */
  library: string;
  /** Where it comes from (core: games::Store). */
  store: 'steam';
  /** The store's id for it. */
  appId: number;
  /** The active profile. */
  profile: string;
  /** The status bar's color the user picked for it ("#rrggbb"); null: the artwork's. */
  color: string | null;
  /** Where it is installed on this PC (null when not found). */
  install: string | null;
  /** The installed build, when the store says (it changes with every update). */
  buildId: string | null;
  /** Stroma has a definition for it. */
  supported: boolean;
  /** Stroma puts the scripts together that several of its mods change. */
  mergesScripts: boolean;
  /** Its name on Nexus Mods, when Stroma knows it ("Mod Manager Download" links name it). */
  nexusDomain: string | null;
  /** Whether a start outside Stroma plays its mods (core: games::Outside; #75). */
  outside: 'unsupported' | 'unasked' | 'on' | 'off';
  /** That goes through a line in its Launch Options in Steam (core: steam_start.rs). */
  throughSteam: boolean;
  /** How its Launch Options in Steam are, when its mods need something there (core: steam_options.rs): `ours` can be
   *  taken out again, `theirs` the user put in. */
  steamOptions: 'missing' | 'ours' | 'theirs' | null;
  /** The Found Files' folders, one per clean-up (what Check Game Files took out), the newest first. */
  found: string[];
}

/** An installed game that could be added (core: games::Candidate). */
export interface Candidate {
  /** The name it will get in the library. */
  name: string;
  /** Steam's app id. */
  appId: number;
  /** Stroma has a definition for it. */
  supported: boolean;
  /** It is in the library already. */
  managed: boolean;
  /** Its name on Nexus Mods, for a game Stroma has a definition for. */
  nexusDomain: string | null;
  /** The anti-cheat that may ban its players for mods (#59): its name, or "an anti-cheat" for a listed game. */
  antiCheat: string | null;
}

/** What the vanilla check found in a game's folder (core: games::vanilla::Report); paths relative to the folder. */
export interface VanillaReport {
  /** Steam's files that differ from what Steam installed. */
  changed: string[];
  /** Steam's files that aren't there. */
  missing: string[];
  /** Files Steam didn't install (mods, logs, settings files the game wrote). */
  extra: string[];
  /** How many files Steam installed. */
  checked: number;
  /** Those of `extra` and `changed` that Vortex put there. */
  vortex: string[];
  /** Those of `extra` that do nothing by themselves (logs, settings). */
  idle: string[];
  /** Those of `extra` that look like saves: never deleted. */
  saves: string[];
}

/** What Clean Up does with the files: into Found Files, there and into Game Output, or deleted for good. */
export type CleanUpKind = 'keep' | 'use' | 'delete';

/** A clean-up's files (core: library::found::FoundFolder). */
export interface FoundFolder {
  /** Its folder's name: the day. */
  folder: string;
  /** Its files by path, and whether each is one of Steam's that was changed. */
  files: { path: string; size: number; steam: boolean }[];
}

/** What Put Back did (core: commands::PutBackDone). */
export interface PutBackDone {
  /** The files back in the game's folder. */
  files: string[];
  /** Those that couldn't be put back, and why. */
  failed: [string, string][];
  /** Those Game Output has a version of its own of. */
  kept: string[];
  /** How many stayed when the user was asked. */
  skipped: number;
}

/** A backup made on this PC (core: commands::BackupView). */
export interface BackupView {
  file: string;
  /** The game's name. */
  game: string;
  /** The id of the library the game was in. */
  library: string;
  /** Seconds since 1970. */
  made: number;
  /** Null: the file isn't there any more. */
  size: number | null;
}

/** What a clean-up did (core: commands::CleanedUp). */
export interface CleanedUp {
  /** How many files are out of the game's folder. */
  files: number;
  /** Those that couldn't be taken out, and why. */
  failed: [string, string][];
  /** How many of them went into Game Output. */
  used: number;
  /** Those Game Output had already. */
  kept: string[];
  /** Steam was asked to restore its own files. */
  repairing: boolean;
}

/** What came of taking Vortex's mods out of the game's folder (core: other_managers::vortex_out::Out). */
export interface VortexOut {
  /** How many files are out, or were gone already. */
  files: number;
  /** Of these, those in Found Files, as Vortex has no such file. */
  found: string[];
  /** The game's own files that are back. */
  back: string[];
  /** What couldn't be done, and why. */
  failed: [string, string][];
}

/** A game's update since its mods were last played (core: games::version::Updated). */
export interface VersionUpdate {
  from: string;
  to: string;
  /** The enabled mods that bring programs (ASI plugins, DLLs). */
  mods: string[];
}

/** A mod that a tool made with other mods than there are now (core: library::made_with::Outdated). */
export interface Outdated {
  mod: string;
  /** The tool, by the name it is known by. */
  tool: string;
  /** The mods whose files changed since. */
  changed: string[];
  /** Those it didn't know. */
  new: string[];
  /** Those that are off or gone. */
  gone: string[];
}

/** What of the mods doesn't work with the installed version of the game (core: games::fits::Misfits). */
export interface Misfits {
  /** The game's version. */
  version: string;
  /** Each file (never empty). */
  files: Misfit[];
}

/** A file that doesn't work with the installed version, or what is missing (core: games::fits::Misfit). */
export interface Misfit {
  /** The mod it is of (null: of none). */
  mod: string | null;
  file: string;
  /** What is wrong, going on from its name. */
  why: string;
  /** It isn't used because the game's folder has another in its place, whatever the version. */
  taken: boolean;
  /** What puts it right: a mod of the profile that is off, the file for the game's version from this page on Nexus Mods, in
   *  place of the mod `replace`, or Check Game Files, which takes out what lies there. */
  fix:
    | { kind: 'switchOn'; mod: string }
    | { kind: 'get'; page: number; replace: string | null }
    | { kind: 'checkFiles' }
    | null;
  /** How that ended (the interface's own): `none`: the page has no file for this version. */
  outcome?: 'working' | 'on' | 'installed' | 'opened' | 'none';
}

/** What the user has said to a launch's questions (core: commands::Said). */
export interface LaunchSaid {
  /** Play, though the game was updated. */
  updated: boolean;
  /** Though its folder isn't as Steam installed it. */
  anyway: boolean;
  /** Though not all of its mods work with its version. */
  unfit: boolean;
  /** It is the next start of the search for the faulty mod. */
  search?: boolean;
}

/** Where the search for the faulty mod of a profile is (core: commands::FaultSearchView). */
export interface FaultSearchView {
  /** How many starts are answered. */
  answered: number;
  /** About how many are left, the next one among them. */
  left: number;
  /** The next one was played: it can be answered. */
  played: boolean;
  /** The mods it can still be, in the list's order; at the end the one it is (several that need each other). */
  suspects: string[];
  /** The mods the next start leaves out. */
  out: string[];
  /** What it came to; null while it goes on. `noMod`: the problem is there without any. */
  outcome: 'noMod' | 'found' | null;
  /** The mods that are on aren't those it began with any more: it has to begin again. */
  changed: boolean;
}

/** The game-file check's card (GameCheck.svelte): which game, and where the check is. */
export interface GameCheckState {
  game: Game;
  /** A launch waits for it (a folder that isn't as Steam installed it is asked about first, once). */
  launch: boolean;
  /** That launch is Play Without Mods: nothing that could be a mod's may be in the folder unasked. */
  plain?: boolean;
  /** Every file read, not just the ones changed since the last check. */
  full: boolean;
  /** Asking about the game's update or mods that don't fit its version (a launch), reading the files, moving them (Clean Up), the check's result, or
   *  the clean-up's. */
  phase: 'updated' | 'unfit' | 'checking' | 'cleaning' | 'result' | 'cleaned';
  /** What the user has said to this launch's questions so far: not asked again when another question follows. */
  said?: LaunchSaid;
  /** Bytes read and bytes to read (core: `vanilla-progress`), once the reading starts. */
  progress: [number, number] | null;
  /** A launch: how far its mods are, per mille (core: `prepare-progress`), once they are being prepared. */
  prepared?: number | null;
  /** What is done to them now ("Merging ui\\menu.xml"). */
  doing?: string;
  /** The update a launch asks about. */
  update?: VersionUpdate;
  /** What of the mods doesn't fit the game's version: a launch asks about it, or tells it with the update. */
  unfit?: Misfits | null;
  /** What the check found (the result). */
  report?: VanillaReport;
  /** Play Without Mods: those of them the user hasn't said yes to yet. */
  fresh?: string[];
  /** Another program's file where Stroma's own goes: Play Anyway moves it out (a launch). */
  inTheWay?: string | null;
  /** What Clean Up did, and which kind it was. */
  cleaned?: CleanedUp & { how: CleanUpKind };
}

/** A game starting or running now (core: running::RunningGame). */
export interface RunningGame {
  /** Its id. */
  game: string;
  /** Steam was asked to start it, or says it runs. */
  phase: 'starting' | 'running';
  /** The profile whose mods it plays, when Stroma knows which. */
  profile: string | null;
  /** It plays its mods (not Play Without Mods, nor a game started outside Stroma without its DLL). */
  modded: boolean;
  /** How far its mods are in it, once it says. */
  mounting: Mounting | null;
  /** Whether its mods came into it: null while that isn't known yet, false once it runs without a sign of them. */
  arrived: boolean | null;
  /** Not the game but a tool seeing its mods runs (#56): the tool's name. */
  tool: string | null;
  /** It is a start of the search for the faulty mod. */
  search: boolean;
}

/** The log that a crash of the game left (core: crash::Crash). */
export interface Crash {
  path: string;
  /** The mod's file it crashed in. */
  inside: { file: string; ofMod: string } | null;
  /** Those that were at work then, the nearest first. */
  near: { file: string; ofMod: string }[];
}

/** What the `game-ended` event carries (core: running::GameEnded). */
export interface GameEnded {
  game: string;
  /** The profile whose mods it played, when known. */
  profile: string | null;
  /** Ending the session failed: why. */
  error: string | null;
  /** What the game plugin's loader couldn't do in this run. */
  loader: string[];
  /** What ended was a tool seeing the mods: its name. */
  tool: string | null;
  /** It played its mods, and they never came in. */
  withoutMods: boolean;
  /** The log its crash left. */
  crash: Crash | null;
  /** It ended right after its start, with an error: which. */
  failed: string | null;
  /** The files it wrote to Game Output, or into the mod `outputMod`. */
  output: string[];
  outputMod: string | null;
  /** How many files the finished mod has that a tool made in its own folder. */
  made: number;
  /** The file that only a finished run leaves in it, when this run didn't. */
  madeWithout: string | null;
  order: ToolOrder | null;
  /** What it changed in the game's plugin list. */
  plugins: RunPlugins | null;
  /** It was a start of the search for the faulty mod. */
  search: boolean;
}

/** What a run changed in the plugin list it was given, for the profile it ran with (core: plugin_files::Rewritten). */
export interface RunPlugins {
  profile: string;
  changed: { order: string[]; moved: number; on: string[]; off: string[] };
}

/** How far the mods are in a game that is starting (core: stroma_vfs::access::Mounting). */
export interface Mounting {
  /** Per mille. */
  mille: number;
  /** What is done now ("Loading x.asi"). */
  doing: string;
  /** They are all in. */
  over: boolean;
  /** What is in the game ("482 packed files"), and what isn't (a sentence each). */
  mounted: string[];
  failed: string[];
}

/** A library as the Storage page shows it (core: storage::LibraryView). */
export interface LibraryView {
  id: string;
  /** Where it is (where it was last found, when not connected). */
  dir: string;
  /** Its drive is there now. */
  connected: boolean;
  /** A folder of the user's own, not the drive's `StromaLibrary`. */
  own: boolean;
  /** Add Game puts its drive's new games here ("Make Default for This Drive"). */
  driveDefault: boolean;
  /** Its drive; null when not connected or Windows doesn't say. */
  drive: { root: string; label: string | null; total: number; free: number } | null;
  games: StorageGame[];
}

/** What a Lite backup would be (core: commands/backups.rs `LiteCheck`). */
export interface LiteCheck {
  /** How many mods are left out, and how much is downloaded for them when it is restored. */
  leftOut: number;
  download: number;
  /** The mods that go in whole: the game, the mod and why. */
  whole: [game: string, mod: string, why: 'no-archive' | 'not-offered' | 'other' | 'unreadable' | 'waiting'][];
  /** How large it gets, and how large a full one does. */
  size: number;
  full: number;
}

/** A game imported from a backup (core: commands::backups::Imported). `notOutside`: why a start outside Stroma has no
 *  mods yet though it should. */
export interface ImportedGame {
  id: string;
  notOutside: string | null;
}

/** A game in a library, counted (core: storage::GameEntry). */
export interface StorageGame {
  id: string;
  name: string;
  mods: number;
  profiles: number;
}

/** A folder by what it is (core: locations::Place); `game` is a game's id, `library` a library's. */
export type Place =
  | { kind: 'library'; library: string }
  | {
      kind: 'game' | 'gameFolder' | 'mods' | 'profiles' | 'downloads' | 'output' | 'generated' | 'found' | 'replaced';
      game: string;
    }
  | { kind: 'profile'; game: string; name: string }
  | { kind: 'settings' | 'logs' | 'program' };

/** A folder in the Explorer view (core: locations::Location). */
export interface LocatedFolder {
  place: Place;
  name: string;
  /** Where it is (where it was last found, for a library not connected); null when not known. */
  path: string | null;
  /** It isn't there now. */
  missing: boolean;
  /** How many mods or profiles it holds, for the folders that hold those. */
  count: number | null;
  children: LocatedFolder[];
}

/** The room a game takes, in bytes (core: storage::Sizes). */
export interface GameSizes {
  mods: number;
  downloads: number;
  profiles: number;
  /** All of it. */
  total: number;
  /** What of it another mod manager has too, as the same files: deleting them here frees nothing. */
  shared: number;
}

/** A profile, with how many mods it has on (core: commands::ProfileView). */
export interface Profile {
  /** Its folder name in the game's Profiles folder. */
  name: string;
  /** The game's main one: what Launch on Home and a start outside Stroma play. Only the user changes it; the first
   *  mods from another manager bring theirs (othermanagers.ts). */
  main: boolean;
  /** How many mods it has on; null when its load order can't be read (the core logs why). */
  enabledCount: number | null;
  /** Its list isn't changed, so that it stays as it was made (#147). */
  locked: boolean;
  /** It was changed all the same. */
  edited: boolean;
  /** Its own saves and settings (#74), of each kind its game names (none: the game names none). */
  own: { kind: OwnKind; on: boolean; kept: boolean }[];
  /** It is a copy of a profile with these collections, whose updates it doesn't get (#147); `original`: that one, null
   *  when it is gone. */
  basedOn: { collections: string[]; original: string | null } | null;
}

/** A kind of a profile's own folders (core: profile_folders::Kind). */
export type OwnKind = 'saves' | 'settings' | 'output';

/** A file or folder of the game's folder as the game sees it (core: virtual_folder::Entry). */
export interface FolderEntry {
  name: string;
  /** Its path in the game's folder. */
  path: string;
  dir: boolean;
  /** The mod the game gets it from; null: the game's own. */
  mod: string | null;
  /** The mods it wins over. */
  beats: string[];
  /** The real file behind it. */
  real: string | null;
  /** Its path in its mod's folder (Hide in Mod). */
  inMod: string | null;
}

/** A file of the game's folder a search found (core: virtual_folder::Found). */
export interface FoundFile {
  path: string;
  /** The mod the game gets it from; null: the game's own. */
  mod: string | null;
}

/** A save or settings file, as the Saves view lists it (core: profile_folders::Item). */
export interface SaveItem {
  name: string;
  path: string;
  /** A folder (a save of several files). */
  folder: boolean;
  /** When it was last written, in seconds since 1970. */
  modified: number | null;
  size: number;
  /** The files that go along with a save: its picture, what a script extender keeps beside it. */
  parts: string[];
}

/** A plugin that a save was written with and the game wouldn't load now (core: plugin_saves::Needed). */
export interface NeededPlugin {
  name: string;
  /** It is there, but off. */
  off: boolean;
  /** The mod that is off and has it. */
  ofMod: string | null;
}

/** What is different now from when a save was made (core: library::save_notes::MadeThen). */
export interface MadeThen {
  /** How many mods were on. */
  mods: number;
  /** Those that are off now. */
  off: string[];
  /** Those that are no longer there. */
  gone: string[];
  /** Those that have another version now (null: it says none). */
  changed: { name: string; then: string | null; now: string | null }[];
  /** Those that are on now and weren't. */
  added: string[];
  /** The ones on both then and now load in another order. */
  reordered: boolean;
}

/** The Saves view's content: a profile's saves and settings, its own or the shared ones (core: commands::SavesView). */
export interface SavesView {
  profile: string;
  kinds: { kind: OwnKind; own: boolean; items: SaveItem[] }[];
  /** What Stroma copied before a start with other mods, of every profile's saves. */
  copies: SaveItem[];
}

/** One line of a profile's load order (core: commands::EntryView). */
export interface Entry {
  /** The mod's folder name, or the separator's label. */
  name: string;
  isSeparator: boolean;
  /** The game gets it (separators are always "on"). */
  enabled: boolean;
  /** 1 = loaded first; separators have none. */
  priority: number | null;
  /** The mod's version, from its Mod.toml. */
  version: string | null;
  /** The mod's folder is gone. */
  missing: boolean;
  /** A mod's modules or variants, and which this profile uses. */
  parts: PartsView | null;
  /** The game update that touched files it replaces, until its files change or it is dismissed (#11). */
  updateNote?: UpdateNote | null;
  /** Its Nexus Mods page (its Mod.toml's). */
  nexusId?: number | null;
  /** What Stroma does with its updates (null: shows them). */
  updates?: ModUpdates | null;
  /** How many changes the user made to its files. */
  changes?: number;
  author?: string | null;
  /** When it was installed (its Mod.toml's date and time). */
  installed?: string | null;
  /** The user's notes on it. */
  notes?: string | null;
  /** Whether Change Options... can ask its installer's questions again (#61): null, it has no installer; false, its
   *  archive is gone. */
  options?: boolean | null;
  /** What is wrong with its Mod.toml, when that can't be read: nothing it says shows, and nothing in it is changed. */
  brokenRecord?: string | null;
  /** Why the game gets nothing from it, when it doesn't (#55). */
  trouble?: Trouble | null;
  /** A tool mod (#65): its files go into the game ('game') or stay in its own folder ('own'). */
  tool?: ToolFiles | null;
  /** What its Nexus page lists as required, each as it stands in this profile. */
  requirements?: Requirement[];
  /** What its author asks for of other mods, and the profile doesn't have (core: library/relations.rs). */
  asks?: Ask[];
  /** Its page on the web, where that isn't on Nexus Mods. */
  page?: string | null;
  /** Its own picture's file, beside its Mod.toml. */
  picture?: string | null;
  /** It was moved here from the game's own folder, and can go back there. */
  fromGame?: boolean;
  /** It holds the game's ReShade, which Stroma installed (#80). */
  reshade?: boolean;
  /** It lies in the game's own folder: not Stroma's, and not in the load order. */
  there?: GameMod;
}

/** ReShade's builds: the one its maker signs, and the one that loads add-ons. */
export type ReShadeBuild = 'standard' | 'addon';

/** A game's ReShade in a profile (core: commands/reshade.rs). */
export interface ReShadeView {
  installed: { name: string; version: string; build: ReShadeBuild; behind: boolean; bannerHidden: boolean } | null;
  /** The newest version as far as it is known, and why it couldn't be asked for. */
  newest: string | null;
  failed: string | null;
  /** Why Stroma can't install it for this game. */
  problem: string | null;
  /** The game's anti-cheat, which may ban for it. */
  antiCheat: string | null;
  /** A mod that is on has an add-on, which only that build loads. */
  needsAddon: boolean;
  /** The other mods that are on and have a ReShade. */
  others: string[];
  /** The one in the game's own folder that gets in the way of Stroma's: its path there, and whether the game loads it in the
   *  place of Stroma's. Else both run. */
  inGame: { path: string; instead: boolean } | null;
  presets: ReShadePreset[];
  /** What opens it in the game: a key's Windows code, then 1 for each of Ctrl, Shift and Alt that goes with it. */
  key: number[];
}

/** A preset of the profile (`own`), or one of its mods that it has no copy of (core: reshade/presets.rs). */
export interface ReShadePreset {
  name: string;
  /** Its path in the game's folder. */
  path: string;
  /** The mod it came with. */
  from: string | null;
  own: boolean;
  used: boolean;
  /** Its mod has a newer one than was copied. */
  newer: boolean;
  /** The effects it turns on that the game doesn't have. */
  missing: string[];
}

/** A collection of effects for ReShade; `isIn`: the game has it. */
export interface ReShadeCollection {
  name: string;
  about: string;
  isIn: boolean;
}

/** A mod in the game's own folder (core: library/from_game.rs). */
export interface GameMod {
  /** No other mod of the game, nor one of Stroma's, has the same name. */
  name: string;
  author: string | null;
  about: string | null;
  page: string | null;
  installed: string | null;
  /** Where the game's own mod browser got it; null: it was put there by hand. */
  from: string | null;
  enabled: boolean;
  /** The game's mod browser has a newer version of it. */
  update: boolean;
  /** Its files and folders in the game's folder. */
  paths: string[];
}

/** A requirement of a mod's as it stands in a profile (core: commands::RequirementView). */
export interface Requirement {
  name: string;
  /** The page on Nexus Mods (the game's), when it is one: only these are checked. */
  nexusId: number | null;
  /** Its address, when it is outside Nexus Mods. */
  url: string | null;
  notes: string | null;
  dlc: boolean;
  /** Its author's note calls it optional ("Optional", "Recommended", "only if you want..."): it never warns. */
  optional: boolean;
  /** met: a mod from its page is on; off: installed, all switched off (the one that warns); ignored: off, and the
   *  user said not to warn; missing: not installed (only listed: pages list alternatives and related mods as
   *  required too); included: off, but the mod has every file of it itself; by-stroma: a program whose work Stroma
   *  does (another mod manager); unchecked: a DLC or a page elsewhere,
   *  only listed. */
  state: 'met' | 'off' | 'missing' | 'ignored' | 'included' | 'by-stroma' | 'unchecked';
  /** The installed mod from its page (the first in the load order), when there is one. */
  installed: string | null;
}

/** Something a mod's author asks for of another mod. */
export interface Ask {
  /** needs: the other is to be on, launches leave this one out without it; below, above: where it belongs in the load
   *  order; conflicts: both are on, and don't work together. */
  kind: 'needs' | 'below' | 'above' | 'conflicts';
  /** The other mod, as the author calls it. */
  name: string;
  /** The installed mod that is. */
  with: string | null;
  /** That one is on, but launches leave it out. */
  left: boolean;
  /** The user said not to mind it. */
  ignored: boolean;
}

/** What a mod is marked for among what its author asks for. */
export const openAsks = (e: Entry): Ask[] => (e.enabled ? (e.asks ?? []).filter((a) => !a.ignored) : []);

/** An ask as the warning says it ('' when its trouble does). */
export function askText({ kind, name, with: other }: Ask): string {
  if (kind === 'conflicts') return `Its author says it doesn't work together with '${other ?? name}', which is on`;
  return kind === 'needs' ? '' : `Its author wants it ${kind} '${other ?? name}' in the load order`;
}

/** A mod that mods about to be installed need, and the profile doesn't have on (core: commands/requirements.rs). */
export interface Needed {
  modId: number;
  name: string;
  /** The mods that need it, and what their pages say about it. */
  by: { name: string; notes: string | null }[];
  /** Only mods that come with the new ones need it, not those themselves. */
  indirect: boolean;
  /** Every page that names it calls it optional. */
  optional: boolean;
  /** The installed mod from its page, which is off; null: it isn't installed. */
  installed: string | null;
}

/** What can be done about a requirement: Turn On its mod, Get it from Nexus Mods, Ignore it (or Warn Again), or
 *  open its page elsewhere. */
export type RequirementAction = 'switch-on' | 'get' | 'ignore' | 'warn' | 'open';

/** The actions a requirement offers, the first the one to do about it. */
export function requirementActions(r: Requirement): RequirementAction[] {
  switch (r.state) {
    case 'off':
      if (r.optional) return r.installed ? ['switch-on'] : [];
      return r.installed ? ['switch-on', 'ignore'] : ['ignore'];
    case 'missing':
      return ['get'];
    case 'ignored':
      return ['warn'];
    case 'unchecked':
      return r.url ? ['open'] : [];
    default:
      return [];
  }
}

/** The requirements a mod warns about, while it is on itself: those installed but switched off in the profile, but
 *  for those its author calls optional, and one its files ask for too ({@link openAsks} says that). */
export const unmet = (e: Entry): Requirement[] =>
  e.enabled
    ? (e.requirements ?? []).filter(
        (r) =>
          r.state === 'off' && !r.optional && !openAsks(e).some((a) => a.kind === 'needs' && a.with === r.installed),
      )
    : [];

/** A requirement as the warning says it. */
export const unmetText = (r: Requirement): string => `Needs ${r.name}, which is turned off in this profile`;

/** Why a mod is broken (core: library::check::Trouble). */
export interface Trouble {
  kind: 'empty' | 'useless' | 'misplaced' | 'archive' | 'broken' | 'to-restore' | 'dlc' | 'needs';
  /** It in words for the user: a sentence about the mod. */
  why: string;
}

/** Whether it isn't the mod's files that are wrong, but what is there besides: sorting them helps nothing. */
export const isOutside = (trouble: Trouble): boolean => ['to-restore', 'dlc', 'needs'].includes(trouble.kind);

/** What the game gets from a mod (core: library::check::Look): how many files, the first few, or why none. */
export interface Look {
  used: number;
  some: string[];
  trouble: Trouble | null;
}

/** Which of an archive's files make up the mod, and where they go (core: library::layout::Layout). */
export interface Layout {
  /** The folder whose contents go into the game's ('': the archive itself). */
  root: string;
  /** Files and folders in it left out (Rust leaves out an empty list). */
  without: string[];
  /** Files and folders put elsewhere: from their path in the archive to one in the game's folder. */
  moved: { from: string; to: string }[];
}

/** A file or folder of a mod, or of Game Output (core: mod_files::FileView). */
export interface FileView {
  /** Its path in the mod as it is on the disk (a hidden one's name with its ending). */
  path: string;
  dir: boolean;
  /** Hidden from the game itself (what is in a hidden folder isn't marked). */
  hidden: boolean;
  /** A file's size in bytes. */
  size: number;
  /** What the user did to it: its content, a file of theirs, its name or folder (core: library::mod_changes). */
  change?: 'edited' | 'new' | 'moved';
}

/** A tab of a mod's window (ModWindow.svelte). */
export type ModWindowTab = 'files' | 'conflicts' | 'nexus' | 'reshade' | 'notes';
/** What its Nexus Mods tab shows of the page (NexusTab.svelte). */
export type NexusSubTab = 'description' | 'changelog' | 'downloads';

/** A text file of a mod as the editor gets it (core: library::mod_texts::TextView). */
export interface TextView {
  text: string;
  /** How its characters are kept on the disk: handed back when it is saved. */
  encoding: string;
  /** It is the game's own copy, in Game Output. */
  output: boolean;
  /** Tells whether the file on the disk is still the one read. */
  stamp: string;
}

/** A game update's note on a mod (core: games::update::Note). */
export interface UpdateNote {
  /** The builds (Steam's build ids). */
  from: string;
  to: string;
  /** The game's files it replaces that the update changed, and removed. */
  changed: string[];
  gone: string[];
}

/** One module or variant of a mod (core: mod_info::Part): its folder in the mod is also its name. */
export interface Part {
  folder: string;
  description?: string;
  /** A module that is always on. */
  required?: boolean;
  /** Of a module: the set it is in, of which only one can be on. */
  'one-of'?: string;
  /** Whether it needs a DLC of the game: without it, launches leave it out. */
  'needs-dlc'?: boolean;
}

/** Which parts are used (core: load_order::Choice): the modules that are on, or the one variant. */
export type Choice = { modules: string[] } | { variant: string };

/** A mod's parts and which are used (core: commands::PartsView). Modules are switched one by one; variants replace
 *  each other. */
export interface PartsView {
  kind: 'modules' | 'variants';
  list: Part[];
  choice: Choice;
}

/** An archive unpacked and waiting for the user's answer (core: commands::PendingView). */
export interface PendingInstall {
  id: number;
  title: string;
  version: string | null;
  author: string | null;
  description: string | null;
  /** The archive's full path. */
  archive: string;
  /** Its parts, for the install dialog to ask about. */
  parts: PartsView | null;
  /** What its FOMOD installer asks (#61), while unanswered. */
  fomod: FomodQuestion | null;
  /** The game gets nothing from it, and there is a program in it: a tool, most likely. */
  program: boolean;
  /** Its files, when they are to be sorted first (#55). */
  sort: { files: FileView[]; layout: Partial<Layout>; look: Look } | null;
  /** The installed mod it replaces, when that is known. */
  replaces: string | null;
  /** That one has parts too: each profile chose among them already. */
  hadParts: boolean;
}

/** The options chosen in one group of a FOMOD installer (core: library::fomod::Answer). */
export interface FomodAnswer {
  step: string;
  group: string;
  chosen: string[];
}

/** A FOMOD installer for some answers (core: library::fomod::State): the steps shown, and the answers as they hold. */
export interface FomodState {
  steps: {
    name: string;
    groups: {
      name: string;
      kind: 'atLeastOne' | 'atMostOne' | 'exactlyOne' | 'all' | 'any';
      options: {
        name: string;
        description: string | null;
        /** Its picture's path in the archive. */
        image: string | null;
        kind: 'required' | 'recommended' | 'optional' | 'couldBeUsable' | 'notUsable';
      }[];
    }[];
  }[];
  answers: FomodAnswer[];
  /** They install no file. */
  nothing: boolean;
}

/** What a FOMOD installer asks (core: library::fomod::Question): its name for the mod and picture, and its steps. */
export interface FomodQuestion extends FomodState {
  name: string | null;
  image: string | null;
}

/** What is known of an archive's Nexus Mods file (core: nexus::lookup::Found): by its MD5 (everything), or offline
 *  from the download's notes or file name (the mod's id, perhaps its version). */
export interface NexusFound {
  by: 'hash' | 'meta' | 'fileName';
  modId: number;
  fileId: number | null;
  modName: string | null;
  fileVersion: string | null;
  latestVersion: string | null;
  endorsements: number | null;
  pictureUrl: string | null;
  thumbnailUrl: string | null;
  adult: boolean;
  gameDomain: string | null;
}

/** An archive that couldn't be installed (core: commands::Failed). */
export interface FailedInstall {
  file: string;
  reason: string;
  replaces: string | null;
}

/** A place in a mod list something new is given, by its neighbours (core: load_order.rs Place). */
export interface ListPlace {
  /** The entry right below it (null: the end). */
  above: { name: string; separator: boolean } | null;
  /** The separator it is under (null: above the first). */
  group: string | null;
  /** The Nexus Mods pages of the mods that need it: before the first of them that is in the list, else as above. */
  before?: number[];
}

/** A mod on its way to a place in the list. */
export interface Arriving {
  key: string;
  name: string;
  place: ListPlace;
  /** How far it is, what it waits for, or why it failed. */
  detail: string;
  /** Stops it; one that failed: takes its row away. */
  cancel?: () => void;
  /** It is paused: goes on with it. */
  resume?: () => void;
  /** It failed; `retry` tries it again. */
  failed?: boolean;
  retry?: () => void;
}

/** A mod an install put in (core: commands::InstalledMod); `new`: it took no other's place. */
export interface InstalledMod {
  name: string;
  new: boolean;
}

/** How far an install is (core: commands::InstallStep): the archive, which of how many, how much of it is unpacked. */
export interface InstallStep {
  file: string;
  at: number;
  of: number;
  done: number | null;
}

/** What an install did (core: commands::InstallReport). */
export interface InstallReport {
  view: GameView;
  installed: InstalledMod[];
  pending: PendingInstall[];
  /** The archives that couldn't be installed (their paths), why, and the installed mod each was to replace. */
  failed: FailedInstall[];
  /** Files hidden from the game in the mods replaced that the new ones don't have, by mod. */
  unhidden: Record<string, string[]>;
  /** The name an update's renamed file gives a mod still carrying the old file's name (#88), by mod: offered only. */
  renames: Record<string, string>;
  /** The known tools the new mods brought, now among the game's. */
  tools: string[];
  /** Saved games now in the profile's own saves (#91), and those that were there already just so. */
  saves: string[];
  savesThere: string[];
  /** The new versions that went in beside the old one, which the locked lists of `profiles` keep (#147). */
  beside: { name: string; old: string; profiles: string[] }[];
  /** The archives left out, as the profile's list is locked. */
  locked: string[];
}

/** Everything the mod list shows for a game (core: commands::GameView). */
export interface GameView {
  game: Game;
  profiles: Profile[];
  entries: Entry[];
  /** The mods in the game's own folder, the one that wins last. */
  there?: GameMod[];
  /** Which mod wins where another than the list says (#89). */
  rules?: Rule[];
  /** How many files Game Output holds. */
  output: number;
  /** Whether the profile's last change can be undone, and one that was made again. */
  canUndo: boolean;
  canRedo: boolean;
  /** Whether the profile's mod list has changes that aren't saved. */
  unsaved: boolean;
}

/** How far a move between the game's folder and Stroma is (core: commands::MoveStep): `files` of mod `name`, which is number `at` of
 *  `of`, are moved. */
export interface MoveStep {
  name: string;
  at: number;
  of: number;
  files: number;
}

/** What it did (core: commands::GameModsMoved). */
export interface GameModsMoved {
  view: GameView;
  /** The mods, by the names they have now. */
  moved: string[];
  /** Those that couldn't be, and why. */
  failed: [name: string, why: string][];
}

/** A game on the Home page (core: commands::HomeGame). */
export interface HomeGame {
  game: Game;
  profiles: Profile[];
  /** How many mods it has, on or off. */
  mods: number;
  /** How many of them a game update left a note on. */
  notes: number;
  /** When it was last played, however it was started (seconds since 1970); null: never. */
  lastPlayed: number | null;
}

/** A script of the game that is put together from several mods' (core: conflicts::ScriptOfSeveral). */
export interface ScriptOfSeveral {
  /** Its name, with its folders among the game's scripts. */
  file: string;
  /** The mods, in load order. */
  mods: string[];
}

/** One file two or more mods provide, from one mod's side (core: conflicts::Contest). */
export interface Contest {
  /** The path in the game's folder (of the mod's archive, when the files are inside one). */
  path: string;
  /** Files packed inside that archive (#58): one by its path, or how many the archive doesn't name. */
  inside?: { name: string | null; files: number };
  /** Winning: the mods it wins over (lowest priority first). Losing: the mod that wins it. */
  mods: string[];
  /** Where the game finds files by name: the others' copies at other paths, each with its mod. */
  elsewhere?: [mod: string, path: string][];
  /** The game's file this one becomes, where that, or the other mod's, has another path. */
  gameFile?: string;
  /** The mods' files are merged, or would be if each could be read: no rule decides there. */
  merged?: boolean;
  /** The places in a merged file that only one of the mods can have (#103). Missing: it is about the whole file. */
  values?: { at: string; gets: string; instead: string }[];
  /** How many other changes to that file of the mod that loses there the game gets, where that is known. */
  used?: number;
  /** Losing where neither the mod list's order nor the archives' says who wins: what does. By plugins:
   *  `own` would have to load after `winner`, and why it can't. By merging: the mod further up the list wins there (`first`), or this one wherever the two are.
   *  By the list: packed files whose order is the mod list's. There: this one lies in the game's own folder, and every mod of Stroma's wins
   *  over it, or the game has its own order among those. */
  decided?:
    | { by: 'plugins'; own: string; winner: string; cannot?: string }
    | { by: 'loose' }
    | { by: 'list' }
    | { by: 'there' }
    | { by: 'merging'; first: boolean }
    | { by: 'rule'; rule: Rule };
  /** Those of `mods` with which this conflict is ignored (#84); missing: none. */
  ignored?: string[];
}

/** "winner wins over loser" (core: library/rules.rs): for all files both have, or only in a folder of the game's, for one file
 *  of the game's, or inside archives. */
export interface Rule {
  winner: string;
  loser: string;
  folder?: string;
  file?: string;
  archives?: boolean;
}

/** A file a rule is or could be about (core: rule_files.rs). */
export interface RuleFile {
  /** Its path in the game's folder, or inside the archives (null: they don't say it). */
  path: string;
  /** What says who wins it: the mod list with the rules (`mods`: with those for whole mods, as the mods have it at different
   *  paths), the archives' order (rules for whole mods count in it), or the game's plugins (no rule does). */
  decided: 'list' | 'mods' | 'archives' | 'plugins';
  /** Both mods of the rule have it. */
  shared: boolean;
  /** It is one of those the rule is for (its folder, its file, inside archives). */
  covered: boolean;
  /** The mod the game gets it from now, and with the rule. */
  before: string;
  after: string;
}

/** A mod's conflicts (core: conflicts::ModConflicts): the files it shares with other enabled mods. */
export interface ModConflicts {
  name: string;
  wins: Contest[];
  loses: Contest[];
  /** Every file it provides is won by other mods (its archives' every packed file): the game gets nothing from it. */
  overridden: boolean;
}

/** What is wrong with a plugin that is on (core: plugin_files::Trouble), and in words. */
export type PluginTrouble = { text: string } & (
  | {
      kind: 'missing' | 'off' | 'late';
      /** The plugins it needs that aren't there, are off or load after it. */
      masters: string[];
    }
  /** `newer`: its header is of a newer version of the game; `oldForm`: made for the game before this one. */
  | { kind: 'damaged' | 'newer' | 'oldForm' }
);

/** A plugin file of the game (core: commands/plugin_list.rs `PluginView`). */
export interface PluginFile {
  name: string;
  /** The mod it is of; null: it is in the game's folder. */
  owner: string | null;
  enabled: boolean;
  /** The game always loads it itself, first. */
  fixed: boolean;
  /** It loads with the master files, before the others. */
  master: boolean;
  /** It takes none of the full plugins' places. */
  light: boolean;
  /** The plugins it needs. */
  masters: string[];
  author: string;
  description: string;
  /** Its place as the game counts ("0A", "FE 01C"); null while it is off. */
  number: string | null;
  troubles: PluginTrouble[];
}

/** The Plugins view's list (core: `PluginsView`), in the order the game loads them. */
export interface PluginsList {
  /** The folder they are in, in the game's. */
  folder: string;
  plugins: PluginFile[];
  /** How many full and light ones are on, and how many the game takes. */
  full: number;
  light: number;
  maxFull: number;
  maxLight: number;
  /** Which mod that is off has each plugin that is needed and missing. */
  offered: Record<string, string>;
  /** LOOT has a list of messages for the game's plugins. */
  advised: boolean;
}

/** How serious a notification is: its icon, how long it stays, and its buttons. */
export type Severity = 'info' | 'warning' | 'error';

/** A notification: a notice from the core (user_data/placement.rs) or one of the interface's own. */
/** How the app was left, as the core keeps it in State.toml (user_data/ui_state.rs: the file's own key names). */
/** Which columns the panel runs under (VS Code's workbench.panel.alignment). */
export type PanelAlignment = 'left' | 'center' | 'right' | 'justify';

/** What the title bar shows (its right-click menu), as State.toml's [title-bar] keeps it. */
export interface TitleBarShown {
  'menu-bar': boolean;
  'command-center': boolean;
  navigation: boolean;
  'layout-controls': boolean;
  /** Layout controls hidden one by one, by label. */
  'hidden-layout-controls': string[];
}

export type ModListView = 'list' | 'icons' | 'grid';

/** The mod list as the user set it up (lib/modcolumns.ts). */
export interface ModListState {
  /** The columns after On and Name, in order. */
  columns: string[];
  /** The widths the user gave columns, as shares of the list's. */
  widths: Record<string, number>;
  /** The folded separators, by the profile's tab id. */
  folded: Record<string, string[]>;
  /** Whether ignored conflicts show too (#84). */
  'show-ignored-conflicts': boolean;
  /** How its mods show: rows, rows with the mods' pictures, or tiles. */
  view: ModListView;
  /** Each separator with its mods on a card. */
  'groups-on-cards': boolean;
  /** The titles over the columns. */
  'column-headers': boolean;
  /** The profiles that hide the mods that are off (#167), by tab id. */
  'hide-off': string[];
}

export interface CompareState {
  'one-list': boolean;
  unchanged: boolean;
}

/** What the Downloads view is sorted by (its "..." menu). */
export type DownloadsSort = 'name' | 'newest' | 'size';

/** How the groups of tabs were left (#165): `layout` is a Layout of their ids as JSON (grouplayout.ts), the one active last is
 *  the first of `open`. */
export interface TabGroupsState {
  layout: string;
  maximized: boolean;
  open: { id: number; tabs: string[]; shown: string; locked: boolean }[];
}

export interface UiState {
  'side-bar-width': number;
  'side-bar-visible': boolean;
  /** Whether the side bars show on a tab without a game (Home, Release Notes). */
  'without-game': { 'side-bar-open': boolean; 'secondary-side-bar-open': boolean };
  'side-bar-position': 'left' | 'right';
  /** The side bar's open container (src/lib/views.ts). */
  'side-bar-view': string;
  'panel-alignment': PanelAlignment;
  'panel-position': 'bottom' | 'top' | 'left' | 'right';
  'panel-width': number;
  'secondary-side-bar': {
    visible: boolean;
    width: number;
    /** While maximized: what showed before (given back on Restore). */
    maximized?: { 'side-bar': boolean; panel: boolean };
  };
  /** The view containers each part holds in order, and the views of those that moved (src/lib/views.ts). */
  views: {
    'side-bar': string[];
    panel: string[];
    'secondary-side-bar': string[];
    containers: Record<string, string[]>;
  };
  'title-bar': TitleBarShown;
  'activity-bar': { visible: boolean };
  /** The panel (Output): shown, its height, filling the editor area. */
  'panel-visible': boolean;
  'panel-height': number;
  'panel-maximized': boolean;
  'mod-list': ModListState;
  /** How two profiles are compared (#166): in one list, and with the mods that are the same. */
  compare: CompareState;
  /** The Nexus Mods tab's choices, by game id (#87). */
  'nexus-browse'?: Record<string, NexusBrowseState>;
  /** How many mods a page of it has, in every game's; 0: no limit. */
  'nexus-per-page'?: number;
  /** Side bar sections by title: open or folded. */
  sections: Record<string, boolean>;
  /** Side bar sections hidden (their context menu), by title. */
  'hidden-sections': string[];
  /** What the Downloads view is sorted by. */
  'downloads-sort'?: DownloadsSort;
  /** What was explained once, by name (`nexus-page`: how a free account's download comes back to Stroma;
   *  `launch`: a game ran with its mods, Get Started's last step; `conflict-order`: the lower mod in the list wins;
   *  `came-over`: what came along from another mod manager; `steam-<app id>`: Set Up in Steam was offered;
   *  `scripts-<app id>`: script mods of that game go together). */
  explained?: string[];
  /** The status bar: shown, and its items hidden by id (its context menu). */
  'status-bar': { visible: boolean; 'hidden-items': string[] };
  /** The open tabs' ids and the active one; missing: the default tabs. */
  tabs?: string[];
  'active-tab'?: string;
  /** The groups they are in, while there are several or the one is locked. */
  'tab-groups'?: TabGroupsState;
  /** The names of the open collections' tabs, by tab id. */
  'tab-names'?: Record<string, string>;
  /** Where the command palette was dragged (fractions of the window); missing: its default place. */
  palette?: { top: number; centre: number };
  /** Where the modal (Settings) was dragged and its size; missing: centred, at the default size. */
  modal?: ModalPlace;
  'find-history': string[];
  /** How far the window is zoomed (VS Code's window.zoomLevel: each level a fifth larger). */
  'zoom-level'?: number;
  /** The commands run from the palette, by id, most recent first. */
  'recent-commands'?: string[];
  /** The profiles opened, by tab id, most recent first. */
  recent: string[];
  /** The Home page's games as the user dragged them, by id. */
  'home-order': string[];
  /** The games whose mods were offered their Nexus pages' names, by id. */
  'page-names-offered'?: string[];
  /** The daily look for the mods' updates, by game id. */
  'mod-updates'?: Record<string, ModUpdatesChecked>;
  /** The version that ran last (a major or minor change opens its release notes). */
  'last-version'?: string;
  /** The newest ReShade version the user was told of. */
  'reshade-told'?: string;
  /** When the reminder to update an outdated version last showed (ms since 1970): once in 30 days at most. */
  'outdated-build-reminder-shown'?: number;
  /** What the user's own theme gives the notice beside a game (themes.ts noticeColors). */
  'notice-colors'?: Record<string, string>;
  /** The notifications: Do Not Disturb (only errors show as toasts). */
  notifications: { 'do-not-disturb': boolean };
}

/** The modal's place and size in pixels (ui_state.rs ModalPlace): each pair missing while at its default. */
export interface ModalPlace {
  left?: number;
  top?: number;
  width?: number;
  height?: number;
  /** Maximised (the place and size above are what it goes back to). */
  maximized?: boolean;
}

/** Where an update of Stroma stands, as VS Code's update states (platform/update/common/update.ts), shown by the title
 *  bar's update button: none, one to download, downloading (with its percentage), ready to restart, restarting. */
/** Where updates stand (the core's update.rs `UpdateState`, VS Code's update states that Stroma has). */
export type UpdateState =
  | { state: 'none' }
  | { state: 'checking' }
  | { state: 'available'; version?: string }
  | { state: 'downloading'; progress: number; version?: string }
  | { state: 'ready'; version?: string }
  | { state: 'restarting' };

/** An activity bar badge (VS Code's NumberBadge / ProgressBadge): what it shows and what it says to the hover. */
export interface ActivityBadge {
  kind: 'number' | 'progress';
  /** Of kind `number`; missing: 1. */
  number?: number;
  description: string;
}

/** A game's move to another drive that was cut short, as the start settled it (core: games::settle_moves). */
export type CutMove =
  | { stands: 'before'; name: string; from: string }
  | { stands: 'arrived'; name: string; to: string; was: string; now: string; left: string | null }
  | { stands: 'left'; name: string; at: string }
  | { stands: 'both'; name: string; from: string; to: string }
  | { stands: 'waits'; name: string; why: string };

export interface Notice {
  /** Stable id: the core's notices are remembered by it in Settings.toml when dismissed ("Don't Show Again"). */
  id: string;
  /** What happened, or what's wrong. */
  message: string;
  /** What to do (shown after the message). */
  suggestion: string;
  /** Missing means a warning, as the core's notices are. A warning without an action offers "Don't Show Again". */
  severity?: Severity;
  /** The interface's own notices: buttons that do what fixes it ("Open Settings (TOML)"), instead of "Don't Show
   *  Again"; the first is the primary one. */
  actions?: NoticeAction[];
  /** The mods it is about: expanded (a click, or its chevron), it lists them, each to its row in the mod list. */
  mods?: string[];
  /** A task running (VS Code's withProgress in a notification): how far, 0-1 (null while it doesn't say). Its toast
   *  stays until the task ends and has no close button; the actions stop it. */
  progress?: number | null;
  /** What it gathers (several downloads, #143): expanded, a row for each. */
  rows?: NoticeRow[];
  /** Expanded from the start. */
  open?: boolean;
}

export interface NoticeAction {
  label: string;
  run: () => void;
  /** The notification stays when it is clicked. */
  keeps?: boolean;
}

/** One of those a notification gathers. */
export interface NoticeRow {
  key: string;
  name: string;
  /** How far it is, or what came of it. */
  detail: string;
  state?: 'done' | 'failed';
  /** As the notification's own. */
  progress?: number | null;
  /** Its buttons, codicons with a label. */
  actions?: (NoticeAction & { icon: string })[];
}

// --- The interface's own

/** An editor tab. */
export interface Tab {
  id: string;
  label: string;
  /** A codicon name shown before the label. */
  icon?: string;
  /** Stroma's logo before the label instead (Home, as VS Code's Welcome page shows its product logo). */
  logo?: boolean;
  /** Dimmed after the label, as VS Code tells files of the same name apart (a profile tab's profile, #29). */
  description?: string;
  /** Its tooltip (VS Code's: the file's whole path); without one, its label and description. */
  title?: string;
  /** A preview (VS Code's italic tab): the next preview opened takes its place; a double-click or an edit keeps it. */
  preview?: boolean;
  /** A lock after the label, as on VS Code's read-only files: what it says. */
  locked?: string;
  /** It has changes that aren't saved (VS Code's dirty editor): a dot where its close button is. */
  dirty?: boolean;
}

/** A game update Steam made since Stroma last saw the game (core: games::update::Update). */
export interface GameUpdate {
  from: string;
  to: string;
  /** How many of the game's files it changed or removed. */
  files: number;
  /** The mods that replace files it changed or removed. */
  mods: { name: string; changed: string[]; gone: string[] }[];
}

/** One step of the path above the editor; the last one is what the editor shows. */
export interface Crumb {
  label: string;
  /** A codicon name shown before the label. */
  icon?: string;
  /** What its picker shows (Breadcrumbs' `picker` draws it); none: the item opens nothing. */
  picker?: string;
  /** What a click does instead (the guide's: that page). */
  run?: () => void;
}

/** A choice in the quick pick. */
export interface PickItem {
  id: string;
  label: string;
  /** Dimmer text after the label. */
  description?: string;
  /** Words it is found by too, after those whose label matches ({@link bestFirst}). */
  also?: string;
  /** A shortcut ("Ctrl+Shift+P"), shown at the row's right end as keycaps. */
  keybinding?: string;
  /** Shown but not choosable. */
  disabled?: boolean;
  /** Starts a group: a line above the row and this label at its right end ('': the line alone; quickInputList.ts
   *  separators; only while nothing is typed). */
  separator?: string;
  /** A codicon before the label (VS Code's `$(icon) label`). */
  icon?: string;
  /** A tick after the label: the option in force (Customize Layout's `$(check)`). */
  checked?: boolean;
  /** For screen readers, when the label alone doesn't say it (VS Code's ariaLabel: "Panel (Select to Hide)"). */
  ariaLabel?: string;
  /** A button at the row's right end, shown on the active or hovered row (VS Code's item buttons). */
  button?: { icon: string; tooltip: string };
}

/** What the quick input is asked for: a pick from a list (`items`) or a typed value (without them). */
export interface QuickRequest {
  /** A title bar above the box (VS Code shows one for input boxes with a title). */
  title?: string;
  /** Buttons at the title bar's right end (VS Code's quickPick.buttons). */
  buttons?: { icon: string; tooltip: string; run: () => void }[];
  /** No field: the list alone, which takes the focus (VS Code's hideInput). */
  hideInput?: boolean;
  /** A pick doesn't close it (VS Code's createQuickPick, whose owner hides it: Customize Layout). */
  keepOpen?: boolean;
  /** An item's button was pressed. */
  onbutton?: (item: PickItem) => void;
  placeholder: string;
  /** A list to pick from; without one the box takes a typed value. */
  items?: PickItem[];
  /** The rows for what is typed, best first: the request finds them itself (VS Code's quick access providers), and they
   *  aren't matched again. In place of `items`. */
  find?: (typed: string) => PickItem[];
  /** The text the box starts with (selected). */
  value?: string;
  /** What the typed text starts with in this mode (VS Code's quick access providers: ">" for commands): not matched. */
  prefix?: string;
  /** The text changed: another mode may take over, with the text and the caret as they are. */
  ontype?: (value: string) => void;
  /** The one row while nothing matches ("No matching commands"); a function where that changes while it is open. */
  noMatches?: string | (() => string);
  /** More rows are on their way: the line under the box moves (VS Code's quickPick.busy). */
  busy?: () => boolean;
  /** Opened by a key held with Ctrl (Ctrl+Tab): letting go of Ctrl picks the active row (quickNavigate). */
  whileCtrl?: boolean;
  /** For a typed value: what to type, shown under the field (VS Code's prompt). */
  prompt?: string;
  /** For a typed value: shown as dots (VS Code's `password`: tokens, keys). */
  password?: boolean;
  /** Stays open when the focus goes elsewhere (VS Code's `ignoreFocusOut`: a value copied from the browser); the
   *  workbench under it takes clicks meanwhile. */
  ignoreFocusOut?: boolean;
  /** For a typed value: a message when it can't be used, else null. */
  validate?: (value: string) => string | null;
  /** The item that is active when the list opens (its id); default the first. */
  active?: string;
  /** Typing matches the items' descriptions too (VS Code's quickPick.matchOnDescription). */
  matchOnDescription?: boolean;
  /** An item was picked. */
  onpick?: (item: PickItem) => void;
  /** The active item changed (the arrows, typing): VS Code's onDidChangeActive, for a live preview. */
  onactive?: (item: PickItem) => void;
  /** It closed without a pick or a value (Escape, a click outside): undo a preview. */
  oncancel?: () => void;
  /** A value was entered (trimmed). */
  onsubmit?: (value: string) => void;
}

/** One entry of a menu: an action, or a separator line. */
/** A game's tool (#65; core: library/tools.rs `Tool`): its program written as the tools file keeps it
 *  (`%GAME%\\...`, a path in the game's library folder, or in full). */
/** Where a tool mod's files go (Mod.toml's `tool`). */
export type ToolFiles = 'game' | 'own';

export interface Tool {
  name: string;
  exe: string;
  arguments: string;
  startIn: string;
  /** It runs through Stroma's file system, seeing the game's folder with the mods. */
  seesMods: boolean;
  /** The mod that what it writes goes into, seeing the mods (#56); none: Game Output. */
  output?: string;
}

/** A program picked to be a tool; `known`: its name and arguments are (core: commands/tools.rs). */
export interface PickedTool {
  tool: Tool;
  known: boolean;
}

/** The Tools view's list (core: commands/tools.rs `ToolsView`): the game's own program first, then its tools. */
export interface ToolsList {
  gameExe: string | null;
  tools: Tool[];
  /** The names of those whose program isn't there. */
  missing: string[];
  /** The names of those with a finished mod in their own folder, which isn't among the mods yet. */
  made: string[];
  /** The mod each tool's finished mod becomes, by the tool's name. */
  madeInto: Record<string, string>;
}

export type MenuEntry =
  | {
      label: string;
      /** The shortcut shown on the right. */
      keybinding?: string;
      disabled?: boolean;
      /** A tick in the check column (VS Code's toggles); undefined for items that aren't toggles. */
      checked?: boolean;
      run: () => void;
      /** Its own menu, opening beside it (VS Code's SubmenuAction: the arrow on the right; `run` isn't called). */
      submenu?: MenuEntry[];
    }
  | 'separator';

/** A menu of the menu bar. */
export interface MenuBarMenu {
  label: string;
  /** The index of its access letter in the label (underlined with Alt; Alt+letter opens it); default 0. */
  mnemonic?: number;
  entries: MenuEntry[];
}

/** The colour themes (Settings.toml `color-theme`). */
export type ColorTheme = 'dark-plus' | 'light-plus' | 'dark-hc' | 'light-hc';

/** Stroma's settings, keyed as in Settings.toml (the core's `Settings`). */
export interface SettingValues {
  'color-theme': ColorTheme;
  /** The user's own theme over it, by its file; '': none. */
  'own-theme': string;
  'startup-editor': 'home' | 'none';
  'home-view': 'banners' | 'covers' | 'list';
  'home-order': 'recent' | 'alphabetical' | 'custom';
  'update-mode': 'none' | 'manual' | 'start' | 'default';
  'update-show-release-notes': boolean;
  'update-show-outdated-build-reminder': boolean;
  'update-title-bar': boolean;
  'dismissed-notices': string[];
  'notifications-position': 'bottom-right' | 'bottom-left' | 'top-right';
  'auto-save-mod-lists': boolean;
  'enable-new-mods': boolean;
  'check-mod-updates': boolean;
  'confirm-permanent-delete': boolean;
  'lock-while-running': boolean;
  'game-notice': boolean;
  'status-bar-game-color': boolean;
  'log-level': 'trace' | 'debug' | 'info' | 'warning' | 'error' | 'off';
  /** Kept in Windows, not in Settings.toml (the core's shell.rs): Nexus Mods' links open with Stroma. */
  'windows-nexus-links': boolean;
  /** Kept in Windows: "Install with Stroma" on archives' right-click menu. */
  'windows-archive-menu': boolean;
}

/** The Nexus Mods API's limits as its last answer gave them (the core's `nexus::client::Limits`); null: unknown. */
export interface NexusLimits {
  hourlyRemaining: number | null;
  hourlyLimit: number | null;
  hourlyReset: string | null;
  dailyRemaining: number | null;
  dailyLimit: number | null;
  dailyReset: string | null;
}

/** Who opens Nexus Mods' links now (the core's `shell::Links`): the other program's file name when not Stroma. */
export interface NexusLinks {
  ours: boolean;
  other: string | null;
}

/** One setting as the Settings page shows it (the core's `SettingInfo`, from its one list of settings). */
export interface SettingInfo {
  key: keyof SettingValues;
  /** Its group; shown before the title, as VS Code does ("Look: Color Theme"). */
  category: string;
  title: string;
  description: string;
  /** More words a search finds it by, never shown: what people call it elsewhere. */
  words: string;
  kind:
    | { type: 'choice'; choices: SettingChoice[] }
    | { type: 'bool' }
    | { type: 'own-theme' }
    | { type: 'notices'; notices: { id: string; title: string }[] };
}

/** A value of a choice setting: as written in Settings.toml, its name, what it does ("" for nothing to add). */
export interface SettingChoice {
  value: string;
  label: string;
  description: string;
}

/** What the core's `settings` answers: the values, their defaults and the list describing them. */
export interface SettingsView {
  values: SettingValues;
  /** The settings Settings.toml sets: the modified ones. */
  set: (keyof SettingValues)[];
  defaults: SettingValues;
  list: SettingInfo[];
}

/** A layout toggle of the title bar (VS Code's MenuId.LayoutControlMenu: Toggle Primary Side Bar, Panel, Secondary
 *  Side Bar), its icon switching with what it shows. */
export interface LayoutToggle {
  label: string;
  /** The codicon while the part shows; `-off` is added while it doesn't. */
  icon: string;
  /** Whether its part shows; undefined for a plain button (Customize Layout...). */
  on?: boolean;
  /** Its shortcut in force, for the hover. */
  key?: string;
  run: () => void;
}

/** The Nexus Mods account as the core's `nexus_account` gives it (nexus/mod.rs `AccountView`). */
export interface AccountView {
  /** Whether this build can use Nexus's sign-in (it has Stroma's client id). */
  available: boolean;
  /** `id`: its number on Nexus Mods, which a sign-in kept by an old version doesn't have. */
  account: { id: string | null; name: string; avatar: string | null; premium: boolean } | null;
  /** A sign-in is waiting for the browser. */
  signingIn: boolean;
  /** Signed in with a personal API key (the fallback until Nexus registers Stroma). */
  apiKey: boolean;
  /** Nexus refused the kept sign-in: the Accounts item asks to sign in again. */
  refused: boolean;
}

/** An archive in the game's downloads folder (`library/downloads.rs`). */
export interface DownloadArchive {
  file: string;
  /** The file's own name, without what Nexus adds to a download's name. */
  title: string;
  size: number;
  /** When it was downloaded, in seconds since 1970. */
  modified: number;
  fileId: number | null;
  /** A label: never compared. */
  version: string | null;
  /** The installed mods that came from this very archive. */
  installed: string[];
}

/** An installed mod that came from a download. */
export interface DownloadInstalled {
  name: string;
  version: string | null;
  fileId: number | null;
}

/** A download: the archives of one Nexus Mods page, or one archive Nexus doesn't name. */
/** A download an earlier run of Stroma left unfinished (core: commands::LeftDownload). */
export interface LeftDownload {
  game: string;
  /** The game's name on Nexus Mods. */
  domain: string;
  modId: number;
  fileId: number;
  name: string | null;
  have: number;
  size: number | null;
}

export interface Download {
  key: string;
  modId: number | null;
  /** Its name until Nexus gives the page's. */
  name: string;
  /** Newest first. */
  archives: DownloadArchive[];
  installed: DownloadInstalled[];
}

/** A mod the Nexus account tracks (core: commands::TrackedMod, #47), and the installed mods from its page. */
export interface TrackedMod {
  modId: number;
  installed: string[];
}

/** The Downloads view's contents. */
export interface DownloadsView {
  folder: string;
  /** The user chose the folder (else the game's own Downloads). */
  chosen: boolean;
  downloads: Download[];
}

/** What a Nexus Mods page says of itself (`nexus/pages.rs`). */
export interface NexusPage {
  modId: number;
  name: string;
  summary: string | null;
  author: string | null;
  endorsements: number | null;
  version: string | null;
  pictureUrl: string | null;
  thumbnailUrl: string | null;
  status: string | null;
  adult: boolean;
}

/** One file of a Nexus Mods page (`nexus/files.rs`). */
export interface ModFile {
  fileId: number;
  name: string;
  /** A label: never compared. */
  version: string | null;
  /** MAIN, OPTIONAL, UPDATE, MISCELLANEOUS, OLD_VERSION, ARCHIVED... */
  category: string;
  /** Uploaded, in seconds since 1970. */
  date: number;
  groupId: number | null;
  /** The author's changelog for it, a line each. */
  changelogText: string[];
  /** What its author wrote about it. */
  description?: string | null;
  /** How large it is, in KB. */
  size?: number | null;
}

/** What Stroma does with a mod's updates (Mod.toml `updates`): Auto Update, Ignore Updates. */
export type ModUpdates = 'auto' | 'ignore';

/** When a game's mods were last looked up by themselves (#81), and the update files the user knows of. */
export interface ModUpdatesChecked {
  checked: number;
  told: number[];
}

/** A file of a mod's page that the user said isn't its update (core: mod_info.rs `DifferentFile`). */
export interface DifferentFile {
  file: number;
  group?: number;
  /** Only a later file is asked about again. */
  date: number;
  /** Its page still offers the installed one. */
  'installed-offered': boolean;
}

/** An installed file's update, by Nexus's files (never by version strings): one for each installed file of a page. */
export interface DownloadUpdate {
  key: string;
  /** The installed mod it was checked for, and what it does with its updates (null: shows them). */
  modName: string;
  updates: ModUpdates | null;
  /** Null: which file of the page it is isn't known. */
  installedFile: number | null;
  /** `unknown`: it can't be checked. `byHand`: Auto Update leaves it, as the user said earlier that it is a different file,
   *  the mod was merged from several files, or only its version says which file it is. `possible`: only they can tell. */
  update:
    | { kind: 'available'; fileId: number; byHand: boolean }
    | { kind: 'possible'; fileId: number }
    | { kind: 'current' | 'retired' | 'unknown' };
  /** The update's file, or the one that could be it, when there is one. */
  file: ModFile | null;
  /** What the page says of the installed file. */
  mine: ModFile | null;
  /** The user answered about its files (Ask Again takes that back). */
  answered: boolean;
}

/** A mod page as a card of the Nexus Mods tab (#87; core: nexus::browse::Card), with what the account did with it. */
export interface NexusCard {
  modId: number;
  name: string;
  summary: string | null;
  author: string | null;
  version: string | null;
  endorsements: number;
  downloads: number;
  thumbnailUrl: string | null;
  /** ISO 8601, UTC (they sort as text). */
  createdAt: string | null;
  updatedAt: string | null;
  /** When the account last downloaded one of its files; null: never. */
  downloaded: string | null;
  tracked: boolean;
  endorsed: boolean;
  adult: boolean;
}

/** Which of a game's mods Nexus Mods is asked for (core: nexus::browse::Query). */
export interface NexusQuery {
  /** Words the name or the author has. */
  search?: string;
  /** Only these mods; none: all. */
  only?: number[] | null;
  /** Not these. */
  without?: number[];
  /** No adult mods, but for `adultToo`. */
  hideAdult?: boolean;
  adultToo?: number[];
  sort: Exclude<BrowseSort, 'downloaded'>;
  /** The first one asked for, counted from 0: `NEXUS_PAGE` come at most (lib/pages.ts). */
  offset: number;
}

/** What it answered: the mods, and how many there are in all. */
export interface NexusCards {
  cards: NexusCard[];
  total: number;
}

/** An account's download history of a game, as Stroma keeps it (#108; core: commands::HistoryView). */
export interface DownloadHistory {
  /** The account's number. */
  account: string;
  cards: NexusCard[];
  /** When the downloads from before were looked up (seconds since 1970); null: not yet. */
  read: number | null;
  /** Looking them up was stopped: how far it was, of how many mods. */
  stopped: [number, number] | null;
  /** It is under way: the same. */
  reading: [number, number] | null;
}

/** Something new in a history (the core's `nexus-history` event): a step of the read, or a download. */
export interface HistoryStep {
  account: string;
  domain: string;
  cards: NexusCard[];
  /** null: no step of the read. */
  reading: [number, number] | null;
  ended: boolean;
  failed: string | null;
}

/** What the Nexus Mods tab shows: one source at a time. */
export type BrowseShow = 'all' | 'updates' | 'tracked' | 'endorsed' | 'history';
/** Its filters (Installed and Not Installed rule each other out). */
export type BrowseOnly = 'notInstalled' | 'installed' | 'hasUpdate' | 'required';
export type BrowseSort = 'endorsements' | 'downloads' | 'updated' | 'created' | 'downloaded' | 'name';

/** A game's Nexus Mods tab as the user left it (core: user_data::ui_state::NexusBrowseState). */
export interface NexusBrowseState {
  show: string;
  only: string[];
  sort: string;
  hidden: number[];
  places?: Partial<Record<BrowseShow, number>>;
}

/** What a row of an ExtensionList shows (the Downloads view's sections, the Collections view). */
export interface ExtensionLook {
  /** The Nexus account tracks it. */
  tracked?: boolean;
  name: string;
  version?: string;
  summary?: string;
  /** The footer's text: the author, and what else is worth a word. */
  publisher?: string;
  picture?: string | null;
  /** The codicon shown without a picture (default: package). */
  icon?: string;
}

/** A Nexus Mods collection as the Collections view lists it (core: nexus::collections::Card, #64). */
export interface CollectionCard {
  slug: string;
  name: string;
  summary: string;
  author: string;
  endorsements: number;
  downloads: number;
  picture: string | null;
  /** Its latest published revision: its number, how many mods, their size in bytes, adult content. */
  revision: number;
  mods: number;
  size: number;
  adult: boolean;
}

/** A page of a game's collections (core: nexus::collections::Found). */
export interface CollectionsFound {
  /** Where the next page starts; null: this was the last. */
  next: number | null;
  cards: CollectionCard[];
}

/** What the Nexus Mods account shows of adult content (core: nexus::adult). */
export interface AdultContent {
  shown: boolean;
  /** Its pictures don't show. */
  blurred: boolean;
}

/** One mod of a collection's revision (core: nexus::collections::Member). */
export interface CollectionMember {
  modId: number;
  name: string;
  author: string;
  summary: string;
  picture: string | null;
  fileId: number;
  fileName: string;
  version: string;
  size: number;
  optional: boolean;
  /** `exact` (only this file) or `latest` (the newest), as the curator chose. */
  updatePolicy: string;
}

/** A collection opened (core: nexus::collections::Collection). */
export interface CollectionDetails extends CollectionCard {
  /** Markdown, as Nexus takes it. */
  description: string;
  installation: string | null;
  members: CollectionMember[];
}

/** Where a collection's mod stands for the game (#64): installed (the mod's name in the list), another file of its
 *  page installed, its archive downloaded, or neither. */
export type CollectionMemberState =
  | { kind: 'installed'; name: string; version: string | null }
  | { kind: 'other'; name: string }
  | { kind: 'downloaded'; file: string }
  | { kind: 'missing' };

/** A collection a profile was installed from (core: commands::collections::InstalledCollection, #64). */
export interface InstalledCollection {
  profile: string;
  slug: string;
  name: string;
  /** The revision all of whose mods are in; null while the first one is still being installed. */
  revision: number | null;
  /** The revision being installed: how many mods it brings, and the file ids of those still to come;
   *  `lock`: the profile was made for it, and its list is locked then. */
  installing: { revision: number; mods: number; waiting: number[]; lock?: boolean } | null;
  /** The profile is a copy of this one, and only based on the collection: no updates. */
  copyOf?: string | null;
  /** Its latest revision; null when Nexus couldn't say. */
  latest: number | null;
}

/** What a collection's revision asks beyond its list (core: nexus::collections::Plan, #64). */
export interface CollectionPlan {
  /** Each mod file's installer answers, by file id. */
  answers: Record<number, FomodAnswer[]>;
  /** File ids in pairs: the first loads before the second, which wins. */
  before: [number, number][];
  /** The curator advises a profile of its own. */
  newProfile: boolean;
}

/** A game's Launch Options in Steam as they are, and as Stroma would leave them (core: steam_options.rs `Preview`). */
export interface LaunchOptions {
  now: string;
  then: string;
}
