// @vitest-environment happy-dom
import { afterEach, describe, expect, it, vi } from 'vitest';
import { leaveComposingAlone } from './composing.ts';

let stop = () => {};
afterEach(() => {
  stop();
  document.body.innerHTML = '';
});

/** Presses Enter in a field in `parent`; what its handler and the page's got. */
function press(init: KeyboardEventInit, parent = '') {
  stop = leaveComposingAlone();
  document.body.innerHTML = `<div class="${parent}"><input /></div>`;
  const input = document.querySelector('input')!;
  const [field, page] = [vi.fn(), vi.fn()];
  input.addEventListener('keydown', field);
  window.addEventListener('keydown', page, { capture: true, once: true });
  const e = new KeyboardEvent('keydown', { key: 'Enter', bubbles: true, cancelable: true, ...init });
  input.dispatchEvent(e);
  window.removeEventListener('keydown', page, true);
  return { field: field.mock.calls.length, page: page.mock.calls.length, prevented: e.defaultPrevented };
}

describe('keys while a word is put together', () => {
  it('reach neither the field nor the shortcuts, and still do their work in the text', () => {
    expect(press({ isComposing: true })).toEqual({ field: 0, page: 0, prevented: false });
    stop();
    expect(press({ keyCode: 229 })).toEqual({ field: 0, page: 0, prevented: false });
  });

  it('are as always otherwise, and in the editor', () => {
    expect(press({})).toEqual({ field: 1, page: 1, prevented: false });
    stop();
    expect(press({ isComposing: true }, 'monaco-editor')).toEqual({ field: 1, page: 1, prevented: false });
  });
});
