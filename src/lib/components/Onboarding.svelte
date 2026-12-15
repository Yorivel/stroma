<script lang="ts">
  /*
   * VS Code's first-start onboarding (contrib/welcomeOnboarding: "Welcome Onboarding 2026", shown on a new install
   * while `workbench.welcomePage.experimentalOnboarding` is on, its default): a card over the whole window, blurred
   * behind, in two steps. Sign in (the product's logo, "Welcome to ...", the sign-in button; once signed in, a check
   * and "You're signed in.") and Make It Yours (the colour themes as preview cards, picked at once). Measured live
   * and read from VS Code 1.147's code and CSS, 2026-12-13.
   *
   * Stroma's steps are the same two: Nexus Mods instead of GitHub (one provider, so one button), Stroma's four
   * themes in one row of four (as VS Code shows four when it leaves out Solarized). The cards preview a mod list in
   * each theme's colours (themes.generated.css `[data-theme-preview]`), where VS Code's show code.
   *
   * Keys as VS Code's: Escape, the close button or a press on the backdrop end it (as "skip"); Tab stays inside; the
   * arrow keys, Home and End move between the theme cards and pick them; every other key stays in the card (the
   * window's shortcuts wait). The window's own buttons stay above it, usable (VS Code's are Windows' own).
   *
   * Without Nexus's OAuth (a build without its client id), "Continue with Nexus Mods" opens the API Access page and
   * the button makes way for the key's form (ApiKeyForm) and Sign In, in the step itself (`keyAsk`). Signed in, the
   * step shows what the account can do in Stroma, Free or Premium (AccountTiers), where VS Code says "You're signed
   * in."
   */
  import { tick } from 'svelte';
  import { roveItems } from '$lib/keys';
  import { trapTab, tabbable } from '$lib/dom';
  import type { AccountView, ColorTheme } from '$lib/types';
  import AccountTiers from './AccountTiers.svelte';
  import ApiKeyForm from './ApiKeyForm.svelte';
  import Logo from './Logo.svelte';

  let {
    account,
    theme,
    onsignin,
    keyAsk = $bindable(null),
    onkeysubmit,
    onopenkeypage,
    onpicktheme,
    onlink,
    ondone,
  }: {
    /** The Nexus Mods account (null until the core answers). */
    account: AccountView | null;
    theme: ColorTheme;
    onsignin: () => void;
    /** The API key asked for (the key typed, a refused key's message, a check under way), null when not. */
    keyAsk?: { key: string; error: string | null; busy: boolean } | null;
    /** Sign In with the key typed. */
    onkeysubmit: () => void;
    /** Opens the API Access page again. */
    onopenkeypage: () => void;
    onpicktheme: (theme: ColorTheme) => void;
    /** A link was clicked: opened in the browser (the core's open_link). */
    onlink: (url: string) => void;
    /** It closed: finished (Get Started) or skipped. */
    ondone: () => void;
  } = $props();

  /** The themes in VS Code's order (dark, high contrast, light, high contrast), with their pick list labels. */
  const THEMES: { id: ColorTheme; label: string }[] = [
    { id: 'dark-plus', label: 'Dark+' },
    { id: 'dark-hc', label: 'Dark High Contrast' },
    { id: 'light-plus', label: 'Light+' },
    { id: 'light-hc', label: 'Light High Contrast' },
  ];
  /** A preview card's mods: name, version, enabled. */
  const MODS: [string, string, boolean][] = [
    ['Better Textures', '2.1.0', true],
    ['Quieter Menus', '1.4.2', true],
    ['Sharper Shadows', '0.9.1', false],
    ['Calm Weather', '1.0.0', true],
  ];
  /** Nexus Mods' terms and privacy statement, linked under the sign-in as VS Code links GitHub's. */
  const NEXUS_TERMS = 'https://help.nexusmods.com/article/18-terms-of-service';
  const NEXUS_PRIVACY = 'https://help.nexusmods.com/article/20-privacy-policy';
  /** A link opens in the browser, never in Stroma's window. */
  function link(e: MouseEvent) {
    e.preventDefault();
    onlink((e.currentTarget as HTMLAnchorElement).href);
  }

  const STEP_INDEXES = [0, 1];
  const STEPS = STEP_INDEXES.length;

  let step = $state(0);
  let visible = $state(false);
  let exiting = $state(false);
  let card = $state<HTMLElement>();
  let content = $state<HTMLElement>();
  const signedIn = $derived(!!account?.account);
  const last = $derived(step === STEPS - 1);

  // Fades in on the next frame (VS Code: "entering", then "visible"); focus moves in, and back on closing.
  const before = document.activeElement;
  $effect(() => {
    document.documentElement.dataset.onboarding = '';
    requestAnimationFrame(() => (visible = true));
    return () => {
      delete document.documentElement.dataset.onboarding;
      if (before instanceof HTMLElement && before.isConnected) before.focus();
    };
  });

  /** The step's first stop takes the focus, else the footer's main button (_focusCurrentStepElement). */
  async function focusStep() {
    await tick();
    const first = content && tabbable(content)[0];
    (first ?? card?.querySelector<HTMLElement>('.onboarding-a-btn-primary, .onboarding-a-btn-secondary'))?.focus();
  }
  $effect(() => {
    void step;
    void focusStep();
  });

  /** Closes it: the backdrop fades out (200 ms) and the card shrinks, then it is gone when the fade ends (at once
   *  where the system asks for less motion: no fade). */
  function dismiss() {
    if (exiting) return;
    exiting = true;
    visible = false;
    if (matchMedia('(prefers-reduced-motion: reduce)').matches) ondone();
  }
  function ontransitionend(e: TransitionEvent) {
    if (exiting && e.target === e.currentTarget && e.propertyName === 'opacity') ondone();
  }
  const next = () => (last ? dismiss() : step++);

  function onkeydown(e: KeyboardEvent) {
    e.stopPropagation();
    if (e.key === 'Escape') {
      e.preventDefault();
      dismiss();
    } else trapTab(e, card!);
  }

  /** The theme cards: a radio group, the arrow keys (wrapping), Home and End move and pick (VS Code's cards). */
  function oncardkey(e: KeyboardEvent) {
    const cards = [...(content?.querySelectorAll<HTMLElement>('.onboarding-a-theme-card') ?? [])];
    if (roveItems(e, cards, { orientation: 'both' })) (document.activeElement as HTMLElement).click();
    else if (e.key === 'Enter' || e.key === ' ') {
      e.preventDefault();
      (e.currentTarget as HTMLElement).click();
    }
  }
</script>

<!-- svelte-ignore a11y_no_noninteractive_element_interactions (the dialog takes the keys of everything inside) -->
<div
  class="onboarding-a-overlay"
  class:visible
  class:exiting
  role="dialog"
  aria-modal="true"
  aria-label="Welcome to Stroma"
  tabindex="-1"
  {onkeydown}
  {ontransitionend}
  onmousedown={(e) => e.target === e.currentTarget && dismiss()}
>
  <div class="onboarding-a-card" bind:this={card}>
    <button class="onboarding-a-close-btn" type="button" aria-label="Close" onclick={dismiss}>
      <span class="codicon codicon-close"></span>
    </button>
    <div class="onboarding-a-header">
      <div class="onboarding-a-progress">
        {#each STEP_INDEXES as i (i)}
          <span class="onboarding-a-progress-dot" class:active={i === step} class:completed={i < step}></span>
        {/each}
        <span class="onboarding-a-step-label">{step + 1} of {STEPS}</span>
      </div>
    </div>
    <div class="onboarding-a-body">
      {#if step === 1}
        <h2 class="onboarding-a-step-title">Make It Yours</h2>
        <p class="onboarding-a-step-subtitle">
          Tip: Press <kbd class="onboarding-a-kbd">Ctrl</kbd>+<kbd class="onboarding-a-kbd">Shift</kbd>+<kbd
            class="onboarding-a-kbd">P</kbd
          > to access all Stroma commands.
        </p>
      {/if}
      <div class="onboarding-a-step-content" bind:this={content}>
        {#if step === 0}
          <div class="onboarding-a-signin">
            <div class="onboarding-a-signin-brand">
              <span class="onboarding-a-signin-brand-icon"><Logo size={148} /></span>
            </div>
            <div class="onboarding-a-signin-content">
              <div class="onboarding-a-signin-content-main">
                <h2 class="onboarding-a-signin-title">Welcome to Stroma</h2>
                <p class="onboarding-a-signin-subtitle">Sign in to download mods from Nexus Mods.</p>
                <div class="onboarding-a-signin-actions">
                  {#if account?.account}
                    <AccountTiers account={account.account} {onlink} />
                  {:else if account?.signingIn}
                    <div class="onboarding-a-signin-confirmation">
                      <span class="codicon codicon-loading codicon-modifier-spin" aria-hidden="true"></span>
                      <span>Waiting for Nexus Mods sign-in to complete...</span>
                    </div>
                  {:else if keyAsk}
                    <div class="onboarding-a-signin-key">
                      <ApiKeyForm
                        bind:key={keyAsk.key}
                        error={keyAsk.error}
                        busy={keyAsk.busy}
                        onsubmit={onkeysubmit}
                        onopenpage={onopenkeypage}
                      />
                      <button
                        class="onboarding-a-btn onboarding-a-btn-primary"
                        type="button"
                        disabled={keyAsk.busy || !keyAsk.key.trim()}
                        onclick={onkeysubmit}>Sign In</button
                      >
                    </div>
                  {:else}
                    <button class="onboarding-a-signin-btn primary" type="button" onclick={onsignin}>
                      <span class="onboarding-a-signin-btn-label">Continue with Nexus Mods</span>
                    </button>
                  {/if}
                </div>
              </div>
            </div>
            <!-- (VS Code's disclaimer under its sign-in: the service's terms and privacy statement; Copilot's own
                 lines about public code and data use have no Stroma counterpart) -->
            <div class="onboarding-a-signin-footer">
              <div class="onboarding-a-signin-disclaimer-col">
                <div class="onboarding-a-signin-disclaimer">
                  By signing in, you agree to Nexus Mods' <a href={NEXUS_TERMS} onclick={link}>Terms</a>
                  and <a href={NEXUS_PRIVACY} onclick={link}>Privacy Statement</a>.
                </div>
              </div>
            </div>
          </div>
        {:else}
          <div class="onboarding-a-personalize">
            <div class="onboarding-a-section-label">Color Theme</div>
            <div class="onboarding-a-theme-hint">You can change this anytime in Settings.</div>
            <div class="onboarding-a-theme-grid" role="radiogroup" aria-label="Choose a color theme">
              {#each THEMES as t (t.id)}
                <div
                  class="onboarding-a-theme-card"
                  class:selected={t.id === theme}
                  role="radio"
                  aria-checked={t.id === theme}
                  aria-label={t.label}
                  tabindex="0"
                  data-theme-preview={t.id}
                  onclick={() => onpicktheme(t.id)}
                  onkeydown={oncardkey}
                >
                  <div class="onboarding-a-theme-preview">
                    <svg class="onboarding-a-theme-preview-img" viewBox="0 0 280 82" aria-hidden="true">
                      <rect class="editor" width="280" height="82" />
                      <rect class="shell" width="22" height="82" />
                      {#each [5, 21, 37] as y (y)}<rect
                          class="activity"
                          x="5"
                          {y}
                          width="12"
                          height="12"
                          rx="2"
                        />{/each}
                      <rect class="strip" x="22" width="258" height="18" />
                      <path class="edge" d="M22 18.5h258M22.5 0v82" />
                      <text class="tab" x="30" y="12">Mods</text>
                      <path class="underline" d="M30 16h19" />
                      <text class="tab inactive" x="58" y="12">Downloads</text>
                      {#each MODS as [name, version, on], i (name)}
                        <rect class="box" x="30.5" y={26.5 + i * 13} width="7" height="7" rx="1.5" />
                        {#if on}<path class="check" d="M32 {30 + i * 13}l1.5 1.5 3-3" />{/if}
                        <text class="name" x="43" y={33 + i * 13}>{name}</text>
                        <text class="version" x="270" y={33 + i * 13}>{version}</text>
                      {/each}
                    </svg>
                  </div>
                  <div class="onboarding-a-theme-label">{t.label}</div>
                </div>
              {/each}
            </div>
          </div>
        {/if}
      </div>
    </div>
    <div class="onboarding-a-footer">
      <div class="onboarding-a-footer-left">
        {#if last && !signedIn}
          <button
            class="onboarding-a-signin-nudge-btn"
            type="button"
            onclick={() => {
              step = 0;
              onsignin();
            }}>Sign in with Nexus Mods</button
          >
        {/if}
      </div>
      <div class="onboarding-a-footer-right">
        {#if step > 0}
          <button class="onboarding-a-btn onboarding-a-btn-secondary" type="button" onclick={() => step--}>Back</button>
        {/if}
        <button
          class="onboarding-a-btn {step === 0 && !signedIn ? 'onboarding-a-btn-secondary' : 'onboarding-a-btn-primary'}"
          type="button"
          onclick={next}
        >
          {last ? 'Get Started' : step === 0 && !signedIn ? 'Continue without Signing In' : 'Continue'}
        </button>
      </div>
    </div>
  </div>
</div>

<style>
  /* VS Code's welcomeOnboarding CSS (1.147), its colours as Stroma's tokens. */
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
  .onboarding-a-progress {
    display: flex;
    align-items: center;
    gap: 6px;
  }
  .onboarding-a-progress-dot {
    width: 8px;
    height: 8px;
    border-radius: 50%;
    background: var(--focus);
    opacity: 0.25;
    outline: 1px solid var(--contrast-border);
    transition: all 0.25s cubic-bezier(0.16, 1, 0.3, 1);
  }
  .onboarding-a-progress-dot.active {
    width: 24px;
    border-radius: 4px;
    opacity: 1;
  }
  .onboarding-a-progress-dot.completed {
    opacity: 0.7;
  }
  .onboarding-a-step-label {
    position: absolute;
    width: 1px;
    height: 1px;
    margin: -1px;
    overflow: hidden;
    clip: rect(0, 0, 0, 0);
    white-space: nowrap;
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
  button {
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
  .onboarding-a-close-btn:focus-visible,
  .onboarding-a-signin-btn:focus-visible,
  .onboarding-a-theme-card:focus-visible {
    outline: 2px solid var(--focus);
    outline-offset: 2px;
  }
  .onboarding-a-btn-primary {
    background: var(--button-bg);
    color: var(--button-fg);
  }
  .onboarding-a-btn-primary:focus-visible,
  .onboarding-a-signin-btn.primary:focus-visible {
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
  /* The disclaimer at the sign-in step's foot (the step keeps 60px free under its content for it). */
  .onboarding-a-signin-footer {
    position: absolute;
    bottom: 0;
    left: 0;
    right: 0;
    display: flex;
    flex-direction: column;
    align-items: flex-start;
    text-align: left;
    gap: 8px;
  }
  .onboarding-a-signin-disclaimer-col {
    display: flex;
    flex-direction: column;
    gap: 4px;
  }
  .onboarding-a-signin-disclaimer {
    font-size: 11px;
    line-height: 1.4;
    color: var(--fg-description);
    white-space: normal;
  }
  .onboarding-a-signin-disclaimer a {
    color: var(--fg-link);
    text-decoration: none;
  }
  .onboarding-a-signin-disclaimer a:hover {
    text-decoration: underline;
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
  /* The key's form: as wide as the text column allows, Sign In under it on the left. */
  .onboarding-a-signin-key {
    display: flex;
    flex-direction: column;
    align-items: flex-start;
    gap: 12px;
    width: 100%;
    max-width: 360px;
  }
  .onboarding-a-signin-key > :global(.api-key-form) {
    align-self: stretch;
  }
  .onboarding-a-signin-key > button:disabled {
    opacity: 0.5;
    cursor: default;
  }
  .onboarding-a-signin-btn {
    display: flex;
    align-items: center;
    justify-content: center;
    gap: 10px;
    padding: 0 16px;
    height: 40px;
    border-radius: 8px;
    border: 1px solid var(--widget-border);
    background: var(--editor-bg);
    color: var(--editor-fg);
    cursor: pointer;
    font-size: 13px;
    font-weight: 600;
    font-family: inherit;
    outline: none;
    transition:
      background 0.12s ease,
      border-color 0.12s ease;
  }
  .onboarding-a-signin-btn.primary {
    background: var(--button-bg);
    color: var(--button-fg);
    border-color: var(--button-bg);
  }
  .onboarding-a-signin-btn.primary:hover {
    background: var(--button-hover);
  }
  .onboarding-a-signin-btn-label {
    white-space: nowrap;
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
    .onboarding-a-signin-brand-icon :global(svg) {
      width: 78px;
      height: 78px;
    }
    .onboarding-a-signin-content {
      max-width: none;
      width: 100%;
    }
    .onboarding-a-theme-grid {
      grid-template-columns: repeat(2, minmax(0, 1fr));
    }
  }
  .onboarding-a-signin-nudge-btn {
    padding: 4px 12px;
    border-radius: 6px;
    border: 1px solid var(--widget-border);
    background: var(--button-secondary-bg);
    color: var(--button-secondary-fg);
    font-size: 12px;
    font-family: inherit;
    cursor: pointer;
    white-space: nowrap;
    transition: background 0.12s ease;
  }
  .onboarding-a-signin-nudge-btn:hover {
    background: var(--button-secondary-hover);
  }
  .onboarding-a-signin-nudge-btn:focus-visible {
    outline: 2px solid var(--focus);
    outline-offset: -2px;
  }
  .onboarding-a-kbd {
    display: inline-block;
    padding: 1px 6px;
    font-family: var(--font-editor);
    font-size: 11px;
    line-height: 1.4;
    color: var(--keybinding-fg);
    background-color: var(--keybinding-bg);
    border: 1px solid var(--keybinding-border);
    border-bottom-color: var(--keybinding-bottom-border);
    border-radius: 3px;
    vertical-align: middle;
  }
  /* Make It Yours: the theme cards. */
  .onboarding-a-personalize {
    display: flex;
    flex-direction: column;
    flex: 1;
    width: 100%;
    min-height: 0;
  }
  .onboarding-a-section-label {
    font-size: 11px;
    font-weight: 600;
    text-transform: uppercase;
    letter-spacing: 0.5px;
    color: var(--fg-description);
    margin-bottom: 2px;
  }
  .onboarding-a-theme-hint {
    font-size: 11px;
    color: var(--fg-description);
    margin-bottom: 8px;
  }
  .onboarding-a-theme-grid {
    display: grid;
    grid-template-columns: repeat(4, minmax(0, 1fr));
    gap: 10px;
    padding: 4px;
  }
  .onboarding-a-theme-card {
    border-radius: 8px;
    border: 2px solid var(--widget-border);
    cursor: pointer;
    overflow: hidden;
    outline: none;
    transition:
      border-color 0.15s ease,
      transform 0.15s ease;
  }
  .onboarding-a-theme-card:hover {
    border-color: var(--focus);
    transform: translateY(-1px);
  }
  .onboarding-a-theme-card.selected {
    border-color: var(--focus);
    box-shadow: 0 0 0 1px var(--focus);
  }
  /* (High Contrast: the cards outlined in the window's contrast colours) */
  :global(:root[data-theme$='-hc']) .onboarding-a-theme-card {
    border-color: var(--contrast-border);
  }
  :global(:root[data-theme$='-hc']) .onboarding-a-theme-card:is(:hover, .selected) {
    border-color: var(--contrast-active-border);
    box-shadow: 0 0 0 1px var(--contrast-active-border);
  }
  .onboarding-a-theme-preview {
    overflow: hidden;
  }
  .onboarding-a-theme-preview-img {
    display: block;
    width: 100%;
    height: auto;
    font-family: var(--font-ui);
  }
  .onboarding-a-theme-label {
    padding: 4px 6px;
    font-size: 12px;
    font-weight: var(--font-semibold);
    text-align: center;
    color: var(--editor-fg);
    border-top: 1px solid var(--widget-border);
    background: var(--widget-bg);
  }
  /* A preview card's picture: in its own theme's colours (the card's data-theme-preview sets them). */
  .editor {
    fill: var(--editor-bg);
  }
  .shell {
    fill: var(--shell);
  }
  .activity {
    fill: var(--activity-fg);
    opacity: 0.35;
  }
  .strip {
    fill: var(--tabs-strip);
  }
  .edge {
    stroke: var(--contrast-border);
    fill: none;
  }
  .tab {
    font-size: 7px;
    fill: var(--tab-active-fg);
  }
  .tab.inactive {
    fill: var(--tab-fg);
  }
  .underline {
    stroke: var(--focus);
    stroke-width: 1.5;
  }
  .box {
    fill: var(--checkbox-bg);
    stroke: var(--checkbox-border);
  }
  .check {
    fill: none;
    stroke: var(--checkbox-fg);
    stroke-width: 1.2;
  }
  .name {
    font-size: 8px;
    fill: var(--fg);
  }
  .version {
    font-size: 8px;
    fill: var(--fg-description);
    text-anchor: end;
  }
  @media (prefers-reduced-motion: reduce) {
    .onboarding-a-overlay,
    .onboarding-a-card,
    .onboarding-a-progress-dot,
    .onboarding-a-theme-card {
      transition: none !important;
    }
  }
</style>
