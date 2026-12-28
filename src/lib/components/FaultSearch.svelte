<script lang="ts">
  /*
   * The card of the search for the mod that causes a problem (#116; lib/workbench/faultsearch.svelte.ts), after VS Code's Extension
   * Bisect: the game is started without its mods first, then with some of them left out, and after each start the card asks
   * whether the problem was there. In the onboarding's card (OnboardingCard), the sign-in step's layout, as the other cards
   * around a start (GameCheck, GameRunning), which take its place while the game is checked and runs.
   *
   * VS Code asks in a small box that can be overlooked behind a game; here the answer is what one comes back for. Neither
   * answer is the main button: Enter may not say something the user hasn't seen.
   */
  import { tick } from 'svelte';
  import { plural } from '#lib/format.ts';
  import type { FaultSearch } from '#lib/workbench/faultsearch.svelte.ts';
  import OnboardingCard from './OnboardingCard.svelte';

  let { search, oncheckfiles }: { search: FaultSearch; /** Check Game Files. */ oncheckfiles: () => void } = $props();

  let card = $state<HTMLElement>();
  const name = $derived(search.game?.name ?? 'The game');
  const view = $derived(search.view);
  const mods = $derived(view?.suspects ?? []);
  const phase = $derived(
    !view
      ? 'reading'
      : view.outcome
        ? view.outcome
        : view.changed
          ? 'changed'
          : !mods.length
            ? 'none'
            : view.played
              ? 'asking'
              : 'ready',
  );
  const title = $derived(
    {
      reading: 'Find the Faulty Mod',
      none: 'No Mod Is On',
      changed: 'Your Mods Were Changed',
      ready: view?.answered ? `Start ${view.answered + 1} of ${view.answered + view.left}` : 'Find the Faulty Mod',
      asking: 'Was the Problem There?',
      noMod: "It Isn't One of Your Mods",
      found: mods.length === 1 ? `It's '${mods[0]}'` : 'It Comes from These Mods',
    }[phase],
  );
  const icon = $derived(
    {
      reading: 'loading codicon-modifier-spin',
      none: 'info',
      changed: 'info',
      ready: 'search',
      asking: 'question',
      noMod: 'info',
      found: 'pass',
    }[phase],
  );
  const wasWithout = $derived(!view?.answered);

  // Each step's main button takes the focus; where there is none, the card itself.
  $effect(() => {
    void phase;
    void view?.answered;
    void tick().then(() =>
      (card?.querySelector<HTMLElement>('.onboarding-a-btn-primary:enabled') ?? card?.parentElement)?.focus(),
    );
  });
</script>

{#snippet button(label: string, run: () => void, primary = false)}
  <button
    class={['onboarding-a-btn', primary ? 'onboarding-a-btn-primary' : 'onboarding-a-btn-secondary']}
    type="button"
    disabled={search.busy}
    onclick={run}
  >
    {label}
  </button>
{/snippet}

<OnboardingCard label="{title}: {name}" bind:card onclose={() => search.close()}>
  <div class="onboarding-a-signin fault-search">
    <div class="onboarding-a-signin-brand">
      <span class="onboarding-a-signin-brand-icon">
        <span class="big codicon codicon-{icon}" aria-hidden="true"></span>
      </span>
    </div>
    <div class="onboarding-a-signin-content">
      <div class="onboarding-a-signin-content-main">
        <h2 class="onboarding-a-signin-title">{title}</h2>
        {#if phase === 'reading'}
          <p class="onboarding-a-signin-subtitle wrap">Looking at which of {name}'s mods need each other...</p>
        {:else if phase === 'none'}
          <p class="onboarding-a-signin-subtitle wrap">
            The profile {search.game?.profile} has no mod turned on, so none of them can be the cause.
          </p>
        {:else if phase === 'changed'}
          <p class="onboarding-a-signin-subtitle wrap">
            Other mods are on now than when the search began, so its answers no longer fit. Turn them back, or begin
            again with those that are on now.
          </p>
        {:else if phase === 'noMod'}
          <p class="onboarding-a-signin-subtitle wrap">
            The problem was there without any of them. What stays in at every start is Game Output, and whatever is in
            the game's own folder: Check Game Files looks at that. It can also be the save, a setting, or the game.
          </p>
        {:else if phase === 'found'}
          <p class="onboarding-a-signin-subtitle wrap">
            {#if mods.length === 1}
              Without it the problem was gone. Look on its page for an update or a hint, or leave it turned off. It can
              also be a mod it doesn't get along with: Conflicts shows those it shares files with.
            {:else}
              They need each other, so they can't be told apart. Look on their pages for updates.
            {/if}
          </p>
          {#if mods.length > 1}{@render list('The mods it comes from')}{/if}
        {:else}
          <p class="onboarding-a-signin-subtitle wrap">
            {#if phase === 'asking'}
              {wasWithout
                ? `${name} ran without any of your mods.`
                : `${name} ran with ${plural(view?.out.length ?? 0, 'mod')} left out.`} If you couldn't tell, start it the
              same way again.
            {:else if wasWithout}
              For a crash, or anything else that is wrong while you play. Stroma starts {name} without your mods first, then
              with some of them left out, and asks each time whether the problem was there. With {plural(
                mods.length,
                'mod',
              )} on, that takes {view?.left} starts at most.
            {:else}
              This time {plural(view?.out.length ?? 0, 'mod')} stay out. Do what brings the problem up, then close the game.
            {/if}
          </p>
          {#if wasWithout}
            <p class="hint">
              Your list isn't changed. The game plays copies of your saves and settings, so what you save or change in
              it during the search isn't kept.
            </p>
          {:else}
            {@render list(`It can still be one of ${mods.length}`, true)}
          {/if}
        {/if}
      </div>
    </div>
  </div>
  {#snippet footerLeft()}
    {#if view && phase !== 'none' && (view.answered || phase === 'changed')}
      {#if phase !== 'changed'}{@render button('Take Back Last Answer', () => void search.take('takeBack'))}{/if}
      {#if !view.outcome}{@render button('Stop Searching', () => search.stop())}{/if}
    {/if}
  {/snippet}
  {#snippet footerRight(dismiss: () => void)}
    {#if phase === 'none'}
      {@render button('OK', dismiss, true)}
    {:else if phase === 'changed'}
      {@render button('Not Now', dismiss)}
      {@render button('Begin Again', () => void search.take('begin'), true)}
    {:else if phase === 'ready'}
      {@render button('Not Now', dismiss)}
      {@render button('Start the Game', () => search.play(), true)}
    {:else if phase === 'asking'}
      {@render button('Start Again', () => search.play())}
      {@render button("It's Still There", () => void search.take('stillThere'))}
      {@render button("It's Gone", () => void search.take('gone'))}
    {:else if phase === 'noMod'}
      {@render button('Close', dismiss)}
      {@render button('Check Game Files', oncheckfiles, true)}
    {:else if phase === 'found'}
      {@render button('Close', dismiss)}
      {@render button('Show in Mod List', () => void search.showFound(false))}
      {@render button('Turn Off', () => void search.showFound(true), true)}
    {/if}
  {/snippet}
</OnboardingCard>

{#snippet list(label: string, told = false)}
  {#if told}<p class="hint">{label}:</p>{/if}
  <!-- svelte-ignore a11y_no_noninteractive_tabindex (a long list scrolls with the keys) -->
  <ul class="suspects" aria-label={label} tabindex="0">
    {#each mods as mod (mod)}<li title={mod}>{mod}</li>{/each}
  </ul>
{/snippet}

<style>
  /* (as GameCheck's) */
  .fault-search {
    padding-bottom: 4px;
  }
  .big {
    font-size: 96px;
    color: var(--fg-description);
  }
  .big.codicon-pass {
    color: var(--progress);
  }
  .wrap {
    white-space: normal;
  }
  .hint {
    margin: 8px 0 0;
    font-size: 12px;
    color: var(--fg-description);
  }
  .suspects {
    list-style: none;
    margin: 4px 0 0;
    padding: 4px 0;
    max-height: 150px;
    overflow: auto;
    border: 1px solid var(--widget-border);
    border-radius: 6px;
    font-size: 12px;
  }
  .suspects:focus-visible {
    outline: 1px solid var(--focus);
  }
  .suspects li {
    padding: 1px 10px;
    line-height: 20px;
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
  }
</style>
