<script lang="ts">
  /*
   * The first download without a sign-in (#125): what it is for, why Nexus Mods wants an account and what comes next.
   * Signing in goes on with the download; Not Now, Escape and the close button leave it. In the first start's card, small.
   * Until Nexus registers Stroma, Continue with Nexus Mods opens the API Access page and the key's form is in the card.
   */
  import { tick } from 'svelte';
  import type { AccountView } from '#lib/types.ts';
  import { API_ACCESS_PAGE, NEXUS_PRIVACY, NEXUS_TERMS, REGISTER_PAGE } from '#lib/workbench/nexusaccount.svelte.ts';
  import type { SignInReason } from '#lib/workbench/nexusaccount.svelte.ts';
  import ApiKeyForm from './ApiKeyForm.svelte';
  import OnboardingCard from './OnboardingCard.svelte';

  let {
    reason,
    account,
    keyAsk = $bindable(null),
    onsignin,
    onkeysubmit,
    onlink,
    onclose,
  }: {
    reason: SignInReason;
    account: AccountView | null;
    /** The API key asked for (the key typed, a refused key's message, a check under way), null when not. */
    keyAsk?: { key: string; error: string | null; busy: boolean } | null;
    onsignin: () => void;
    onkeysubmit: () => void;
    /** Opens a link in the browser. */
    onlink: (url: string) => void;
    /** Not now. */
    onclose: () => void;
  } = $props();

  const title = $derived(reason.name ? `Sign in to download '${reason.name}'` : 'Sign in to download the mod');
  const waits = $derived(!!account?.signingIn);

  let card = $state<HTMLElement>();
  // (the main button takes the focus, also when the wait for the browser ends without a sign-in; the key's form its own)
  $effect(() => {
    if (!keyAsk && !waits)
      void tick().then(() => card?.querySelector<HTMLElement>('.onboarding-a-btn-primary')?.focus());
  });
  function link(e: MouseEvent) {
    e.preventDefault();
    onlink((e.currentTarget as HTMLAnchorElement).href);
  }
</script>

<OnboardingCard label={title} small bind:card {onclose}>
  <div class="heading">
    <span class="codicon codicon-account" aria-hidden="true"></span>
    <h2>{title}</h2>
  </div>
  {#if keyAsk}
    <ApiKeyForm
      bind:key={keyAsk.key}
      error={keyAsk.error}
      busy={keyAsk.busy}
      onsubmit={onkeysubmit}
      onopenpage={() => onlink(API_ACCESS_PAGE)}
    />
  {:else}
    <p>
      Nexus Mods needs an account for downloads.
      {account?.available
        ? 'You sign in on their page in your browser, so Stroma never sees your password.'
        : 'You copy a key from their page in your browser, so Stroma never sees your password.'}
    </p>
    {#if reason.from === 'page'}
      <p>
        With a free account, the mod's page opens next: press <strong>Mod Manager Download</strong> there, and it arrives
        here. With Premium it downloads right away.
      </p>
    {:else if reason.from === 'collection'}
      <p>With a free account, you download each mod on its page. With Premium they all download by themselves.</p>
    {/if}
    {#if waits}
      <p class="onboarding-a-signin-confirmation" role="status">
        <span class="codicon codicon-loading codicon-modifier-spin" aria-hidden="true"></span>
        Waiting for Nexus Mods sign-in to complete...
      </p>
    {/if}
  {/if}
  <p class="terms">
    By signing in, you agree to Nexus Mods' <a href={NEXUS_TERMS} onclick={link}>Terms</a>
    and <a href={NEXUS_PRIVACY} onclick={link}>Privacy Statement</a>.
  </p>
  {#snippet footerLeft()}
    <a href={REGISTER_PAGE} onclick={link}>Create an Account</a>
  {/snippet}
  {#snippet footerRight(dismiss: () => void)}
    <button class="onboarding-a-btn onboarding-a-btn-secondary" type="button" onclick={dismiss}>Not Now</button>
    {#if keyAsk}
      <button
        class="onboarding-a-btn onboarding-a-btn-primary"
        type="button"
        disabled={keyAsk.busy || !keyAsk.key.trim()}
        onclick={onkeysubmit}
      >
        Sign In
      </button>
    {:else}
      <button class="onboarding-a-btn onboarding-a-btn-primary" type="button" disabled={waits} onclick={onsignin}>
        Continue with Nexus Mods
      </button>
    {/if}
  {/snippet}
</OnboardingCard>

<style>
  .heading {
    display: flex;
    gap: 16px;
    align-items: center;
    margin-bottom: 16px;
    padding-right: 32px;
  }
  .heading .codicon {
    font-size: 24px;
    color: var(--info);
  }
  h2 {
    margin: 0;
    font-size: 18px;
    font-weight: 600;
    line-height: 24px;
    overflow-wrap: anywhere;
  }
  p {
    margin: 0 0 12px;
    line-height: 1.5;
    color: var(--fg-description);
  }
  .terms {
    margin: 12px 0 0;
    font-size: 11px;
  }
  p + .terms {
    margin-top: 0;
  }
  a {
    color: var(--fg-link);
    text-decoration: none;
  }
  a:hover {
    text-decoration: underline;
  }
</style>
