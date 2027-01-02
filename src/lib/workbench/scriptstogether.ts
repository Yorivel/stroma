/*
 * Script mods that go together (#169): the players of some games (The Witcher 2 and 3) know that two mods with the same script
 * need a merged version, which Stroma makes needless. It says so once per game, when they would go looking for one: the
 * first time two of their mods change a script. The walkthrough behind it is ScriptsTogether.svelte.
 */
import type { Game, ModConflicts, NoticeAction, ScriptOfSeveral } from '#lib/types.ts';

/** What `explained` remembers it by, for this game. */
export const scriptsOnce = (game: Pick<Game, 'appId'>) => `scripts-${game.appId}`;

/** What is said of them. */
export function togetherInWords({ mods }: ScriptOfSeveral): string {
  const names = mods.slice(0, 2).map((name) => `'${name}'`);
  const more = mods.length - names.length;
  const who = more ? `${names.join(', ')} and ${more} more` : names.join(' and ');
  return `${who} change the same script. Stroma combines their changes when the game starts, so you don't need a merged version.`;
}

/** The first of the script's mods that contradicts another one, if any does: where Show Conflicts leads. */
export const contradicted = ({ mods }: ScriptOfSeveral, conflicts: ModConflicts[]): string | undefined =>
  mods.find((name) => conflicts.some((m) => m.name === name && m.loses.length)) ??
  mods.find((name) => conflicts.some((m) => m.name === name));

/** The buttons of the notification. */
export function togetherActions(explain: () => void, showConflicts?: () => void): NoticeAction[] {
  return [
    { label: 'Show How It Works', run: explain },
    ...(showConflicts ? [{ label: 'Show Conflicts', run: showConflicts }] : []),
  ];
}
