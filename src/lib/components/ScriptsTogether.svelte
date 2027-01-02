<script lang="ts">
  /*
   * How script mods work together (#169): three short steps for the players of games whose mods all change the same scripts,
   * and who know compilations and Script Merger from them. Opened by the notification about the first such mods
   * (workbench/scriptstogether.ts) and from the Help menu. In the first start's card; its example is the player's own mods.
   * Keys: Enter goes on, Escape closes.
   */
  import { tick } from 'svelte';
  import { scrollbar } from '#lib/scrollbar.ts';
  import type { ScriptOfSeveral } from '#lib/types.ts';
  import CardSteps from './CardSteps.svelte';
  import OnboardingCard from './OnboardingCard.svelte';

  let {
    game,
    example,
    onconflicts,
    onclose,
  }: {
    /** The game it is about; undefined: none that merges scripts is open. */
    game?: string;
    /** Mods of the open profile that change one script; null: there are none. */
    example: ScriptOfSeveral | null;
    /** Opens the Conflicts view; missing where there is none to open. */
    onconflicts?: () => void;
    onclose: () => void;
  } = $props();

  const TITLES = ['Your Script Mods Work Together', 'Stroma Combines Their Changes', 'You Choose Where They Disagree'];
  let at = $state(0);
  let card = $state<HTMLElement>();
  let toConflicts = false;

  const script = $derived(example?.file.split('\\').at(-1) ?? 'player.ws');
  /** The upper one and the lower one of the list. */
  const mods = $derived(example ? [example.mods[0], example.mods.at(-1)!] : ['First Mod', 'Second Mod']);

  /** Each step's main button takes the focus, and a screen reader reads the step. */
  $effect(() => {
    void at;
    void tick().then(() => card?.querySelector<HTMLElement>('.onboarding-a-btn-primary')?.focus());
  });
</script>

{#snippet dots()}<CardSteps {at} of={TITLES.length} />{/snippet}

{#snippet fact(icon: string, text: string)}
  <p class="fact"><span class="codicon codicon-{icon}" aria-hidden="true"></span>{text}</p>
{/snippet}

{#snippet mod(name: string, says = '', wins = false)}
  <div class={['mod', { wins }]}>
    <span class="codicon codicon-layers" aria-hidden="true"></span>
    <span class="name">{name}</span>
    {#if says}<span class="says">{says}</span>{/if}
  </div>
{/snippet}

<OnboardingCard
  label="How Script Mods Work Together"
  bind:card
  header={dots}
  onclose={() => {
    onclose();
    if (toConflicts) onconflicts?.();
  }}
>
  <div class="tour" {@attach scrollbar()}>
    <div aria-live="polite">
      <h1>{TITLES[at]}</h1>
      <p>
        {#if at === 0}
          Many mods for {game ?? 'some games'} change the same scripts. In Stroma you can use them side by side.
        {:else if at === 1}
          When the game starts, it gets one script with the changes of all your mods.
        {:else}
          Sometimes two mods change the same line, each in its own way. The game can only use one of them: the lower mod
          in the list wins there. Everything else of both is still used.
        {/if}
      </p>
    </div>
    <div class={['picture', { joined: at === 1 }]}>
      <div class="mods">
        {@render mod(mods[0], at === 1 ? `changes ${script}` : '')}
        {@render mod(mods[1], at === 1 ? `changes ${script}` : at === 2 ? 'wins' : '', at === 2)}
      </div>
      {#if at === 1}
        <span class="codicon codicon-arrow-right" aria-hidden="true"></span>
        <div class="mod wins">
          <span class="codicon codicon-merge" aria-hidden="true"></span>
          <span class="name">{script}</span>
          <span class="says">both changes</span>
        </div>
      {/if}
    </div>
    <div class="facts">
      {#if at === 0}
        {@render fact('check', 'Install the mods you want, each as its author made it. No extra program is needed.')}
        {@render fact(
          'info',
          "You don't need a merged version or a compilation to make mods fit together. One may still have fixes of its own: its page says so.",
        )}
      {:else if at === 1}
        {@render fact('files', "Your mods and the game's folder stay as they are.")}
        {@render fact('sync', 'Add, update or switch off a mod, and the next start has the right script again.')}
      {:else}
        {@render fact('list-ordered', 'Want the other one to win? Drag it below in the list.')}
        {@render fact('git-compare', 'The Conflicts view shows each such line, with what both mods say.')}
      {/if}
    </div>
  </div>
  {#snippet footerRight(dismiss: () => void)}
    {#if at > 0}
      <button class="onboarding-a-btn onboarding-a-btn-secondary" type="button" onclick={() => at--}>Back</button>
    {/if}
    {#if at < TITLES.length - 1}
      <button class="onboarding-a-btn onboarding-a-btn-primary" type="button" onclick={() => at++}>Continue</button>
    {:else}
      {#if onconflicts}
        <button
          class="onboarding-a-btn onboarding-a-btn-secondary"
          type="button"
          onclick={() => {
            toConflicts = true;
            dismiss();
          }}
        >
          Show Conflicts
        </button>
      {/if}
      <button class="onboarding-a-btn onboarding-a-btn-primary" type="button" onclick={dismiss}>Got It</button>
    {/if}
  {/snippet}
</OnboardingCard>

<style>
  .tour {
    flex: 1;
    min-height: 0;
    overflow: auto;
    padding: 4px 12px 8px;
  }
  h1 {
    margin: 0 0 8px;
    font-size: 22px;
    font-weight: 600;
    line-height: 30px;
  }
  p {
    margin: 0;
    color: var(--fg-description);
    overflow-wrap: anywhere;
  }
  .picture {
    display: flex;
    flex-wrap: wrap;
    align-items: center;
    gap: 16px;
    margin: 32px 0;
  }
  .picture > .codicon {
    font-size: 24px;
    color: var(--fg-icon);
  }
  .mods {
    display: grid;
    gap: 8px;
    flex: 1 1 320px;
    min-width: 0;
    max-width: 480px;
  }
  .mod {
    display: flex;
    align-items: center;
    gap: 12px;
    min-width: 0;
    padding: 12px 16px;
    border: 1px solid var(--widget-border);
    border-radius: 8px;
  }
  .picture > .mod {
    flex: 1 1 240px;
  }
  .mod.wins {
    border-color: var(--focus);
  }
  .mod .codicon {
    color: var(--fg-icon);
  }
  .name {
    flex: 1;
    min-width: 0;
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
  }
  .says {
    flex: none;
    font-size: 12px;
    color: var(--fg-description);
  }
  .facts {
    display: grid;
    gap: 12px;
  }
  .fact {
    display: flex;
    gap: 12px;
    align-items: center;
  }
</style>
