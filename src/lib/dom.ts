/**
 * Small DOM helpers the components share.
 */
import { tick } from 'svelte';
import { log } from './log';

/** Scrolls the element in `container` that matches `selector` into view (as little as needed), after the DOM updates. */
export async function reveal(container: ParentNode | null | undefined, selector: string): Promise<void> {
  await tick();
  container?.querySelector(selector)?.scrollIntoView({ block: 'nearest' });
}

/**
 * Whether a key press comes from a text field, where the app's shortcuts are left alone. A field inside an element
 * marked `data-shortcuts` takes them anyway (the find box: Ctrl+F there selects its text again).
 */
export function fromTextField(e: Event): boolean {
  const target = e.target;
  return (
    target instanceof Element &&
    target.closest('input, textarea, [contenteditable="true"]') !== null &&
    target.closest('[data-shortcuts]') === null
  );
}

/** Puts `text` on the clipboard (the menus' Copy entries); a failure is only logged, as VS Code's is. */
export async function copyText(text: string): Promise<void> {
  try {
    await navigator.clipboard.writeText(text);
  } catch (e) {
    log.warn(`copying failed: ${e}`);
  }
}
