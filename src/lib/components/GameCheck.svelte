<script lang="ts">
  /*
   * The game-file check's card (the vanilla check, games/vanilla.rs): it locks the window while Stroma reads or moves
   * a game's files (Check Game Files, the check after adding a game, the one before a launch, Clean Up), in the
   * onboarding's card (OnboardingCard), the sign-in step's layout: a large icon beside the text. The check can be
   * cancelled; its result stays in the card (a clean folder, or the files found with Clean Up...), as the sign-in step
   * turns into the account. The status bar shows the check too.
   */
  import { tick } from 'svelte';
  import { bytes } from '$lib/format';
  import type { GameCheckState } from '$lib/types';
  import OnboardingCard from './OnboardingCard.svelte';

  let {
    check,
    oncancel,
    oncleanup,
    onfull,
    oncheckagain,
    onclose,
  }: {
    check: GameCheckState;
    /** Cancel: the check stops (what it read is kept for the next one). */
    oncancel: () => void;
    /** Clean Up...: the core asks, then moves the files. */
    oncleanup: () => void;
    /** Read Every File: the check again, hashing every file. */
    onfull: () => void;
    /** Check Again, after a clean-up. */
    oncheckagain: () => void;
    onclose: () => void;
  } = $props();

  let card = $state<HTMLElement>();
  const name = $derived(check.game.name);
  const busy = $derived(check.phase === 'checking' || check.phase === 'cleaning');
  const [done, total] = $derived(check.progress ?? [0, 0]);
  /** The check has read all it had to: a launch goes on to start the game. */
  const read = $derived(!!check.progress && done >= total);
  const percent = $derived(total ? Math.floor((done * 100) / total) : 0);
  const files = (n: number) => `${n} ${n === 1 ? 'file' : 'files'}`;
  /** What the check found, by kind (the empty ones left out). */
  const found = $derived(
    check.report
      ? (
          [
            ['not from Steam', check.report.extra],
            ['changed', check.report.changed],
            ['missing', check.report.missing],
          ] as [string, string[]][]
        ).filter(([, paths]) => paths.length)
      : [],
  );
  const clean = $derived(check.phase === 'result' && !found.length);

  // Each step's main button takes the focus (the card's footer, as the onboarding's steps).
  $effect(() => {
    void check.phase;
    void tick().then(() =>
      (
        card?.querySelector<HTMLElement>('.onboarding-a-btn-primary') ??
        card?.querySelector<HTMLElement>('.onboarding-a-btn-secondary')
      )?.focus(),
    );
  });
</script>

<OnboardingCard label="Checking {name}'s files" closable={!busy} bind:card {onclose}>
  <div class="onboarding-a-signin game-check">
    <div class="onboarding-a-signin-brand">
      <span class="onboarding-a-signin-brand-icon">
        {#if check.phase === 'cleaning' || (check.launch && read)}
          <span class="big codicon codicon-loading codicon-modifier-spin" aria-hidden="true"></span>
        {:else if check.phase === 'checking'}
          <span class="big codicon codicon-verified" aria-hidden="true"></span>
        {:else if clean || check.phase === 'cleaned'}
          <span class="big codicon codicon-pass" aria-hidden="true"></span>
        {:else}
          <span class="big codicon codicon-warning" aria-hidden="true"></span>
        {/if}
      </span>
    </div>
    <div class="onboarding-a-signin-content">
      <div class="onboarding-a-signin-content-main">
        {#if check.phase === 'checking'}
          <h2 class="onboarding-a-signin-title">Checking {name}'s Files</h2>
          <p class="onboarding-a-signin-subtitle wrap">
            Stroma compares the game's folder with what Steam installed, so mods only ever go on top of the game as
            Steam has it.
          </p>
          <div class="onboarding-a-signin-actions column">
            {#if check.launch && read}
              <div class="onboarding-a-signin-confirmation">Starting {name}...</div>
            {:else}
              <div
                class="bar"
                role="progressbar"
                aria-label="Files read"
                aria-valuemin="0"
                aria-valuemax="100"
                aria-valuenow={check.progress ? percent : undefined}
              >
                <div class="bit" class:busy={!check.progress} style:width="{check.progress ? percent : 100}%"></div>
              </div>
              <div class="detail">
                {check.progress
                  ? `${bytes(done)} of ${bytes(total)} read (${percent}%)`
                  : 'Reading Steam’s list of the game’s files...'}
              </div>
              <div class="hint">The first check reads every file; later ones read only what changed since.</div>
            {/if}
          </div>
        {:else if check.phase === 'cleaning'}
          <h2 class="onboarding-a-signin-title">Cleaning Up {name}'s Folder</h2>
          <p class="onboarding-a-signin-subtitle wrap">
            Moving the files that aren't as Steam installed them into the game's library folder...
          </p>
        {:else if check.phase === 'cleaned'}
          <h2 class="onboarding-a-signin-title">Moved {files(check.moved ?? 0)} out of {name}'s Folder</h2>
          <p class="onboarding-a-signin-subtitle wrap">
            They're in "Found in Game Folder" in its library folder, to put back or make a mod of. If Steam is restoring
            the game's own files, check again once it has finished.
          </p>
        {:else if clean}
          <h2 class="onboarding-a-signin-title">{name}'s Folder Is as Steam Installed It</h2>
          <p class="onboarding-a-signin-subtitle wrap">
            {check.report?.checked} files checked.{check.full
              ? ''
              : ' Only files changed since the last check were read.'}
          </p>
        {:else}
          <h2 class="onboarding-a-signin-title">
            {check.launch ? `${name} Wasn't Started` : `${name}'s Folder Isn't as Steam Installed It`}
          </h2>
          <p class="onboarding-a-signin-subtitle wrap">
            {check.launch ? 'Its folder has ' : 'It has '}{found
              .map(([kind, paths]) => `${files(paths.length)} ${kind}`)
              .join(', ')}. Clean Up moves the extra and changed files into its library folder, where you can put them
            back or make a mod of them; Steam then restores its own.
          </p>
          <ul class="found" aria-label="Files found">
            {#each found as [kind, paths] (kind)}
              {#each paths as path (path)}
                <li><span class="path">{path}</span><span class="kind">{kind}</span></li>
              {/each}
            {/each}
          </ul>
        {/if}
      </div>
    </div>
  </div>
  {#snippet footerLeft()}
    {#if clean && !check.full}
      <button class="onboarding-a-btn onboarding-a-btn-secondary" type="button" onclick={onfull}>Read Every File</button
      >
    {/if}
  {/snippet}
  {#snippet footerRight(dismiss: () => void)}
    {#if check.phase === 'checking'}
      {#if !(check.launch && read)}
        <button class="onboarding-a-btn onboarding-a-btn-secondary" type="button" onclick={oncancel}>Cancel</button>
      {/if}
    {:else if check.phase === 'cleaned'}
      <button class="onboarding-a-btn onboarding-a-btn-secondary" type="button" onclick={dismiss}>Close</button>
      <button class="onboarding-a-btn onboarding-a-btn-primary" type="button" onclick={oncheckagain}>Check Again</button
      >
    {:else if check.phase === 'result'}
      {#if clean}
        <button class="onboarding-a-btn onboarding-a-btn-primary" type="button" onclick={dismiss}>Continue</button>
      {:else}
        <button class="onboarding-a-btn onboarding-a-btn-secondary" type="button" onclick={dismiss}>Not Now</button>
        <button class="onboarding-a-btn onboarding-a-btn-primary" type="button" onclick={oncleanup}>Clean Up...</button>
      {/if}
    {/if}
  {/snippet}
</OnboardingCard>

<style>
  /* (the sign-in step's layout, without the disclaimer's space under it) */
  .game-check {
    padding-bottom: 4px;
  }
  .big {
    font-size: 96px;
    color: var(--fg-description);
  }
  .big.codicon-pass {
    color: var(--progress);
  }
  .big.codicon-warning {
    color: var(--warning);
  }
  .wrap {
    white-space: normal;
  }
  .column {
    flex-direction: column;
    gap: 6px;
    width: 420px;
    max-width: 100%;
  }
  /* VS Code's progress bar (progressbar.css), 2 px; an unknown length runs as its infinite bar. */
  .bar {
    height: 2px;
    overflow: hidden;
    background: var(--widget-border);
  }
  .bit {
    height: 100%;
    background: var(--progress);
  }
  .bit.busy {
    width: 2% !important;
    animation: running 4s linear infinite;
  }
  @keyframes running {
    from {
      transform: translateX(0) scaleX(1);
    }
    to {
      transform: translateX(4950%) scaleX(3);
    }
  }
  .detail {
    font-size: 13px;
    color: var(--editor-fg);
    font-variant-numeric: tabular-nums;
  }
  .hint {
    font-size: 12px;
    color: var(--fg-description);
  }
  .found {
    list-style: none;
    margin: 4px 0 0;
    padding: 4px 0;
    max-height: 190px;
    overflow: auto;
    border: 1px solid var(--widget-border);
    border-radius: 6px;
    font-size: 12px;
  }
  .found li {
    display: flex;
    gap: 12px;
    padding: 1px 10px;
    line-height: 20px;
  }
  .path {
    flex: 1;
    min-width: 0;
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
  }
  .kind {
    flex: none;
    color: var(--fg-description);
  }
  @media (prefers-reduced-motion: reduce) {
    .bit.busy {
      animation: none;
    }
  }
</style>
