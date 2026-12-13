<script lang="ts">
  /*
   * A section of the side bar: VS Code's view pane (base/browser/ui/splitview/paneview.*, workbench/browser/parts/views,
   * contrib/modernUI/.../paneHeaders.css, padding.css, fontRamp.css). The header is the focusable element: Enter / Space
   * toggle, Left closes, Right opens, Up / Down move to the previous / next header (paneview.ts). Its buttons show only
   * while the section is open and the pointer is over it or something in it has focus. Opening and closing animate
   * over 0.15 s on CSS ease-out (paneview.css:121-136; checked live).
   * A view's pane (src/lib/views.ts: a view dropped onto a container) is one too: `pane` names it for drops onto it,
   * `onpress` lets its header be dragged, `fill` gives its body the room it has (a view sized by its pane, not by its
   * content), and `horizontal` sets it beside the others (the bottom panel's panes: paneview.css `.pane.horizontal`,
   * a 1 px panelSection.border left of every pane but the first, and folded it is a 28 px column).
   */
  import type { Snippet } from 'svelte';
  import { toolbar } from '$lib/keys';
  import { prefersReducedMotion } from 'svelte/motion';
  import { slide } from 'svelte/transition';
  import { easeOut } from '$lib/easing';
  import { rove } from '$lib/keys';

  let {
    title,
    open = $bindable(true),
    ontoggle,
    children,
    actions,
    badge,
    pane,
    onpress,
    fill = false,
    horizontal = false,
    grow,
    min,
  }: {
    title: string;
    open?: boolean;
    /** It was opened or folded (to remember it). */
    ontoggle?: (open: boolean) => void;
    children?: Snippet;
    /** Buttons at the header's right end (VS Code's pane header actions). */
    actions?: Snippet;
    /** A count after them (VS Code's view count badge: the Extensions view's sections). */
    badge?: number;
    /** Its id for drops onto it (`data-drop-pane`, lib/viewdrag.svelte.ts). */
    pane?: string;
    /** A press on its header: the start of dragging it. */
    onpress?: (e: PointerEvent, header: HTMLElement) => void;
    /** Open, its body takes the room the pane has. */
    fill?: boolean;
    /** Beside the others rather than under them. */
    horizontal?: boolean;
    /** With `fill`, open: its share of the room (flex-grow; equal shares without it). */
    grow?: number;
    /** With `fill`, open: the least room it keeps, header and body, in px. */
    min?: number;
  } = $props();

  /** Opening and closing take this long (paneview.css:121-136). */
  const SLIDE_MS = 150;

  function set(next: boolean) {
    if (next === open) return;
    open = next;
    ontoggle?.(next);
  }

  function keydown(e: KeyboardEvent) {
    if (e.target !== e.currentTarget) return; // (keys in the header's own buttons)
    if (e.key === 'Enter' || e.key === ' ') {
      e.preventDefault();
      set(!open);
    } else if (e.key === 'ArrowLeft') {
      e.preventDefault();
      set(false);
    } else if (e.key === 'ArrowRight') {
      e.preventDefault();
      set(true);
    } else if (e.currentTarget instanceof Element) {
      rove(e, e.currentTarget.closest('.panes'), '.pane-header', {
        orientation: 'vertical',
        wrap: false,
        homeEnd: false,
      });
    }
  }
</script>

<section
  class="pane"
  class:expanded={open}
  class:fill
  class:horizontal
  data-section={title}
  data-drop-pane={pane}
  style:flex-grow={fill && open ? grow : null}
  style:min-width={fill && open && horizontal && min ? `${min}px` : null}
  style:min-height={fill && open && !horizontal && min ? `${min}px` : null}
>
  <div
    class="pane-header"
    role="button"
    tabindex="0"
    aria-expanded={open}
    onclick={() => set(!open)}
    onkeydown={keydown}
    onpointerdown={(e) => !(e.target as Element).closest('.actions') && onpress?.(e, e.currentTarget)}
  >
    <span class="codicon {open ? 'codicon-chevron-down' : 'codicon-chevron-right'}"></span>
    <h3 class="title">{title}</h3>
    {#if actions}
      <!-- svelte-ignore a11y_click_events_have_key_events, a11y_no_static_element_interactions -->
      <div
        class="actions"
        use:toolbar={{ label: `${title} actions`, tabStop: false }}
        onclick={(e) => e.stopPropagation()}
      >
        {@render actions()}
      </div>
    {/if}
    {#if badge !== undefined}<span class="count-badge">{badge}</span>{/if}
  </div>
  {#if open && children}
    <div
      class="pane-body"
      transition:slide={{ duration: prefersReducedMotion.current ? 0 : SLIDE_MS, easing: easeOut }}
    >
      {@render children()}
    </div>
  {/if}
</section>

<style>
  .pane {
    display: flex;
    flex-direction: column;
  }
  /* The header (paneview.css:25-57, padding.css:35-39, paneHeaders.css:78-101). */
  .pane-header {
    position: relative;
    height: 28px;
    line-height: 28px;
    display: flex;
    align-items: center;
    flex-shrink: 0;
    overflow: hidden;
    margin: 0 4px;
    padding-left: 4px;
    border-radius: var(--radius-s);
    background: var(--surface);
    color: var(--fg);
    cursor: pointer;
  }
  /* No hover tint: paneHeaders.css:98-101 has one, but in the side bar its 82-87 rule (the side bar's colour, also
     !important, more specific) wins, so VS Code's side bar headers never tint (checked live). */
  /* Mouse focus shows no ring; keyboard focus 2 px in (paneHeaders.css:108-119). */
  .pane-header:focus-visible {
    outline-offset: -2px;
  }
  /* The line above every section but the first, 4 px in from the header's sides (paneHeaders.css:37-63). */
  .pane:not(:first-of-type) > .pane-header::before {
    content: '';
    position: absolute;
    top: 0;
    left: 4px;
    right: 4px;
    height: 1px;
    background: var(--section-border);
    pointer-events: none;
  }
  .codicon {
    font-size: 16px;
    margin: 0 2px;
    color: var(--fg-icon); /* (icon.foreground, as every workbench codicon: checked live) */
  }
  .expanded .codicon {
    transform: translateY(1px);
  }
  .title {
    margin: 0;
    flex: 1;
    min-width: 0;
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
    font-size: 12px;
    font-weight: 600;
    text-transform: capitalize;
  }
  /* The header's buttons (paneview.css:64-84). */
  .actions {
    display: none;
    margin-left: auto;
    gap: 4px;
    padding-right: 4px;
    color: var(--fg-icon);
  }
  .pane.expanded:hover .actions,
  .pane.expanded:focus-within .actions {
    display: flex;
  }
  /* The count badge (countBadge.css, Modern UI's padding.css:336-344 and fontRamp.css:95): a 19 px pill 6 px in from
     the header's end, in the badge colours. */
  .count-badge {
    flex-shrink: 0;
    margin-left: auto;
    margin-right: 6px;
    min-width: 19px;
    height: 19px;
    padding: 4px 6px;
    box-sizing: border-box;
    border-radius: 9999px;
    font-size: 10px;
    line-height: 11px;
    text-align: center;
    background: var(--badge-bg);
    color: var(--badge-fg);
  }
  .actions + .count-badge {
    margin-left: 0;
  }
  .pane-body {
    display: flex;
    flex-direction: column;
    overflow: hidden;
  }
  .pane.fill {
    min-height: 0;
    min-width: 0;
  }
  .pane.fill.expanded {
    flex: 1 1 0;
  }
  .pane.fill > .pane-body {
    flex: 1;
    min-height: 0;
    position: relative;
  }
  /* Beside the others (paneview.css:21-61, paneview.ts style: leftBorder panelSection.border); every header has its
     line (measured live: the first's too), folded the pane is a column of its header. */
  .pane.horizontal {
    height: 100%;
  }
  .pane.horizontal:not(:first-child) {
    border-left: 1px solid var(--panel-section-border);
  }
  .pane.horizontal > .pane-header::before {
    content: '';
    position: absolute;
    top: 0;
    left: 4px;
    right: 4px;
    height: 1px;
    background: var(--panel-section-border);
    pointer-events: none;
  }
  .pane.horizontal:not(.expanded) {
    flex-direction: row;
  }
  .pane.horizontal:not(.expanded) > .pane-header {
    flex-direction: column;
    height: 100%;
    width: 28px;
    margin: 0;
    padding-left: 0;
  }
  .pane.horizontal:not(.expanded) > .pane-header > .codicon {
    margin: 2px;
  }
  .pane.horizontal:not(.expanded) > .pane-header > :not(.codicon) {
    display: none;
  }
</style>
