/*
 * Where a colour shows: the elements on the page that use one of the style sheets' values (`--list-hover`). The Theme
 * Designer marks them, so that nobody has to guess what a colour is for. The rules say which elements may use it; what an
 * element really shows says whether it does (another rule may win over that one).
 */
import { colorFrom } from './colors';
import { PARTS, SHARED, type Part } from './themes';

/** One place in the style sheets that uses a value: `prop` of what `selector` finds, or of its pseudo-element. */
export type Use = { selector: string; pseudo: string; prop: string; isMixed: boolean };

/** Splits at commas and semicolons that aren't inside brackets or quotes. */
export function split(text: string, at: ',' | ';'): string[] {
  const all = [''];
  let depth = 0;
  let quote = '';
  for (const c of text) {
    if (quote) quote = c === quote ? '' : quote;
    else if (c === '"' || c === "'") quote = c;
    else if ('([{'.includes(c)) depth++;
    else if (')]}'.includes(c)) depth--;
    if (c === at && !depth && !quote) all.push('');
    else all[all.length - 1] += c;
  }
  return all.map((it) => it.trim()).filter(Boolean);
}

/** A rule's uses, by the value: `selector` and its declarations as the style sheet has them. */
export function usesIn(selector: string, declarations: string): [value: string, use: Use][] {
  const its = split(selector, ',').map((one) => {
    const pseudo = /::[\w-]+(\([^)]*\))?$/.exec(one)?.[0] ?? '';
    return { selector: one.slice(0, one.length - pseudo.length) || '*', pseudo };
  });
  return split(declarations, ';').flatMap((line) => {
    const colon = line.indexOf(':');
    const [prop, said] = [line.slice(0, colon).trim(), line.slice(colon + 1)];
    return [...said.matchAll(/var\(\s*--([\w-]+)/g)].flatMap(([, value]) =>
      its.map((it): [string, Use] => [value, { ...it, prop, isMixed: said.includes('color-mix(') }]),
    );
  });
}

/** When a rule counts that finds nothing now, as the end of "It shows ...". */
export function whenOf(uses: readonly Use[]): string | null {
  const states: [RegExp, string][] = [
    [/:hover/, 'while the pointer is on it'],
    [/:active/, 'while it is pressed'],
    [/:focus/, 'while the keyboard is on it'],
  ];
  const said = states.find(([state]) => uses.length && uses.every(({ selector }) => state.test(selector)));
  if (said) return said[1];
  if (uses.length && uses.every(({ pseudo }) => pseudo === '::selection')) return 'on selected text';
  return null;
}

function* styleRules(rules: CSSRuleList): Generator<CSSStyleRule> {
  for (const rule of rules) {
    if (rule instanceof CSSStyleRule) yield rule;
    else if (rule instanceof CSSMediaRule && !matchMedia(rule.media.mediaText).matches) continue;
    else if ('cssRules' in rule && !(rule instanceof CSSKeyframesRule)) yield* styleRules(rule.cssRules as CSSRuleList);
  }
}

const PLACES = PARTS.flatMap(({ at }) => at ?? []).join(', ');
const SHARED_VALUES = new Set<string>(Object.values(SHARED).flat());

/** The place in the window an element is in and the part it belongs to: the nearest around it, whose shared values it gets. */
export function placeOf(element: Element): { place: Element; part: Part } | null {
  const place = element.closest(PLACES);
  const part = place && PARTS.findLast(({ at }) => at && place.matches(at));
  return part ? { place, part } : null;
}

const COLORS = /rgba?\([^)]*\)/g;
const near = (a: number, b: number, by: number) => Math.abs(a - b) <= by;

/** Whether what the browser computed for a property has the colour in it. */
export function hasColor(computed: string, wanted: string): boolean {
  const it = colorFrom(wanted);
  if (!it) return true; // (one that is mixed out of others: the rule alone has to do)
  return (computed.match(COLORS) ?? []).some((text) => {
    const c = colorFrom(text);
    return (
      !!c &&
      near(c.alpha, it.alpha, 0.01) &&
      near(c.red, it.red, 1) &&
      near(c.green, it.green, 1) &&
      near(c.blue, it.blue, 1)
    );
  });
}

/** Whether the element has a line there at all: a border without a width has a colour too. */
function hasLine(style: CSSStyleDeclaration, prop: string): boolean {
  if (prop.startsWith('outline')) return style.outlineStyle !== 'none' && style.outlineWidth !== '0px';
  if (!prop.startsWith('border') || prop.includes('radius')) return true;
  const side = /^border-(top|right|bottom|left)/.exec(prop)?.[1];
  const sides = side ? [side] : ['top', 'right', 'bottom', 'left'];
  return sides.some((it) => style.getPropertyValue(`border-${it}-width`) !== '0px');
}

const hasText = (element: Element) =>
  element.classList.contains('codicon') ||
  [...element.childNodes].some((node) => node.nodeType === Node.TEXT_NODE && node.nodeValue?.trim());

/** What the page's style sheets use, read once for {@link Uses.of}. */
export class Uses {
  #by = new Map<string, Use[]>();
  /** The rules that set a text's colour, to tell where one is handed on and where another begins. */
  #textRules: Use[] = [];

  constructor() {
    for (const sheet of document.styleSheets)
      for (const rule of styleRules(sheet.cssRules)) {
        for (const [value, use] of usesIn(rule.selectorText, rule.style.cssText)) {
          const all = this.#by.get(value);
          if (all) all.push(use);
          else this.#by.set(value, [use]);
        }
        if (rule.style.color && rule.style.color !== 'inherit')
          for (const selector of split(rule.selectorText, ','))
            if (!selector.includes('::')) this.#textRules.push({ selector, pseudo: '', prop: 'color', isMixed: false });
      }
  }

  /** All uses of the value, also under another name it is given on the way (`--glass-color: var(--menu-bg)`). */
  of(value: string, seen = new Set<string>()): Use[] {
    if (seen.has(value)) return [];
    seen.add(value);
    return (this.#by.get(value) ?? []).flatMap((use) =>
      use.prop.startsWith('--') ? this.of(use.prop.slice(2), seen) : [use],
    );
  }

  /** The elements that show the part's value now. */
  shown(part: Part, value: string): Element[] {
    const found = new Set<Element>();
    const isShared = part.at !== null && SHARED_VALUES.has(value);
    const isIts = (element: Element) => !isShared || placeOf(element)?.part === part;
    const uses = this.of(value);
    const texts = new Set(uses.filter(({ prop }) => prop === 'color').map(({ selector }) => selector));
    const others = this.#textRules.filter(({ selector }) => !texts.has(selector)).map(({ selector }) => selector);
    const otherText = others.join(', ');
    for (const { selector, pseudo, prop, isMixed } of uses) {
      for (const element of document.querySelectorAll(selector)) {
        if (found.has(element) || !isIts(element) || !element.checkVisibility()) continue;
        const wanted = getComputedStyle(element).getPropertyValue(`--${value}`).trim();
        if (/^(transparent|#[\da-f]{6}00)$/i.test(wanted)) continue;
        const style = getComputedStyle(element, pseudo || null);
        if (pseudo && style.content === 'none' && pseudo !== '::placeholder') continue;
        if (!hasLine(style, prop)) continue;
        const computed = style.getPropertyValue(prop);
        if (computed && !isMixed && !hasColor(computed, wanted)) continue;
        if (prop !== 'color' || pseudo) found.add(element);
        else this.#text(element, wanted, isIts, otherText, found);
      }
    }
    return [...found];
  }

  /** The texts in `from` that got its colour handed on. */
  #text(from: Element, wanted: string, isIts: (it: Element) => boolean, others: string, found: Set<Element>) {
    if (hasText(from)) found.add(from);
    for (const child of from.children) {
      if (found.has(child) || !isIts(child) || (others && child.matches(others))) continue;
      if (hasColor(getComputedStyle(child).color, wanted)) this.#text(child, wanted, isIts, others, found);
    }
  }
}

export type Box = { left: number; top: number; width: number; height: number };

/** The part of the element that can be seen: nothing of it when it is scrolled away, or outside the window. */
export function boxOf(element: Element): Box | null {
  if (!element.checkVisibility({ opacityProperty: true, visibilityProperty: true })) return null;
  let { left, top, right, bottom } = element.getBoundingClientRect();
  const cut = (by: { left: number; top: number; right: number; bottom: number }) => {
    [left, top] = [Math.max(left, by.left), Math.max(top, by.top)];
    [right, bottom] = [Math.min(right, by.right), Math.min(bottom, by.bottom)];
  };
  cut({ left: 0, top: 0, right: innerWidth, bottom: innerHeight });
  for (let around = element.parentElement; around; around = around.parentElement)
    if (getComputedStyle(around).overflow !== 'visible') cut(around.getBoundingClientRect());
  return right - left >= 1 && bottom - top >= 1 ? { left, top, width: right - left, height: bottom - top } : null;
}
