<script lang="ts">
  /*
   * The release notes tab, as VS Code's (contrib/update/browser/releaseNotesEditor.ts): a version's notes in the
   * editor, drawn with VS Code's webview defaults (webview/browser/pre/index.html: the editor's text colour, 13 px UI
   * font, links in textLink, inline code in textPreformat) and its Markdown page styles (markdownDocumentRenderer.ts
   * DEFAULT_MARKDOWN_STYLES: 10 px 20 px around, 22 px lines, at most 882 px wide and centred, headings not bold, the
   * first one underlined). The notes are this version's CHANGELOG.md section, built into the app.
   */
  import PageFind from './PageFind.svelte';
  import { takesFocus } from '#lib/focus.ts';
  import { parse, type Inline, type Item } from '#lib/markdown.ts';
  import { scrollbar } from '#lib/scrollbar.ts';

  let {
    version,
    source,
    onlink,
  }: {
    /** The version the notes are for. */
    version: string;
    /** Its CHANGELOG section (Markdown). */
    source: string;
    /** Opens a link in the browser. */
    onlink: (url: string) => void;
  } = $props();

  const blocks = $derived(parse(source));
</script>

{#snippet text(runs: Inline[])}
  {#each runs as run}
    {#if run.kind === 'code'}<code>{run.text}</code>
    {:else if run.kind === 'bold'}<strong>{run.text}</strong>
    {:else if run.kind === 'link'}<a href={run.href} onclick={(e) => (e.preventDefault(), onlink(run.href))}>
        {run.text}
      </a>
    {:else}{run.text}{/if}
  {/each}
{/snippet}

{#snippet list(items: Item[])}
  <ul>
    {#each items as item}
      <li>
        {@render text(item.text)}{#if item.items.length}{@render list(item.items)}{/if}
      </li>
    {/each}
  </ul>
{/snippet}

<!-- (focusable, so PageDown and Space scroll it) -->
<PageFind>
  <div class="release-notes" tabindex="-1" {@attach scrollbar()} {@attach takesFocus()}>
    <article>
      <h1>Stroma {version}</h1>
      {#each blocks as block}
        {#if block.kind === 'heading'}
          <svelte:element this={`h${Math.min(block.level, 6)}`}>{@render text(block.text)}</svelte:element>
        {:else if block.kind === 'list'}
          {@render list(block.items)}
        {:else}
          <p>{@render text(block.text)}</p>
        {/if}
      {/each}
    </article>
  </div>
</PageFind>

<style>
  .release-notes {
    flex: 1;
    min-height: 0;
    overflow: auto;
    outline: none;
    background: var(--editor-bg);
    color: var(--editor-fg);
    font-size: 13px;
    user-select: text;
  }
  article {
    padding: 10px 20px;
    line-height: 22px;
    max-width: 882px;
    margin: 0 auto;
  }
  article > :last-child {
    margin-bottom: 0;
  }
  h1,
  h2,
  h3 {
    font-weight: normal;
  }
  h1 {
    font-size: 2em;
    margin: 0.67em 0;
    padding-bottom: 0.3em;
    line-height: 1.2;
    border-bottom: 1px solid rgba(255, 255, 255, 0.18); /* (.vscode-dark h1; not a theme colour) */
  }
  :global(:root[data-theme='light-plus']) h1 {
    border-bottom-color: rgba(0, 0, 0, 0.18); /* (.vscode-light h1) */
  }
  :global(:root[data-theme$='-hc']) h1 {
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
  ul {
    margin: 1em 0;
  }
  ul ul {
    margin: 0;
  }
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
</style>
