import type { ModFile } from './types';

/** A size in bytes as people read it: "840 KB", "12.4 MB", "412.0 GB", "1.8 TB" (the mod page's downloads, free space). */
export function bytes(n: number): string {
  const units: [number, string][] = [
    [1024 ** 4, 'TB'],
    [1024 ** 3, 'GB'],
    [1024 ** 2, 'MB'],
  ];
  for (const [size, unit] of units) if (n >= size) return `${(n / size).toFixed(1)} ${unit}`;
  return `${Math.max(1, Math.round(n / 1024))} KB`;
}

/** A count with its noun: "1 file", "3 files" (regular plurals only). */
export const plural = (n: number, noun: string) => `${n} ${noun}${n === 1 ? '' : 's'}`;

// (one collator: `localeCompare` with options makes one per comparison)
const collator = new Intl.Collator(undefined, { numeric: true, sensitivity: 'base' });
/** How every list orders names: letter case aside, numbers as numbers ("Mod 3" before "Mod 13"), as VS Code's; two that
 *  are equal so ("foo1" and "foo01") the shorter first (base/common/comparers.ts compareFileNames). */
export const byName = (a: string, b: string) => collator.compare(a, b) || a.length - b.length;

/** The same for files by their path: each folder's own together, folders first, a folder before what is in it. */
export function byPath(a: { path: string; dir: boolean }, b: { path: string; dir: boolean }): number {
  const [x, y] = [a.path.split('\\'), b.path.split('\\')];
  const at = x.findIndex((name, i) => name !== y[i]);
  if (at < 0) return x.length - y.length;
  if (at >= y.length) return 1;
  const isDir = (parts: string[], dir: boolean) => Number(at < parts.length - 1 || dir);
  return isDir(y, b.dir) - isDir(x, a.dir) || byName(x[at], y[at]);
}

/** Names under a question, one on each line: ten, then how many more, as VS Code's (dialogs.ts getFileNamesMessage). A
 *  box with a line for each of hundreds is taller than the screen, its buttons with it. */
export function nameLines(names: string[], noun: string): string {
  const more = names.length - 10;
  const rest = more > 0 ? [`...${more} additional ${noun}${more === 1 ? '' : 's'} not shown`] : [];
  return [...names.slice(0, 10), ...rest].join('\n');
}

/** Characters Windows refuses in a folder name (the core checks names fully; this answers while typing). */
const BAD_NAME = /[<>:"/\\|?*]/;

/** A Nexus page's files still offered (not old versions, archived or removed ones: core nexus/files.rs `current`),
 *  main files first, each kind newest first. */
export const currentFiles = (files: ModFile[]) =>
  files
    .filter((f) => !['OLD_VERSION', 'ARCHIVED', 'REMOVED', 'DELETED'].includes(f.category))
    .sort((a, b) => Number(b.category === 'MAIN') - Number(a.category === 'MAIN') || b.date - a.date);

/** What is wrong with a name being typed, its middle part bold; null when nothing is. */
export type NameProblem = [before: string, name: string, after: string] | null;

/** VS Code's messages for a new name (explorerViewer.ts validateFileName) of a `kind` ("mod"), `taken` by another or
 *  not; `folder`: it names a folder too, so Windows' rules count. */
export function nameProblem(kind: string, typed: string, taken: string[], folder = true): NameProblem {
  const name = typed.trim();
  if (!name) return [`A ${kind} name must be provided.`, '', ''];
  if (folder && (BAD_NAME.test(name) || name.endsWith('.')))
    return ['The name ', name, ` is not valid as a ${kind} name. Please choose a different name.`];
  return taken.some((t) => t.toLowerCase() === name.toLowerCase())
    ? [`A ${kind} `, name, ' already exists. Please choose a different name.']
    : null;
}

/** A day as the user's Windows writes it; `seconds` since 1970. */
export const shortDate = (seconds: number): string => new Date(seconds * 1000).toLocaleDateString();

/** When something was written: the time today and yesterday, where it tells one from the next, else the day. */
export function shortTime(seconds: number, now = new Date()): string {
  const then = new Date(seconds * 1000);
  const yesterday = new Date(now.getFullYear(), now.getMonth(), now.getDate() - 1);
  if (then < yesterday || then > now) return shortDate(seconds);
  const time = then.toLocaleTimeString(undefined, { hour: 'numeric', minute: '2-digit' });
  return then.getDate() === now.getDate() ? time : `Yesterday ${time}`;
}

/** Day and time in full, for a tooltip. */
export const fullTime = (seconds: number): string => new Date(seconds * 1000).toLocaleString();

/** How much room a download's archives take. */
export const sizeOf = (download: { archives: { size: number }[] }): number =>
  download.archives.reduce((sum, a) => sum + a.size, 0);

/** Whether Stroma installs a file, by its name (install.rs ARCHIVES). */
export const isArchive = (path: string): boolean => /\.(zip|7z|rar)$/i.test(path);
