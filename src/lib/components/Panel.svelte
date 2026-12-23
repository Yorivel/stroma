<script lang="ts">
  /*
   * VS Code's panel (workbench/browser/parts/panel/panelPart.ts, paneCompositePart.ts), as Modern UI draws it: a card
   * under the editor (1 px border, 8 px corners, 4 px from its neighbours: measured live, 1.150), its views as
   * connected pane tabs (EditorTabs `pane`), the active view's actions at the strip's right end, then a separator and
   * the panel's own: Maximize Panel (one icon, shown pressed while maximized: "Restore Panel") and Hide Panel (Ctrl+J); VS Code's
   * icons panel-maximize and panel-close are screen-full and close (panelActions.ts). VS Code's panel holds Problems,
   * Output, Debug Console, Terminal and Ports; Stroma's has the views it needs (Output, #24).
   * The secondary side bar (auxiliarybar/auxiliaryBarPart.ts) is the same card right of the editor, its views as the
   * same tabs (`name` "Secondary Side Bar"); with no view it shows VS Code's empty message (paneCompositePart.ts).
   */
  import EditorTabs from './EditorTabs.svelte';
  import { contextmenu, isBlank } from '#lib/contextmenu.svelte.ts';
  import { hover } from '#lib/hover.ts';
  import { toolbar } from '#lib/keys.ts';
  import type { Snippet } from 'svelte';
  import type { MenuEntry, Tab } from '#lib/types.ts';
  import { viewDrag, type ViewPart } from '#lib/viewdrag.svelte.ts';

  let {
    name = 'Panel',
    views,
    active = $bindable(),
    maximized,
    onmaximize,
    onclose,
    closeKey,
    actions,
    children,
    menu,
    blankMenu,
    part,
  }: {
    /** The part, for its labels: "Panel", or "Secondary Side Bar". */
    name?: string;
    /** The views, as tabs. */
    views: Tab[];
    /** The view showing. */
    active: string;
    /** It fills the editor area (the editor hidden). */
    maximized?: boolean;
    /** Maximize Panel, or Restore Panel when maximized (no button without it). */
    onmaximize?: () => void;
    /** Hide Panel (Hide Secondary Side Bar). */
    onclose: () => void;
    /** Hide Panel's shortcut in force (View: Toggle Panel Visibility's), for its label and hover. */
    closeKey?: string;
    /** The active view's actions (VS Code's view title actions). */
    actions?: Snippet;
    children?: Snippet;
    /** The title strip's right-click menu (VS Code's panel title: Panel Position, Align Panel, Hide Panel). */
    menu?: MenuEntry[];
    /** The menu of its view's empty space. */
    blankMenu?: () => MenuEntry[];
    /** Which part it is, for dragging views' tabs to and from it (lib/viewdrag.svelte.ts). */
    part?: ViewPart;
  } = $props();

  /** A view dragged over it while it has none (paneCompositePart.ts setDropBackgroundFeedback: the title and the
   *  empty message take `editorGroup.dropBackground`). */
  const dropping = $derived(!!part && !views.length && viewDrag.over?.part === part);

  const closeLabel = $derived(`Hide ${name}${closeKey ? ` (${closeKey})` : ''}`);
</script>

<section
  class="panel"
  data-part={part === 'secondary' ? 'secondary' : 'panel'}
  aria-label={name}
  {@attach contextmenu((target) =>
    target.closest('.title') ? (menu ?? null) : isBlank(target) ? (blankMenu?.() ?? null) : null,
  )}
>
  <EditorTabs pane tabs={views} bind:active dropPart={part} {dropping}>
    {#snippet actions()}
      {@render actions?.()}
      {#if actions}<span class="separator" role="separator"></span>{/if}
      <span class="contents" {@attach toolbar()}>
        {#if onmaximize}
          <button
            class={['icon-button', { checked: maximized }]}
            aria-label={maximized ? `Restore ${name}` : `Maximize ${name}`}
            aria-pressed={maximized}
            {@attach hover({ text: maximized ? `Restore ${name}` : `Maximize ${name}` })}
            onclick={onmaximize}
          >
            <span class="codicon codicon-screen-full"></span>
          </button>
        {/if}
        <button class="icon-button" aria-label={closeLabel} {@attach hover({ text: closeLabel })} onclick={onclose}>
          <span class="codicon codicon-close"></span>
        </button>
      </span>
    {/snippet}
  </EditorTabs>
  <div class="content">
    {#if children && views.length}{@render children()}{:else}<div
        class={['empty-pane-message', { dropping }]}
        data-view-part={part}
      >
        Drag a view here to display.
      </div>{/if}
  </div>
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
  /* (none when the view has no actions: VS Code's global actions then stand alone, measured live) */
  .separator:first-child {
    display: none;
  }
  .content {
    flex: 1;
    min-height: 0;
    position: relative;
  }
  /* No view (paneCompositePart.css:396-412): the message centred, 12 px around it. */
  .empty-pane-message {
    position: absolute;
    inset: 0;
    display: flex;
    align-items: center;
    justify-content: center;
    padding: 12px;
    text-align: center;
  }
  .empty-pane-message.dropping {
    background: var(--editor-drop);
  }
</style>
