/*
 * Installed mods' pictures, as small copies for the mod list (#157): the one beside a mod's Mod.toml, or its Nexus Mods page's
 * (core: nexus/pictures.rs) where it has none. The files are as large as their page has them, so each is read once, made
 * small off the window's thread, and only the copy is kept.
 */
import { invoke } from '@tauri-apps/api/core';
import { log } from '#lib/log.ts';

/** A mod's own picture (`installed` tells a new version's from the one before it), or that of its page: an adult one only
 *  with `adult`. */
export type ModPictureOf =
  | { game: string; mod: string; file: string; installed: string | null }
  | { game: string; page: number; adult: boolean };

/** A copy's width in px: sharp also on a screen at 200 %. */
const WIDTH = 320;
/** How many copies are kept, the ones read last. */
const KEPT = 400;
const pictures = new Map<string, { address: string | null; read: Promise<string | null> }>();
const keyOf = (of: ModPictureOf) =>
  JSON.stringify('page' in of ? [of.game, of.page, of.adult] : [of.game, of.mod, of.file, of.installed]);
/** How long after it couldn't be loaded a picture is asked for again (offline, or Nexus Mods doesn't answer). */
const AGAIN_MS = 60_000;

async function smallCopy(bytes: ArrayBuffer): Promise<string | null> {
  if (!bytes.byteLength) return null;
  const small = await createImageBitmap(new Blob([bytes]), { resizeWidth: WIDTH, resizeQuality: 'medium' });
  const canvas = new OffscreenCanvas(small.width, small.height);
  canvas.getContext('2d')?.drawImage(small, 0, 0);
  small.close();
  return URL.createObjectURL(await canvas.convertToBlob({ type: 'image/webp', quality: 0.85 }));
}

/** A mod's picture as an address for the page, when it was read before. */
export const readPicture = (of: ModPictureOf): string | null => pictures.get(keyOf(of))?.address ?? null;

/** Reads a mod's picture, for its address; null when it can't be read. */
export function modPicture(of: ModPictureOf): Promise<string | null> {
  const key = keyOf(of);
  const known = pictures.get(key);
  if (known) return known.read;
  const bytes =
    'page' in of
      ? invoke<ArrayBuffer>('page_picture', { game: of.game, id: of.page, adult: of.adult })
      : invoke<ArrayBuffer>('mod_picture', { game: of.game, name: of.mod });
  bytes.catch((e) => {
    log.info(`a mod's picture: ${e}`);
    setTimeout(() => pictures.get(key) === picture && pictures.delete(key), AGAIN_MS);
  });
  const read = bytes.then(smallCopy).catch(() => null);
  const picture = { address: null as string | null, read };
  pictures.set(key, picture);
  void read.then((address) => (picture.address = address));
  // (a row that shows the one that goes keeps it: only its address ends)
  if (pictures.size > KEPT) {
    const [oldest, gone] = pictures.entries().next().value!;
    pictures.delete(oldest);
    void gone.read.then((address) => address && URL.revokeObjectURL(address));
  }
  return read;
}
