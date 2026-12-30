<script lang="ts">
  /*
   * VS Code's breadcrumbs (base/browser/ui/breadcrumbs/breadcrumbsWidget.*, workbench/browser/parts/editor/
   * breadcrumbsControl.ts, media/breadcrumbscontrol.css, editortitlecontrol.css): 22 px, 16 px in, each item its icon
   * (6 px gap), label and the chevron after it (hidden on the last, which keeps 8 px on its right). Hover and keyboard
   * focus brighten an item; a focused item is underlined. One Tab stop (the item focused last); Left / Right move
   * between items. An item with a `picker` opens it under itself (breadcrumbsPicker.ts, breadcrumbsControl.ts:684-745,
   * measured live): a tree in a box with an arrow to the pointer, focused; Escape, a press elsewhere or a pick closes it.
   */
  import type { Snippet } from 'svelte';
  import { rove } from '#lib/keys.ts';
  import type { Crumb } from '#lib/types.ts';

  let {
    items,
    picker,
    onpicker,
    actions,
  }: {
    /** The path, outermost first: the game, the profile, what the editor shows. */
    items: Crumb[];
    /** The picker of an item that has one: its tree, which takes the focus as it shows, given the item's `picker` and
     *  what closes it. */
    picker?: Snippet<[string, () => void]>;
    /** A picker is about to open: what it shows is read again first. */
    onpicker?: () => Promise<void>;
    /** Buttons at the right end of the row (Stroma's own: VS Code has its editor's in the tab row). */
    actions?: Snippet;
  } = $props();

  let stop = $state(0);
  let bar = $state<HTMLElement>();
  let box = $state<HTMLDivElement>();

  /** The open picker: its item, its place and its arrow's. */
  let open = $state<{ index: number; x: number; y: number; width: number; maxHeight: number; arrow: number } | null>(
    null,
  );
  const ARROW = 8;

  async function toggle(e: MouseEvent & { currentTarget: HTMLElement }, index: number) {
    if (items[index].run) return items[index].run();
    if (open?.index === index) return close(true);
    open = null;
    if (!items[index].picker) return;
    const item = e.currentTarget;
    await onpicker?.();
    if (!item.isConnected) return;
    const r = item.getBoundingClientRect();
    const room = window.innerWidth - 8;
    const width = Math.min(room, Math.max(240, room / 4.17));
    const y = r.bottom + ARROW + 2; // (the breadcrumbs' row: 2 px more, measured live)
    let maxHeight = Math.min(window.innerHeight * 0.7, 300);
    if (y + maxHeight >= window.innerHeight) maxHeight = window.innerHeight - y - 30;
    let x = Math.min(r.left, room - width);
    // (the arrow under the pointer, or a third along the item from the keyboard)
    let arrow = (e.detail ? e.clientX : r.left + r.width * 0.3) - x;
    const most = width - 2 * ARROW;
    if (arrow > most) {
      x = Math.min(room - width, x + arrow - most);
      arrow = most;
    }
    open = { index, x, y, width, maxHeight: maxHeight - 2 * ARROW, arrow: Math.max(0, arrow) };
  }

  function close(refocus = false) {
    const index = open?.index;
    open = null;
    if (refocus && index !== undefined) bar?.querySelectorAll<HTMLElement>('.item')[index]?.focus();
  }

  /** A press elsewhere closes it (its rows' right-click menu isn't elsewhere; its item closes it by itself). */
  function pressOutside(e: PointerEvent) {
    const target = e.target;
    if (!open || !(target instanceof Element) || box?.contains(target) || target.closest('[role="menu"]')) return;
    if (bar?.querySelectorAll('.item')[open.index]?.contains(target)) return;
    close();
  }
</script>

<svelte:document onpointerdowncapture={pressOutside} />
<svelte:window onresize={() => close()} />

<!-- svelte-ignore a11y_no_noninteractive_element_interactions -->
<div class="row">
  <nav
    bind:this={bar}
    class="breadcrumbs"
    aria-label="Location"
    onkeydown={(e) => rove(e, e.currentTarget, '.item', { orientation: 'horizontal', wrap: false, homeEnd: false })}
  >
    {#each items as item, i}
      <button
        class={['item', { selected: open?.index === i }]}
        tabindex={i === Math.min(stop, items.length - 1) ? 0 : -1}
        aria-haspopup={item.picker ? 'tree' : undefined}
        aria-expanded={item.picker ? open?.index === i : undefined}
        onfocus={() => (stop = i)}
        onclick={(e) => void toggle(e, i)}
      >
        {#if item.icon}<span class="icon codicon codicon-{item.icon}"></span>{/if}
        <span class="label">{item.label}</span>
        <span class="separator codicon codicon-chevron-right"></span>
      </button>
    {/each}
  </nav>
  {#if actions}<div class="actions">{@render actions()}</div>{/if}
</div>
{#if open && items[open.index]?.picker}
  <!-- svelte-ignore a11y_no_static_element_interactions (Escape in the tree) -->
  <div
    class="picker"
    bind:this={box}
    style:left="{open.x}px"
    style:top="{open.y}px"
    style:width="{open.width}px"
    onkeydowncapture={(e) => {
      if (e.key !== 'Escape') return;
      e.preventDefault();
      e.stopPropagation();
      close(true);
    }}
  >
    <div class="arrow" style:left="{open.arrow}px"></div>
    <div class="tree" style:max-height="{open.maxHeight}px">
      {@render picker?.(items[open.index].picker ?? '', () => close())}
    </div>
  </div>
{/if}

<style>
  .row {
    height: 22px;
    flex-shrink: 0;
    display: flex;
    background: var(--editor-bg);
  }
  .actions {
    display: flex;
    align-items: center;
    margin-right: 8px;
  }
  .breadcrumbs {
    flex: 1;
    min-width: 0;
    display: flex;
    align-items: center;
    padding-left: 16px;
    overflow: hidden;
    color: var(--breadcrumb-fg);
  }
  .item {
    max-width: 80%;
    height: 100%;
    display: flex;
    align-items: center;
    flex-shrink: 0;
    white-space: nowrap;
  }
  .item:last-child {
    padding-right: 8px;
  }
  .item:hover,
  .item.selected,
  .item:focus-visible {
    color: var(--breadcrumb-focus-fg);
  }
  .item:focus-visible {
    outline: none;
  }
  .item.selected .label,
  .item:focus-visible .label {
    text-decoration: underline;
  }
  .icon {
    font-size: 16px;
    padding-right: 6px;
  }
  .separator {
    font-size: 16px;
  }
  .item:last-child .separator {
    display: none;
  }
  .picker {
    position: fixed;
    z-index: 2500; /* (VS Code's context view) */
    color: var(--fg);
  }
  .arrow {
    position: absolute;
    top: -16px;
    border: 8px solid transparent;
    border-bottom-color: var(--breadcrumb-picker-bg);
  }
  /* (measured live: the rows, 2 px above them, 22 px each; widget.border, shadow-lg, 3 px corners) */
  .tree {
    display: flex;
    flex-direction: column;
    box-sizing: content-box;
    width: 100%;
    padding-top: 2px;
    border: 1px solid var(--widget-border);
    border-radius: 3px;
    background: var(--breadcrumb-picker-bg);
    box-shadow: var(--shadow-lg);
  }
  .tree > :global(.scroll) {
    flex: 0 1 auto;
  }
  .tree :global(.tree-list) {
    padding-bottom: 0;
  }
</style>
