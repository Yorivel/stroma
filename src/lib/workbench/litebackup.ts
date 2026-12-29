/*
 * What is said of a Lite backup before it is made (#133; core: backup/lite.rs): what it saves, what restoring it will
 * need, and which mods go in whole all the same, and why.
 */
import { bytes, plural } from '#lib/format.ts';
import type { LiteCheck } from '#lib/types.ts';

export const LITE = '&Lite Backup...';
const FULL = '&Full Backup...';

/** How many mods are named for each reason. */
const NAMED = 5;

const WHY: [LiteCheck['whole'][number][2], string][] = [
  ['no-archive', 'Their download is not on this PC'],
  ['not-offered', 'Not on Nexus Mods, or not any more'],
  ['other', 'Their files are not those of their download'],
  ['unreadable', "Their download couldn't be read"],
];

export function liteQuestion(what: string, check: LiteCheck): { message: string; detail: string; buttons: string[] } {
  const { leftOut, whole, size, full, download } = check;
  const several = new Set(whole.map(([game]) => game)).size > 1;
  const reason = (why: string, text: string) => {
    const mods = whole.filter(([, , w]) => w === why).map(([game, mod]) => (several ? `${mod} (${game})` : mod));
    const more = mods.length - NAMED;
    // (never "and 1 more": its name is as short)
    const named = more > 1 ? [...mods.slice(0, NAMED), `and ${more} more`] : mods;
    return mods.length ? [`${text}: ${named.join(', ')}`] : [];
  };
  const reasons = WHY.flatMap(([why, text]) => reason(why, text));
  const waiting = reason('waiting', 'Still waiting for their files, and they go in without them');
  // (a few tiny files: their recipes take as much)
  if (!leftOut || size >= full) {
    return {
      message: leftOut
        ? `A Lite backup of ${what} wouldn't be any smaller.`
        : `No mod of ${what} can be left out of a backup.`,
      detail: [`A full backup is ${bytes(full)}.`, ...reasons, ...waiting].join('\n\n'),
      buttons: [FULL],
    };
  }
  const needs = [
    `Restoring it needs the internet and downloads ${plural(leftOut, 'mod')} from Nexus Mods (${bytes(download)}), except for what is still on the PC.`,
    'With a free account, each download is a click on its page.',
    'A mod that is taken down there by then has to come from you.',
  ].join(' ');
  const inWhole = whole.filter(([, , why]) => why !== 'waiting').length;
  const kept = inWhole ? [`${plural(inWhole, 'mod')} ${inWhole === 1 ? 'goes' : 'go'} in whole:`] : [];
  return {
    message: `A Lite backup of ${what} is ${bytes(size)} instead of ${bytes(full)}.`,
    detail: [needs, ...(kept.length ? [[...kept, ...reasons].join('\n')] : []), ...waiting].join('\n\n'),
    buttons: [LITE, FULL],
  };
}
