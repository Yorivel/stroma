<script lang="ts">
  /*
   * The Get Started page, after VS Code's walkthroughs (contrib/welcomeGettingStarted: gettingStarted.ts, gettingStarted.css):
   * the steps at the left, one open at a time with its text, button and link, a circle that becomes a tick; what the open
   * step is about at the right. Kept short on purpose: three steps, and the guide for the rest (docs/VSCODE-PARITY.md).
   * Keys as there: Up and Down move between the steps, Enter or Space opens one.
   */
  import { gameArt } from '#lib/home.ts';
  import { takesFocus } from '#lib/focus.ts';
  import { rove } from '#lib/keys.ts';
  import { scrollbar } from '#lib/scrollbar.ts';
  import type { Candidate, Game, Entry } from '#lib/types.ts';
  import type { GetStarted } from '#lib/workbench/getstarted.svelte.ts';

  let {
    guide,
    game,
    mods,
    candidates,
    onadd,
    onlearn,
    onclose,
  }: {
    guide: GetStarted;
    /** The game shown, and its mods. */
    game: Game | null;
    mods: Entry[];
    /** The supported games found on this PC, while none is added. */
    candidates: Candidate[];
    onadd: (game: Candidate) => void;
    /** Opens a place in the guide. */
    onlearn: (place: string) => void;
    /** Skipped, or done. */
    onclose: () => void;
  } = $props();

  const steps = $derived(guide.steps);
  const allDone = $derived(guide.done === steps.length);
  const open = $derived(guide.open);
  /** For when they are curious. */
  const NEXT = [
    ['Change the order of your mods', 'mods/mod-list.md'],
    ['Two mods, one file: who wins?', 'mods/conflicts.md'],
    ['Keep a second setup', 'play/profiles.md'],
  ];
  const SHOWN = 6;
</script>

{#snippet art(appId: number)}
  {#await gameArt(appId, 'cover') then url}
    {#if url}<img src={url} alt="" draggable="false" />{:else}<span class="codicon codicon-game"></span>{/if}
  {/await}
{/snippet}

{#snippet learn(label: string, place: string)}
  <button class="link" onclick={() => onlearn(place)}>{label}</button>
{/snippet}

<div class="get-started" tabindex="-1" {@attach scrollbar()} {@attach takesFocus()}>
  <div class="page">
    {#if allDone}
      <h1>You're all set</h1>
      <p class="detail">That's all you need. The rest can wait until you're curious:</p>
      <ul>
        {#each NEXT as [label, place] (place)}<li>{@render learn(label, place)}</li>{/each}
      </ul>
      <div><button class="monaco-button primary tool" onclick={onclose}>Done</button></div>
    {:else}
      <h1>Get Started</h1>
      <p class="detail">Three steps to your first modded game.</p>
      <div class="columns">
        <!-- svelte-ignore a11y_no_noninteractive_element_interactions (the keys between the steps) -->
        <ol onkeydown={(e) => rove(e, e.currentTarget, '.title', { orientation: 'vertical', wrap: false })}>
          {#each steps as step (step.id)}
            {const isOpen = $derived(step.id === open)}
            <li class={{ open: isOpen, done: step.done }}>
              <h2>
                <button
                  class="title"
                  tabindex={isOpen ? 0 : -1}
                  aria-expanded={isOpen}
                  aria-label="{step.title}{step.done ? ', done' : ''}"
                  onclick={() => (guide.open = step.id)}
                >
                  <span class="codicon codicon-{step.done ? 'pass-filled' : 'circle-large-outline'}"></span>{step.title}
                </button>
              </h2>
              {#if isOpen}
                <div class="body">
                  <p>{step.text}</p>
                  <div class="actions">
                    {#each step.actions as action, i (action.label)}
                      <button
                        class={['monaco-button tool', i || step.done ? 'secondary' : 'primary']}
                        disabled={!action.enabled}
                        onclick={action.run}
                      >
                        {action.label}
                      </button>
                    {/each}
                    {@render learn('Learn More', step.learn)}
                  </div>
                </div>
              {/if}
            </li>
          {/each}
        </ol>
        <div class="picture">
          {#if open === 'mod'}
            {#each mods.slice(0, SHOWN) as mod (mod.name)}
              <div class="mod"><span class="codicon codicon-{mod.enabled ? 'check' : 'blank'}"></span>{mod.name}</div>
            {:else}
              <span class="codicon codicon-layers large"></span>
              <span class="detail">Your mods will show here</span>
            {/each}
            {#if mods.length > SHOWN}<span class="detail">and {mods.length - SHOWN} more</span>{/if}
          {:else if game}
            <div class="cover">{@render art(game.appId)}</div>
            <span>{game.name}</span>
          {:else if candidates.length}
            <div class="covers">
              {#each candidates.slice(0, 3) as c (c.appId)}
                <button onclick={() => onadd(c)} aria-label="Add {c.name}">
                  <span class="cover">{@render art(c.appId)}</span>{c.name}
                </button>
              {/each}
            </div>
          {:else}
            <span class="codicon codicon-game large"></span>
          {/if}
        </div>
      </div>
      <footer>
        <button class="link" onclick={onclose}>Skip for Now</button>
        <span class="detail">Help &gt; Get Started brings it back</span>
      </footer>
    {/if}
  </div>
</div>

<style>
  .get-started {
    flex: 1;
    min-height: 0;
    overflow: auto;
    outline: none;
    container-type: inline-size;
    font-size: 13px;
    color: var(--fg);
    background: var(--editor-bg);
  }
  .page {
    display: flex;
    flex-direction: column;
    box-sizing: border-box;
    min-height: 100%;
    max-width: 1100px;
    margin: 0 auto;
    padding: 40px 48px 16px;
  }
  h1 {
    margin: 0;
    font-size: 2em;
    font-weight: normal;
    line-height: 1.2;
  }
  h2 {
    margin: 0;
    font-size: inherit;
    font-weight: inherit;
  }
  .detail {
    color: var(--fg-description);
  }
  .page > .detail {
    margin: 4px 0 24px;
  }
  .columns {
    display: grid;
    grid-template-columns: minmax(0, 360px) minmax(0, 1fr);
    gap: 40px;
    align-items: start;
  }
  ol,
  ul {
    margin: 0;
    padding: 0;
    list-style: none;
  }
  ul {
    margin-bottom: 24px;
    line-height: 26px;
  }
  /* (gettingStarted.css .getting-started-step: the open one in a box of its own) */
  li {
    font-size: 13px;
  }
  ol > li {
    margin-bottom: 4px;
    border: 1px solid transparent;
    border-radius: var(--radius-m);
  }
  ol > li.open {
    background: var(--list-hover);
    border-color: var(--widget-border);
  }
  .title {
    display: flex;
    align-items: center;
    gap: 10px;
    width: 100%;
    padding: 10px 12px;
    text-align: left;
    border-radius: inherit;
  }
  .title:focus-visible {
    outline: 1px solid var(--focus);
    outline-offset: -1px;
  }
  .open .title {
    font-weight: 600;
  }
  .title .codicon {
    color: var(--fg-description);
  }
  .done .title .codicon {
    color: var(--fg-link);
  }
  .body {
    padding: 0 12px 14px 38px;
  }
  .body p {
    margin: 0 0 12px;
    line-height: 20px;
  }
  .actions {
    display: flex;
    flex-wrap: wrap;
    align-items: center;
    gap: 8px 12px;
  }
  .link {
    color: var(--fg-link);
  }
  .link:hover {
    color: var(--fg-link-active);
    text-decoration: underline;
  }
  .picture {
    display: flex;
    flex-direction: column;
    align-items: center;
    justify-content: center;
    gap: 10px;
    min-height: 260px;
  }
  .large {
    font-size: 64px;
    color: var(--fg-description);
    opacity: 0.5;
  }
  .cover {
    display: flex;
    align-items: center;
    justify-content: center;
    width: 160px;
    aspect-ratio: 2 / 3;
    overflow: hidden;
    border-radius: var(--radius-m);
    background: var(--list-hover);
  }
  .cover img {
    width: 100%;
    height: 100%;
    object-fit: cover;
  }
  .cover :global(.codicon) {
    font-size: 40px;
    color: var(--fg-description);
  }
  .covers {
    display: flex;
    flex-wrap: wrap;
    justify-content: center;
    gap: 16px;
  }
  .covers button {
    display: flex;
    flex-direction: column;
    gap: 8px;
    width: 130px;
  }
  .covers .cover {
    width: 100%;
  }
  .covers button:is(:hover, :focus-visible) .cover {
    outline: 2px solid var(--focus);
    outline-offset: 2px;
  }
  .mod {
    display: flex;
    gap: 8px;
    box-sizing: border-box;
    width: min(100%, 360px);
    padding: 4px 8px;
    overflow: hidden;
    white-space: nowrap;
    border-radius: var(--radius-s);
    background: var(--list-hover);
  }
  footer {
    display: flex;
    flex-wrap: wrap;
    justify-content: space-between;
    gap: 8px;
    margin-top: auto;
    padding-top: 24px;
  }
  @container (max-width: 700px) {
    .page {
      padding: 20px 16px 12px;
    }
    .columns {
      grid-template-columns: minmax(0, 1fr);
      gap: 16px;
    }
  }
</style>
