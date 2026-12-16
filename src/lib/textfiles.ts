/** Which files of a mod are text: the mod window's Text Files tab lists them. No UI here. */

const ENDINGS =
  'txt md log nfo json jsonc json5 ini cfg conf config settings properties toml yaml yml reg xml xaml html htm css ' +
  'js mjs ts lua py ps1 bat cmd sh csv tsv fx fxh hlsl glsl c cpp h hpp ws reds swift tweak';
const TEXT = new RegExp(`(\\.(${ENDINGS.replaceAll(' ', '|')})|(^|\\\\)(readme|licen[cs]e|changelog|credits))$`, 'i');

/** Whether the file at `path` (as the game would see it) is one for the text editor, by its name. */
export const isTextFile = (path: string): boolean => TEXT.test(path);
