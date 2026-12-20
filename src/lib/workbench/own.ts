/*
 * A profile's own saves and settings (#74; core: profile_folders.rs): the entries every menu of a profile has (its
 * row's right-click, the Profiles view's "..."), and the questions they ask: how its own start (empty, a copy of the
 * shared ones, the ones it kept), what happens to them when it shares the game's again (kept aside, or moved into the
 * shared ones), and a confirm before Copy Saves To replaces saves.
 */
import type { MenuEntry, OwnKind, Profile, QuickRequest } from '#lib/types.ts';

/** What the entries need of the workbench. */
export interface OwnHost {
  /** The shown game's profiles. */
  readonly profiles: Profile[];
  /** The shown game runs: nothing changes meanwhile. */
  readonly running: boolean;
  ask(request: QuickRequest): void;
  /** Windows' dialog; whether the user went on. */
  confirm(message: string, detail: string, button: string): Promise<boolean>;
  /** A change to the shown game, answered with its view (Workbench's `edit`). */
  edit(command: string, args: Record<string, unknown>): Promise<void>;
  /** Shows a folder in Explorer. */
  reveal(name: string, kind: OwnKind): void;
}

const WORDS: Record<OwnKind, { title: string; word: string }> = {
  saves: { title: 'Saves', word: 'saves' },
  settings: { title: 'Settings', word: 'settings' },
};

/** The profile's own-folder entries, for the kinds its game names; none for a game that names none. */
export function ownEntries(host: OwnHost, profile: Profile): MenuEntry[] {
  if (!profile.own.length) return [];
  const toggles: MenuEntry[] = profile.own.map((own) => ({
    label: `Own ${WORDS[own.kind].title}`,
    checked: own.on,
    disabled: host.running,
    run: () => (own.on ? turnOff : turnOn)(host, profile.name, own.kind, own.kept),
  }));
  const opens: MenuEntry[] = profile.own.map((own) => ({
    label: `Open ${WORDS[own.kind].title} Folder`,
    run: () => host.reveal(profile.name, own.kind),
  }));
  const saves = profile.own.find((o) => o.kind === 'saves');
  // (shared saves to a profile sharing them too would copy them onto themselves)
  const ownSaves = (p: Profile) => !!p.own.find((o) => o.kind === 'saves')?.on;
  const targets = host.profiles.filter((p) => p.name !== profile.name && (ownSaves(profile) || ownSaves(p)));
  const copy: MenuEntry[] = saves
    ? [
        {
          label: 'Copy Saves To',
          // (nowhere to copy to: the only profile, sharing the game's saves)
          disabled: host.running || (!targets.length && !saves.on),
          run: () => {},
          submenu: [
            ...targets.map((p) => ({ label: p.name, run: () => void copySaves(host, profile.name, p.name) })),
            ...(saves.on
              ? [
                  ...(targets.length ? ['separator' as const] : []),
                  { label: 'Shared Saves', run: () => void copySaves(host, profile.name, null) },
                ]
              : []),
          ],
        },
      ]
    : [];
  return [...toggles, 'separator', ...opens, ...copy];
}

/** Own Saves / Own Settings turned on: how they start (the kept ones offered when there are some). */
function turnOn(host: OwnHost, name: string, kind: OwnKind, kept: boolean) {
  const { title, word } = WORDS[kind];
  host.ask({
    placeholder: `How should ${name}'s own ${word} start?`,
    items: [
      kind === 'saves'
        ? { id: 'empty', label: 'Start Empty', description: 'no saves: a new game' }
        : { id: 'empty', label: "Start with the Game's Defaults", description: 'the game writes them anew' },
      { id: 'copy', label: `Copy the Current ${title}`, description: `the shared ${word}, as they are now` },
      ...(kept ? [{ id: 'kept', label: `Use the Kept ${title}`, description: `the ${word} it had before` }] : []),
    ],
    onpick: (item) => void host.edit('set_own_folders', { name, kind, on: true, start: item.id }),
  });
}

/** Own Saves / Own Settings turned off: kept aside, or moved into the shared ones. */
function turnOff(host: OwnHost, name: string, kind: OwnKind) {
  const { title, word } = WORDS[kind];
  host.ask({
    placeholder: `${name} shares the game's ${word} again: what happens to its own?`,
    items: [
      { id: 'keep', label: 'Keep Them Aside', description: `to use when Own ${title} is turned on again` },
      { id: 'merge', label: `Move Them into the Shared ${title}`, description: 'the same names there are replaced' },
    ],
    onpick: (item) => void host.edit('set_own_folders', { name, kind, on: false, merge: item.id === 'merge' }),
  });
}

/** Copy Saves To another profile (`to`), or into the shared saves (null), once confirmed. */
async function copySaves(host: OwnHost, from: string, to: string | null) {
  const where = to === null ? 'the shared saves' : `${to}'s saves`;
  if (
    !(await host.confirm(`Copy ${from}'s saves to ${where}?`, 'Saves with the same names there are replaced.', '&Copy'))
  )
    return;
  await host.edit('copy_saves', { from, to });
}

/** The profile's own kinds that are on, as a picker names them ("own saves · own settings"). */
export function ownText(profile: Profile): string {
  return profile.own
    .filter((o) => o.on)
    .map((o) => `own ${WORDS[o.kind].word}`)
    .join(' · ');
}
