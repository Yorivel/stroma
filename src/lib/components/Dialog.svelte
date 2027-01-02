<script lang="ts">
  /*
   * The one shell every Stroma dialog uses: its questions (Questions.svelte), the install dialog, the API key's. A card
   * in the style of the sign-in (OnboardingCard.svelte; how it differs from VS Code's dialogs, and why:
   * docs/VSCODE-PARITY.md, "Dialogs") over the dimmed window: the icon and the message with its detail, which scrolls
   * when it is long; below a line the checkbox and the buttons, always in view; the close button at the top right.
   *
   * Keys as VS Code's (base/browser/ui/dialog/dialog.ts) and Windows' dialogs: Escape cancels, Tab stays inside, the
   * primary button has the focus (or the dialog's first input when it has one) and Enter picks it, Left and Right move
   * between the buttons, Up and Down scroll a long message, Alt with a button's letter picks that button. On a choice
   * (a radio button, a checkbox) Enter is the primary button: Space picks. While it is open the window's shortcuts are
   * held back and its title bar buttons dim.
   */
  import { holdFocus, holdWindow } from '#lib/focus.ts';
  import { atLetter } from '#lib/questions.svelte.ts';
  import { scrollbar } from '#lib/scrollbar.ts';
  import { onMount, type Snippet } from 'svelte';
  import Guard from './Guard.svelte';

  let {
    title,
    width = 620,
    question = false,
    buttons,
    cancel = 'Cancel',
    cancelPrimary = false,
    oncancel,
    icon,
    children,
    body,
    foot,
    quiet = false,
    checkbox,
    checked = $bindable(false),
  }: {
    title: string;
    /** The card's width; wider when its buttons need it. */
    width?: number;
    /** Whether it only asks or tells something: screen readers then read its text as it opens. */
    question?: boolean;
    /** The buttons, the first one primary (unless it is `secondary`, or another is `primary`); `&` before the letter Alt
     *  picks one with. */
    buttons: { label: string; run: () => void; disabled?: boolean; secondary?: boolean; primary?: boolean }[];
    /** The last button, which cancels (null: none, as a dialog that only tells something has OK alone). */
    cancel?: string | null;
    /** Whether that is the primary one: for what can't be undone. */
    cancelPrimary?: boolean;
    /** Cancel, Escape or the close button. */
    oncancel: () => void;
    /** The icon left of the message. */
    icon?: Snippet;
    /** What goes under the message. */
    children?: Snippet;
    /** A list below the message, under a line; it scrolls by itself, the message stays. */
    body?: Snippet;
    /** What stands left of the buttons. */
    foot?: Snippet;
    /** It comes unasked: what the user types into keeps the keyboard until they leave it. */
    quiet?: boolean;
    /** A checkbox beside the buttons, with this label (dialog.ts's `checkboxLabel`: "Don't ask again"). */
    checkbox?: string;
    /** Whether it is ticked. */
    checked?: boolean;
  } = $props();

  const id = `dialog-${Math.random().toString(36).slice(2)}`;
  let box: HTMLElement;
  let message: HTMLElement;
  let buttonRow: HTMLElement;
  /** Whether the buttons' letters are underlined: once Alt is pressed, as in Windows' dialogs. */
  let letters = $state(false);

  const primary = $derived(
    cancelPrimary
      ? -1
      : Math.max(
          buttons.findIndex((b) => b.primary),
          buttons[0]?.secondary ? -1 : 0,
        ),
  );

  function takeFocus() {
    (
      box.querySelector<HTMLElement>('[data-takes-focus]') ??
      box.querySelector<HTMLElement>('input') ??
      buttonRow.querySelector<HTMLElement>('button.primary:not(:disabled)') ??
      // (nothing to confirm yet: the first choice; a button that is off can't have the focus, nor hear Escape)
      box.querySelector<HTMLElement>('[role="radio"][tabindex="0"], [role="checkbox"]') ??
      buttonRow.querySelector<HTMLElement>('button:not(:disabled)') ??
      box
    )?.focus();
  }

  onMount(() => {
    const giveBack = holdFocus();
    const letGo = holdWindow();
    const typing = document.activeElement;
    const waits = quiet && typing instanceof HTMLElement && typing.matches(TYPED_IN);
    // (left, or gone: the card is next, wherever the keyboard was going, but for a question over it)
    const left = new AbortController();
    const next = (to: EventTarget | null) => {
      if (!document.hasFocus() || to === typing) return;
      left.abort();
      if (!(to instanceof Element && to.closest('[aria-modal="true"]'))) takeFocus();
    };
    if (waits) {
      document.addEventListener('focusin', (e) => next(e.target), left);
      typing.addEventListener('blur', (e) => e.relatedTarget || queueMicrotask(() => next(null)), left);
    } else takeFocus();
    return () => {
      left.abort();
      letGo();
      giveBack(box);
    };
  });

  /** What text is typed into. */
  const TYPED_IN = 'input:not([type="checkbox"], [type="radio"]), textarea, [contenteditable="true"]';
  /** What Tab goes through (a tree: as a whole). */
  const STOPS = ':is(button, input, a[href], [tabindex="0"]):not(:disabled, [tabindex="-1"])';
  /** The keys that scroll a message too long for the window: by how much of what shows of it. */
  const SCROLLS: Record<string, number> = { ArrowUp: -0.1, ArrowDown: 0.1, PageUp: -0.9, PageDown: 0.9 };

  function onkeydown(e: KeyboardEvent) {
    const inButtons = buttonRow.contains(document.activeElement);
    if (e.key === 'Escape') {
      e.preventDefault();
      if (!e.repeat) oncancel();
    } else if (e.key === 'Alt') {
      e.preventDefault();
      letters = true;
    } else if (e.altKey && !e.ctrlKey && e.key.length === 1) {
      const at = buttons.findIndex((b) => atLetter(b.label).letter.toLowerCase() === e.key.toLowerCase());
      if (at >= 0 && !buttons[at].disabled && !e.repeat) buttons[at].run();
      e.preventDefault();
    } else if (e.key.toLowerCase() === 'a' && e.ctrlKey && !e.altKey && !e.shiftKey && !e.defaultPrevented) {
      // (its own text, to copy; not that of the window behind it)
      if (!(e.target as HTMLElement).matches('input, textarea')) {
        getSelection()?.selectAllChildren(message);
        e.preventDefault();
      }
    } else if (e.key === 'Tab') {
      // (Tab stays in the dialog, as dialog.ts's focus trap)
      const stops = [...box.querySelectorAll<HTMLElement>(STOPS)];
      const at = stops.indexOf(document.activeElement as HTMLElement);
      const next =
        stops[
          at < 0 ? (e.shiftKey ? stops.length - 1 : 0) : (at + (e.shiftKey ? -1 : 1) + stops.length) % stops.length
        ];
      if (next) {
        e.preventDefault();
        next.focus();
      }
    } else if ((e.key === 'ArrowLeft' || e.key === 'ArrowRight') && inButtons) {
      const list = [...buttonRow.querySelectorAll<HTMLElement>('button:not(:disabled)')];
      const at = list.indexOf(document.activeElement as HTMLElement);
      list[(at + (e.key === 'ArrowRight' ? 1 : -1) + list.length) % list.length]?.focus();
      e.preventDefault();
    } else if (e.key in SCROLLS && inButtons) {
      message.scrollBy({ top: SCROLLS[e.key] * message.clientHeight });
      e.preventDefault();
    } else if (e.key === 'Enter' && e.repeat) {
      // (the Enter that opened it, still held: not its answer)
      e.preventDefault();
    } else if (e.key === 'Enter' && document.activeElement?.matches('[role="radio"], [role="checkbox"]')) {
      e.preventDefault();
      buttonRow.querySelector<HTMLElement>('button.primary:not(:disabled)')?.click();
    }
    // (the window's shortcuts are held back meanwhile, as under a modal)
    e.stopPropagation();
  }

  /** Alt let go would put the keyboard into the window's system menu. */
  const onkeyup = (e: KeyboardEvent) => e.key === 'Alt' && e.preventDefault();
  /** A press beside the card leaves the keyboard in it. */
  const onmousedown = (e: MouseEvent) => e.target === e.currentTarget && e.preventDefault();
</script>

<!-- svelte-ignore a11y_no_static_element_interactions (the block: keys are the dialog's while it is open) -->
<div class="monaco-dialog-modal-block" {onkeydown} {onkeyup} {onmousedown}>
  <div
    class="monaco-dialog-box"
    style:width="{width}px"
    role={question ? 'alertdialog' : 'dialog'}
    aria-modal="true"
    aria-labelledby="{id}-title"
    aria-describedby={question ? `${id}-text` : undefined}
    tabindex="-1"
    bind:this={box}
  >
    <div class={['dialog-message-row', { above: body }]}>
      {#if icon}<div class="dialog-icon">{@render icon()}</div>{/if}
      <div class={['dialog-message-container', { 'no-icon': !icon }]} bind:this={message} {@attach scrollbar()}>
        <div class="dialog-message" id="{id}-title">{title}</div>
        <div id="{id}-text"><Guard what="This dialog" output={false}>{@render children?.()}</Guard></div>
      </div>
    </div>
    {#if body}
      <div class="dialog-body"><Guard what="This dialog" output={false}>{@render body()}</Guard></div>
    {/if}
    <div class="dialog-buttons-row">
      {@render foot?.()}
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
      <div class="dialog-buttons" bind:this={buttonRow}>
        {#each buttons as button, i (i)}
          {const label = $derived(atLetter(button.label))}
          <button
            class={['monaco-button', i === primary ? 'primary' : 'secondary']}
            disabled={button.disabled}
            aria-keyshortcuts={label.letter ? `Alt+${label.letter.toUpperCase()}` : undefined}
            onclick={button.run}
          >
            {label.before}{#if letters && label.letter}<u>{label.letter}</u>{:else}{label.letter}{/if}{label.after}
          </button>
        {/each}
        {#if cancel}
          <button class={['monaco-button', cancelPrimary ? 'primary' : 'secondary']} onclick={oncancel}>
            {cancel}
          </button>
        {/if}
      </div>
    </div>
    <button class="icon-button dialog-close" aria-label="Close Dialog" onclick={oncancel}>
      <span class="codicon codicon-close"></span>
    </button>
  </div>
</div>

<style>
  /* The block over the whole window: dimmed, not blurred, as a question is often about the list behind it. */
  .monaco-dialog-modal-block {
    position: fixed;
    inset: 0;
    z-index: 2575;
    display: flex;
    justify-content: center;
    align-items: center;
    background: rgba(0, 0, 0, 0.5);
    animation: dialog-dim 0.3s cubic-bezier(0.16, 1, 0.3, 1);
  }
  /* (below a card that came over the window: coverDialogs) */
  .monaco-dialog-modal-block:global([data-covered]) {
    z-index: 942;
  }
  /* The card: colours, corners, shadow, margins and fade are the sign-in's (OnboardingCard.svelte). */
  .monaco-dialog-box {
    --side: 28px;
    position: relative;
    display: flex;
    flex-direction: column;
    box-sizing: border-box;
    min-width: min-content; /* (the buttons' row: the message takes the width it gets) */
    max-height: calc(100vh - 32px);
    overflow: hidden;
    color: var(--editor-fg);
    background: var(--editor-bg);
    border: 1px solid var(--widget-border);
    border-radius: 12px;
    box-shadow:
      0 16px 48px #0006,
      0 0 0 1px #ffffff0d inset;
    animation: dialog-in 0.3s cubic-bezier(0.16, 1, 0.3, 1);
  }
  .monaco-dialog-box:focus {
    outline: none;
  }
  @keyframes dialog-dim {
    from {
      opacity: 0;
    }
  }
  @keyframes dialog-in {
    from {
      transform: scale(0.96) translateY(8px);
    }
  }
  @media (prefers-reduced-motion: reduce) {
    .monaco-dialog-modal-block,
    .monaco-dialog-box {
      animation: none;
    }
  }
  .dialog-close {
    position: absolute;
    top: 16px;
    right: 16px;
    width: 28px;
    height: 28px;
    border-radius: 6px;
  }
  .dialog-message-row {
    position: relative; /* (holds the scrollbar) */
    display: flex;
    min-height: 0;
    contain: inline-size;
  }
  .dialog-message-row.above {
    flex: none;
    max-height: 40%;
  }
  .dialog-message-row.above > .dialog-message-container {
    padding-bottom: 16px;
  }
  .dialog-body {
    flex: 1;
    display: flex;
    flex-direction: column;
    min-height: 0;
  }
  /* (its line stands between the card's margins) */
  .dialog-body::before {
    content: '';
    flex: none;
    height: 1px;
    margin: 0 var(--side);
    background: var(--widget-border);
  }
  .dialog-icon {
    flex: none;
    display: flex; /* (a picture keeps its width) */
    align-items: flex-start;
    padding: var(--side) 18px 0 var(--side);
  }
  .dialog-icon > :global(.codicon) {
    display: block;
    width: 32px;
    height: 32px;
    font-size: 32px;
    line-height: 32px;
  }
  .dialog-message-container {
    flex: 1;
    min-width: 0;
    padding: var(--side) var(--side) 24px 0;
    overflow: hidden auto;
    overflow-wrap: anywhere;
    user-select: text;
  }
  .dialog-message-container.no-icon {
    padding-left: var(--side);
  }
  .dialog-message {
    margin: 0 32px 0 0; /* (beside the close button) */
    padding-top: 4px; /* (its first line in the middle of the icon) */
    font-size: 18px;
    font-weight: 600;
    line-height: 1.3;
  }
  .dialog-message-container :global(.dialog-message-detail) {
    margin-top: 10px;
    color: var(--fg-description);
    line-height: 1.5;
  }
  .dialog-buttons-row {
    flex: none;
    display: flex;
    align-items: center;
    gap: 12px 24px;
    padding: 16px var(--side) 20px;
    border-top: 1px solid var(--widget-border);
  }
  .dialog-checkbox-row {
    display: flex;
    align-items: center;
    gap: 8px;
    white-space: nowrap;
  }
  .dialog-checkbox-message {
    cursor: pointer;
    user-select: none;
  }
  .dialog-buttons {
    display: flex;
    gap: 8px;
    margin-left: auto;
  }
  /* (onboarding-a-btn's size) */
  .dialog-buttons .monaco-button {
    height: 31px;
    padding: 0 17px;
    font-size: 13px;
    border-radius: 6px;
  }
  /* (always, not only after a key: it shows what Enter picks) */
  .dialog-buttons .monaco-button:focus {
    outline: 2px solid var(--focus);
    outline-offset: 2px;
  }
  /* A window too narrow for the buttons in a row: they wrap, and the margins shrink. */
  @media (max-width: 680px) {
    .monaco-dialog-box {
      --side: 20px;
      min-width: 0;
      max-width: calc(100vw - 32px);
    }
    .dialog-buttons-row,
    .dialog-buttons {
      flex-wrap: wrap;
      justify-content: flex-end;
    }
    .dialog-checkbox-row {
      margin-right: auto;
    }
  }
</style>
