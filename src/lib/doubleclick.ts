const WORDED = '.extension-action, .monaco-button';

/**
 * A double click acts on one button. When the first click makes the list move up (an install that is over at once), the
 * second lands on what is under the pointer by then, which nobody aimed at: it is dropped. Only on buttons with a word on
 * them (Install, Delete): a row of tabs or notifications is closed with quick clicks on purpose.
 */
export function oneButton(): (e: MouseEvent) => void {
  let first: Element | null = null;
  return (e) => {
    const button = e.target instanceof Element ? e.target.closest('button, [role="button"]') : null;
    if (e.detail <= 1) first = button;
    else if (button?.matches(WORDED) && button !== first) {
      e.preventDefault();
      e.stopImmediatePropagation();
    }
  };
}
