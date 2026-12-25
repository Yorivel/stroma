<script lang="ts">
  /*
   * VS Code's custom dialog (base/browser/ui/dialog/dialog.ts, dialog.css with Modern UI's rules, measured from VS Code
   * 1.146's workbench CSS), the one shell every Stroma dialog uses (the install dialog, the API key's): a 50% black
   * block over the whole window, the box centred on it in the dialog's frosted glass (editorWidget.background), 8 px
   * corners, shadow-xl, 4 px padding; the close button at the top right (8 px in); the message row (16 px 8 px 0) with
   * the icon and the message (13 px semibold, 2 px above and 12 px below) over its detail (descriptionForeground,
   * 20 px lines); the buttons at the bottom right (16 px above, 4 px apart). Escape cancels, Tab stays inside, the
   * first button has the focus (or the dialog's first input, which dialog.ts focuses when it has one), Left / Right
   * move between the buttons. On a choice (a radio button, a checkbox) Enter is the primary button, as in Windows'
   * dialogs: Space picks. While it is open the window's shortcuts are held back and its title bar buttons dim.
   */
  import { holdFocus } from '#lib/focus.ts';
  import { onMount, type Snippet } from 'svelte';
  import Guard from './Guard.svelte';

  let {
    title,
    width = 620,
    buttons,
    cancel = 'Cancel',
    oncancel,
    icon,
    children,
    checkbox,
    checked = $bindable(false),
  }: {
    title: string;
    /** The box's width (VS Code's is 620 px for a detailed dialog). */
    width?: number;
    /** The buttons, the first one primary (unless it is `secondary`, or another is `primary`). */
    buttons: { label: string; run: () => void; disabled?: boolean; secondary?: boolean; primary?: boolean }[];
    /** The last button, which cancels (null: none, as a dialog that only tells something has OK alone). */
    cancel?: string | null;
    /** Cancel, Escape or the close button. */
    oncancel: () => void;
    /** The icon left of the message. */
    icon: Snippet;
    /** What goes under the message. */
    children?: Snippet;
    /** A checkbox under it, with this label (dialog.ts's `checkboxLabel`: "Don't ask again"). */
    checkbox?: string;
    /** Whether it is ticked. */
    checked?: boolean;
  } = $props();

  const titleId = `dialog-${Math.random().toString(36).slice(2)}`;
  let box: HTMLElement;
  let buttonRow: HTMLElement;
  onMount(() => {
    const giveBack = holdFocus();
    document.documentElement.dataset.modal = '';
    (
      box.querySelector<HTMLElement>('input') ??
      buttonRow.querySelector<HTMLElement>('button.primary:not(:disabled)') ??
      // (nothing to confirm yet: the first choice; a button that is off can't have the focus, nor hear Escape)
      box.querySelector<HTMLElement>('[role="radio"][tabindex="0"], [role="checkbox"]') ??
      buttonRow.querySelector<HTMLElement>('button:not(:disabled)') ??
      box
    )?.focus();
    return () => {
      delete document.documentElement.dataset.modal;
      giveBack(box);
    };
  });

  /** What Tab goes through (a tree: as a whole). */
  const STOPS = ':is(button, input, a[href], [tabindex="0"]):not(:disabled, [tabindex="-1"])';

  function onkeydown(e: KeyboardEvent) {
    if (e.key === 'Escape') {
      e.preventDefault();
      oncancel();
    } else if (e.key === 'Tab') {
      // (Tab stays in the dialog, as dialog.ts's focus trap)
      const stops = [...box.querySelectorAll<HTMLElement>(STOPS)];
      const at = stops.indexOf(document.activeElement as HTMLElement);
      const next = stops[(at + (e.shiftKey ? -1 : 1) + stops.length) % stops.length];
      if (next) {
        e.preventDefault();
        next.focus();
      }
    } else if ((e.key === 'ArrowLeft' || e.key === 'ArrowRight') && buttonRow.contains(document.activeElement)) {
      const list = [...buttonRow.querySelectorAll<HTMLElement>('button')];
      const at = list.indexOf(document.activeElement as HTMLElement);
      list[(at + (e.key === 'ArrowRight' ? 1 : -1) + list.length) % list.length]?.focus();
      e.preventDefault();
    } else if (e.key === 'Enter' && document.activeElement?.matches('[role="radio"], [role="checkbox"]')) {
      e.preventDefault();
      if (!e.repeat) buttonRow.querySelector<HTMLElement>('button.primary:not(:disabled)')?.click();
    }
    // (the window's shortcuts are held back meanwhile, as under a modal)
    e.stopPropagation();
  }
</script>

<!-- svelte-ignore a11y_no_static_element_interactions (the block: keys are the dialog's while it is open) -->
<div class="monaco-dialog-modal-block" {onkeydown}>
  <div
    class="monaco-dialog-box glass"
    style:width="{width}px"
    role="dialog"
    aria-modal="true"
    aria-labelledby={titleId}
    tabindex="-1"
    bind:this={box}
  >
    <div class="dialog-buttons-row">
      <div class="dialog-buttons" bind:this={buttonRow}>
        {#each buttons as button, i (i)}
          <button
            class="monaco-button {(button.primary ?? (i === 0 && !button.secondary && !buttons.some((b) => b.primary)))
              ? 'primary'
              : 'secondary'}"
            disabled={button.disabled}
            onclick={button.run}
          >
            {button.label}
          </button>
        {/each}
        {#if cancel}<button class="monaco-button secondary" onclick={oncancel}>{cancel}</button>{/if}
      </div>
    </div>
    <div class="dialog-message-row">
      {@render icon()}
      <div class="dialog-message-container">
        <div class="dialog-message" id={titleId}>{title}</div>
        <Guard what="This dialog" output={false}>{@render children?.()}</Guard>
        {#if checkbox}
          <!-- (dialog.ts: the checkbox, then its label, which ticks it too) -->
          <div class="dialog-checkbox-row">
            <button
              class={['monaco-checkbox', { checked }]}
              role="checkbox"
              aria-checked={checked}
              aria-label={checkbox}
              onclick={() => (checked = !checked)}
            >
              {#if checked}<span class="codicon codicon-check"></span>{/if}
            </button>
            <!-- svelte-ignore a11y_click_events_have_key_events, a11y_no_static_element_interactions (the box is the control) -->
            <div class="dialog-checkbox-message" onclick={() => (checked = !checked)}>{checkbox}</div>
          </div>
        {/if}
      </div>
    </div>
    <div class="dialog-toolbar-row">
      <button class="icon-button" aria-label="Close Dialog" onclick={oncancel}>
        <span class="codicon codicon-close"></span>
      </button>
    </div>
  </div>
</div>

<style>
  /* dialog.css: the block over the whole window, dimmed. */
  .monaco-dialog-modal-block {
    position: fixed;
    inset: 0;
    z-index: 2575;
    display: flex;
    justify-content: center;
    align-items: center;
    background: rgba(0, 0, 0, 0.5);
  }
  /* The box: its parts in reverse (buttons last on screen, first for focus), min 440 px, at most 90% of the window. */
  .monaco-dialog-box {
    position: relative;
    display: flex;
    flex-direction: column-reverse;
    box-sizing: border-box;
    min-width: 440px;
    max-width: 90vw;
    max-height: 90vh;
    min-height: 75px;
    padding: 4px;
    overflow: hidden;
    color: var(--fg);
    border-radius: var(--radius-l);
    box-shadow: var(--shadow-xl);
  }
  .monaco-dialog-box:focus {
    outline: none;
  }
  .dialog-toolbar-row {
    position: absolute;
    top: 8px;
    right: 8px;
  }
  .dialog-message-row {
    display: flex;
    flex-grow: 1;
    align-items: flex-start;
    min-height: 0;
    padding: 16px 8px 0;
    overflow: hidden;
  }
  /* A codicon for the icon (dialog.css: 48 px). */
  .dialog-message-row > :global(.codicon) {
    flex: 0 0 48px;
    height: 48px;
    font-size: 48px;
  }
  .dialog-message-container {
    display: flex;
    flex-direction: column;
    align-self: stretch;
    min-height: 0;
    padding: 0 20px 0 8px;
    overflow: hidden auto;
    word-wrap: break-word;
    user-select: text;
  }
  .dialog-message {
    display: flex;
    align-items: center;
    min-height: 22px;
    margin: 2px 0 12px;
    font-size: 13px;
    font-weight: 600;
  }
  .dialog-message-container :global(.dialog-message-detail) {
    color: var(--fg-description);
    line-height: 20px;
  }
  /* dialog.css: 15 px above, the label clickable and not selected. */
  .dialog-checkbox-row {
    display: flex;
    align-items: center;
    gap: 6px;
    padding: 15px 0 0;
  }
  .dialog-checkbox-message {
    cursor: pointer;
    user-select: none;
  }
  .dialog-buttons-row {
    display: flex;
    align-items: center;
    padding: 16px 0 0;
    overflow: hidden;
    white-space: nowrap;
  }
  .dialog-buttons {
    display: flex;
    justify-content: flex-end;
    width: 100%;
    margin-left: 67px;
    overflow: hidden;
  }
  .dialog-buttons .monaco-button {
    margin: 4px;
    outline-offset: 1px;
  }
</style>
