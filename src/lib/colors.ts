/*
 * Colours worked out in OKLab, where equal steps look equally large: how light one is, what follows another, what reads on
 * what. For the status bar's colour (tint.ts) and one's own themes (themes.ts).
 */

/** Red, green and blue from 0 to 255, and how opaque it is, from 0 to 1. */
export type Color = { red: number; green: number; blue: number; alpha: number };
/** Lightness from 0 to 1, and the two axes of the hue: green to red, blue to yellow. */
export type Lab = [lightness: number, a: number, b: number];

/** The least contrast text needs to be read well (WCAG AA). */
export const READABLE = 4.5;

export const linear = (c: number) => (c <= 10.31475 ? c / 3294.6 : ((c / 255 + 0.055) / 1.055) ** 2.4);
const channel = (c: number) => {
  const v = Math.min(1, Math.max(0, c));
  return Math.round(255 * (v <= 0.0031308 ? 12.92 * v : 1.055 * v ** (1 / 2.4) - 0.055));
};

export function labOf({ red, green, blue }: Omit<Color, 'alpha'>): Lab {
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

export function colorOf([lightness, a, b]: Lab, alpha = 1): Color {
  const l = (lightness + 0.3963377774 * a + 0.2158037573 * b) ** 3;
  const m = (lightness - 0.1055613458 * a - 0.0638541728 * b) ** 3;
  const s = (lightness - 0.0894841775 * a - 1.291485548 * b) ** 3;
  return {
    red: channel(4.0767416621 * l - 3.3077115913 * m + 0.2309699292 * s),
    green: channel(-1.2684380046 * l + 2.6097574011 * m - 0.3413193965 * s),
    blue: channel(-0.0041960863 * l - 0.7034186147 * m + 1.707614701 * s),
    alpha,
  };
}

/** The colour written as #rgb, #rrggbb, #rrggbbaa, rgb(...), rgba(...) or transparent; null: it is none. */
export function colorFrom(text: string): Color | null {
  const said = text.trim().toLowerCase();
  if (said === 'transparent') return { red: 0, green: 0, blue: 0, alpha: 0 };
  const digits = /^#([\da-f]{3}|[\da-f]{6}|[\da-f]{8})$/.exec(said)?.[1];
  if (digits) {
    const full = digits.length === 3 ? [...digits].map((d) => d + d).join('') : digits;
    const [red, green, blue, alpha = 255] = full.match(/../g)!.map((pair) => parseInt(pair, 16));
    return { red, green, blue, alpha: alpha / 255 };
  }
  const parts = /^rgba?\(([\d\s.,]+)\)$/.exec(said)?.[1].split(',').map(Number);
  if (!parts || parts.length < 3 || parts.length > 4 || parts.some((n) => !Number.isFinite(n))) return null;
  const [red, green, blue, alpha = 1] = parts;
  return Math.max(red, green, blue) > 255 || alpha > 1 ? null : { red, green, blue, alpha };
}

/** #rrggbb, or #rrggbbaa for one that lets something through. */
export function hexOf({ red, green, blue, alpha }: Color): string {
  const all = alpha < 1 ? [red, green, blue, alpha * 255] : [red, green, blue];
  return `#${all.map((c) => Math.round(c).toString(16).padStart(2, '0')).join('')}`;
}

/** `top` as it looks on `below`. */
export function over(top: Color, below: Color): Color {
  const mixed = (a: number, b: number) => a * top.alpha + b * (1 - top.alpha);
  return {
    red: mixed(top.red, below.red),
    green: mixed(top.green, below.green),
    blue: mixed(top.blue, below.blue),
    alpha: 1,
  };
}

const luminance = ({ red, green, blue }: Color) =>
  0.2126 * linear(red) + 0.7152 * linear(green) + 0.0722 * linear(blue);

/** How well `text` stands out on `background`, from 1 to 21. */
export function contrast(text: Color, background: Color): number {
  const [a, b] = [luminance(over(text, background)), luminance(background)];
  return (Math.max(a, b) + 0.05) / (Math.min(a, b) + 0.05);
}

/** The colour nearest to `text` that reads on `background`: a bit lighter or darker, whichever is the smaller step. */
export function readableOn(text: Color, background: Color): Color {
  if (contrast(text, background) >= READABLE) return text;
  const [lightness, a, b] = labOf(over(text, background));
  for (let step = 0.01; step <= 1; step += 0.01) {
    for (const to of [lightness + step, lightness - step]) {
      if (to < 0 || to > 1) continue;
      // (paler towards black and white, where there is no such strong colour)
      const kept = 1 - step;
      const found = colorOf([to, a * kept, b * kept]);
      if (contrast(found, background) >= READABLE) return found;
    }
  }
  const [white, black] = [255, 0].map((c) => ({ red: c, green: c, blue: c, alpha: 1 }));
  return contrast(white, background) >= contrast(black, background) ? white : black;
}

/** What becomes of `value` when `from`, which it goes with, becomes `to`: as far from it as before. One that would be lighter
 *  than white or darker than black goes the other way, so that a hovered row still shows. */
export function follow(value: Color, from: Color, to: Color): Color {
  if (!value.alpha) return value;
  const [was, now, its] = [labOf(from), labOf(to), labOf(value)];
  const away = its[0] - was[0];
  const lightness = now[0] + away;
  const kept = lightness < 0 || lightness > 1 ? now[0] - away : lightness;
  return colorOf([Math.min(1, Math.max(0, kept)), now[1] + its[1] - was[1], now[2] + its[2] - was[2]], value.alpha);
}
