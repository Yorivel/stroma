/**
 * Finding text in a page made of elements (a mod's, a collection's, the release notes): its text as one string, and the
 * places in it as DOM ranges, which CSS highlights paint without touching the page (app.css `::highlight`).
 */
import { ranges } from './find';

/** The nearest element that starts its own line. */
function blockOf(node: Node): Element | null {
  let at = node.parentElement;
  while (at && getComputedStyle(at).display.startsWith('inline')) at = at.parentElement;
  return at;
}

/** Where `regex` matches in the text `page` shows, in order; not across two paragraphs. */
export function findIn(page: Element, regex: RegExp): Range[] {
  const walker = document.createTreeWalker(page, NodeFilter.SHOW_TEXT);
  const nodes: { node: Node; start: number }[] = [];
  let text = '';
  let block: Element | null = null;
  while (walker.nextNode()) {
    const node = walker.currentNode;
    if (!node.nodeValue?.trim() || !node.parentElement?.checkVisibility()) continue;
    const own = blockOf(node);
    if (own !== block) text += '\n';
    block = own;
    nodes.push({ node, start: text.length });
    text += node.nodeValue;
  }
  const place = (at: number) => {
    const { node, start } = nodes.findLast((n) => n.start <= at)!;
    return [node, Math.min(at - start, node.nodeValue!.length)] as const;
  };
  return ranges(text, regex)
    .filter((m) => !text.slice(m.start, m.end).includes('\n'))
    .map((m) => {
      const range = new Range();
      range.setStart(...place(m.start));
      const [node, offset] = place(m.end - 1);
      range.setEnd(node, offset + 1);
      return range;
    });
}

/** The highlight `name` (all pages share it). */
function highlight(name: string): Highlight {
  let found = CSS.highlights.get(name);
  if (!found) CSS.highlights.set(name, (found = new Highlight()));
  return found;
}

/** Paints a page's matches, `current` apart; the answer takes them off again. */
export function paint(matches: Range[], current: Range | undefined): () => void {
  const [all, one] = [highlight('find-match'), highlight('find-current')];
  one.priority = 1;
  for (const m of matches) all.add(m);
  if (current) one.add(current);
  return () => {
    for (const m of matches) all.delete(m);
    if (current) one.delete(current);
  };
}
