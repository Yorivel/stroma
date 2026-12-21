/**
 * VS Code's overlay scrollbars as an attachment: `<div class="list" {@attach scrollbar()}>` (base/browser/ui/scrollbar/*,
 * media/scrollbars.css, contrib/modernUI/.../roundedCorners.css and modernUI.contribution.ts).
 *
 * The element's own scrollbar is hidden and VS Code's is drawn over the content on its edge instead: 8 px (Modern UI's
 * size; `size` overrides it, e.g. 3 for the tab strip), a slider with 4 px corners in the scrollbar slider colours.
 * As in scrollableElement.ts: it shows while the pointer is over the element (fading in over 100 ms) and starts
 * fading out (800 ms) the moment the pointer leaves; a scroll without the pointer over it shows it for
 * {@link HIDE_AFTER} ms, and so does a change of what scrolls, the element's size or its content's (`_onDidScroll`
 * runs on scroll dimension changes too: the palette opening, a side bar section folding). The slider can be dragged; a click on the track moves the slider there. While scrolled away
 * from the top, a 3 px shadow lies under the top edge (`shadow: false` drops it, as the tab strip and breadcrumbs do).
 *
 * The wheel scrolls as VS Code's does, not as the browser's: {@link WHEEL_STEP} px per notch (Windows' "lines to
 * scroll" setting doesn't apply), the stronger axis only, Shift for sideways, Alt five times as far; a horizontal bar
 * turns the wheel sideways (the tab strip's `scrollYToX`). `smooth` glides there over that many ms, ease-out cubic
 * (the side bar's split view: 125); lists jump. `hidden` keeps the bar from showing, the scrolling and shadow stay
 * (a page without one). The element's parent holds the bar and shadow, so it must be positioned (relative).
 */
import type { Action } from 'svelte/action';
import { trackPointer } from './pointer';
import { attachment } from './attach';

/** How long the scrollbar stays after a scroll without the pointer over it (scrollableElement.ts HIDE_TIMEOUT). */
const HIDE_AFTER = 500;
/** The smallest slider (scrollbarState.ts MINIMUM_SLIDER_SIZE). */
const MIN_SLIDER = 20;
/** Pixels per wheel notch (scrollableElement.ts SCROLL_WHEEL_SENSITIVITY; a notch is wheelDelta 120). */
const WHEEL_STEP = 50;
/** How much farther the wheel goes with Alt held (fastScrollSensitivity's default). */
const FAST_SCROLL = 5;

/** Which way the bar scrolls, how thick it is, and how it behaves (see the module comment). */
export interface ScrollbarOptions {
  /** Vertical (default) or horizontal. */
  horizontal?: boolean;
  /** Its thickness in px (Modern UI: 8). */
  size?: number;
  /** A horizontal bar at the top instead of the bottom (the editor tabs' strip). */
  top?: boolean;
  /** The shadow under the top edge while scrolled (default on). */
  shadow?: boolean;
  /** Wheel scrolls glide over this many ms (0, the default: they jump). */
  smooth?: number;
  /** The bar never shows (the element still scrolls, with its shadow). */
  hidden?: boolean;
}

/** One wheel event as VS Code reads it (mouseEvent.ts StandardWheelEvent): notches, positive = up / left. */
function wheelSteps(e: WheelEvent): [x: number, y: number] {
  const w = e as WheelEvent & { wheelDeltaX?: number; wheelDeltaY?: number };
  const line = e.deltaMode === 1; // (WheelEvent.DOM_DELTA_LINE)
  const y = w.wheelDeltaY !== undefined ? w.wheelDeltaY / 120 : line ? -e.deltaY : -e.deltaY / 40;
  const x = w.wheelDeltaX !== undefined ? w.wheelDeltaX / 120 : line ? -e.deltaX : -e.deltaX / 40;
  return [x, y];
}

/** The pixels a wheel event scrolls, positive = down / right, or 0 (scrollableElement.ts `_onMouseWheel`). */
export function wheelDistance(e: WheelEvent, horizontal: boolean): number {
  let [x, y] = wheelSteps(e);
  if (Math.abs(y) >= Math.abs(x)) x = 0;
  else y = 0;
  if ((horizontal || e.shiftKey) && !x) [x, y] = [y, 0];
  const steps = (horizontal ? x : y) * (e.altKey ? FAST_SCROLL : 1);
  if (!steps) return 0;
  const px = WHEEL_STEP * steps;
  // (less than a pixel still scrolls one, as VS Code rounds away from zero)
  return -(px < 0 ? Math.floor(px) : Math.ceil(px));
}

/** The ease-out cubic of VS Code's smooth scrolling (scrollable.ts). */
const easeOutCubic = (t: number) => 1 - Math.pow(1 - t, 3);

/** Gives the element VS Code's overlay scrollbar; see the module comment. */
const scrollbarAction: Action<HTMLElement, ScrollbarOptions | undefined> = (node, options = {}) => {
  const horizontal = options.horizontal ?? false;
  const size = options.size ?? 8;
  // (the browser's own bar hidden by an inline style: a class would go as soon as Svelte sets the element's classes
  // again, as Tree.svelte's `scrolled` does on the first scroll, and the browser's bar would show beside this one)
  node.style.setProperty('scrollbar-width', 'none');

  const bar = document.createElement('div');
  bar.className = `overlay-scrollbar ${horizontal ? 'horizontal' : 'vertical'} invisible`;
  const slider = document.createElement('div');
  slider.className = 'slider';
  bar.append(slider);
  node.parentElement?.append(bar);
  const shadow = options.shadow === false || horizontal ? null : document.createElement('div');
  if (shadow) {
    shadow.className = 'scroll-shadow';
    node.parentElement?.append(shadow);
  }

  let hideTimer = 0;
  let hovering = false;
  let dragging = false;

  function show() {
    clearTimeout(hideTimer);
    if (options.hidden) return;
    bar.classList.remove('invisible', 'fade');
    bar.classList.add('visible');
  }
  /** Fades out now, unless the pointer is over it or the slider is held (scrollableElement.ts `_hide`). */
  function hide() {
    clearTimeout(hideTimer);
    if (hovering || dragging || !bar.classList.contains('visible')) return;
    bar.classList.remove('visible');
    bar.classList.add('invisible', 'fade');
  }
  /** Fades out {@link HIDE_AFTER} ms from now (`_scheduleHide`): after a scroll the pointer isn't over. */
  function hideLater() {
    clearTimeout(hideTimer);
    if (!hovering && !dragging) hideTimer = window.setTimeout(hide, HIDE_AFTER);
  }

  /** The scroll dimensions at the last layout (visible size, content size): a change reveals the bar. */
  let dims = '';
  /** Places the bar over the element's edge and sizes the slider; no bar when nothing overflows. A change of the
   *  scroll dimensions shows it for {@link HIDE_AFTER} ms, as a scroll does. */
  function layout() {
    const view = horizontal ? node.clientWidth : node.clientHeight;
    const full = horizontal ? node.scrollWidth : node.scrollHeight;
    const now = `${view}x${full}`;
    const resized = now !== dims;
    dims = now;
    const pos = horizontal ? node.scrollLeft : node.scrollTop;
    const top = node.offsetTop;
    const left = node.offsetLeft;
    if (shadow) {
      shadow.classList.toggle('top', node.scrollTop > 0);
      shadow.style.cssText = `top:${top}px; left:${left + 3}px; width:${Math.max(0, node.clientWidth - 3)}px`;
    }
    bar.hidden = full <= view + 1;
    if (bar.hidden) return;
    if (horizontal) {
      bar.style.cssText = `left:${left}px; width:${view}px; height:${size}px; top:${options.top ? top : top + node.clientHeight - size}px`;
    } else {
      bar.style.cssText = `top:${top}px; height:${view}px; width:${size}px; left:${left + node.clientWidth - size}px`;
    }
    const length = Math.max(MIN_SLIDER, (view * view) / full);
    const at = ((view - length) * pos) / (full - view);
    slider.style.cssText = horizontal
      ? `left:${at}px; width:${length}px; height:100%`
      : `top:${at}px; height:${length}px; width:100%`;
    if (resized) {
      show();
      hideLater();
    }
  }

  const onScroll = () => {
    layout();
    show();
    hideLater();
  };
  const onEnter = () => {
    hovering = true;
    layout();
    show();
  };
  // (the bar lies over the element but isn't inside it: moving between the two isn't leaving)
  const onLeave = (e: PointerEvent) => {
    const to = e.relatedTarget as Node | null;
    if (to && (node.contains(to) || bar.contains(to))) return;
    hovering = false;
    hide();
  };

  // The wheel: VS Code's distance, axis rules and modifiers; a glide when `smooth` is set (SmoothScrollingOperation:
  // from where it is now, 10 ms already gone, ease-out cubic; a new notch mid-glide continues from its target).
  let glide = 0;
  let glideTo: number | null = null;
  const onWheel = (e: WheelEvent) => {
    const px = wheelDistance(e, horizontal);
    if (!px) return;
    e.preventDefault();
    const max = horizontal ? node.scrollWidth - node.clientWidth : node.scrollHeight - node.clientHeight;
    const now = horizontal ? node.scrollLeft : node.scrollTop;
    const to = Math.max(0, Math.min(max, (glideTo ?? now) + px));
    const set = (v: number) => (horizontal ? (node.scrollLeft = v) : (node.scrollTop = v));
    const duration = options.smooth ?? 0;
    cancelAnimationFrame(glide);
    glideTo = null;
    if (!duration) {
      set(to);
      return;
    }
    const start = performance.now() - 10;
    glideTo = to;
    const step = (time: number) => {
      const t = Math.min(1, (time - start) / (duration + 10));
      set(now + (to - now) * easeOutCubic(t));
      if (t < 1) glide = requestAnimationFrame(step);
      else glideTo = null;
    };
    glide = requestAnimationFrame(step);
  };

  // Dragging the slider; a click on the track puts the slider's middle there.
  function scrollTo(clientPos: number, grabAt: number) {
    const r = bar.getBoundingClientRect();
    const view = horizontal ? node.clientWidth : node.clientHeight;
    const full = horizontal ? node.scrollWidth : node.scrollHeight;
    const length = Math.max(MIN_SLIDER, (view * view) / full);
    const offset = clientPos - (horizontal ? r.left : r.top) - grabAt;
    const ratio = Math.max(0, Math.min(1, offset / Math.max(1, view - length)));
    if (horizontal) node.scrollLeft = ratio * (full - view);
    else node.scrollTop = ratio * (full - view);
  }
  let stopDrag: (() => void) | null = null;
  bar.addEventListener('pointerdown', (e) => {
    if (e.button !== 0) return;
    e.preventDefault();
    const s = slider.getBoundingClientRect();
    const client = horizontal ? e.clientX : e.clientY;
    const onSlider = e.target === slider;
    const grabAt = onSlider ? client - (horizontal ? s.left : s.top) : (horizontal ? s.width : s.height) / 2;
    if (!onSlider) scrollTo(client, grabAt);
    dragging = true;
    slider.classList.add('active');
    stopDrag = trackPointer(
      e,
      {
        move: (ev) => scrollTo(horizontal ? ev.clientX : ev.clientY, grabAt),
        end: () => {
          stopDrag = null;
          dragging = false;
          slider.classList.remove('active');
          hide();
        },
      },
      bar,
    );
  });
  bar.addEventListener('pointerenter', () => (hovering = true));
  bar.addEventListener('pointerleave', onLeave);
  bar.addEventListener('wheel', onWheel, { passive: false });

  const resize = new ResizeObserver(layout);
  resize.observe(node);
  const content = new MutationObserver(layout);
  content.observe(node, { childList: true, subtree: true });
  node.addEventListener('scroll', onScroll, { passive: true });
  node.addEventListener('pointerenter', onEnter);
  node.addEventListener('pointerleave', onLeave);
  node.addEventListener('wheel', onWheel, { passive: false });
  layout();

  return {
    destroy() {
      stopDrag?.();
      clearTimeout(hideTimer);
      cancelAnimationFrame(glide);
      resize.disconnect();
      content.disconnect();
      node.removeEventListener('scroll', onScroll);
      node.removeEventListener('pointerenter', onEnter);
      node.removeEventListener('pointerleave', onLeave);
      node.removeEventListener('wheel', onWheel);
      bar.remove();
      shadow?.remove();
    },
  };
};

export const scrollbar = attachment(scrollbarAction);
