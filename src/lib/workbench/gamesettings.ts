/*
 * What Settings shows besides Settings.toml (#131): the open game's tab, with what is set for the game and its open
 * profile, and what is set somewhere else in Stroma, which only a search finds. Each row does what the command or menu
 * of its thing does.
 */
import { OUTSIDE } from '#lib/home.ts';
import type { PlacedSetting } from '#lib/settings.ts';
import type { Game, Profile } from '#lib/types.ts';
import { toggleOwn, type OwnHost } from './own';

/** What the game's tab needs of the workbench. */
export interface GameSettingsHost {
  game: Game;
  profile: Profile;
  /** The game runs: what it uses stays as it is. */
  running: boolean;
  own: OwnHost;
  /** Its downloads folder (null: not read yet), and whether the user chose it. */
  downloads: { folder: string; chosen: boolean } | null;
  chooseDownloads(reset: boolean): void;
  toggleOutside(): void;
  makeMain(): void;
  /** The colour of its artwork as the status bar has it; null: none. */
  artwork: string | null;
  /** The status bar takes a game's colour at all (the setting for all games). */
  colored: boolean;
  turnOnColors(): void;
  setColor(color: string | null): void;
  /** Shows a colour in the status bar while it is being picked; null: no longer. */
  tryColor(color: string | null): void;
}

/** The game's own settings: the ones its plugin has no use for are left out. */
export function gameSettings(host: GameSettingsHost): PlacedSetting[] {
  const { game, profile, own } = host;
  const outside = game.outside === 'on';
  const busy = host.running ? `${game.name} is running. This can be changed when it is closed.` : undefined;
  const ofProfile = `Profile ${profile.name}`;
  const rows: PlacedSetting[] = [
    {
      key: 'game-color',
      category: 'Look',
      title: 'Color in the Status Bar',
      description: `The bar at the bottom while a tab of ${game.name} is open. It comes from the game's artwork, or is one you choose.`,
      words: 'status bar color colour custom own tint accent artwork theme',
      kind: {
        type: 'color',
        color: game.color,
        artwork: host.artwork,
        set: host.setColor,
        attempt: host.tryColor,
      },
      hint: host.colored
        ? undefined
        : {
            text: "It doesn't show now: The Game's Color in the Status Bar is off for all games.",
            label: 'Turn On',
            run: host.turnOnColors,
          },
      reset: game.color ? () => host.setColor(null) : undefined,
    },
  ];
  if (game.outside !== 'unsupported')
    rows.push({
      key: 'game-outside',
      category: 'Playing',
      title: OUTSIDE,
      description: `${game.name} has its mods also when Steam, a shortcut or its own program starts it. When off, only Stroma loads them.`,
      words: 'steam shortcut vanilla without',
      kind: { type: 'switch', on: outside, toggle: host.toggleOutside },
      disabled: busy,
      reset: outside ? host.toggleOutside : undefined,
    });
  rows.push({
    key: 'game-downloads',
    category: 'Downloads',
    title: 'Downloads Folder',
    description: `Where ${game.name}'s downloaded files are kept on this PC.`,
    words: 'location path directory drive disk move archive',
    kind: {
      type: 'action',
      now: host.downloads?.folder,
      label: 'Change Downloads Folder...',
      run: () => host.chooseDownloads(false),
    },
    reset: host.downloads?.chosen ? () => host.chooseDownloads(true) : undefined,
  });
  const owns = {
    saves: {
      title: 'Own Saves',
      description:
        'This profile keeps saves of its own. When off, it plays the ones it shares with the other profiles.',
      words: 'separate savegame character specific',
    },
    settings: {
      title: 'Own Game Settings',
      description:
        "This profile keeps the game's settings files for itself. When off, it shares them with the other profiles.",
      words: 'separate ini options graphics specific',
    },
    output: {
      title: 'Own Game Output',
      description:
        "What the game, its mods and tools write while this profile plays stays with it: mods' settings, caches, logs. When off, it shares them with the other profiles.",
      words: 'separate overwrite generated files cache logs specific',
    },
  };
  for (const { kind, on } of profile.own) {
    const toggle = () => toggleOwn(own, profile, kind);
    rows.push({
      key: `profile-${kind}`,
      category: ofProfile,
      ...owns[kind],
      kind: { type: 'switch', on, toggle },
      disabled: busy,
      reset: on ? toggle : undefined,
    });
  }
  rows.push({
    key: 'profile-main',
    category: ofProfile,
    title: 'Main Profile',
    description: "The profile that Home's Launch and a start outside Stroma play. Each game has one.",
    words: 'default favorite active',
    kind: { type: 'switch', on: profile.main, toggle: host.makeMain },
    disabled: profile.main ? 'To change it, make another profile the main one.' : undefined,
  });
  return rows;
}

/** Where the rows of {@link elsewhere} lead; none (undefined): not there now, and its row isn't either. */
export interface Ways {
  /** Opens a game: while none is open, for its tab in Settings. */
  openGame?: () => void;
  modList?: () => void;
  columns?: () => void;
  output?: () => void;
  withoutMods?: () => void;
  storage: () => void;
  /** The account's content settings on nexusmods.com. */
  adult: () => void;
}

/** What is set somewhere else, for the search: what it is, and the way there. */
export function elsewhere(ways: Ways): PlacedSetting[] {
  const row = (
    key: string,
    title: string,
    description: string,
    words: string,
    label: string,
    run: (() => void) | undefined,
  ): PlacedSetting[] =>
    run ? [{ key, category: 'Elsewhere', title, description, words, kind: { type: 'action', label, run } }] : [];
  return [
    ...row(
      'elsewhere-game',
      'Settings of One Game',
      'Its color, its downloads folder, whether a start outside Stroma loads its mods, and own saves, settings and Game Output of a profile. Open the game: Settings then has a tab with its name.',
      'steam vanilla location custom colour separate savegame main default',
      'Open a Game...',
      ways.openGame,
    ),
    ...row(
      'elsewhere-mod-updates',
      'Updates of One Mod',
      'Whether a mod updates by itself, or its updates are ignored: right-click the mod.',
      'auto automatic ignore pin version nexus',
      'Open the Mod List',
      ways.modList,
    ),
    ...row(
      'elsewhere-columns',
      'Columns of the Mod List',
      'Which columns show: right-click a heading.',
      'version priority category size notes flags sort',
      'Choose Columns...',
      ways.columns,
    ),
    ...row(
      'elsewhere-output',
      'Game Output',
      'What games and tools write while they run goes there, never into the game or a mod.',
      'overwrite generated files',
      'Show Game Output',
      ways.output,
    ),
    ...row(
      'elsewhere-storage',
      'Libraries and Backups',
      'Where your mods are, how much room they take, and backups of them.',
      'storage folder location move drive disk space restore',
      'Open Storage',
      ways.storage,
    ),
    ...row(
      'elsewhere-without-mods',
      'Play Without Mods',
      "One start of the game as it came, without any mod. It is in the Run menu and the game's right-click menu too.",
      'vanilla unmodded disable all',
      'Play Without Mods',
      ways.withoutMods,
    ),
    ...row(
      'elsewhere-adult',
      'Adult Content',
      'Shows as it is set in your account on nexusmods.com, under Content Blocking.',
      'nsfw filter hidden blocked blur',
      'Open My Account Page',
      ways.adult,
    ),
  ];
}
