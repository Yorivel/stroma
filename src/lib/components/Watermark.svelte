<script lang="ts">
  /*
   * What an editor area with no tab shows: VS Code's watermark (workbench/browser/parts/editor/editorGroupWatermark.ts,
   * media/editorgroupview.css). The logo pressed into the background (letterpress: black at 30 %, up to 256 px), then
   * a column of shortcuts, at most 320 px wide: each a row of 28 px with its icon, its name and its keys; a click
   * runs it. As in VS Code, only commands that have a shortcut and can run now are listed; it hides on a short
   * editor (under 478 px tall, as VS Code's `max-height-478px`).
   */
  import type { Command } from '$lib/commands';
  import { hover } from '$lib/hover';
  import Keybinding from './Keybinding.svelte';
  import Logo from './Logo.svelte';

  let {
    commands,
    keyOf,
  }: {
    commands: Command[];
    /** A command's shortcut in force (lib/commands.ts shownKey). */
    keyOf: (id: string) => string | undefined;
  } = $props();

  const shown = $derived(commands.filter((c) => keyOf(c.id) && (c.enabled?.() ?? true)));
  let height = $state(1000);
</script>

<div class="editor-group-watermark-wrapper" bind:clientHeight={height}>
  <div class="editor-group-watermark">
    <div class="watermark-container">
      <div class="letterpress"><Logo size={256} letterpress /></div>
      {#if height >= 478}
        <div class="watermark-box" role="toolbar" aria-orientation="vertical" aria-label="Editor Shortcuts">
          {#each shown as c (c.id)}
            <button
              class="watermark-entry"
              aria-label="{c.label} ({keyOf(c.id)})"
              use:hover={{ text: c.label, placement: 'top', plain: true }}
              onclick={c.run}
            >
              <span class="watermark-icon codicon codicon-{c.icon ?? 'blank'}" aria-hidden="true"></span>
              <span class="watermark-label">{c.label}</span>
              <span class="watermark-keybinding"><Keybinding keys={keyOf(c.id) ?? ''} /></span>
            </button>
          {/each}
        </div>
      {/if}
    </div>
  </div>
</div>

<style>
  .editor-group-watermark-wrapper {
    position: relative;
    flex: 1;
    min-height: 0;
    background: var(--editor-bg);
  }
  /* (editorgroupview.css: the column, 24 px clear of each side, at most 320 px) */
  .editor-group-watermark {
    display: flex;
    height: 100%;
    width: calc(100% - 48px);
    max-width: 320px;
    margin: auto;
    flex-direction: column;
    align-items: center;
    justify-content: center;
  }
  .watermark-container {
    display: flex;
    width: 100%;
    flex-direction: column;
    align-items: center;
    justify-content: center;
    gap: 24px;
  }
  .letterpress {
    display: flex;
    justify-content: center;
    width: 100%;
    max-width: 256px;
    max-height: 100%;
    aspect-ratio: 1 / 1;
  }
  .letterpress :global(.logo) {
    width: 100%;
    height: 100%;
  }
  .watermark-box {
    display: flex;
    flex-direction: column;
    width: 100%;
  }
  /* A shortcut (editorgroupview.css .watermark-entry): 28 px, 8 px in and between, the toolbar's hover fill. */
  .watermark-entry {
    display: flex;
    align-items: center;
    gap: 8px;
    height: 28px;
    padding: 0 8px;
    border-radius: var(--radius-s);
    color: var(--fg);
    font-size: 13px;
    font-weight: 400;
    text-align: left;
    cursor: pointer;
  }
  .watermark-entry:hover {
    background: var(--toolbar-hover);
  }
  /* High Contrast (no fills there): VS Code's outlines in contrastActiveBorder, inset 1 px - selected dotted, active
     solid, hovered dashed (measured live 2026-11-21, Dark High Contrast). */
  :global(:root[data-theme$='-hc']) .watermark-entry:hover {
    outline: 1px dashed var(--contrast-active-border);
    outline-offset: -1px;
  }
  .watermark-entry:focus-visible {
    outline: 1px solid var(--focus);
    outline-offset: -1px;
  }
  .watermark-icon {
    flex: 0 0 auto;
    width: 16px;
    font-size: 16px;
    color: var(--fg-description);
  }
  .watermark-label {
    flex: 1 1 auto;
    min-width: 0;
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
  }
  .watermark-keybinding {
    flex: 0 0 auto;
    color: var(--fg-description);
  }
</style>
