<script lang="ts">
  /*
   * Markdown as VS Code shows it in the editor (the release notes, the guide): VS Code's webview defaults
   * (webview/browser/pre/index.html: the editor's text colour, 13 px UI font, links in textLink, inline code in
   * textPreformat) and its Markdown page styles (markdownDocumentRenderer.ts DEFAULT_MARKDOWN_STYLES: 10 px 20 px around,
   * 22 px lines, at most 882 px wide and centred, headings not bold, the first one underlined; its tables). GitBook's hints
   * are VS Code's alerts (a coloured line at the left), its page links rows of links.
   */
  import type { Snippet } from 'svelte';
  import { parse, type Block, type Inline, type Item } from '#lib/markdown.ts';

  let {
    source = '',
    blocks = parse(source),
    onlink,
    onpage,
    anchorOf,
    pictureOf,
    before,
  }: {
    /** The page as text. */
    source?: string;
    /** The page as its blocks already, instead of `source`. */
    blocks?: Block[];
    /** Opens a link in the browser. */
    onlink?: (url: string) => void;
    /** Opens a page beside this one, by the link's address; without it such links are plain text. */
    onpage?: (href: string) => void;
    /** What a heading is called in a link to it (`data-anchor`). */
    anchorOf?: (heading: string) => string;
    /** A picture's address in the app; a picture without one isn't shown. */
    pictureOf?: (src: string) => string | undefined;
    /** What comes first on the page. */
    before?: Snippet;
  } = $props();

  const plain = (runs: Inline[]): string =>
    runs.map((run) => (typeof run.text === 'string' ? run.text : plain(run.text))).join('');
</script>

{#snippet page(label: string, href: string)}
  {#if onpage}<a {href} onclick={(e) => (e.preventDefault(), onpage(href))} onauxclick={(e) => e.preventDefault()}>
      {label}
    </a>{:else}{label}{/if}
{/snippet}

{#snippet text(runs: Inline[])}
  {#each runs as run}
    {#if run.kind === 'code'}<code>{run.text}</code>
    {:else if run.kind === 'bold'}<strong>{@render text(run.text)}</strong>
    {:else if run.kind === 'slanted'}<em>{@render text(run.text)}</em>
    {:else if run.kind === 'page'}{@render page(run.text, run.href)}
    {:else if run.kind === 'link'}<a href={run.href} onclick={(e) => (e.preventDefault(), onlink?.(run.href))}>
        {run.text}
      </a>
    {:else}{run.text}{/if}
  {/each}
{/snippet}

{#snippet list(items: Item[], ordered = false)}
  <svelte:element this={ordered ? 'ol' : 'ul'}>
    {#each items as item}
      <li>
        {@render text(item.text)}{#if item.items.length}{@render list(item.items)}{/if}
      </li>
    {/each}
  </svelte:element>
{/snippet}

{#snippet draw(blocks: Block[])}
  {#each blocks as block}
    {#if block.kind === 'heading'}
      <svelte:element this={`h${Math.min(block.level, 6)}`} data-anchor={anchorOf?.(plain(block.text))}>
        {@render text(block.text)}
      </svelte:element>
    {:else if block.kind === 'list'}
      {@render list(block.items, block.ordered)}
    {:else if block.kind === 'code'}
      <pre>{block.text}</pre>
    {:else if block.kind === 'table'}
      <table>
        <thead>
          <tr>
            {#each block.head as cell}<th>{@render text(cell)}</th>{/each}
          </tr>
        </thead>
        <tbody>
          {#each block.rows as row}
            <tr>
              {#each row as cell}<td>{@render text(cell)}</td>{/each}
            </tr>
          {/each}
        </tbody>
      </table>
    {:else if block.kind === 'picture'}
      {const src = $derived(pictureOf?.(block.src))}
      {#if src}<img {src} alt={block.alt} draggable="false" />{/if}
    {:else if block.kind === 'hint'}
      <div class={['hint', block.style]}>
        <span class="codicon codicon-{block.style === 'warning' ? 'warning' : 'info'}" aria-hidden="true"></span>
        <div>{@render draw(block.blocks)}</div>
      </div>
    {:else if block.kind === 'fold'}
      <details>
        <summary>{@render text(block.summary)}</summary>
        {@render draw(block.blocks)}
      </details>
    {:else if block.kind === 'pages'}
      <ul class="pages">
        {#each block.links as link}
          <li><span class="codicon codicon-book" aria-hidden="true"></span>{@render page(link.text, link.href)}</li>
        {/each}
      </ul>
    {:else}
      <p>{@render text(block.text)}</p>
    {/if}
  {/each}
{/snippet}

<article>
  {@render before?.()}
  {@render draw(blocks)}
</article>

<style>
  article {
    padding: 10px 20px;
    line-height: 22px;
    max-width: 882px;
    margin: 0 auto;
  }
  article > :last-child {
    margin-bottom: 0;
  }
  article :global(h1),
  h2,
  h3 {
    font-weight: normal;
  }
  article :global(h1) {
    font-size: 2em;
    margin: 0.67em 0;
    padding-bottom: 0.3em;
    line-height: 1.2;
    border-bottom: 1px solid rgba(255, 255, 255, 0.18); /* (.vscode-dark h1; not a theme colour) */
  }
  :global(:root[data-theme='light-plus']) article :global(h1) {
    border-bottom-color: rgba(0, 0, 0, 0.18); /* (.vscode-light h1) */
  }
  :global(:root[data-theme$='-hc']) article :global(h1) {
    border-bottom-color: rgb(0, 0, 0); /* (.vscode-high-contrast h1, as VS Code has it) */
  }
  h2 {
    font-size: 1.5em;
    margin: 0.83em 0;
  }
  h3 {
    font-size: 1.17em;
    margin: 1em 0;
  }
  p,
  ol,
  ul {
    margin: 1em 0;
  }
  li > ul {
    margin: 0;
  }
  ol,
  ul {
    padding-left: 40px;
  }
  a {
    color: var(--fg-link);
    text-decoration: none;
  }
  a:hover {
    color: var(--fg-link-active);
    text-decoration: underline;
  }
  code {
    font-family: var(--font-editor);
    color: var(--text-preformat-fg);
    background: var(--text-preformat-bg);
    padding: 1px 3px;
    border-radius: 4px;
  }
  pre {
    margin: 1em 0;
    padding: 16px;
    overflow: auto;
    font-family: var(--font-editor);
    line-height: 1.357;
    background: var(--text-preformat-bg);
    border-radius: 3px;
  }
  /* (markdown.css: its tables, the lines at the notes' own strength) */
  table {
    margin: 1em 0;
    border-collapse: collapse;
  }
  th {
    text-align: left;
    border-bottom: 1px solid var(--fg-description);
  }
  th,
  td {
    padding: 5px 10px;
    vertical-align: top;
  }
  tr + tr > td {
    border-top: 1px solid var(--widget-border);
  }
  img {
    display: block;
    max-width: 100%;
    margin: 1em 0;
    border-radius: var(--radius-s);
  }
  .hint {
    display: flex;
    gap: 8px;
    margin: 1em 0;
    padding: 0 16px;
    border-left: 4px solid var(--info);
  }
  .hint.warning {
    border-left-color: var(--warning);
  }
  .hint > .codicon {
    flex: none;
    line-height: 22px;
    color: var(--info);
  }
  .hint.warning > .codicon {
    color: var(--warning);
  }
  .hint > div {
    min-width: 0;
  }
  .hint > div > :global(:first-child) {
    margin-top: 0;
  }
  .hint > div > :global(:last-child) {
    margin-bottom: 0;
  }
  details {
    margin: 1em 0;
  }
  summary {
    cursor: pointer;
  }
  .pages {
    padding-left: 0;
    list-style: none;
  }
  .pages .codicon {
    margin-right: 6px;
    vertical-align: text-bottom;
    color: var(--fg-description);
  }
</style>
