/*
 * The mods a tool made with other mods than there are now (#116; core: library/made_with.rs): the mod list flags them with
 * what is different, and their menu runs the tool again.
 */
import type { Outdated, ToolsList } from '#lib/types.ts';

/** So many mods are named in a hover. */
const NAMED = 8;

/** Why the mod may be outdated, in words. */
export function outdatedText({ tool, changed, new: added, gone }: Outdated): string {
  const mods = [
    ...changed.map((name) => `${name} (changed)`),
    ...added.map((name) => `${name} (new)`),
    ...gone.map((name) => `${name} (off or gone)`),
  ];
  const shown = mods.length > NAMED + 1 ? mods.slice(0, NAMED) : mods;
  return [
    `It may be outdated: ${tool} made it before other mods it works with changed.`,
    ...shown.map((mod) => `  ${mod}`),
    ...(mods.length > shown.length ? [`  and ${mods.length - shown.length} more`] : []),
  ].join('\n');
}

/** The tool that makes the mod `name`, by its place in the list; -1: none of them does. */
export const makerOf = ({ tools, madeInto }: ToolsList, name: string): number => {
  const is = (other: string | undefined) => other?.toLowerCase() === name.toLowerCase();
  const writes = tools.findIndex((t) => is(t.output));
  return writes >= 0 ? writes : tools.findIndex((t) => is(madeInto[t.name]));
};
