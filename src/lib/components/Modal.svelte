<script lang="ts">
  /*
   * VS Code's modal editor (workbench/browser/parts/editor/modalEditorPart.ts, media/modalEditorPart.css, VS Code
   * 1.147's `workbench.editor.useModal: "some"`): Settings and, later, Keyboard Shortcuts open in a window-sized card
   * over the workbench instead of a tab. Measured live 2026-11-21.
   *
   * A backdrop (50% black) covers the whole window, title bar included; the window's own buttons stay usable, dimmed
   * (hostService.setWindowDimmed: their colours halved, see TitleBar). The card is 80% of the window (at most 1400 x 900;
   * the height counted below the title bar), centred, never above the title bar: 8 px corners, a 1 px border (Modern
   * UI's card border, `--surface-border`), the large shadow. Its header is 32 px in the title bar's colours: the icon
   * and the title (12 px semibold), the content's own actions, a separator, then the modal's (Close).
   * Escape (unless the content used it) or a press on the backdrop closes it.
   * Tab stays inside; the window's shortcuts are held back meanwhile (Command.inModal); focus goes back on closing.
   * The header drags the card (the grabbing cursor meanwhile); its edges and corners resize it (VS Code's sashes:
   * 4 px, lit after resting on them; a double-click puts that side's size back). Where it was left and its size are
   * kept for the next opening (`place`, saved in State.toml as VS Code keeps them).
   * Maximize (its button, or a double-click on the header) fills the window but for 8 px each side, below the title
   * bar; it can't be dragged or resized then, and putting it back brings back its place and size.
   */
  import type { Snippet } from 'svelte';
  import Guard from './Guard.svelte';
  import { getCurrentWindow } from '@tauri-apps/api/window';
  import { trapTab } from '#lib/dom.ts';
  import { holdFocus } from '#lib/focus.ts';
  import { hover } from '#lib/hover.ts';
  import { pressOf } from '#lib/keybindings.ts';
  import { trackPointer } from '#lib/pointer.ts';
  import { sash } from '#lib/sash.ts';
  import type { ModalPlace } from '#lib/types.ts';

  /** A button in the modal's header. */
  export interface ModalAction {
    /** Codicon name. */
    icon: string;
    /** Its name (tooltip and accessible name). */
    label: string;
    run: () => void;
  }

  /** Where the content is in a list that can be gone through (IModalEditorNavigation). */
  export interface ModalNavigation {
    /** Its place, from 0, and how many there are. */
    current: number;
    total: number;
    go: (to: number) => void;
  }

  let {
    title,
    icon,
    navigation,
    actions = [],
    place = $bindable(),
    onclose,
    children,
  }: {
    /** The header's title (VS Code: the editor's name). */
    title: string;
    /** The header's codicon, before the title. */
    icon: string;
    /** Previous and Next with "3 of 12" between them, and Alt+Up / Alt+Down; not shown for a list of one. */
    navigation?: ModalNavigation;
    /** The content's own header buttons (Settings: Open Settings (TOML)), left of the separator. */
    actions?: ModalAction[];
    /** Where it was dragged and the size it was given; missing (or a pair missing): centred, the default size. */
    place?: ModalPlace;
    onclose: () => void;
    children?: Snippet;
  } = $props();

  /** The default size (modalEditorPart.ts): 80% of the window, at most 1400 x 900. */
  const SHARE = 0.8;
  const MAX_WIDTH = 1400;
  const MAX_HEIGHT = 900;
  /** Maximised, the card leaves this much of the window free across (MODAL_MAXIMIZED_PADDING). */
  const MAXIMIZED_PADDING = 16;
  /** The smallest size a resize leaves (MODAL_MIN_WIDTH / HEIGHT). */
  const MIN_WIDTH = 400;
  const MIN_HEIGHT = 300;
  /** A dragged card snaps to the centre within this many px (MODAL_SNAP_THRESHOLD). */
  const SNAP = 20;
  let windowWidth = $state(window.innerWidth);
  let windowHeight = $state(window.innerHeight);
  let titleHeight = $state(0);
  let part: HTMLElement;

  // (VS Code's layoutService.mainContainerOffset.top: the title bar's height; the card stays below it)
  $effect(() => {
    titleHeight = parseFloat(getComputedStyle(document.documentElement).getPropertyValue('--title-height')) || 0;
  });

  let dragging = $state(false);

  // (layoutModal: a saved size and place are kept inside the window and below the title bar, also when the window
  // gets smaller; the saved values stay as they were)
  const maximized = $derived(!!place?.maximized);

  const box = $derived.by(() => {
    const below = Math.max(windowHeight - titleHeight, 0);
    const standard = {
      width: Math.min(windowWidth * SHARE, MAX_WIDTH, windowWidth),
      height: Math.min(below * SHARE, MAX_HEIGHT, below),
    };
    // (maximised: the window less 8 px each side, below the title bar and as far from the bottom)
    const width = maximized
      ? Math.max(windowWidth - MAXIMIZED_PADDING, 0)
      : place?.width
        ? clamp(Math.min(place.width, windowWidth), MIN_WIDTH, windowWidth)
        : standard.width;
    const height = maximized
      ? Math.max(below - Math.max(titleHeight, MAXIMIZED_PADDING), 0)
      : place?.height
        ? clamp(Math.min(place.height, below), MIN_HEIGHT, below)
        : standard.height;
    const centre = { left: (windowWidth - width) / 2, top: Math.max(titleHeight, (windowHeight - height) / 2) };
    const at = !maximized &&
      place?.left !== undefined &&
      place.top !== undefined && {
        left: clamp(place.left, 0, windowWidth - width),
        top: clamp(place.top, titleHeight, titleHeight + below - height),
      };
    return { width, height, below, standard, centre, ...(at || centre) };
  });

  /** A place from its place, size and maximised state, each left out (undefined) when at its default; nothing left:
   *  undefined. */
  function placed(
    at?: { left: number; top: number },
    size?: { width: number; height: number },
    maximized = false,
  ): ModalPlace | undefined {
    // (whole pixels, as State.toml keeps them)
    const next: ModalPlace = Object.fromEntries(Object.entries({ ...at, ...size }).map(([k, v]) => [k, Math.round(v)]));
    if (maximized) next.maximized = true;
    return Object.keys(next).length ? next : undefined;
  }
  /** Within a pixel (the saved values are whole, the default place and size need not be). */
  const near = (a: number, b: number) => Math.abs(a - b) < 1;
  const sizeOf = (p?: ModalPlace) => (p?.width ? { width: p.width, height: p.height ?? 0 } : undefined);
  const atOf = (p?: ModalPlace) => (p?.left !== undefined ? { left: p.left, top: p.top ?? 0 } : undefined);

  /** `v` kept between `min` and `max` (`min` wins when there is no room). */
  const clamp = (v: number, min: number, max: number) => Math.max(min, Math.min(Math.max(min, max), v));

  /** Dragging the header moves the card (modalEditorPart.ts): left button, not on its buttons; within 20 px of the
   *  centre it snaps there, and a card left there is centred again from then on. */
  function drag(e: PointerEvent) {
    if (maximized || e.button !== 0 || (e.target as Element).closest('button')) return;
    e.preventDefault(); // (no text selection)
    const start = { x: e.clientX, y: e.clientY, left: box.left, top: box.top };
    dragging = true;
    trackPointer(
      e,
      {
        move: (ev) => {
          const { width, height, centre } = box;
          let left = clamp(start.left + ev.clientX - start.x, 0, windowWidth - width);
          let top = clamp(start.top + ev.clientY - start.y, titleHeight, windowHeight - height);
          if (Math.abs(left - centre.left) < SNAP && Math.abs(top - centre.top) < SNAP)
            [left, top] = [centre.left, centre.top];
          place = placed({ left, top }, sizeOf(place));
        },
        end: () => {
          dragging = false;
          if (near(box.left, box.centre.left) && near(box.top, box.centre.top))
            place = placed(undefined, sizeOf(place));
        },
      },
      e.currentTarget as Element,
    );
  }

  /** Which edges a handle moves: n, e, s, w, or two of them at a corner. */
  type Edges = { n?: boolean; e?: boolean; s?: boolean; w?: boolean };
  const EDGES: { name: string; edges: Edges; cursor: string }[] = [
    { name: 'n', edges: { n: true }, cursor: 'ns-resize' },
    { name: 'e', edges: { e: true }, cursor: 'ew-resize' },
    { name: 's', edges: { s: true }, cursor: 'ns-resize' },
    { name: 'w', edges: { w: true }, cursor: 'ew-resize' },
  ];
  const CORNERS: { name: string; edges: Edges; cursor: string }[] = [
    { name: 'nw', edges: { n: true, w: true }, cursor: 'nwse-resize' },
    { name: 'ne', edges: { n: true, e: true }, cursor: 'nesw-resize' },
    { name: 'se', edges: { s: true, e: true }, cursor: 'nwse-resize' },
    { name: 'sw', edges: { s: true, w: true }, cursor: 'nesw-resize' },
  ];

  /** The card as a resize started, and as it is now. */
  let resizeFrom = { left: 0, top: 0, width: 0, height: 0 };
  let resizeNow = { ...resizeFrom };

  /** Resizing by `edges` (ResizableHTMLElement and modalEditorPart.ts onDidResize): the size stays between the
   *  smallest and what the window has room for, the card inside the window, the opposite edges where they were.
   *  A corner moves its two edges one after the other, as VS Code's two sashes report: the side one first, then the
   *  top or bottom one, which takes the left edge as it was at the start. So a corner pulled past the window's left
   *  edge also pushes the right one out, as in VS Code. */
  function resize(edges: Edges, dx: number, dy: number) {
    const across = edges.e ? dx : edges.w ? -dx : 0;
    const down = edges.s ? dy : edges.n ? -dy : 0;
    const sides: Edges[] = [
      { e: edges.e, w: edges.w },
      { n: edges.n, s: edges.s },
    ].filter((one) => Object.values(one).some(Boolean));
    for (const one of sides) {
      const from = resizeFrom;
      let width = clamp(from.width + across, MIN_WIDTH, windowWidth);
      let height = clamp(from.height + down, MIN_HEIGHT, box.below);
      let left = one.w ? from.left - (width - from.width) : from.left;
      let top = one.n ? from.top - (height - from.height) : from.top;
      if (left < 0) [width, left] = [width + left, 0];
      if (top < titleHeight) [height, top] = [height + top - titleHeight, titleHeight];
      width = Math.min(width, windowWidth - left);
      height = Math.min(height, windowHeight - top);
      resizeNow = { ...resizeNow, width, height, ...(one.w && { left }), ...(one.n && { top }) };
    }
    const { left, top, width, height } = resizeNow;
    place = placed({ left, top }, { width, height });
  }

  /** A double-click puts the size across (e, w) or down (n, s) back to the default; with both back, the card is
   *  centred again too. */
  function resetSize(edges: Edges) {
    const width = edges.e || edges.w ? box.standard.width : box.width;
    const height = edges.n || edges.s ? box.standard.height : box.height;
    place =
      near(width, box.standard.width) && near(height, box.standard.height)
        ? undefined
        : placed(atOf(place) ?? { left: box.left, top: box.top }, { width, height });
  }

  /** Maximise or put back (the Maximize button): back, it has the place and size it had before. */
  function toggleMaximized() {
    place = placed(atOf(place), sizeOf(place), !maximized);
  }

  /** A double-click on the header (handleHeaderDoubleClick): maximised, or given a size, back to the default; else
   *  maximised. */
  function headerDoubleClick(e: MouseEvent) {
    e.preventDefault();
    if (maximized || place?.width) place = undefined;
    else place = placed(atOf(place), undefined, true);
  }

  /** A press on the backdrop closes the modal; on the title bar's empty space (which VS Code leaves to Windows, under
   *  its backdrop) it moves the window instead, or maximises it on a double press, as the title bar itself does.
   *  (mousedown, as VS Code's and Tauri's drag regions: a pointerdown's `detail` doesn't count presses.) */
  function backdropPress(e: MouseEvent) {
    if (e.target !== e.currentTarget) return;
    e.preventDefault();
    const under = document.elementsFromPoint(e.clientX, e.clientY).find((el) => el !== e.currentTarget);
    if (e.button === 0 && under?.hasAttribute('data-tauri-drag-region')) {
      const win = getCurrentWindow();
      void (e.detail === 2 ? win.toggleMaximize() : win.startDragging());
    } else onclose();
  }

  // The window's buttons dim while a modal is open (TitleBar reads this). Focus moves in - onto the card, unless the
  // content took it already (Settings: its search box, as VS Code's editor focuses it) - and on closing goes back to
  // where it was (lib/focus.ts). Where it was is read before the
  // content mounts: the content's own focus comes first.
  const giveBack = holdFocus();
  $effect(() => {
    document.documentElement.dataset.modal = '';
    const own = part;
    if (!own.contains(document.activeElement)) own.focus();
    return () => {
      delete document.documentElement.dataset.modal;
      giveBack(own);
    };
  });

  /** The header's Previous and Next. */
  const steps = $derived(
    navigation && navigation.total > 1
      ? ([
          { by: -1, label: 'Previous', icon: 'chevron-left', key: 'Alt+Up' },
          { by: 1, label: 'Next', icon: 'chevron-right', key: 'Alt+Down' },
        ] as const)
      : [],
  );
  const canGo = (by: -1 | 1) =>
    !!navigation && navigation.current + by >= 0 && navigation.current + by < navigation.total;
  function go(by: -1 | 1) {
    if (navigation && canGo(by)) navigation.go(navigation.current + by);
  }

  function onkeydown(e: KeyboardEvent) {
    if (e.defaultPrevented) return;
    if (e.key === 'Escape') {
      e.preventDefault();
      onclose();
    } else if (steps.length && (pressOf(e) === 'alt+up' || pressOf(e) === 'alt+down')) {
      // (editorCommands.ts navigateModalEditorPrevious / Next)
      e.preventDefault();
      go(pressOf(e) === 'alt+up' ? -1 : 1);
    } else trapTab(e, part); // (Tab stays in the modal)
  }
</script>

<!-- (what had the focus may be gone, a link whose page was left: its keys are the modal's still) -->
<svelte:window
  bind:innerWidth={windowWidth}
  bind:innerHeight={windowHeight}
  onkeydown={(e) => e.target === document.body && onkeydown(e)}
/>

<!-- svelte-ignore a11y_no_static_element_interactions (the backdrop: a press outside the card closes it, as VS Code's) -->
<div class="modal-block" onmousedown={backdropPress} {onkeydown}>
  <div
    class="modal-box"
    style:left="{box.left}px"
    style:top="{box.top}px"
    style:width="{box.width}px"
    style:height="{box.height}px"
  >
    <div
      class="modal-part"
      role="dialog"
      aria-modal="true"
      aria-labelledby="modal-title"
      tabindex="-1"
      bind:this={part}
    >
      <!-- svelte-ignore a11y_no_static_element_interactions (dragging the card: a pointer gesture, as VS Code's) -->
      <div
        class={['modal-header', { dragging, navigated: steps.length }]}
        onpointerdown={drag}
        ondblclick={headerDoubleClick}
      >
        <div class="modal-title" id="modal-title">
          <span class="codicon codicon-{icon}"></span>{title}
        </div>
        {#if navigation && steps.length}
          <!-- svelte-ignore a11y_no_static_element_interactions (a double click here isn't the header's) -->
          <div class="modal-navigation" ondblclick={(e) => e.stopPropagation()}>
            {#each steps as s (s.by)}
              {#if s.by === 1}<span aria-live="polite">{navigation.current + 1} of {navigation.total}</span>{/if}
              <!-- (aria-disabled: at the list's end the button keeps the focus) -->
              <button
                class="icon-button"
                aria-label={s.label}
                aria-disabled={!canGo(s.by)}
                {@attach hover({ text: `${s.label} (${s.key})` })}
                onclick={() => go(s.by)}
              >
                <span class="codicon codicon-{s.icon}"></span>
              </button>
            {/each}
          </div>
        {/if}
        <div class="modal-actions">
          {#each actions as a (a.label)}
            <button class="icon-button" aria-label={a.label} {@attach hover({ text: a.label })} onclick={a.run}>
              <span class="codicon codicon-{a.icon}"></span>
            </button>
          {/each}
          {#if actions.length}<div class="separator"></div>{/if}
          <!-- (VS Code's "Maximize Modal Editor" / "Restore Modal Editor", a toggle: pressed while maximised) -->
          <button
            class={['icon-button', { checked: maximized }]}
            aria-label={maximized ? 'Restore' : 'Maximize'}
            aria-pressed={maximized}
            {@attach hover({ text: maximized ? 'Restore' : 'Maximize' })}
            onclick={toggleMaximized}
          >
            <span class="codicon codicon-screen-full"></span>
          </button>
          <button class="icon-button" aria-label="Close" {@attach hover({ text: 'Close (Escape)' })} onclick={onclose}>
            <span class="codicon codicon-close"></span>
          </button>
        </div>
      </div>
      <div class="modal-content">
        <Guard what={title}>{@render children?.()}</Guard>
      </div>
    </div>
    {#each maximized ? [] : [...EDGES, ...CORNERS] as h (h.name)}
      <div
        class={[`modal-sash ${h.name}`, { corner: h.name.length === 2 }]}
        aria-hidden="true"
        {@attach sash({
          onstart: () => {
            resizeFrom = { left: box.left, top: box.top, width: box.width, height: box.height };
            resizeNow = { ...resizeFrom };
          },
          onmove: (dx, dy) => resize(h.edges, dx, dy),
          // (back at the default size: centred again, as VS Code's)
          onend: () => {
            if (near(box.width, box.standard.width) && near(box.height, box.standard.height)) place = undefined;
          },
          onreset: () => resetSize(h.edges),
          cursor: () => h.cursor,
        })}
      ></div>
    {/each}
  </div>
</div>

<style>
  /* modalEditorPart.css: the block over everything but the quick input, menus and hovers. */
  .modal-block {
    position: fixed;
    inset: 0;
    z-index: 940;
    overflow: hidden;
    background: rgba(0, 0, 0, 0.5);
  }
  .modal-box {
    position: absolute;
    border-radius: var(--radius-l);
    box-shadow: var(--shadow-xl);
  }
  /* The edges (sash.css, measured live): 4 px, across the card's edge. Modern UI's floating-panels rule nudges VS Code's
     side sashes 2 px right and stops their highlight 4 px above the bottom; it reaches the modal's too, so here as
     well. The highlight is the focus colour (2 px corners) after resting on one (lib/sash.ts sets `hover`). */
  .modal-sash {
    position: absolute;
    z-index: 35;
    touch-action: none;
  }
  .modal-sash.e,
  .modal-sash.w {
    top: 0;
    width: 4px;
    height: 100%;
    cursor: ew-resize;
  }
  .modal-sash.e {
    left: 100%;
  }
  .modal-sash.w {
    left: 0;
  }
  .modal-sash.n,
  .modal-sash.s {
    left: 0;
    width: 100%;
    height: 4px;
    cursor: ns-resize;
  }
  .modal-sash.n {
    top: -2px;
  }
  .modal-sash.s {
    top: calc(100% - 2px);
  }
  .modal-sash:not(.corner)::before {
    content: '';
    position: absolute;
    inset: 0;
    border-radius: 2px;
    transition: background-color 0.1s ease-out;
  }
  .modal-sash.e::before,
  .modal-sash.w::before {
    bottom: 4px;
  }
  /* The corners (orthogonal-drag-handle): 8 px squares on the card's corners, over the edges; resting on one lights
     both edges that meet there. */
  .modal-sash.corner {
    z-index: 100;
    width: 8px;
    height: 8px;
  }
  .modal-sash.nw,
  .modal-sash.se {
    cursor: nwse-resize;
  }
  .modal-sash.ne,
  .modal-sash.sw {
    cursor: nesw-resize;
  }
  .modal-sash.nw,
  .modal-sash.ne {
    top: -4px;
  }
  .modal-sash.sw,
  .modal-sash.se {
    top: calc(100% - 4px);
  }
  .modal-sash.nw,
  .modal-sash.sw {
    left: -4px;
  }
  .modal-sash.ne,
  .modal-sash.se {
    left: calc(100% - 4px);
  }
  .modal-sash:not(.corner):global(.hover)::before,
  .modal-box:has(> .nw:global(.hover)) > :is(.n, .w)::before,
  .modal-box:has(> .ne:global(.hover)) > :is(.n, .e)::before,
  .modal-box:has(> .se:global(.hover)) > :is(.s, .e)::before,
  .modal-box:has(> .sw:global(.hover)) > :is(.s, .w)::before {
    background: var(--focus);
  }
  @media (prefers-reduced-motion: reduce) {
    .modal-sash::before {
      transition: none;
    }
  }
  .modal-part {
    display: grid;
    grid-template-rows: auto 1fr;
    width: 100%;
    height: 100%;
    box-sizing: border-box;
    background: var(--editor-bg);
    border: 1px solid var(--surface-border);
    border-radius: var(--radius-l);
    overflow: hidden;
  }
  .modal-part:focus {
    outline: none;
  }
  /* The header: auto 1fr auto 1fr columns (the sidebar toggle is never shown here), 32 px and
     its 1 px bottom edge below that (33 in all, as VS Code's), the active title bar's colours (also while the window is in the background) and its border (High Contrast). */
  .modal-header {
    display: grid;
    grid-template-columns: 1fr auto;
    align-items: center;
    box-sizing: content-box;
    height: 32px;
    padding: 0 8px 0 10px;
    color: var(--title-active-fg);
    background: var(--title-active-bg);
    border-bottom: 1px solid var(--title-border);
  }
  /* (the navigation in the middle of the card, whatever is beside it) */
  .modal-header.navigated {
    grid-template-columns: 1fr auto 1fr;
    column-gap: 8px;
  }
  .modal-header.dragging {
    cursor: grabbing;
  }
  .modal-title {
    display: flex;
    align-items: center;
    gap: 6px;
    overflow: hidden;
    white-space: nowrap;
    font-size: 12px;
    font-weight: 600;
  }
  .modal-navigation {
    display: flex;
    align-items: center;
    gap: 4px;
    font-size: 12px;
    white-space: nowrap;
    font-variant-numeric: tabular-nums;
  }
  .modal-actions {
    display: flex;
    align-items: center;
    justify-content: end;
    gap: 4px;
  }
  :is(.modal-actions, .modal-navigation) .icon-button {
    color: inherit;
  }
  /* (4 px each side: the actions' gap; VS Code's margin: 0 4px sits between toolbars without one) */
  .separator {
    width: 1px;
    height: 16px;
    background: var(--title-active-fg);
    opacity: 0.3;
  }
  .modal-content {
    min-height: 0;
    overflow: hidden;
  }
</style>
