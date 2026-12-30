/** The changelogs of a mod's files on Nexus Mods, as its page's Changelog and the update card show them. */
import { decodeEntities } from './bbcode';
import type { ModFile } from './types';

/** The files with a changelog, one per version, as `files` has them (newest first). */
export function withChangelog(files: ModFile[]): ModFile[] {
  const seen = new Set<string>();
  return files
    .filter((f) => f.changelogText.some((l) => l.trim()))
    .filter((f) => !seen.has(f.version ?? '') && seen.add(f.version ?? ''));
}

/** Those of them that are newer than the installed file (null: it isn't known). */
export function newerThan(files: ModFile[], installed: number | null | undefined): ModFile[] {
  const since = files.find((f) => f.fileId === installed)?.date;
  return since === undefined ? [] : withChangelog(files).filter((f) => f.date > since);
}

/** Its lines that say something. */
export const linesOf = (f: ModFile): string[] =>
  f.changelogText.map((l) => decodeEntities(l).trim()).filter((l) => l && !/^[=\-_*]{4,}$/.test(l));

/** A line as a list item, a heading (short, no closing punctuation) or a paragraph. */
export function lineKind(line: string): { kind: 'li' | 'h3' | 'p'; text: string } {
  if (/^[-*•]\s/.test(line)) return { kind: 'li', text: line.replace(/^[-*•]\s+/, '') };
  return { kind: line.length < 32 && !/[.:!]$/.test(line) ? 'h3' : 'p', text: line };
}
