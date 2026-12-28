<script lang="ts">
  /*
   * The card that locks the window while a game runs (MO2's lock): in the onboarding's card (OnboardingCard), the
   * sign-in step's layout, as the game-file check's (GameCheck.svelte), which it follows at a launch. It shows from
   * the moment Steam is asked to start the game until Steam says it has ended, however it was started, and while a
   * tool that sees the game's mods runs (#56), until its process has ended. While the game mounts its mods it shows
   * how far that is, then what is in and what isn't. Unlock opens
   * the window for the rest of that run; Don't Lock Again turns the setting (`lock-while-running`) off.
   */
  import { tick } from 'svelte';
  import type { RunningGame } from '#lib/types.ts';
  import CardProgress from './CardProgress.svelte';
  import OnboardingCard from './OnboardingCard.svelte';

  let {
    name,
    run,
    onunlock,
    onnever,
    onstopwaiting,
  }: {
    /** The game's name. */
    name: string;
    run: RunningGame;
    /** Unlock: the window opens until the game's next run. */
    onunlock: () => void;
    /** Don't Lock Again: the setting goes off. */
    onnever: () => void;
    /** Stop Waiting: Steam isn't going to start it (its start was cancelled there). */
    onstopwaiting: () => void;
  } = $props();

  let card = $state<HTMLElement>();
  const starting = $derived(run.phase === 'starting');
  const mods = $derived(run.mounting);
  const mounting = $derived(!!mods && !mods.over);
  const plays = $derived(
    !run.modded
      ? 'without mods'
      : run.search
        ? 'for the search for the faulty mod'
        : run.profile
          ? `with the mods of its ${run.profile} profile`
          : 'with its mods',
  );
  /** What is known of its mods by now: they are in it, or it was started with them. */
  const stands = $derived(run.modded && !run.arrived ? `was started ${plays}` : `runs ${plays}`);
  /** What runs: the game, or a tool seeing its mods. */
  const what = $derived(run.tool ?? name);

  // (the dialog itself takes the focus: Enter or Space pressed for the game mustn't unlock)
  $effect(() => {
    void tick().then(() => card?.parentElement?.focus());
  });
</script>

<OnboardingCard label="{what} is running" closable={false} bind:card onclose={onunlock}>
  <div class="onboarding-a-signin game-running-card">
    <div class="onboarding-a-signin-brand">
      <span class="onboarding-a-signin-brand-icon">
        {#if starting || mounting}
          <span class="big codicon codicon-loading codicon-modifier-spin" aria-hidden="true"></span>
        {:else}
          <span class="big codicon codicon-{run.tool ? 'tools' : 'game'}" aria-hidden="true"></span>
        {/if}
      </span>
    </div>
    <div class="onboarding-a-signin-content">
      <div class="onboarding-a-signin-content-main">
        {#if mounting}
          <h2 class="onboarding-a-signin-title">Mounting {name}'s Mods</h2>
          <p class="onboarding-a-signin-subtitle wrap">
            {run.tool ? 'The tool' : 'The game'} loads its mods before it starts.
          </p>
          <div class="onboarding-a-signin-actions column">
            <CardProgress
              label="Mods mounted"
              percent={Math.floor((mods?.mille ?? 0) / 10)}
              doing={mods?.doing ?? ''}
            />
          </div>
        {:else if starting}
          <h2 class="onboarding-a-signin-title">Starting {name}</h2>
          <p class="onboarding-a-signin-subtitle wrap">
            Steam is starting it {plays}. If Steam asks something first, answer it there; if you cancelled the start in
            Steam, stop waiting.
          </p>
        {:else}
          <h2 class="onboarding-a-signin-title">{what} Is Running</h2>
          <p class="onboarding-a-signin-subtitle wrap">
            {#if run.tool}
              {run.arrived ? `It sees ${name}'s files ${plays}` : `It was started ${plays}`}. Stroma is locked until it
              ends: a running tool takes changes only at its next start, and can fail when a mod it is using is removed
              or updated. {name} starts once it has ended.
            {:else if run.search}
              It {stands}. See whether the problem is there, then close it: Stroma asks you next. What you save or
              change in it isn't kept.
            {:else}
              It {stands}. Stroma is locked until it ends: a running game takes changes only at its next start, and can
              fail when a mod it is using is removed or updated.
            {/if}
          </p>
          {#if run.modded && run.arrived === false}
            <p class="onboarding-a-signin-subtitle wrap failed" role="alert">
              <span class="codicon codicon-warning" aria-hidden="true"></span>The mods didn't come in: nothing of
              Stroma's is in {what}. Its log in Output may say why, or a virus scanner took Stroma's files away. Close
              it and launch it from Stroma again.
            </p>
          {/if}
          {#if mods?.mounted.length}
            <p class="onboarding-a-signin-subtitle wrap mounted">
              <span class="codicon codicon-check" aria-hidden="true"></span>Loaded: {mods.mounted.join(', ')}
            </p>
          {/if}
          {#each mods?.failed ?? [] as what, i (i)}
            <p class="onboarding-a-signin-subtitle wrap failed">
              <span class="codicon codicon-warning" aria-hidden="true"></span>{what}
            </p>
          {/each}
        {/if}
      </div>
    </div>
  </div>
  {#snippet footerLeft()}
    {#if !starting}
      <button class="onboarding-a-btn onboarding-a-btn-secondary" type="button" onclick={onnever}>
        Don't Lock Again
      </button>
    {/if}
  {/snippet}
  {#snippet footerRight(dismiss: () => void)}
    {#if starting}
      <button class="onboarding-a-btn onboarding-a-btn-secondary" type="button" onclick={onstopwaiting}>
        Stop Waiting
      </button>
    {:else}
      <button class="onboarding-a-btn onboarding-a-btn-primary" type="button" onclick={dismiss}>Unlock</button>
    {/if}
  {/snippet}
</OnboardingCard>

<style>
  /* (as GameCheck's) */
  .game-running-card {
    padding-bottom: 4px;
  }
  .big {
    font-size: 96px;
    color: var(--fg-description);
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
  .mounted,
  .failed {
    margin-top: 8px;
  }
  .mounted .codicon,
  .failed .codicon {
    margin-right: 6px;
    vertical-align: text-bottom;
  }
  .failed .codicon {
    color: var(--warning);
  }
</style>
