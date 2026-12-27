/** A mod's modules as they are ticked: by themselves, but for those of a set, of which only one can be on. */
import type { Part } from './types';

/** The folders of the modules that are on once `part` is clicked: a required one stays on, and one of a set takes the
 *  place of the other. */
export function ticked(list: Part[], on: string[], part: Part): string[] {
  if (part.required) return on;
  if (on.includes(part.folder)) return on.filter((folder) => folder !== part.folder);
  const set = part['one-of'];
  const others = set ? list.filter((other) => other['one-of'] === set).map((other) => other.folder) : [];
  return [...on.filter((folder) => !others.includes(folder)), part.folder];
}

/** What is said beside a module's name: that it can't be switched off, or the set it is one of, and that it needs the DLC. */
export function partNote(part: Part): string {
  const set = part['one-of'] && `one of ${part['one-of']}`;
  return [part.required ? 'always on' : set, part['needs-dlc'] && 'needs the DLC'].filter(Boolean).join(', ');
}
