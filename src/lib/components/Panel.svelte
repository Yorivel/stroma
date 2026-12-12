<script lang="ts">
  /*
   * VS Code's panel (workbench/browser/parts/panel/panelPart.ts, paneCompositePart.ts), as Modern UI draws it: a card
   * under the editor (1 px border, 8 px corners, 4 px from its neighbours: measured live, 1.150), its views as
   * connected pane tabs (EditorTabs `pane`), the active view's actions at the strip's right end, then a separator and
   * the panel's own: Maximize Panel (one icon, shown pressed while maximized: "Restore Panel") and Hide Panel (Ctrl+J); VS Code's
   * icons panel-maximize and panel-close are screen-full and close (panelActions.ts). VS Code's panel holds Problems,
   * Output, Debug Console, Terminal and Ports; Stroma's has the views it needs (Output, #24).
   */
  import EditorTabs from './EditorTabs.svelte';
  import { hover } from '$lib/hover';
  import { toolbar } from '$lib/keys';
  import type { Snippet } from 'svelte';
  import type { Tab } from '$lib/types';

  let {
    views,
    active = $bindable(),
    maximized,
    onmaximize,
    onclose,
    closeKey,
    actions,
    children,
  }: {
    /** The views, as tabs. */
    views: Tab[];
    /** The view showing. */
    active: string;
    /** It fills the editor area (the editor hidden). */
    maximized: boolean;
    /** Maximize Panel, or Restore Panel when maximized. */
    onmaximize: () => void;
    /** Hide Panel. */
    onclose: () => void;
    /** Hide Panel's shortcut in force (View: Toggle Panel Visibility's), for its label and hover. */
    closeKey?: string;
    /** The active view's actions (VS Code's view title actions). */
    actions?: Snippet;
    children: Snippet;
  } = $props();

  const closeLabel = $derived(`Hide Panel${closeKey ? ` (${closeKey})` : ''}`);
</script>

<section class="panel" aria-label="Panel">
  <EditorTabs pane tabs={views} bind:active>
    {#snippet actions()}
      {@render actions?.()}
      <span class="separator" role="separator"></span>
      <span class="contents" use:toolbar>
        <button
          class="icon-button"
          class:checked={maximized}
          aria-label={maximized ? 'Restore Panel' : 'Maximize Panel'}
          aria-pressed={maximized}
          use:hover={{ text: maximized ? 'Restore Panel' : 'Maximize Panel' }}
          onclick={onmaximize}
        >
          <span class="codicon codicon-screen-full"></span>
        </button>
        <button class="icon-button" aria-label={closeLabel} use:hover={{ text: closeLabel }} onclick={onclose}>
          <span class="codicon codicon-close"></span>
        </button>
      </span>
    {/snippet}
  </EditorTabs>
  <div class="content">{@render children()}</div>
</section>

<style>
  .panel {
    flex: 1;
    min-height: 0;
    display: flex;
    flex-direction: column;
    background: var(--panel-bg);
    border: 1px solid var(--surface-border);
    border-radius: var(--radius-l);
    overflow: hidden;
  }
  /* Between the view's actions and the panel's: 1 x 16 in the foreground at half strength, 8 px after the last view
     action and 4 px before Maximize (measured live: the strip's 4 px gap, then a 9 px separator item with its line
     4 px in). */
  .separator {
    width: 1px;
    height: 16px;
    margin-left: 4px;
    background: var(--fg);
    opacity: 0.5;
  }
  .content {
    flex: 1;
    min-height: 0;
    position: relative;
  }
</style>
