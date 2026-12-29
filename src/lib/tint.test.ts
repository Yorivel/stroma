import { describe, expect, it, vi } from 'vitest';

vi.mock('@tauri-apps/api/core', () => ({ invoke: vi.fn() }));

import { ownTint, tintOf } from './tint';

type Rgb = [number, number, number];
const picture = (...parts: [number, Rgb][]) =>
  parts.flatMap(([n, rgb]) =>
    Array(n)
      .fill([...rgb, 255])
      .flat(),
  );
const rgb = (hex: string) => [1, 3, 5].map((i) => parseInt(hex.slice(i, i + 2), 16));
const luminance = (hex: string) => {
  const [r, g, b] = rgb(hex).map((c) => (c / 255 <= 0.04045 ? c / 3294.6 : ((c / 255 + 0.055) / 1.055) ** 2.4));
  return 0.2126 * r + 0.7152 * g + 0.0722 * b;
};
const contrast = (a: string, b: string) => {
  const [x, y] = [luminance(a), luminance(b)].sort((p, q) => q - p);
  return (x + 0.05) / (y + 0.05);
};

describe("the colour of a game's artwork", () => {
  it('is what the picture has most of, not its average', () => {
    const tint = tintOf(picture([60, [200, 20, 20]], [25, [20, 60, 200]], [15, [0, 0, 0]]));
    const [r, g, b] = rgb(tint!.background);
    expect(r).toBeGreaterThan(g + 30);
    expect(r).toBeGreaterThan(b + 30);
  });

  it("is a soft one the bar's dark text is easy to read on, in every hue", () => {
    const strong: Rgb[] = [
      [255, 0, 0],
      [255, 128, 0],
      [255, 240, 0],
      [0, 255, 0],
      [0, 255, 255],
      [0, 0, 255],
      [255, 0, 255],
    ];
    for (const color of strong) {
      const { background, inactive } = tintOf(picture([10, color]))!;
      expect(contrast(background, '#1f1f1f')).toBeGreaterThan(7);
      expect(contrast(inactive, '#1f1f1f')).toBeGreaterThan(5.5);
      const [low, high] = [Math.min(...rgb(background)), Math.max(...rgb(background))];
      expect(high - low).toBeLessThan(110);
    }
  });

  it('takes the faint cast of a grey picture, whatever small bright spot is in it', () => {
    const [r, , b] = rgb(tintOf(picture([95, [90, 100, 112]], [5, [255, 0, 0]]))!.background);
    expect(b).toBeGreaterThan(r);
  });

  it('takes what glows in a grey picture without a cast', () => {
    const eyes = tintOf(picture([970, [60, 60, 60]], [30, [150, 60, 55]]))!;
    const [r, g] = rgb(eyes.background);
    expect(r).toBeGreaterThan(g + 20);
  });

  it('is none without a colour or a picture', () => {
    expect(tintOf(picture([50, [128, 128, 128]], [50, [0, 0, 0]]))).toBeNull();
    expect(tintOf([])).toBeNull();
  });
});

describe('a colour picked for a game', () => {
  it('is the bar as it was picked, with text that reads on it, in an inactive window too', () => {
    for (let i = 0; i < 4096; i++) {
      const color = `#${[i >> 8, (i >> 4) & 15, i & 15].map((c) => (c * 17).toString(16).padStart(2, '0')).join('')}`;
      const tint = ownTint(color);
      expect(tint.background).toBe(color);
      expect(contrast(tint.background, tint.text), color).toBeGreaterThanOrEqual(4.5);
      expect(contrast(tint.inactive, tint.text), `${color} inactive`).toBeGreaterThanOrEqual(4.2);
    }
    expect([ownTint('#ffe08a').text, ownTint('#20305a').text]).toEqual(['#1f1f1f', '#ffffff']);
  });
});
