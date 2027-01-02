<script lang="ts">
  /*
   * The card of VS Code's first-start onboarding (contrib/welcomeOnboarding, 1.147): over the whole window, blurred
   * behind, fading in and out; its header, body and footer filled by the page that uses it. Shared by Stroma's
   * onboarding (Onboarding.svelte) and the game-file check (GameCheck.svelte), which locks the window while it runs.
   *
   * Keys as VS Code's: Escape, the close button or a press on the backdrop close it (only when `closable`); Tab stays
   * inside; every other key stays in the card (the window's shortcuts wait). The window's own buttons stay above it.
   * A dialog that was open waits below it, as it was: a game can start while the user picks mods from a list.
   *
   * Its classes (`onboarding-a-*`, VS Code's names) are global, so the pages' own markup inside takes them: the
   * buttons (`onboarding-a-btn` with `-primary` or `-secondary`), the titles, and the sign-in step's layout (a large
   * icon beside the text).
   */
  import type { Snippet } from 'svelte';
  import { trapTab } from '#lib/dom.ts';
  import { coverDialogs, holdFocus } from '#lib/focus.ts';

  let {
    label,
    closable = true,
    small = false,
    card = $bindable(),
    header,
    children,
    footerLeft,
    footerRight,
    onclose,
  }: {
    /** What the dialog is, for screen readers. */
    label: string;
    /** Whether Escape, the close button and the backdrop close it (not while it locks the window). */
    closable?: boolean;
    /** One question: narrower, and as tall as what is in it. */
    small?: boolean;
    /** The card element (for a page that moves the focus inside it). */
    card?: HTMLElement;
    header?: Snippet;
    children: Snippet;
    /** The footer's two sides; each is given `dismiss`, which closes the card with its fade. */
    footerLeft?: Snippet<[() => void]>;
    footerRight?: Snippet<[() => void]>;
    /** It closed (after its fade). */
    onclose: () => void;
  } = $props();

  // (another of these cards is up: this one takes its place, without fading in again)
  let visible = $state('onboarding' in document.documentElement.dataset);
  let exiting = $state(false);

  // Fades in on the next frame (VS Code: "entering", then "visible"); focus moves back on closing.
  const giveBack = holdFocus();
  const uncover = coverDialogs();
  $effect(() => {
    document.documentElement.dataset.onboarding = '';
    const own = card;
    requestAnimationFrame(() => (visible = true));
    return () => {
      delete document.documentElement.dataset.onboarding;
      uncover();
      giveBack(own);
    };
  });

  /** Closes it: the backdrop fades out (200 ms) and the card shrinks, then it is gone when the fade ends (at once
   *  where the system asks for less motion: no fade). */
  function dismiss() {
    if (exiting) return;
    exiting = true;
    visible = false;
    if (matchMedia('(prefers-reduced-motion: reduce)').matches) onclose();
  }
  function ontransitionend(e: TransitionEvent) {
    if (exiting && e.target === e.currentTarget && e.propertyName === 'opacity') onclose();
  }

  function onkeydown(e: KeyboardEvent) {
    e.stopPropagation();
    if (e.key === 'Escape') {
      e.preventDefault();
      if (closable) dismiss();
    } else trapTab(e, card!);
  }
</script>

<!-- svelte-ignore a11y_no_noninteractive_element_interactions (the dialog takes the keys of everything inside) -->
<div
  class={['onboarding-a-overlay', { visible, exiting }]}
  role="dialog"
  aria-modal="true"
  aria-label={label}
  tabindex="-1"
  {onkeydown}
  {ontransitionend}
  onmousedown={(e) => closable && e.target === e.currentTarget && dismiss()}
>
  <div class={['onboarding-a-card', { small }]} bind:this={card}>
    {#if closable}
      <button class="onboarding-a-close-btn" type="button" aria-label="Close" onclick={dismiss}>
        <span class="codicon codicon-close"></span>
      </button>
    {/if}
    {#if !small}<div class="onboarding-a-header">{@render header?.()}</div>{/if}
    <div class="onboarding-a-body">{@render children()}</div>
    <div class="onboarding-a-footer">
      <div class="onboarding-a-footer-left">{@render footerLeft?.(dismiss)}</div>
      <div class="onboarding-a-footer-right">{@render footerRight?.(dismiss)}</div>
    </div>
  </div>
</div>

<style>
  /* VS Code's welcomeOnboarding CSS (1.147), its colours as Stroma's tokens: the card, its buttons, and the sign-in
     step's layout. */
  :global {
    .onboarding-a-overlay {
      position: fixed;
      inset: 0;
      z-index: 943; /* (over the title bar and the modal's backdrop, under the window's buttons and the quick input) */
      display: flex;
      align-items: center;
      justify-content: center;
      background: #0006;
      backdrop-filter: blur(8px);
      opacity: 0;
      outline: none;
      transition: opacity 0.3s cubic-bezier(0.16, 1, 0.3, 1);
    }
    .onboarding-a-overlay.visible {
      opacity: 1;
    }
    .onboarding-a-overlay.exiting {
      opacity: 0;
      transition: opacity 0.2s ease-out;
    }
    .onboarding-a-card {
      box-sizing: content-box; /* (VS Code's: its border outside the 960 x 570) */
      background: var(--editor-bg);
      color: var(--editor-fg);
      border: 1px solid var(--widget-border);
      border-radius: 12px;
      box-shadow:
        0 16px 48px #0006,
        0 0 0 1px #ffffff0d inset;
      width: min(960px, 92vw);
      height: min(570px, 85vh);
      display: flex;
      flex-direction: column;
      overflow: hidden;
      position: relative;
      transform: scale(0.96) translateY(8px);
      transition: transform 0.3s cubic-bezier(0.16, 1, 0.3, 1);
    }
    .onboarding-a-card.small {
      width: min(520px, 92vw);
      height: auto;
      max-height: 85vh;
    }
    .onboarding-a-card.small .onboarding-a-body {
      padding: 32px 40px 24px;
      overflow: auto;
    }
    .onboarding-a-card.small .onboarding-a-footer {
      padding: 16px 40px 20px;
    }
    .visible .onboarding-a-card {
      transform: scale(1) translateY(0);
    }
    .exiting .onboarding-a-card {
      transform: scale(0.96) translateY(8px);
    }
    .onboarding-a-header {
      display: flex;
      align-items: center;
      justify-content: space-between;
      padding: 20px 28px 0;
    }
    .onboarding-a-close-btn {
      position: absolute;
      top: 16px;
      right: 16px;
      z-index: 1;
      display: flex;
      align-items: center;
      justify-content: center;
      width: 28px;
      height: 28px;
      border: none;
      border-radius: 6px;
      background: transparent;
      color: var(--fg-description);
      cursor: pointer;
      padding: 0;
      transition:
        background 0.15s ease,
        color 0.15s ease;
    }
    .onboarding-a-close-btn:hover {
      background: var(--toolbar-hover);
      color: var(--editor-fg);
    }
    .onboarding-a-body {
      flex: 1;
      display: flex;
      flex-direction: column;
      padding: 20px 28px 18px;
      overflow: hidden;
      min-height: 0;
    }
    .onboarding-a-step-title {
      font-size: 22px;
      font-weight: 600;
      margin: 0 0 4px;
      color: var(--editor-fg);
      line-height: 1.3;
    }
    .onboarding-a-step-subtitle {
      font-size: 13px;
      color: var(--fg-description);
      margin: 0 0 14px;
      padding-bottom: 14px;
      border-bottom: 1px solid var(--widget-border);
      line-height: 1.5;
    }
    .onboarding-a-step-content {
      flex: 1;
      display: flex;
      flex-direction: column;
      min-height: 0;
    }
    .onboarding-a-footer {
      display: flex;
      align-items: center;
      justify-content: space-between;
      padding: 16px 28px 20px;
      border-top: 1px solid var(--widget-border);
    }
    .onboarding-a-footer-left {
      display: flex;
      align-items: center;
      gap: 12px;
    }
    .onboarding-a-footer-right {
      display: flex;
      gap: 8px;
    }
    /* (the buttons keep the browser's normal line height, as VS Code's do) */
    .onboarding-a-card button {
      line-height: normal;
    }
    .onboarding-a-btn {
      padding: 6px 16px;
      border-radius: 6px;
      border: 1px solid transparent;
      cursor: pointer;
      font-size: 13px;
      font-family: inherit;
      outline: none;
      transition:
        background 0.15s ease,
        opacity 0.15s ease;
    }
    .onboarding-a-btn:focus-visible,
    .onboarding-a-close-btn:focus-visible {
      outline: 2px solid var(--focus);
      outline-offset: 2px;
    }
    .onboarding-a-card.small .onboarding-a-btn:disabled {
      opacity: 0.4;
      cursor: default;
    }
    .onboarding-a-btn-primary {
      background: var(--button-bg);
      color: var(--button-fg);
    }
    .onboarding-a-btn-primary:focus-visible {
      outline: none;
      box-shadow:
        0 0 0 2px var(--widget-bg),
        0 0 0 4px var(--focus);
    }
    .onboarding-a-btn-primary:hover {
      background: var(--button-hover);
    }
    .onboarding-a-btn-secondary {
      background: var(--button-secondary-bg);
      color: var(--button-secondary-fg);
    }
    .onboarding-a-btn-secondary:hover {
      background: var(--button-secondary-hover);
    }
    /* The sign-in step: the logo and the text side by side, centred, a stacked column in narrow windows. */
    .onboarding-a-signin {
      display: grid;
      grid-template-columns: auto auto;
      align-items: center;
      justify-content: center;
      gap: 34px;
      width: 100%;
      margin: 0 auto;
      padding: 4px 0 60px;
      min-height: 0;
      flex: 1;
      position: relative;
    }
    .onboarding-a-signin-brand {
      display: flex;
      align-items: center;
      justify-content: center;
      flex: 0 0 170px;
    }
    .onboarding-a-signin-brand-icon {
      display: inline-flex;
      align-items: center;
      justify-content: center;
      width: 152px;
      height: 152px;
    }
    .onboarding-a-signin-content {
      display: flex;
      flex-direction: column;
      gap: 12px;
      min-height: 0;
      min-width: 0;
      max-width: 500px;
    }
    .onboarding-a-signin-content-main {
      display: flex;
      flex-direction: column;
      justify-content: center;
      gap: 10px;
      min-width: 0;
    }
    .onboarding-a-signin-title {
      margin: 0;
      font-size: 22px;
      font-weight: 600;
      line-height: 1.15;
      color: var(--fg);
    }
    .onboarding-a-signin-subtitle {
      margin: 0;
      font-size: 14px;
      line-height: 1.45;
      color: var(--fg-description);
      white-space: nowrap;
    }
    .onboarding-a-signin-actions {
      display: flex;
      align-items: stretch;
      gap: 8px;
      margin-top: 4px;
      min-width: 0;
    }
    .onboarding-a-signin-confirmation {
      display: flex;
      align-items: center;
      gap: 8px;
      padding: 8px 0;
      font-size: 13px;
      color: var(--fg-description);
    }
    @media (max-width: 720px) {
      .onboarding-a-signin {
        display: flex;
        flex-direction: column;
        align-items: flex-start;
        gap: 20px;
      }
      .onboarding-a-signin-brand {
        flex-basis: auto;
        width: 100%;
        justify-content: flex-start;
      }
      .onboarding-a-signin-brand-icon {
        width: 124px;
        height: 124px;
      }
      .onboarding-a-signin-brand-icon svg {
        width: 78px;
        height: 78px;
      }
      .onboarding-a-signin-content {
        max-width: none;
        width: 100%;
      }
    }
    @media (prefers-reduced-motion: reduce) {
      .onboarding-a-overlay,
      .onboarding-a-card {
        transition: none !important;
      }
    }
  }
</style>
