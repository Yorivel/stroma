/*
 * What the game-file check's card says about Clean Up before it runs (GameCheck.svelte, #161): that the setup in the
 * game's folder may not come back as it was, and what Steam does about the game's own files.
 */
import { plural } from './format.ts';
import type { CleanUpKind, VanillaReport } from './types.ts';

const filesTitled = (n: number) => (n === 1 ? '1 File' : `${n} Files`);

/** What the button says once it was pressed: what the second press does to the `picked` files. */
export function sureLabel(report: VanillaReport, picked: string[], how: CleanUpKind): string {
  if (!picked.length) return `Restore ${filesTitled(report.missing.length)}?`;
  return how === 'delete' ? `Delete ${filesTitled(picked.length)} for Good?` : `Move ${filesTitled(picked.length)}?`;
}

/** What to know first: `lead` in short, `text` in full. Null: nothing would leave the folder. */
export function beforeCleanUp(
  report: VanillaReport,
  picked: string[],
  how: CleanUpKind,
): { lead: string; text: string } | null {
  const ticked = new Set(picked);
  const changed = report.changed.filter((path) => ticked.has(path)).length;
  const stays = report.changed.length - changed;
  // (Steam's repair would replace a changed file that stays, so it isn't started then: launch.rs, `clean_up`)
  const steam =
    stays && (changed || report.missing.length)
      ? `Steam doesn't restore the game's own files while ${plural(stays, 'changed one')} ${stays === 1 ? 'stays' : 'stay'}, as it would replace ${stays === 1 ? 'that' : 'those'} too.`
      : '';
  if (!picked.length) return steam ? { lead: 'Nothing is restored yet.', text: steam } : null;
  const said =
    how === 'delete'
      ? [
          'Stroma keeps no copy, so nothing brings these files back.',
          changed && 'That includes changes you made to game files yourself.',
        ]
      : [
          "The ticked files leave the game's folder, and Stroma keeps a copy.",
          'You can put them back, but once the game is updated, old mods and changed game files may no longer fit.',
          changed && 'Changes you made to game files yourself are only in that copy.',
        ];
  if (changed && !stays) said.push('Steam restores its own version of the changed files.');
  return {
    lead: how === 'delete' ? 'Your current setup will be gone.' : 'Your current setup may not work the same again.',
    text: [...said, steam].filter(Boolean).join(' '),
  };
}
