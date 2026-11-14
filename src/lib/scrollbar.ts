/**
 * VS Code's overlay scrollbars as a Svelte action: `<div class="list" use:scrollbar>` (base/browser/ui/scrollbar/*,
 * media/scrollbars.css, contrib/modernUI/.../roundedCorners.css and modernUI.contribution.ts).
 *
 * The element keeps scrolling natively; its own scrollbar is hidden and VS Code's is drawn over the content on its
 * edge instead: 8 px (Modern UI's size; `size` overrides it, e.g. 3 for the tab strip), a slider with 4 px corners in
 * the scrollbar slider colours. It shows while the pointer is over the element or it scrolls (fading in over 100 ms)
 * and hides {@link HIDE_AFTER} ms after the pointer leaves, fading out over 800 ms. The slider can be dragged; a click
 * on the track moves the slider there. The element's parent holds the bars, so it must be positioned (relative).
 */
import type { Action } from 'svelte/action';
import { trackPointer } from './pointer';

/** How long the scrollbar stays after the pointer leaves (scrollableElement.ts HIDE_TIMEOUT). */
const HIDE_AFTER = 500;
/** The smallest slider (scrollbarState.ts MINIMUM_SLIDER_SIZE). */
const MIN_SLIDER = 20;

/** Which way the bar scrolls and how thick it is. */
export interface ScrollbarOptions {
  /** Vertical (default) or horizontal. */
  horizontal?: boolean;
  /** Its thickness in px (Modern UI: 8). */
  size?: number;
  /** A horizontal bar at the top instead of the bottom (the editor tabs' strip). */
  top?: boolean;
}

/** Gives the element VS Code's overlay scrollbar; see the module comment. */
export const scrollbar: Action<HTMLElement, ScrollbarOptions | undefined> = (node, options = {}) => {
  const horizontal = options.horizontal ?? false;
  const size = options.size ?? 8;
  node.classList.add('scrollbar-hidden');

  const bar = document.createElement('div');
  bar.className = `overlay-scrollbar ${horizontal ? 'horizontal' : 'vertical'} invisible`;
  const slider = document.createElement('div');
  slider.className = 'slider';
  bar.append(slider);
  node.parentElement?.append(bar);

  let hideTimer = 0;
  let hovering = false;
  let dragging = false;

  function show() {
    clearTimeout(hideTimer);
    bar.classList.remove('invisible', 'fade');
    bar.classList.add('visible');
  }
  function hideLater() {
    clearTimeout(hideTimer);
    hideTimer = window.setTimeout(() => {
      if (hovering || dragging) return;
      bar.classList.remove('visible');
      bar.classList.add('invisible', 'fade');
    }, HIDE_AFTER);
  }

  /** Places the bar over the element's edge and sizes the slider; no bar when nothing overflows. */
  function layout() {
    const view = horizontal ? node.clientWidth : node.clientHeight;
    const full = horizontal ? node.scrollWidth : node.scrollHeight;
    const pos = horizontal ? node.scrollLeft : node.scrollTop;
    bar.hidden = full <= view + 1;
    if (bar.hidden) return;
    const top = node.offsetTop;
    const left = node.offsetLeft;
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
  const onLeave = () => {
    hovering = false;
    hideLater();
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
          hideLater();
        },
      },
      bar,
    );
  });
  bar.addEventListener('pointerenter', () => (hovering = true));
  bar.addEventListener('pointerleave', onLeave);

  const resize = new ResizeObserver(layout);
  resize.observe(node);
  const content = new MutationObserver(layout);
  content.observe(node, { childList: true, subtree: true });
  node.addEventListener('scroll', onScroll, { passive: true });
  node.addEventListener('pointerenter', onEnter);
  node.addEventListener('pointerleave', onLeave);
  layout();

  return {
    destroy() {
      stopDrag?.();
      clearTimeout(hideTimer);
      resize.disconnect();
      content.disconnect();
      node.removeEventListener('scroll', onScroll);
      node.removeEventListener('pointerenter', onEnter);
      node.removeEventListener('pointerleave', onLeave);
      bar.remove();
    },
  };
};
