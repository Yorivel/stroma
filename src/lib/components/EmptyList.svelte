<script lang="ts">
  /*
   * A mod list with nothing in it (#125): what to do now, where it happens, as VS Code's empty editor and welcome views
   * lead to their next step. Until a game ran with its mods, the three steps of Get Started stand above it
   * (workbench/getstarted.svelte.ts: ticked by what is there, never by a button), and what to do is its second step's: a
   * first mod, or another manager's mods brought along.
   */
  import type { GetStarted } from '#lib/workbench/getstarted.svelte.ts';

  let {
    guide,
    launched,
    folder,
    oncollections,
    onfolder,
    onplace,
  }: {
    guide: GetStarted;
    /** A game ran with its mods before: nobody has to be led any more. */
    launched: boolean;
    /** Where the game's mods live. */
    folder: string;
    /** Shows the collections; missing: the game has none. */
    oncollections?: () => void;
    /** Opens that folder in File Explorer. */
    onfolder: () => void;
    /** Puts the game's mods elsewhere; missing: not now. */
    onplace?: () => void;
  } = $props();

  const steps = $derived(guide.steps);
  const step = $derived(steps.find((s) => s.id === 'mod')!);
</script>

<div class="empty-list">
  {#if !launched}
    <ol aria-label="Get Started">
      {#each steps as { id, title, done } (id)}
        <li
          class={{ now: id === 'mod' }}
          aria-current={id === 'mod' ? 'step' : undefined}
          aria-label="{title}{done ? ', done' : ''}"
        >
          <span class="codicon codicon-{done ? 'pass-filled' : 'circle-large-outline'}" aria-hidden="true"
          ></span>{title}
        </li>
      {/each}
    </ol>
  {/if}
  <h2>{launched && step.title === 'Get your first mod' ? 'No mods in this profile yet' : step.title}</h2>
  <p>{step.text}</p>
  <div class="actions">
    {#each step.actions as action, i (action.label)}
      <button
        class={['monaco-button tool', i ? 'secondary' : 'primary']}
        disabled={!action.enabled}
        onclick={action.run}
      >
        {action.label}
      </button>
    {/each}
  </div>
  <p>Already have one? Drop its .zip, .7z or .rar here.</p>
  {#if oncollections}
    <p>
      Or <button class="link" onclick={oncollections}>start with a collection</button>: many mods that belong together,
      picked by someone else.
    </p>
  {/if}
  <p class="place">
    Your mods live in {folder}. <button class="link" onclick={onfolder}>Open Folder</button>
    {#if onplace}<button class="link" onclick={onplace}>Change...</button>{/if}
  </p>
</div>

<style>
  .empty-list {
    display: flex;
    flex-direction: column;
    gap: 8px;
    box-sizing: border-box;
    width: 100%;
    max-width: 560px;
    margin: 0 auto;
    padding: min(120px, 12vh) 20px 20px;
    line-height: 1.5;
  }
  ol {
    display: flex;
    flex-wrap: wrap;
    gap: 4px 24px;
    margin: 0 0 24px;
    padding: 0;
    list-style: none;
    color: var(--fg-description);
  }
  li {
    display: flex;
    align-items: center;
    gap: 6px;
  }
  li.now {
    color: var(--fg);
    font-weight: 600;
  }
  li .codicon-pass-filled {
    color: var(--fg-link);
  }
  h2 {
    margin: 0;
    font-size: var(--font-heading2);
    font-weight: 600;
  }
  p {
    margin: 0;
    color: var(--fg-description);
    overflow-wrap: anywhere;
  }
  .actions {
    display: flex;
    flex-wrap: wrap;
    gap: 8px;
    margin: 8px 0;
  }
  .link {
    padding: 0;
    color: var(--fg-link);
    font: inherit;
  }
  .link:hover {
    text-decoration: underline;
  }
  .place {
    margin-top: 16px;
  }
</style>
