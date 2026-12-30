import { describe, expect, it } from 'vitest';
import { colorFrom, contrast, follow, hexOf, labOf, READABLE, readableOn } from './colors';

const color = (text: string) => colorFrom(text)!;

describe('a colour', () => {
  it('is read in every way it is written, and nothing else is', () => {
    for (const [said, is] of [
      ['#FFF', '#ffffff'],
      ['#1e1e1e', '#1e1e1e'],
      ['#ffffff66', '#ffffff66'],
      ['rgba(204, 204, 204, 0.7)', '#ccccccb3'],
      ['rgb(1,2,3)', '#010203'],
      ['transparent', '#00000000'],
    ])
      expect(hexOf(color(said))).toBe(is);
    for (const said of ['', 'red', '#12', '#12345', 'rgb(300, 0, 0)', 'rgba(1, 2)', 'rgb(1, , 3)x', 'url(x)'])
      expect(colorFrom(said), said).toBeNull();
  });

  it('keeps its distance to the one it follows', () => {
    const [from, hover, to] = [color('#1e1e1e'), color('#2a2d2e'), color('#20304a')];
    const now = follow(hover, from, to);
    expect(labOf(now)[0] - labOf(to)[0]).toBeCloseTo(labOf(hover)[0] - labOf(from)[0], 1);
    expect(hexOf(follow(hover, from, from))).toBe('#2a2d2e');
    // (half see-through it stays, and nothing stays nothing)
    expect(follow(color('#cccccc80'), color('#cccccc'), color('#ff8800')).alpha).toBeCloseTo(0.5, 1);
    expect(hexOf(follow(color('transparent'), from, to))).toBe('#00000000');
  });

  it('still shows beside white and black', () => {
    const white = color('#ffffff');
    expect(labOf(follow(color('#2a2d2e'), color('#1e1e1e'), white))[0]).toBeLessThan(0.97);
  });

  it('that is hard to read has one near it that is not', () => {
    for (const [text, on] of [
      ['#555555', '#1e1e1e'],
      ['#ffff00', '#ffffff'],
      ['#808080', '#7f7f7f'],
      ['#0000ff', '#000000'],
    ])
      expect(contrast(readableOn(color(text), color(on)), color(on)), text).toBeGreaterThanOrEqual(READABLE);
    expect(hexOf(readableOn(color('#cccccc'), color('#1e1e1e')))).toBe('#cccccc');
  });
});
