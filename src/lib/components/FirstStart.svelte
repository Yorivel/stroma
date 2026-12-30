<script lang="ts">
  /*
   * The first start's card (#125; workbench/welcome.svelte.ts), from the look approved on 2026-12-28: what the user has
   * already comes first, another manager's mods or the games on this PC. A setup leads on to what comes along and to the
   * copy; a game's cover adds it and opens its list. The sign-in comes at the first download (SignInFirst), the theme is in
   * Settings. In VS Code's onboarding card (OnboardingCard), its dots only on the import's three steps.
   * Keys: Tab, the arrow keys between the covers, Escape closes for good (Help > Get Started leads back).
   */
  import { tick } from 'svelte';
  import { gameArt } from '#lib/home.ts';
  import { bytes, plural } from '#lib/format.ts';
  import { roveItems } from '#lib/keys.ts';
  import { scrollbar } from '#lib/scrollbar.ts';
  import { whose } from '#lib/workbench/othermanagers.ts';
  import type { Operation } from '#lib/workbench/operations.svelte.ts';
  import type { Welcome } from '#lib/workbench/welcome.svelte.ts';
  import CardProgress from './CardProgress.svelte';
  import Logo from './Logo.svelte';
  import OnboardingCard from './OnboardingCard.svelte';

  let {
    welcome,
    downloadsFor,
    copying,
  }: {
    welcome: Welcome;
    /** The games that downloads wait for, clicked on Nexus Mods before the game was here; undefined: one Stroma can't name. */
    downloadsFor: (string | undefined)[];
    /** The copy that runs. */
    copying?: Operation;
  } = $props();

  let card = $state<HTMLElement>();
  let covers = $state<HTMLElement>();
  const { setups, games, step, bringing, busy } = $derived(welcome);
  const looking = $derived(!setups && !welcome.failed);
  const importing = $derived(step !== 'hello' || !!setups?.length);
  const at = $derived(['hello', 'bring', 'work'].indexOf(step));
  const list = new Intl.ListFormat('en', { type: 'conjunction' });

  /** Each step's main button takes the focus, else the first cover, else the card. */
  $effect(() => {
    void [step, looking, welcome.full];
    void tick().then(() =>
      (
        card?.querySelector<HTMLElement>('.onboarding-a-btn-primary:enabled, .cover:enabled') ?? card?.parentElement
      )?.focus(),
    );
  });
  const names = $derived(downloadsFor.filter((name) => name !== undefined));
  function oncoverkey(e: KeyboardEvent) {
    roveItems(e, [...(covers?.querySelectorAll<HTMLElement>('.cover') ?? [])], { orientation: 'both' });
  }
</script>

{#snippet dots()}
  {#if importing}
    <div class="dots" role="img" aria-label="Step {at + 1} of 3">
      {#each [0, 1, 2] as i (i)}<span class={{ active: i === at, completed: i < at }}></span>{/each}
    </div>
  {/if}
{/snippet}

{#snippet button(label: string, run: () => void, primary = false, disabled = false, name?: string)}
  <button
    class={['onboarding-a-btn', primary ? 'onboarding-a-btn-primary' : 'onboarding-a-btn-secondary']}
    type="button"
    aria-label={name}
    {disabled}
    onclick={run}
  >
    {label}
  </button>
{/snippet}

{#snippet fact(icon: string, text: string, problem = false)}
  <p class={['fact', { problem }]} role={problem ? 'alert' : undefined}>
    <span class="codicon codicon-{icon}" aria-hidden="true"></span>{text}
  </p>
{/snippet}

<OnboardingCard label="Welcome to Stroma" bind:card header={dots} onclose={() => welcome.close()}>
  <div class="first-start" {@attach scrollbar()}>
    {#if step === 'hello'}
      <div class="heading">
        <Logo size={48} />
        <div>
          <h1>Welcome to Stroma</h1>
          <p>Get mods, switch them on and play. Your mods stay out of your games' folders.</p>
        </div>
      </div>
      <div role="status">
        {#if downloadsFor.length}
          {@render fact(
            'cloud-download',
            `Your download from Nexus Mods starts once you add ${names.length === downloadsFor.length ? list.format(names) : 'its game'}.`,
          )}
        {/if}
      </div>
      {#if looking}
        <p class="looking" role="status">
          <span class="codicon codicon-loading codicon-modifier-spin" aria-hidden="true"></span>Looking for your games
          and mods...
        </p>
      {:else}
        {#each setups ?? [] as setup, i (`${setup.at.dir}|${setup.at.game}`)}
          <div class="box">
            <span class="codicon codicon-package" aria-hidden="true"></span>
            <div class="grow">
              <strong>{whose(setup)}</strong>
              <p>{plural(setup.mods, 'mod')} for {setup.game}</p>
            </div>
            {@render button(
              'Bring My Mods Over',
              () => void welcome.show(setup),
              i === 0,
              busy,
              `Bring My Mods Over: ${whose(setup)}, ${setup.game}`,
            )}
          </div>
        {/each}
        {#if games?.length}
          <h2 id="first-start-games">
            {setups?.length
              ? 'Or start fresh with one of your games'
              : 'Found on this PC. Which one do you want to mod first?'}
          </h2>
          <!-- svelte-ignore a11y_interactive_supports_focus (its covers have the focus) -->
          <div
            class="covers"
            role="toolbar"
            aria-labelledby="first-start-games"
            bind:this={covers}
            onkeydown={oncoverkey}
          >
            {#each games as game (game.appId)}
              <button class="cover" type="button" disabled={busy} onclick={() => void welcome.add(game)}>
                <span class="art">
                  {#await gameArt(game.appId, 'cover') then url}
                    {#if url}<img src={url} alt="" draggable="false" />{:else}<span class="codicon codicon-game"
                      ></span>{/if}
                  {/await}
                </span>
                {game.name}
                {#if game.antiCheat}<span class="risk">Its anti-cheat may ban for mods</span>{/if}
              </button>
            {/each}
          </div>
        {:else if welcome.failed}
          <div class="box">
            <span class="codicon codicon-error" aria-hidden="true"></span>
            <div class="grow">
              <strong>Your games couldn't be looked for</strong>
              <p>Skip this for now, and the message at the bottom right says why.</p>
            </div>
            {@render button('Look Again', () => void welcome.look(), !setups?.length)}
          </div>
        {:else if !setups?.length}
          <div class="box">
            <span class="codicon codicon-search" aria-hidden="true"></span>
            <div class="grow">
              <strong>{welcome.added ? 'No other supported games found' : 'No supported games found'}</strong>
              <p>
                Stroma looked in your Steam libraries.
                {#if welcome.known.length}It supports {list.format(welcome.known)}.{/if}
              </p>
            </div>
            {@render button('Look Again', () => void welcome.look(), true)}
          </div>
        {/if}
      {/if}
    {:else if bringing}
      {const { setup, plan, picked } = $derived(bringing)}
      <h1>{step === 'bring' ? 'Bring Your Mods Over' : 'Bringing Your Mods Over'}</h1>
      <p>{whose(setup)}, {setup.game}</p>
      {#if step === 'bring'}
        <h2>Profiles</h2>
        {#each plan.profiles as profile (profile.name)}
          <button
            class="profile"
            type="button"
            role="checkbox"
            aria-checked={picked.has(profile.name)}
            onclick={() => welcome.toggle(profile.name)}
          >
            <span class={['monaco-checkbox', { checked: picked.has(profile.name) }]} aria-hidden="true">
              {#if picked.has(profile.name)}<span class="codicon codicon-check"></span>{/if}
            </span>
            {profile.name}
            <span class="aside">{profile.enabled ? `${plural(profile.enabled, 'mod')} on` : 'no mods on'}</span>
          </button>
        {/each}
        <div class="facts">
          {@render fact(
            'copy',
            `Your mods are copied to ${plan.dir}. ${setup.manager} stays as it is, so you can always go back.`,
          )}
          {#if welcome.full}
            {@render fact(
              'error',
              `They take ${bytes(plan.bytes)}, and there are only ${bytes(plan.free!)} free there. Free some room, then check again${welcome.movesInstead ? ', or move them here instead of copying' : ''}.`,
              true,
            )}
          {:else if plan.mods}
            {@render fact(
              'database',
              `Needs ${bytes(plan.bytes)}.${plan.free === null ? '' : ` There are ${bytes(plan.free)} free.`}${plan.already ? ` ${plural(plan.already, 'mod')} ${plan.already === 1 ? 'is' : 'are'} here already.` : ''}`,
            )}
          {:else}
            {@render fact('check', 'Every mod is here already.')}
          {/if}
          {@render fact(
            'list-ordered',
            setup.at.manager === 'mo2'
              ? 'Your order, separators, notes and tools come along.'
              : 'Your order, notes and what is on come along.',
          )}
        </div>
      {:else}
        <div class="progress">
          <CardProgress
            label="Copying your mods"
            percent={copying?.progress == null ? null : Math.floor(copying.progress * 100)}
            doing={copying?.detail || 'Getting ready...'}
          />
        </div>
      {/if}
    {/if}
  </div>
  {#snippet footerLeft()}
    <span class="hint">
      {#if step === 'work'}
        If you stop, what was copied is kept. The next time only the rest is copied.
      {:else if step === 'hello' && games?.length}
        You can add the others at any time.
      {/if}
    </span>
  {/snippet}
  {#snippet footerRight(dismiss: () => void)}
    {#if step === 'hello'}
      {@render button('Skip for Now', dismiss)}
    {:else if step === 'bring' && bringing}
      {const { plan, picked } = $derived(bringing)}
      {@render button('Back', () => welcome.back())}
      {#if welcome.full}
        {#if welcome.movesInstead}{@render button('Move Instead...', () => welcome.move())}{/if}
        {@render button('Check Again', () => void welcome.show(bringing.setup), true)}
      {:else}
        {@render button(
          plan.mods ? `Copy ${plural(plan.mods, 'Mod')}` : `Import ${plural(picked.size, 'Profile')}`,
          () => void welcome.copy(),
          true,
          !picked.size && !plan.mods,
        )}
      {/if}
    {:else}
      {@render button('Cancel', () => welcome.cancel())}
      {@render button('Continue in Background', dismiss, true)}
    {/if}
  {/snippet}
</OnboardingCard>

<style>
  .first-start {
    flex: 1;
    min-height: 0;
    overflow: auto;
    padding: 4px 12px 8px;
  }
  .dots {
    display: flex;
    gap: 6px;
    min-height: 8px;
  }
  .dots span {
    width: 8px;
    height: 8px;
    border-radius: 50%;
    background: var(--focus);
    opacity: 0.25;
    outline: 1px solid var(--contrast-border);
  }
  .dots .active {
    width: 24px;
    border-radius: 4px;
    opacity: 1;
  }
  .dots .completed {
    opacity: 0.7;
  }
  .heading {
    display: flex;
    gap: 16px;
    align-items: center;
    margin-bottom: 24px;
  }
  h1 {
    margin: 0;
    font-size: 22px;
    font-weight: 600;
    line-height: 30px;
  }
  h2 {
    margin: 24px 0 8px;
    font-size: 12px;
    font-weight: 600;
    color: var(--fg-description);
  }
  p {
    margin: 0;
    color: var(--fg-description);
    overflow-wrap: anywhere;
  }
  .looking,
  .fact {
    display: flex;
    gap: 12px;
    align-items: center;
  }
  .box {
    display: flex;
    align-items: center;
    gap: 16px;
    margin-bottom: 8px;
    padding: 16px;
    border: 1px solid var(--widget-border);
    border-radius: 8px;
  }
  .box > .codicon {
    font-size: 24px;
    color: var(--fg-icon);
  }
  .grow {
    flex: 1;
    min-width: 0;
  }
  .covers {
    display: flex;
    flex-wrap: wrap;
    gap: 16px;
  }
  .cover {
    display: flex;
    flex-direction: column;
    gap: 8px;
    width: 132px; /* (six in a row) */
    scroll-margin: 8px; /* (its focus ring) */
    padding: 0;
    text-align: left;
    font-size: 13px;
    border-radius: 6px;
  }
  .cover:disabled {
    opacity: 0.6;
  }
  .cover:focus-visible {
    outline: 2px solid var(--focus);
    outline-offset: 4px;
  }
  .art {
    display: flex;
    align-items: center;
    justify-content: center;
    width: 132px;
    height: 198px;
    overflow: hidden;
    border-radius: 6px;
    background: var(--button-secondary-bg);
  }
  .art img {
    width: 100%;
    height: 100%;
    object-fit: cover;
  }
  .art .codicon {
    font-size: 40px;
  }
  .cover:hover:enabled .art {
    outline: 1px solid var(--focus);
  }
  .risk,
  .aside,
  .hint {
    font-size: 12px;
    color: var(--fg-description);
  }
  .profile {
    display: flex;
    align-items: center;
    gap: 8px;
    width: 100%;
    min-height: 32px;
    text-align: left;
    overflow-wrap: anywhere;
  }
  .facts {
    display: grid;
    gap: 12px;
    margin-top: 24px;
  }
  .fact.problem {
    color: var(--fg);
  }
  .fact.problem .codicon {
    color: var(--error);
  }
  .progress {
    margin-top: 120px;
  }
</style>
