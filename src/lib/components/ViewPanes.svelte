<script lang="ts">
  /*
   * A view container's content (VS Code's ViewPaneContainer, workbench/browser/parts/views/viewPaneContainer.ts, and
   * its splitview of panes, base/browser/ui/splitview/paneview.ts): one view fills it with no header (its name and
   * actions are the part's title); two or more stack as panes (SideSection.svelte), each with its header, its actions
   * on hover, and a drag handle in that header. In the bottom panel they sit side by side (`horizontal`), in the side
   * bars one under the other. They share the room equally until a sash between two open panes (4 px, over their
   * border) moves it; a pane keeps 120 px (200 px side by side: viewPane.ts minimumBodySize).
   * The content takes dropped views (`data-drop-container`, lib/viewdrag.svelte.ts), each pane marked for the half of
   * it a drop would land in.
   */
  import type { Snippet } from 'svelte';
  import { sash } from '#lib/sash.ts';
  import { viewDrag, type ViewPart } from '#lib/viewdrag.svelte.ts';
  import SideSection from './SideSection.svelte';

  let {
    container,
    views,
    location,
    horizontal = false,
    label,
    body,
    paneActions,
    sections = $bindable({}),
  }: {
    /** The container's id. */
    container: string;
    /** Its views, in order. */
    views: string[];
    /** Where it is: its drop colour, and the part a header drag comes from. */
    location: 'sidebar' | 'panel' | 'secondary';
    /** Side by side (the bottom panel). */
    horizontal?: boolean;
    /** A view's name, for its pane's header. */
    label: (view: string) => string;
    /** A view's content. */
    body: Snippet<[string]>;
    /** A view's actions, in its pane's header. */
    paneActions?: Snippet<[string]>;
    /** The panes' open states, keyed `view:<id>` (State.toml's sections). */
    sections?: Record<string, boolean>;
  } = $props();

  /** A pane's body keeps this much room (viewPane.ts minimumBodySize), its header besides. */
  const MIN_BODY = $derived(horizontal ? 200 : 120);
  const HEADER = 28;

  const key = (view: string) => `view:${view}`;
  const open = (view: string) => sections[key(view)] ?? true;

  /** The panes' shares of the room (flex-grow); equal until a sash moves them. */
  let weights = $state<Record<string, number>>({});
  let box = $state<HTMLElement>();

  const from: ViewPart = $derived(location === 'sidebar' ? 'activity' : location);

  /** The sash after pane `i`: from its press the two open panes beside it trade room, each keeping its minimum. */
  function between(i: number) {
    let sizes: number[] = [];
    let a = -1;
    let b = -1;
    return {
      onstart: () => {
        const panes = [...(box?.querySelectorAll<HTMLElement>(':scope > .pane') ?? [])];
        sizes = panes.map((p) => (horizontal ? p.offsetWidth : p.offsetHeight));
        a = views.slice(0, i + 1).findLastIndex(open);
        b = views.findIndex((v, j) => j > i && open(v));
        weights = Object.fromEntries(views.map((v, j) => [v, open(v) ? sizes[j] : 0]));
      },
      onmove: (dx: number, dy: number) => {
        if (a < 0 || b < 0) return;
        const min = MIN_BODY + HEADER;
        const d = Math.max(min - sizes[a], Math.min(sizes[b] - min, horizontal ? dx : dy));
        weights = { ...weights, [views[a]]: sizes[a] + d, [views[b]]: sizes[b] - d };
      },
      onreset: () => (weights = {}),
      cursor: () => (horizontal ? 'ew-resize' : 'ns-resize'),
    };
  }
</script>

<div
  class={['view-panes panes', { horizontal, panel: location === 'panel' }]}
  data-drop-container={container}
  data-orientation={horizontal ? 'horizontal' : 'vertical'}
  data-location={location}
  bind:this={box}
>
  {#if views.length === 1}
    <div class="single" data-drop-pane={views[0]}>{@render body(views[0])}</div>
  {:else}
    {#each views as view, i (view)}
      <SideSection
        title={label(view)}
        pane={view}
        fill
        {horizontal}
        open={open(view)}
        ontoggle={(o) => (sections = { ...sections, [key(view)]: o })}
        onpress={(e, header) => viewDrag.press(e, { kind: 'view', id: view }, header, from)}
        grow={weights[view]}
        min={MIN_BODY + HEADER}
      >
        {#snippet actions()}{@render paneActions?.(view)}{/snippet}
        {@render body(view)}
      </SideSection>
      {#if i < views.length - 1 && open(view) && views.slice(i + 1).some(open)}
        <div class="pane-sash" {@attach sash(between(i))}></div>
      {/if}
    {/each}
  {/if}
</div>

<style>
  .view-panes {
    position: absolute;
    inset: 0;
    display: flex;
    flex-direction: column;
    overflow: hidden;
  }
  .view-panes.horizontal {
    flex-direction: row;
  }
  .single {
    flex: 1;
    min-height: 0;
    min-width: 0;
    position: relative;
  }
  /* The panel's pane headers in its own colour (paneview.ts: the panel's headerBackground). */
  .view-panes.panel :global(.pane-header) {
    background: var(--panel-bg);
  }
  /* Between two open panes: no room of its own, 4 px over their border (splitview.css' sash), lit as the other
     sashes (lib/sash.ts `hover`). */
  .pane-sash {
    position: relative;
    z-index: 5;
    flex: none;
    height: 4px;
    margin: -2px 0;
    touch-action: none;
    cursor: ns-resize;
  }
  .horizontal > .pane-sash {
    height: auto;
    width: 4px;
    margin: 0 -2px;
    cursor: ew-resize;
  }
  .pane-sash::before {
    content: '';
    position: absolute;
    inset: 0;
    background: transparent;
    transition: background-color 0.1s ease-out;
  }
  .pane-sash:global(.hover)::before {
    background: var(--focus);
  }
</style>
