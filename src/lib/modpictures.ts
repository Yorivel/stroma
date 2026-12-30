/*
 * The pictures installed mods have beside their Mod.toml, as small copies for the mod list (#157). The files are as large as
 * their Nexus Mods page has them, so each is read once, made small off the window's thread, and only the copy is kept.
 */
import { invoke } from '@tauri-apps/api/core';

/** A mod's picture: `installed` tells a new version's from the one before it. */
export interface ModPictureOf {
  game: string;
  mod: string;
  file: string;
  installed: string | null;
}

/** A copy's width in px: sharp also on a screen at 200 %. */
const WIDTH = 320;
/** How many copies are kept, the ones read last. */
const KEPT = 400;
const pictures = new Map<string, { address: string | null; read: Promise<string | null> }>();
const keyOf = ({ game, mod, file, installed }: ModPictureOf) => JSON.stringify([game, mod, file, installed]);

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
  const read = invoke<ArrayBuffer>('mod_picture', { game: of.game, name: of.mod })
    .then(smallCopy)
    .catch(() => null);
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
