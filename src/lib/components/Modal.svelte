<script lang="ts" module>
  /** Where the last modal was dragged to, for the next one (VS Code keeps it with its window state). */
  let moved: { left: number; top: number } | undefined;
</script>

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
   * The header drags the card (the grabbing cursor meanwhile); where it was left is kept for the next opening.
   * (Later pieces: resizing, maximize.)
   */
  import type { Snippet } from 'svelte';
  import { getCurrentWindow } from '@tauri-apps/api/window';
  import { hover } from '$lib/hover';
  import { trackPointer } from '$lib/pointer';

  /** A button in the modal's header. */
  export interface ModalAction {
    /** Codicon name. */
    icon: string;
    /** Its name (tooltip and accessible name). */
    label: string;
    run: () => void;
  }

  let {
    title,
    icon,
    actions = [],
    onclose,
    children,
  }: {
    /** The header's title (VS Code: the editor's name). */
    title: string;
    /** The header's codicon, before the title. */
    icon: string;
    /** The content's own header buttons (Settings: Open Settings (TOML)), left of the separator. */
    actions?: ModalAction[];
    onclose: () => void;
    children?: Snippet;
  } = $props();

  /** The default size (modalEditorPart.ts): 80% of the window, at most 1400 x 900. */
  const SHARE = 0.8;
  const MAX_WIDTH = 1400;
  const MAX_HEIGHT = 900;
  /** A dragged card snaps to the centre within this many px (MODAL_SNAP_THRESHOLD). */
  const SNAP = 20;
  /** What can take focus (modalEditorPart.ts' MODAL_FOCUSABLE_SELECTOR). */
  const FOCUSABLE =
    'a[href], area[href], button, input, select, textarea, iframe, object, embed, [contenteditable="true"], [tabindex]';

  let windowWidth = $state(window.innerWidth);
  let windowHeight = $state(window.innerHeight);
  let titleHeight = $state(0);
  let part: HTMLElement;

  // (VS Code's layoutService.mainContainerOffset.top: the title bar's height; the card stays below it)
  $effect(() => {
    titleHeight = parseFloat(getComputedStyle(document.documentElement).getPropertyValue('--title-height')) || 0;
  });

  /** Where the card was dragged to (its top-left corner); centred while unset. */
  let position = $state(moved);
  let dragging = $state(false);

  const box = $derived.by(() => {
    const below = Math.max(windowHeight - titleHeight, 0);
    const width = Math.min(windowWidth * SHARE, MAX_WIDTH, windowWidth);
    const height = Math.min(below * SHARE, MAX_HEIGHT, below);
    const centre = { left: (windowWidth - width) / 2, top: Math.max(titleHeight, (windowHeight - height) / 2) };
    // (a dragged card stays inside the window and below the title bar, also when the window gets smaller)
    const at = position && {
      left: clamp(position.left, 0, windowWidth - width),
      top: clamp(position.top, titleHeight, titleHeight + below - height),
    };
    return { width, height, centre, ...(at ?? centre) };
  });

  /** `v` kept between `min` and `max` (`min` wins when there is no room). */
  const clamp = (v: number, min: number, max: number) => Math.max(min, Math.min(Math.max(min, max), v));

  /** Dragging the header moves the card (modalEditorPart.ts): left button, not on its buttons; within 20 px of the
   *  centre it snaps there, and a card left there is centred again from then on. */
  function drag(e: PointerEvent) {
    if (e.button !== 0 || (e.target as Element).closest('button')) return;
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
          position = { left, top };
        },
        end: () => {
          dragging = false;
          if (position && position.left === box.centre.left && position.top === box.centre.top) position = undefined;
          moved = position;
        },
      },
      e.currentTarget as Element,
    );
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

  // The window's buttons dim while a modal is open (TitleBar reads this). Focus moves in, and on closing goes back to
  // where it was (if that is still there; VS Code then focuses its editor area).
  $effect(() => {
    const before = document.activeElement;
    document.documentElement.dataset.modal = '';
    part.focus();
    return () => {
      delete document.documentElement.dataset.modal;
      if (before instanceof HTMLElement && before.isConnected) before.focus();
    };
  });

  /** What Tab stops at in the modal, in Tab order (modalEditorPart.ts' getModalTabbableElements). */
  function tabbable(): HTMLElement[] {
    const visible = (e: HTMLElement) => {
      for (let at: HTMLElement | null = e; at && at !== part; at = at.parentElement) {
        const style = getComputedStyle(at);
        if (at.hidden || at.ariaHidden === 'true' || style.display === 'none' || style.visibility === 'hidden')
          return false;
      }
      return true;
    };
    const all = [...part.querySelectorAll<HTMLElement>(FOCUSABLE)].filter(
      (e) => e.tabIndex >= 0 && !e.matches(':disabled') && !e.closest('[inert]') && visible(e),
    );
    // (positive tabindex first, in its order; then the rest in document order)
    return [
      ...all.filter((e) => e.tabIndex > 0).sort((a, b) => a.tabIndex - b.tabIndex),
      ...all.filter((e) => !e.tabIndex),
    ];
  }

  function onkeydown(e: KeyboardEvent) {
    if (e.defaultPrevented) return;
    if (e.key === 'Escape') {
      e.preventDefault();
      onclose();
    } else if (e.key === 'Tab' && !e.ctrlKey && !e.altKey && !e.metaKey) {
      // Tab stays in the modal: past the last stop to the first, Shift+Tab before the first to the last. (Also from
      // the card itself, focused on opening: Shift+Tab there would leave.)
      const stops = tabbable();
      const target = e.shiftKey ? stops.at(-1) : stops[0];
      const boundary = e.shiftKey ? stops[0] : stops.at(-1);
      const at = document.activeElement as HTMLElement | null;
      if (target && (at === boundary || !at || !stops.includes(at))) {
        e.preventDefault();
        target.focus();
      }
    }
  }
</script>

<svelte:window bind:innerWidth={windowWidth} bind:innerHeight={windowHeight} />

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
      <div class="modal-header" class:dragging onpointerdown={drag}>
        <div class="modal-title" id="modal-title">
          <span class="codicon codicon-{icon}"></span>{title}
        </div>
        <div class="modal-actions">
          {#each actions as a (a.label)}
            <button class="icon-button" aria-label={a.label} use:hover={{ text: a.label }} onclick={a.run}>
              <span class="codicon codicon-{a.icon}"></span>
            </button>
          {/each}
          {#if actions.length}<div class="separator"></div>{/if}
          <button class="icon-button" aria-label="Close" use:hover={{ text: 'Close (Escape)' }} onclick={onclose}>
            <span class="codicon codicon-close"></span>
          </button>
        </div>
      </div>
      <div class="modal-content">
        {@render children?.()}
      </div>
    </div>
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
    overflow: hidden;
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
  /* The header: auto 1fr auto 1fr columns (the sidebar toggle and the navigation are never shown here), 32 px and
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
  .modal-actions {
    display: flex;
    align-items: center;
    gap: 4px;
  }
  .modal-actions .icon-button {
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
