/**
 * A mod's files, each once, with where it stands (#144): installed, downloaded, or only on its page. The Downloads view's
 * row, its Install and the page's list of files (PageFiles.svelte) all go by it.
 */
import { currentFiles } from './format.ts';
import type { Download, DownloadArchive, DownloadUpdate, ModFile } from './types.ts';
import { newVersion } from './updates.ts';

/** Nexus's file categories, as its pages name them. */
export const FILE_KINDS: Record<string, string> = {
  MAIN: 'Main file',
  UPDATE: 'Update file',
  OPTIONAL: 'Optional file',
  MISCELLANEOUS: 'Miscellaneous file',
};

export interface PageFile {
  key: string;
  name: string;
  version: string | null;
  state: 'installed' | 'downloaded' | 'online';
  /** Its download (none: it isn't here, or was deleted after it was installed). */
  archive?: DownloadArchive;
  /** What its page says of it (none: not read, or not there). */
  file?: ModFile;
  /** What takes its place, once a check found it. */
  newer?: DownloadUpdate & { version: string };
  /** What could take its place: only the user can tell. */
  possible?: DownloadUpdate;
  /** A download that a later version took the place of. */
  older: boolean;
}

const same = (a: DownloadArchive, f: ModFile) =>
  a.fileId === null ? a.title === f.name && a.version === f.version : a.fileId === f.fileId;

/** The files of `download`: installed ones, downloaded ones (main files first), those on its page, then older versions.
 *  `files`: its page's, once read. */
export function filesOf(download: Download, files: ModFile[] = [], updates: DownloadUpdate[] = []): PageFile[] {
  const current = currentFiles(files);
  const comes = updates.filter((u) => u.update.kind === 'available');
  const waitsFor = (fileId: number | null): Pick<PageFile, 'newer' | 'possible'> => {
    const newer = comes.find((u) => u.installedFile === fileId);
    if (newer) return { newer: { ...newer, version: newVersion(newer) } };
    return { possible: updates.find((u) => u.installedFile === fileId && u.update.kind === 'possible') };
  };
  const isIn = (fileId: number | null) => fileId !== null && download.installed.some((i) => i.fileId === fileId);
  const here = download.archives.map((archive, at): PageFile => {
    const file = files.find((f) => same(archive, f));
    const installed = archive.installed.length > 0 || isIn(archive.fileId);
    // (newest first: one of the same name before it is a later version)
    const replaced = download.archives.slice(0, at).some((a) => a.title === archive.title);
    return {
      key: archive.file,
      name: archive.title,
      version: archive.version,
      state: installed ? 'installed' : 'downloaded',
      archive,
      file,
      ...(installed && waitsFor(archive.fileId)),
      older: !installed && (replaced || (!!file && !current.includes(file))),
    };
  });
  // (installed, and its download is gone)
  const without = download.installed
    .filter(
      (i) => i.fileId !== null && !download.archives.some((a) => a.fileId === i.fileId || a.installed.includes(i.name)),
    )
    .map((i): PageFile => {
      const file = files.find((f) => f.fileId === i.fileId);
      return {
        key: `in:${i.fileId}`,
        name: file?.name ?? i.name,
        version: file?.version ?? i.version,
        state: 'installed',
        file,
        ...waitsFor(i.fileId),
        older: false,
      };
    });
  const known = [...here, ...without];
  const online = current
    .filter((f) => !known.some((k) => k.file === f))
    .map((file): PageFile => ({
      key: `on:${file.fileId}`,
      name: file.name,
      version: file.version,
      state: 'online',
      file,
      older: false,
    }));
  // (the update is told in the row of the file it is for)
  const told = new Set(known.flatMap((k) => k.newer?.file?.fileId ?? []));
  const idOf = (f: PageFile) => f.archive?.fileId ?? f.file?.fileId ?? null;
  const all = [...known, ...online].filter((f) => !(f.state !== 'installed' && told.has(idOf(f) ?? -1)));
  const rank = (f: PageFile) =>
    f.older ? 9 : { installed: 0, downloaded: 3, online: 6 }[f.state] + Number(f.file?.category !== 'MAIN');
  return all.sort((a, b) => rank(a) - rank(b));
}

/** The downloaded files that Install puts in, the main one first: not older versions, nor what Update brings. */
export function waitingFiles(download: Download, files?: ModFile[], updates?: DownloadUpdate[]): PageFile[] {
  const all = filesOf(download, files, updates);
  const waiting = all.filter((f) => f.state === 'downloaded' && !f.older);
  // (nothing but old versions here: the newest of them can still be installed)
  if (waiting.length || download.installed.length || !download.archives.length) return waiting;
  return all.filter((f) => f.archive === download.archives[0]);
}

/** The one ticked when Install asks: the newest main file, or the newest file while the page isn't read; an extra never. */
export const suggested = (waiting: PageFile[]): PageFile | undefined =>
  waiting.some((f) => f.file) ? waiting.find((f) => f.file?.category === 'MAIN') : waiting[0];

/** "3 files", or how many of them are installed. */
export function filesTold(download: Download, waiting: PageFile[]): string {
  const installed = filesOf(download).filter((f) => f.state === 'installed').length;
  const all = installed + waiting.length;
  if (all < 2 || !waiting.length) return '';
  return installed ? `${installed} of ${all} installed` : `${all} files`;
}

/** The version a mod's row and page tell: the installed one, else that of the file Install suggests, never an extra's. With
 *  several files and its page's files not read, the one that has the page's version (`onPage`); empty when none does. */
export function versionTold(download: Download, waiting: PageFile[], onPage?: string | null): string {
  if (download.installed.length) return download.installed[0].version ?? '';
  if (waiting.length < 2) return (waiting[0] ?? download.archives[0])?.version ?? '';
  if (waiting.some((f) => f.file)) return suggested(waiting)?.version ?? '';
  return waiting.find((f) => f.version && f.version === onPage)?.version ?? '';
}
