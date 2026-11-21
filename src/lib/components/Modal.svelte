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
   * (Later pieces: focus kept inside and the workbench's shortcuts held back, dragging, resizing, maximize.)
   */
  import type { Snippet } from 'svelte';
  import { hover } from '$lib/hover';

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

  let windowWidth = $state(window.innerWidth);
  let windowHeight = $state(window.innerHeight);
  let titleHeight = $state(0);
  let part: HTMLElement;

  // (VS Code's layoutService.mainContainerOffset.top: the title bar's height; the card stays below it)
  $effect(() => {
    titleHeight = parseFloat(getComputedStyle(document.documentElement).getPropertyValue('--title-height')) || 0;
  });

  const box = $derived.by(() => {
    const below = Math.max(windowHeight - titleHeight, 0);
    const width = Math.min(windowWidth * SHARE, MAX_WIDTH, windowWidth);
    const height = Math.min(below * SHARE, MAX_HEIGHT, below);
    return { width, height, left: (windowWidth - width) / 2, top: Math.max(titleHeight, (windowHeight - height) / 2) };
  });

  // The window's buttons dim while a modal is open (TitleBar reads this).
  $effect(() => {
    document.documentElement.dataset.modal = '';
    part.focus();
    return () => delete document.documentElement.dataset.modal;
  });

  function onkeydown(e: KeyboardEvent) {
    if (e.key === 'Escape' && !e.defaultPrevented) {
      e.preventDefault();
      onclose();
    }
  }
</script>

<svelte:window bind:innerWidth={windowWidth} bind:innerHeight={windowHeight} />

<!-- svelte-ignore a11y_no_static_element_interactions (the backdrop: a press outside the card closes it, as VS Code's) -->
<div
  class="modal-block"
  onpointerdown={(e) => {
    if (e.target === e.currentTarget) {
      e.preventDefault();
      onclose();
    }
  }}
  {onkeydown}
>
  <div
    class="modal-box"
    style:left="{box.left}px"
    style:top="{box.top}px"
    style:width="{box.width}px"
    style:height="{box.height}px"
  >
    <div class="modal-part" role="dialog" aria-modal="true" aria-labelledby="modal-title" tabindex="-1" bind:this={part}>
      <div class="modal-header">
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
