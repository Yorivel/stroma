// @vitest-environment happy-dom
import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest';
import { toolbar } from './keys';

/** A toolbar of buttons a, b, c (b disabled when asked), as the panel's strip has. */
function make(disabled = '') {
  document.body.innerHTML = `<div id="bar">${['a', 'b', 'c']
    .map((n) => `<button id="${n}"${n === disabled ? ' disabled' : ''}></button>`)
    .join('')}</div>`;
  const bar = document.getElementById('bar')!;
  toolbar({ label: 'Test actions' })(bar);
  return { bar, get: (id: string) => document.getElementById(id)! };
}

const press = (key: string) =>
  document.activeElement!.dispatchEvent(new KeyboardEvent('keydown', { key, bubbles: true, cancelable: true }));

describe("toolbars, as VS Code's action bar", () => {
  // (happy-dom lays nothing out: every button counts as shown)
  beforeEach(() => {
    vi.spyOn(Element.prototype, 'getClientRects').mockReturnValue([{}] as unknown as DOMRectList);
  });
  afterEach(() => vi.restoreAllMocks());

  it('is one Tab stop, named', () => {
    const { bar, get } = make();
    expect(bar.getAttribute('role')).toBe('toolbar');
    expect(bar.getAttribute('aria-label')).toBe('Test actions');
    expect(['a', 'b', 'c'].map((id) => get(id).tabIndex)).toEqual([0, -1, -1]);
  });

  it('moves with the arrows, wrapping, and keeps the stop on the button used last', () => {
    const { get } = make();
    get('a').focus();
    press('ArrowLeft');
    expect(document.activeElement).toBe(get('c'));
    press('ArrowRight');
    expect(document.activeElement).toBe(get('a'));
    press('End');
    expect(document.activeElement).toBe(get('c'));
    expect(['a', 'b', 'c'].map((id) => get(id).tabIndex)).toEqual([-1, -1, 0]);
  });

  it('skips disabled buttons', () => {
    const { get } = make('b');
    get('a').focus();
    press('ArrowRight');
    expect(document.activeElement).toBe(get('c'));
  });

  it('can leave Tab out entirely (pane header actions)', () => {
    const { bar, get } = make();
    toolbar({ tabStop: false })(bar); // (the attachment running again, its argument changed)
    expect(['a', 'b', 'c'].map((id) => get(id).tabIndex)).toEqual([-1, -1, -1]);
  });
});
