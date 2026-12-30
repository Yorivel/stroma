/**
 * Text put together by an input method (Japanese, Chinese, Korean): until a word is confirmed, its Enter, Escape, Tab and
 * arrow keys belong to the input method's own list. Stroma's fields and shortcuts would take them as theirs, so a name
 * would be saved half written.
 */

/** Whether a key goes to the input method (229: the first key of a word, which comes before `isComposing` is set). */
const isComposing = (e: KeyboardEvent) => e.isComposing || e.keyCode === 229;

/** Keeps such keys from every handler of the page. Called once, before any of them is there; the editor has its own way
 *  with them and gets them as always. */
export function leaveComposingAlone(page: Window = window) {
  const keydown = (e: KeyboardEvent) => {
    if (isComposing(e) && !(e.target instanceof Element && e.target.closest('.monaco-editor')))
      e.stopImmediatePropagation();
  };
  page.addEventListener('keydown', keydown, true);
  return () => page.removeEventListener('keydown', keydown, true);
}
