/*
 * What puts right a mod that doesn't fit the game's version (#116; core: games/fits.rs `Fix`): the question before the start
 * has a button for it. A mod of the profile that is off is switched on; else the page's file for the installed version is
 * installed, in place of the wrong one. Without Premium its page opens at that file.
 */
import { invoke } from '@tauri-apps/api/core';
import { log } from '#lib/log.ts';
import type { Misfit, ModFile } from '#lib/types.ts';
import type { Target, Workbench } from './context';
import type { GetOptions, Place } from './downloads.svelte';
import type { Installed } from './installing.svelte';
import type { SignInReason } from './nexusaccount.svelte';

export interface MisfitsHost extends Pick<Workbench, 'call'> {
  readonly premium: boolean;
  /** Check Game Files, for the game. */
  checkFiles(game: string): void;
  edit(command: string, args: Record<string, unknown>, target: Target): Promise<unknown>;
  /** The profile to download into (null: its game isn't on Nexus Mods). */
  placeOf(target: Target): Place | null;
  /** Asks for a sign-in where there is none; whether the download can go on. */
  signInFor(reason: SignInReason): Promise<boolean>;
  getFile(modId: number, fileId: number | undefined, options: GetOptions): Promise<Installed | null>;
}

/** Each of the pages `modIds` whose files go by the game's version, with its file for the installed one (null: none yet).
 *  None when Nexus can't be asked. */
export async function fittingFiles(game: string, modIds: number[]): Promise<Record<number, ModFile | null>> {
  try {
    return await invoke<Record<number, ModFile | null>>('fitting_files', { game, modIds });
  } catch (e) {
    log.warn(`files for the game's version: ${e}`);
    return {};
  }
}

/** Whether one of them was put right (being at it, or a page without a file for the version, isn't). */
export const isPutRight = (files: Misfit[] = []) =>
  files.some((f) => !!f.outcome && !['working', 'none'].includes(f.outcome));

/** What each mod's warning says of them, by its name: every one, and where to look for another file. */
export function misfitTexts(files: Misfit[] = []): Record<string, string[]> {
  const texts: Record<string, string[]> = {};
  for (const { mod, file, why } of files) if (mod) (texts[mod] ??= []).push(`${file} ${why}`);
  for (const mod of new Set(files.filter((f) => !f.taken).map((f) => f.mod)))
    if (mod) texts[mod].push('Its page may have a file for your version of the game.');
  return texts;
}

/** Puts `misfit` right in the profile `target`; how that ended (undefined: it didn't, and why was told). */
export async function putMisfitRight(host: MisfitsHost, target: Target, misfit: Misfit): Promise<Misfit['outcome']> {
  const { fix } = misfit;
  if (!fix) return undefined;
  if (fix.kind === 'switchOn')
    return (await host.edit('set_mod_enabled', { names: [fix.mod], enabled: true }, target)) ? 'on' : undefined;
  if (fix.kind === 'checkFiles') {
    host.checkFiles(target.game);
    return undefined;
  }
  const { page, replace } = fix;
  if (!(await host.signInFor({ name: misfit.file, from: 'page' }))) return undefined;
  const found = await host.call<Record<number, ModFile | null>>('fitting_files', { game: target.game, modIds: [page] });
  const into = host.placeOf(target);
  if (!found || !into) return undefined;
  const file = found[page];
  if (!file) return 'none';
  // (what it needs in turn is in the same question)
  const options = { into, replace: replace ?? undefined, name: misfit.file, asked: true };
  const done = await host.getFile(page, file.fileId, options);
  if (!host.premium) return 'opened';
  return done?.installed.length ? 'installed' : undefined;
}
