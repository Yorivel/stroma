/**
 * What the installed files' pages say of them (core: nexus/files.rs `update_for`), one answer for each file: a page can have
 * several installed ones, so a download's row has a list of them.
 */
import { currentFiles, shortDate } from './format.ts';
import type { DifferentFile, DownloadUpdate, ModFile } from './types.ts';

/** An installed file's update that waits: found, and not ignored. */
export const isWaiting = (u?: DownloadUpdate): boolean => u?.update.kind === 'available' && u.updates !== 'ignore';
/** A file that could be its update, which only the user can tell. */
export const isPossible = (u?: DownloadUpdate): boolean => u?.update.kind === 'possible' && u.updates !== 'ignore';

/** The one a row of several files goes by: an update that waits, then an ignored one, then the first. */
export const leading = (of: DownloadUpdate[] = []): DownloadUpdate | undefined =>
  of.find(isWaiting) ?? of.find((u) => u.update.kind === 'available') ?? of[0];

/** By the downloads' keys. */
export function byDownload(updates: DownloadUpdate[]): Record<string, DownloadUpdate[]> {
  const found: Record<string, DownloadUpdate[]> = {};
  for (const u of updates) (found[u.key] ??= []).push(u);
  return found;
}

/** The newer file's version, with its date where the author didn't raise the number. */
export function newVersion({ file, mine }: Pick<DownloadUpdate, 'file' | 'mine'>): string {
  if (!file?.version) return '';
  const same = file.version.trim().toLowerCase() === mine?.version?.trim().toLowerCase();
  return same ? `${file.version} of ${shortDate(file.date)}` : file.version;
}

/** "Update to 2.1", as every button and menu says it. */
export const updateLabel = (version: string): string => `Update to ${version || 'the newest file'}`;

/** The button that opens the question about a possible one. */
export const POSSIBLE = 'Possible Update...';

/** What the core keeps of a file that isn't the update: enough to know when to ask again. */
export const differentFile = ({ file, mine }: DownloadUpdate): DifferentFile | null =>
  file && {
    file: file.fileId,
    ...(file.groupId === null ? {} : { group: file.groupId }),
    date: file.date,
    'installed-offered': !!mine && stillOffered(mine),
  };

/** Whether the page still offers a file. */
export const stillOffered = (file: ModFile): boolean => currentFiles([file]).length > 0;
