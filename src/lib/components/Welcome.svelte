<script lang="ts">
  /*
   * What an empty view says, with what can be done about it as buttons (VS Code's view welcome content:
   * viewPane.ts ViewWelcomeController, views.css .welcome-view-content: 20 px in, the buttons under the text at its
   * width, 300 px at most). The buttons are commands' entries: the same words and state as in the menus.
   */
  import type { Snippet } from 'svelte';
  import type { MenuEntry } from '#lib/types.ts';

  let { children, actions }: { children: Snippet; actions: MenuEntry[] } = $props();
</script>

<div class="welcome">
  <p>{@render children()}</p>
  {#each actions as action, i (i)}
    {#if action !== 'separator'}
      <button class="monaco-button primary" disabled={action.disabled} onclick={action.run}>{action.label}</button>
    {/if}
  {/each}
</div>

<style>
  .welcome {
    display: flex;
    flex-direction: column;
    gap: 13px;
    padding: 5px 20px 13px;
  }
  p {
    margin: 0;
    overflow-wrap: anywhere;
  }
  .monaco-button {
    width: 100%;
    max-width: 300px;
  }
</style>
