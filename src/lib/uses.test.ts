import { describe, expect, it } from 'vitest';
import { hasColor, split, usesIn, whenOf } from './uses';

describe('where a color is used', () => {
  it('is read out of a rule, with its pseudo-element and what is mixed', () => {
    const uses = usesIn(
      '.row:is(.a, .b):hover, .row::before',
      'border: 1px solid var(--edge); background: color-mix(in srgb, var(--list-hover) 50%, transparent)',
    );
    expect(uses).toEqual([
      ['edge', { selector: '.row:is(.a, .b):hover', pseudo: '', prop: 'border', isMixed: false }],
      ['edge', { selector: '.row', pseudo: '::before', prop: 'border', isMixed: false }],
      ['list-hover', { selector: '.row:is(.a, .b):hover', pseudo: '', prop: 'background', isMixed: true }],
      ['list-hover', { selector: '.row', pseudo: '::before', prop: 'background', isMixed: true }],
    ]);
  });

  it('is split only outside brackets and quotes', () => {
    expect(split("[a=','] b, :is(c, d)", ',')).toEqual(["[a=','] b", ':is(c, d)']);
  });

  it('says when it shows, if every use is of that kind', () => {
    const at = (selector: string, pseudo = '') => ({ selector, pseudo, prop: 'color', isMixed: false });
    expect(whenOf([at('.a:hover'), at('.b:hover')])).toBe('while the pointer is on it');
    expect(whenOf([at('.a:hover'), at('.b')])).toBeNull();
    expect(whenOf([at('*', '::selection')])).toBe('on selected text');
    expect(whenOf([])).toBeNull();
  });

  it('counts only where the element really shows it', () => {
    expect(hasColor('1px solid rgb(255, 0, 0)', '#ff0000')).toBe(true);
    expect(hasColor('rgba(255, 255, 255, 0.1)', '#ffffff1a')).toBe(true);
    expect(hasColor('rgb(254, 9, 0)', '#ff0000')).toBe(false);
    expect(hasColor('none', '#ff0000')).toBe(false);
  });
});
