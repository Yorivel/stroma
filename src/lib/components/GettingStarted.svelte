<script lang="ts">
  /*
   * VS Code's welcome page layout (contrib/welcomeGettingStarted/browser/media/gettingStarted.css, Modern UI's
   * fontRamp.css), shared by the Welcome tab and the first run's setup page. Its grid: a header row a quarter of the
   * height down ("Stroma" and the subtitle), then two columns, then the footer. Narrow windows stack the columns.
   * The columns' type (h2 headings, lists, links, paragraphs) is styled here for both pages' content.
   */
  import type { Snippet } from 'svelte';
  import { scrollbar } from '$lib/scrollbar';

  let {
    subtitle,
    left,
    right,
    footer,
  }: {
    subtitle: string;
    left: Snippet;
    right: Snippet;
    footer?: Snippet;
  } = $props();

  let width = $state(1000);
</script>

<div
  class="gettingStartedContainer"
  class:width-constrained={width < 600}
  bind:clientWidth={width}
  use:scrollbar={{ hidden: true }}
>
  <div class="gettingStartedCategoriesContainer">
    <div class="header">
      <h1 class="product-name">Stroma</h1>
      <p class="subtitle description">{subtitle}</p>
    </div>
    <div class="categories-column left">{@render left()}</div>
    <div class="categories-column right">{@render right()}</div>
    {#if footer}<div class="footer">{@render footer()}</div>{/if}
  </div>
</div>

<style>
  .gettingStartedContainer {
    flex: 1;
    min-height: 0;
    overflow: auto;
    font-size: 13px;
    line-height: 16px; /* (gettingStarted.css: the title inherits it) */
    color: var(--fg);
    background: var(--editor-bg);
    padding: 12px 24px;
  }
  /* The grid (gettingStarted.css:110-135). */
  .gettingStartedCategoriesContainer {
    display: grid;
    height: 100%;
    max-width: 1200px;
    margin: 0 auto;
    grid-template-rows: 25% minmax(min-content, auto) min-content;
    grid-template-columns: 1fr 6fr 1fr 6fr 1fr;
    grid-template-areas:
      '.  header header header .'
      '. left-column . right-column .'
      '. footer footer footer .';
  }
  .width-constrained .gettingStartedCategoriesContainer {
    grid-template-rows: auto min-content minmax(min-content, auto) min-content;
    grid-template-columns: 1fr;
    grid-template-areas: 'header' 'left-column' 'right-column' 'footer';
  }
  .header {
    grid-area: header;
    align-self: end;
  }
  .left {
    grid-area: left-column;
  }
  .right {
    grid-area: right-column;
  }
  .footer {
    grid-area: footer;
    align-self: end;
  }
  /* Sizes and weights from Modern UI's type ramp (fontRamp.css), over gettingStarted.css's own */
  h1 {
    padding: 5px 0 0;
    margin: 0;
    font-weight: var(--font-semibold);
    font-size: var(--font-heading1);
    white-space: nowrap;
  }
  .description {
    margin: 0.6em 0 1em; /* (a paragraph: the browser's 1em below it stays) */
    color: var(--fg-description);
    line-height: 1.4em;
    font-size: var(--font-heading2);
    font-weight: var(--font-semibold);
  }
  .categories-column :global(h2) {
    font-weight: var(--font-semibold);
    margin: 0 0 5px;
    font-size: var(--font-heading2);
    line-height: normal;
  }
  .categories-column :global(.index-list) {
    margin-bottom: 32px;
  }
  .categories-column :global(ul) {
    margin: 0;
    padding: 0;
    line-height: 24px;
  }
  .categories-column :global(li) {
    list-style: none;
    white-space: nowrap;
    overflow: hidden;
    text-overflow: ellipsis;
  }
  /* Links (gettingStarted.css:287-293, 879-898): the link colour, no underline. */
  .categories-column :global(.button-link) {
    margin: 2px;
    max-width: 100%;
    overflow: hidden;
    text-overflow: ellipsis;
    color: var(--fg-link);
    line-height: 24px;
  }
  /* A link and its details taking what is left, as a Recent row (gettingStarted.css:240-255): the link its text's
     height, centred on the 24 px row (measured live 2026-12-15). */
  .categories-column :global(.link-row) {
    display: flex;
    align-items: center;
  }
  .categories-column :global(.link-row .button-link) {
    flex-shrink: 0;
    line-height: normal;
  }
  .categories-column :global(.link-row .path) {
    flex: 1;
    min-width: 0;
    padding-left: 1em;
    overflow: hidden;
    text-overflow: ellipsis;
  }
  .categories-column :global(.icon-widget) {
    font-size: 20px;
    padding-right: 8px;
    position: relative;
    top: 3px;
  }
  .categories-column :global(p) {
    margin: 0 0 8px;
    line-height: 1.4em;
    max-width: 520px;
  }
  .categories-column :global(.description-small) {
    color: var(--fg-description);
  }
</style>
