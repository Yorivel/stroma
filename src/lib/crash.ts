/**
 * What the log of a game's crash says of the mods (core: crash.rs), in words. Pure (crash.test.ts).
 */
import type { Crash } from './types.ts';

/** The notification after a crash: what is told, what can be done, and the mods it is about. The one the game crashed
 *  in is named alone; those that only were at work, the nearest three, without blaming them. */
export function crashText(game: string, { inside, near }: Crash): { message: string; hint: string; mods: string[] } {
  if (inside)
    return {
      message: `${game} crashed in ${inside.file}, a file of the mod '${inside.ofMod}'.`,
      hint: 'Look for an update of it, or turn it off and see whether that ends it. Now and then another mod is behind it.',
      mods: [inside.ofMod],
    };
  const mods = [...new Set(near.map((n) => n.ofMod))];
  if (!mods.length) return { message: `${game} crashed. Its crash log names none of your mods.`, hint: '', mods };
  const some = mods.slice(0, 3).map((name) => `'${name}'`);
  const more = mods.length > 3 ? ` and ${mods.length - 3} more` : '';
  return {
    message: `${game} crashed. Its crash log names ${some.join(', ')}${more}.`,
    hint: `${mods.length === 1 ? 'It was' : 'They were'} at work at that moment, which doesn't make ${mods.length === 1 ? 'it' : 'them'} the cause.`,
    mods,
  };
}
