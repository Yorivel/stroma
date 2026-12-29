<script lang="ts">
  /*
   * The top of a mod's page, the same before it is installed (ModPage.svelte) and after (ModWindow.svelte), so that nothing
   * jumps as it is (#144): the picture across the top, the name, a line about it, the buttons with the Manage gear.
   * Shared look: `.mod-page` in app.css.
   */
  import type { Snippet } from 'svelte';
  import { fadeIn } from '#lib/dom.ts';
  import { hover } from '#lib/hover.ts';

  let {
    pictureUrl,
    title,
    subtitle,
    actions,
    onmanage,
    gear = $bindable(),
    children,
  }: {
    pictureUrl?: string | null;
    title: Snippet;
    /** The line's entries (`.subtitle-entry`). */
    subtitle: Snippet;
    /** The buttons. */
    actions: Snippet;
    /** The Manage gear was clicked (its menu opens under it, right-aligned). */
    onmanage?: (at: { x: number; y: number; keyboard: boolean }) => void;
    gear?: HTMLElement;
    /** What stands under the buttons. */
    children?: Snippet;
  } = $props();

  /** The picture that couldn't be shown (another mod's gets its own try). */
  let failed = $state<string>();
</script>

<header>
  {#if pictureUrl && pictureUrl !== failed}
    <img
      class="picture"
      src={pictureUrl}
      alt=""
      {@attach fadeIn(pictureUrl)}
      onerror={() => (failed = pictureUrl ?? undefined)}
    />
  {/if}
  <div class="about">
    {@render title()}
    <div class="subtitle">{@render subtitle()}</div>
    <div class="actions">
      {@render actions()}
      {#if onmanage}
        <button
          class="icon-button"
          bind:this={gear}
          aria-label="Manage"
          {@attach hover({ text: 'Manage' })}
          onclick={(e) => {
            const r = e.currentTarget.getBoundingClientRect();
            onmanage({ x: r.right, y: r.bottom, keyboard: e.detail === 0 });
          }}
        >
          <span class="codicon codicon-gear"></span>
        </button>
      {/if}
    </div>
    {@render children?.()}
  </div>
</header>

<style>
  header {
    flex-shrink: 0;
    display: flex;
    flex-direction: column;
    gap: 12px;
    padding: 12px 20px;
    font-size: 14px;
  }
  .picture {
    flex-shrink: 0;
    width: 100%;
    max-width: 480px;
    height: 104px;
    object-fit: cover;
    border-radius: var(--radius-s);
  }
  .about {
    width: 100%;
    min-width: 0;
    user-select: text;
  }
  .about :global(h1) {
    font-size: 20px;
    line-height: 26px;
    white-space: normal;
    overflow-wrap: anywhere;
  }
</style>
