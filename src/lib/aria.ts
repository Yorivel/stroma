/**
 * What a screen reader is told besides what has the focus (base/browser/ui/aria/aria.ts `status`): something that
 * happened to a row the reader is on, and that is otherwise only seen.
 */

let region: HTMLElement | undefined;

/** Says `message` once what is being read has ended. */
export function say(message: string) {
  if (!region?.isConnected) {
    region = document.createElement('div');
    region.className = 'aria-container';
    region.setAttribute('role', 'status');
    document.body.append(region);
  }
  // (the same words again are said only when the text changes: aria.ts insertMessage)
  region.textContent = region.textContent === message ? `${message}\u00a0` : message;
}
