<script lang="ts">
  /*
   * The bar under a long list in pages (lib/pages.ts): which of the items show, the pages (Previous, the numbers, Next; "..."
   * asks for a number), and how many each has. Its right-click menu has the same.
   */
  import { contextmenu } from '#lib/contextmenu.svelte.ts';
  import { hover } from '#lib/hover.ts';
  import { menuButton } from '#lib/menubutton.ts';
  import { notAPage, PAGE_SIZE, PAGE_SIZES, pageNumbers, type Paged } from '#lib/pages.ts';
  import type { MenuEntry, QuickRequest } from '#lib/types.ts';
  import Menu from './Menu.svelte';

  let {
    at,
    total,
    size,
    onpage,
    onsize,
    ask,
  }: {
    at: Paged;
    total: number;
    /** The items on each page; 0: no limit. */
    size: number;
    onpage: (page: number) => void;
    onsize: (size: number) => void;
    /** Asks for a value (the quick input). */
    ask: (request: QuickRequest) => void;
  } = $props();

  const count = new Intl.NumberFormat();
  const sizeLabel = (n: number) => (n ? `${n} per Page` : 'No Limit');
  let open = $state<{ x: number; y: number; above: number; keyboard: boolean }>();

  function turn(page: number) {
    if (page >= 1 && page <= at.pages && page !== at.page) onpage(page);
  }
  const askPage = () =>
    ask({
      title: 'Go to Page',
      placeholder: `Page (1 to ${at.pages})`,
      prompt: `Page ${at.page} of ${at.pages} shows now`,
      value: `${at.page}`,
      validate: (typed) => notAPage(typed, at.pages),
      onsubmit: (typed) => turn(Number(typed)),
    });
  const sizes = (): MenuEntry[] =>
    PAGE_SIZES.map((n) => ({
      label: n === PAGE_SIZE ? `${sizeLabel(n)} (Default)` : sizeLabel(n),
      checked: n === size,
      run: () => n !== size && onsize(n),
    }));
  const menu = (): MenuEntry[] => [
    { label: 'Previous Page', disabled: at.page === 1, run: () => turn(at.page - 1) },
    { label: 'Next Page', disabled: at.page === at.pages, run: () => turn(at.page + 1) },
    { label: 'First Page', disabled: at.page === 1, run: () => turn(1) },
    { label: 'Last Page', disabled: at.page === at.pages, run: () => turn(at.pages) },
    { label: 'Go to Page...', disabled: at.pages === 1, run: askPage },
    'separator',
    ...sizes(),
  ];
</script>

<!-- (a button at the end stays where the keyboard is: aria-disabled) -->
{#snippet arrow(label: string, icon: string, page: number)}
  <button
    class="page"
    aria-label={label}
    aria-disabled={page < 1 || page > at.pages}
    {@attach hover({ text: label })}
    onclick={() => turn(page)}
  >
    <span class="codicon codicon-{icon}"></span>
  </button>
{/snippet}

<div class="pager" {@attach contextmenu(menu)}>
  <span class="range" role="status">
    {total ? `${count.format(at.from + 1)}–${count.format(at.to)} of ${count.format(total)}` : ''}
  </span>
  {#if at.pages > 1}
    <nav aria-label="Pages" style:--digits={`${at.pages}`.length}>
      {@render arrow('Previous Page', 'chevron-left', at.page - 1)}
      <!-- (by place: the button under the pointer stays the same one) -->
      {#each pageNumbers(at.page, at.pages) as n, i (i)}
        {#if n === null}
          <button class="page" aria-label="Go to Page..." {@attach hover({ text: 'Go to Page...' })} onclick={askPage}>
            ...
          </button>
        {:else}
          <button
            class={['page number', { current: n === at.page }]}
            aria-label="Page {n}"
            aria-current={n === at.page ? 'page' : undefined}
            onclick={() => turn(n)}
          >
            {n}
          </button>
        {/if}
      {/each}
      {@render arrow('Next Page', 'chevron-right', at.page + 1)}
    </nav>
  {/if}
  <div class="size">
    <button
      class="monaco-button secondary tool"
      aria-haspopup="menu"
      {@attach menuButton((button, keyboard) => {
        if (open) return void (open = undefined);
        const r = button.getBoundingClientRect();
        open = { x: r.left, y: r.bottom, above: r.top, keyboard };
      })}
    >
      {sizeLabel(size)}<span class="codicon codicon-chevron-down"></span>
    </button>
  </div>
</div>

{#if open}
  <Menu
    entries={sizes()}
    x={open.x}
    y={open.y}
    above={open.above}
    selectFirst={open.keyboard}
    onclose={() => (open = undefined)}
  />
{/if}

<style>
  .pager {
    flex-shrink: 0;
    display: flex;
    align-items: center;
    gap: 8px;
    padding: 8px 40px;
    border-top: 1px solid var(--section-border);
  }
  /* (the same room at both ends: the pages are in the middle) */
  .range,
  .size {
    flex: 1 1 0;
    white-space: nowrap;
  }
  .range {
    color: var(--fg-description);
  }
  .size {
    display: flex;
    justify-content: flex-end;
  }
  nav {
    display: flex;
    gap: 4px;
  }
  .page {
    display: flex;
    align-items: center;
    justify-content: center;
    height: 24px;
    min-width: max(24px, calc(var(--digits) * 1ch + 12px));
    padding: 0 4px;
    border: 1px solid transparent;
    border-radius: var(--radius-s);
    color: var(--fg);
    font-variant-numeric: tabular-nums;
  }
  .page:hover:not([aria-disabled='true']) {
    background: var(--list-hover);
  }
  .page.current {
    border-color: var(--focus);
    font-weight: 600;
  }
  .page[aria-disabled='true'] {
    opacity: 0.4;
    cursor: default;
  }
  @container (max-width: 700px) {
    .pager {
      padding: 8px 16px;
    }
  }
  @container (max-width: 560px) {
    .pager {
      flex-wrap: wrap;
    }
    nav {
      order: -1;
      flex: 1 0 100%;
      justify-content: center;
    }
  }
  /* (room for the page that shows, "..." and both arrows) */
  @container (max-width: 400px) {
    .number:not(.current) {
      display: none;
    }
  }
</style>
