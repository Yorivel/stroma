/*
 * The status bar's colour on a game's tab (#104): the colour its artwork has most of, as a soft pastel the bar's dark
 * text is easy to read on; or the one the user picked for the game (#131), as it is, with the text that reads on it.
 * Worked out in OKLCH, where equal lightness looks equally light in every hue.
 */
import { gameArt } from './home';

export type Tint = { background: string; inactive: string; text: string };

/** The bar's dark text. */
const DARK = '#1f1f1f';

const linear = (c: number) => (c <= 10.31475 ? c / 3294.6 : ((c / 255 + 0.055) / 1.055) ** 2.4);
const channel = (c: number) => {
  const v = Math.min(1, Math.max(0, c));
  return Math.round(255 * (v <= 0.0031308 ? 12.92 * v : 1.055 * v ** (1 / 2.4) - 0.055));
};

/** sRGB (0-255) as OKLab. */
function oklab(red: number, green: number, blue: number): [number, number, number] {
  const [r, g, b] = [linear(red), linear(green), linear(blue)];
  const l = Math.cbrt(0.4122214708 * r + 0.5363325363 * g + 0.0514459929 * b);
  const m = Math.cbrt(0.2119034982 * r + 0.6806995451 * g + 0.1073969566 * b);
  const s = Math.cbrt(0.0883024619 * r + 0.2817188376 * g + 0.6299787005 * b);
  return [
    0.2104542553 * l + 0.793617785 * m - 0.0040720468 * s,
    1.9779984951 * l - 2.428592205 * m + 0.4505937099 * s,
    0.0259040371 * l + 0.7827717662 * m - 0.808675766 * s,
  ];
}

function hex(lightness: number, chroma: number, hue: number): string {
  const [a, b] = [chroma * Math.cos(hue), chroma * Math.sin(hue)];
  const l = (lightness + 0.3963377774 * a + 0.2158037573 * b) ** 3;
  const m = (lightness - 0.1055613458 * a - 0.0638541728 * b) ** 3;
  const s = (lightness - 0.0894841775 * a - 1.291485548 * b) ** 3;
  const rgb = [
    4.0767416621 * l - 3.3077115913 * m + 0.2309699292 * s,
    -1.2684380046 * l + 2.6097574011 * m - 0.3413193965 * s,
    -0.0041960863 * l - 0.7034186147 * m + 1.707614701 * s,
  ];
  return `#${rgb.map((c) => channel(c).toString(16).padStart(2, '0')).join('')}`;
}

const TURN = 2 * Math.PI;
/** The hues are counted in this many parts of the circle. */
const PARTS = 24;
/** A picture with less than this share of coloured pixels is a grey one. */
const COLOURED = 0.12;
/** The least share a colour needs in one without a cast. */
const SPOT = 0.015;
/** Pastels of one lightness, but yellow: at theirs it looks like khaki. */
const LIGHTNESS = 0.8;
const YELLOW = (105 / 360) * TURN;

/** The pastel of the picture `pixels` (red, green, blue, alpha of each); null for one without any colour at all. */
export function tintOf(pixels: ArrayLike<number>): Tint | null {
  const weights = new Array<number>(PARTS).fill(0);
  const coloured: { hue: number; chroma: number; weight: number }[] = [];
  let [count, allA, allB] = [0, 0, 0];
  for (let i = 0; i + 3 < pixels.length; i += 4) {
    const [lightness, a, b] = oklab(pixels[i], pixels[i + 1], pixels[i + 2]);
    count++;
    allA += a;
    allB += b;
    const chroma = Math.hypot(a, b);
    if (lightness < 0.18 || chroma < 0.03) continue; // (too dark or too grey to be seen as a colour)
    const hue = (Math.atan2(b, a) + TURN) % TURN;
    const weight = chroma * Math.min(1, lightness / 0.45);
    weights[Math.floor((hue / TURN) * PARTS) % PARTS] += weight;
    coloured.push({ hue, chroma, weight });
  }
  if (!count) return null;
  if (coloured.length < count * COLOURED) {
    // (a grey picture: the faint cast it has as a whole, as Skyrim's cold one)
    if (Math.hypot(allA, allB) / count > 0.002) return pastel((Math.atan2(allB, allA) + TURN) % TURN, 0.028);
    if (coloured.length < count * SPOT) return null; // (else what glows in it, as the eyes of The Witcher's medallion)
  }
  const around = weights.map((w, i) => w + 0.6 * (weights[(i + PARTS - 1) % PARTS] + weights[(i + 1) % PARTS]));
  const middle = ((around.indexOf(Math.max(...around)) + 0.5) / PARTS) * TURN;
  let [x, y, sum, chroma] = [0, 0, 0, 0];
  for (const c of coloured) {
    const away = Math.abs(((c.hue - middle + 1.5 * TURN) % TURN) - TURN / 2);
    if (away > TURN / 16) continue;
    x += c.weight * Math.cos(c.hue);
    y += c.weight * Math.sin(c.hue);
    sum += c.weight;
    chroma += c.weight * c.chroma;
  }
  return pastel((Math.atan2(y, x) + TURN) % TURN, Math.min(0.075, Math.max(0.035, (chroma / sum) * 0.75)));
}

function pastel(hue: number, chroma: number): Tint {
  const lightness = LIGHTNESS + 0.08 * Math.max(0, Math.cos(hue - YELLOW)) ** 4;
  return { background: hex(lightness, chroma, hue), inactive: hex(lightness - 0.06, chroma * 0.8, hue), text: DARK };
}

/** The least contrast text needs to be read well (WCAG AA). */
const READABLE = 4.5;

/** The bar in the colour the user picked ("#rrggbb"): exactly that one, and the text that reads on it. In an inactive
 *  window it is a bit paler, away from the text, so that this stays readable. */
export function ownTint(color: string): Tint {
  const [red, green, blue] = [1, 3, 5].map((at) => parseInt(color.slice(at, at + 2), 16));
  const [lightness, a, b] = oklab(red, green, blue);
  const light = 0.2126 * linear(red) + 0.7152 * linear(green) + 0.0722 * linear(blue) + 0.05;
  const text = light / (linear(0x1f) + 0.05) >= READABLE ? DARK : 1.05 / light >= READABLE ? '#ffffff' : '#000000';
  const away = text === '#ffffff' ? -0.04 : 0.04;
  const inactive = hex(Math.min(1, Math.max(0, lightness + away)), Math.hypot(a, b) * 0.8, Math.atan2(b, a));
  return { background: color, inactive, text };
}

const tints = new Map<number, Promise<Tint | null>>();

/** The colour of a game's artwork (kept for the run); null without artwork on this PC, or a colour in it. */
export function gameTint(appId: number): Promise<Tint | null> {
  let tint = tints.get(appId);
  if (!tint) {
    tint = read(appId).catch(() => null);
    tints.set(appId, tint);
  }
  return tint;
}

async function read(appId: number): Promise<Tint | null> {
  const url = (await gameArt(appId, 'hero')) ?? (await gameArt(appId, 'header')) ?? (await gameArt(appId, 'cover'));
  if (!url) return null;
  const picture = new Image();
  picture.src = url;
  await picture.decode();
  const canvas = new OffscreenCanvas(64, 40); // (small: the picture's own averaging takes out specks)
  const context = canvas.getContext('2d', { willReadFrequently: true });
  if (!context) return null;
  context.imageSmoothingQuality = 'high';
  context.drawImage(picture, 0, 0, canvas.width, canvas.height);
  return tintOf(context.getImageData(0, 0, canvas.width, canvas.height).data);
}
