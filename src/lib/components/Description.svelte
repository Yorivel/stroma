<script lang="ts">
  /*
   * A mod's description from Nexus Mods (bbcode.ts), drawn as the release notes are (VS Code's Markdown page). Colours
   * the author chose are made readable on the theme's background (Nexus's pages are dark), and left out in high contrast.
   * Pictures come from where the author put them, as they near the view.
   */
  import { parseBBCode, textOf, webAddress, youtubeId, type Part } from '#lib/bbcode.ts';
  import { LINKS, pieces, ranges } from '#lib/find.ts';
  import { hover } from '#lib/hover.ts';

  let {
    source,
    onlink,
  }: {
    source: string;
    onlink: (url: string) => void;
  } = $props();

  const parts = $derived(parseBBCode(source));
  /** Nexus's seven sizes, 2 being the text's own. */
  const SIZES = [0.8, 1, 1.15, 1.4, 1.7, 2.1, 2.6];
  const size = (value: string) => SIZES[Math.min(7, Math.max(1, parseInt(value) || 2)) - 1];
</script>

{#snippet link(url: string, inner: Part[], text?: string)}
  <a
    href={url}
    target="_blank"
    rel="noreferrer"
    {@attach hover({ text: url })}
    onclick={(e) => {
      e.preventDefault();
      onlink(url);
    }}
  >
    {#if text}{text}{:else}{@render all(inner, true)}{/if}
  </a>
{/snippet}

{#snippet all(list: Part[], linked: boolean)}
  {#each list as part}
    {#if typeof part === 'string'}
      {#if linked}{part}{:else}{#each pieces(part, ranges(part, LINKS)) as piece}{#if piece.match}{@render link(
              piece.text,
              [],
              piece.text,
            )}{:else}{piece.text}{/if}{/each}{/if}
    {:else if part.tag === 'b'}<strong>{@render all(part.children, linked)}</strong>
    {:else if part.tag === 'i'}<em>{@render all(part.children, linked)}</em>
    {:else if part.tag === 'u' || part.tag === 's' || part.tag === 'sub' || part.tag === 'sup'}
      <svelte:element this={part.tag}>{@render all(part.children, linked)}</svelte:element>
    {:else if part.tag === 'size'}
      <span class="sized" style:font-size="{size(part.value)}em">{@render all(part.children, linked)}</span>
    {:else if part.tag === 'color'}
      <span class="coloured" style:--chosen={part.value}>{@render all(part.children, linked)}</span>
    {:else if part.tag === 'url'}
      {const url = $derived(webAddress(part.value || textOf(part.children)))}
      {#if url && !linked}{@render link(url, part.children)}{:else}{@render all(part.children, linked)}{/if}
    {:else if part.tag === 'img'}
      {const url = $derived(webAddress(part.value))}
      {#if url}<img
          src={url}
          alt=""
          loading="lazy"
          referrerpolicy="no-referrer"
          onerror={(e) => ((e.currentTarget as HTMLElement).hidden = true)}
        />{/if}
    {:else if part.tag === 'youtube'}
      {const id = $derived(youtubeId(part.value))}
      {#if id}
        {const url = $derived(`https://www.youtube.com/watch?v=${id}`)}
        <button class="video" aria-label="Watch on YouTube" {@attach hover({ text: url })} onclick={() => onlink(url)}>
          <img src="https://i.ytimg.com/vi/{id}/hqdefault.jpg" alt="" loading="lazy" referrerpolicy="no-referrer" />
          <span class="codicon codicon-play"></span>
        </button>
      {/if}
    {:else if part.tag === 'list'}
      <svelte:element this={/^[1ai]/i.test(part.value) ? 'ol' : 'ul'}>
        {#each part.children as item}
          {#if typeof item !== 'string'}<li>{@render all(item.tag === '*' ? item.children : [item], linked)}</li>{/if}
        {/each}
      </svelte:element>
    {:else if part.tag === 'code'}<pre>{textOf(part.children)}</pre>
    {:else if part.tag === 'quote'}<blockquote>{@render all(part.children, linked)}</blockquote>
    {:else if part.tag === 'spoiler'}
      <details>
        <summary>Spoiler</summary>
        {@render all(part.children, linked)}
      </details>
    {:else if part.tag === 'heading'}<h2>{@render all(part.children, linked)}</h2>
    {:else if part.tag === 'line'}<hr />
    {:else if part.tag === 'center' || part.tag === 'right' || part.tag === 'left' || part.tag === 'justify'}
      <div style:text-align={part.tag}>{@render all(part.children, linked)}</div>
    {:else if part.tag === 'table'}
      <table>
        <tbody>
          {#each part.children as row}
            {#if typeof row !== 'string'}
              <tr>
                {#each row.tag === 'tr' ? row.children : [row] as cell}
                  {#if typeof cell !== 'string'}
                    <svelte:element this={cell.tag === 'th' ? 'th' : 'td'}>
                      {@render all(cell.children, linked)}
                    </svelte:element>
                  {/if}
                {/each}
              </tr>
            {/if}
          {/each}
        </tbody>
      </table>
    {:else}{@render all(part.children, linked)}{/if}
  {/each}
{/snippet}

<article>{@render all(parts, false)}</article>

<style>
  article {
    max-width: 882px;
    margin: 0 auto;
    padding: 0 20px 20px;
    line-height: 22px;
    white-space: pre-wrap;
    overflow-wrap: anywhere;
    user-select: text;
  }
  .sized {
    line-height: 1.35;
  }
  .coloured {
    color: oklch(from var(--chosen) max(l, 0.68) c h);
  }
  :global(:root[data-theme='light-plus']) .coloured {
    color: oklch(from var(--chosen) min(l, 0.52) c h);
  }
  :global(:root[data-theme$='-hc']) .coloured {
    color: inherit;
  }
  a {
    color: var(--fg-link);
    text-decoration: none;
  }
  a:hover {
    color: var(--fg-link-active);
    text-decoration: underline;
  }
  img {
    max-width: 100%;
    vertical-align: bottom;
    border-radius: var(--radius-s);
  }
  .video {
    position: relative;
    width: 480px;
    max-width: 100%;
  }
  .video img {
    display: block;
    width: 100%;
    aspect-ratio: 16 / 9;
    object-fit: cover;
  }
  .video .codicon {
    position: absolute;
    inset: 0;
    margin: auto;
    width: 56px;
    height: 56px;
    display: grid;
    place-items: center;
    font-size: 28px;
    border-radius: 50%;
    background: rgba(0, 0, 0, 0.7);
    color: #fff;
  }
  ul,
  ol {
    margin: 4px 0 8px;
    padding-left: 24px;
    white-space: normal;
  }
  ul {
    list-style: disc;
  }
  li {
    white-space: pre-wrap;
  }
  h2 {
    margin: 16px 0 6px;
    font-size: 1.5em;
    font-weight: normal;
    line-height: 1.35;
  }
  pre {
    margin: 8px 0;
    padding: 12px;
    font: 13px/19px var(--font-editor);
    white-space: pre-wrap;
    border-radius: var(--radius-s);
    background: var(--text-preformat-bg);
  }
  blockquote {
    margin: 8px 0;
    padding: 4px 12px;
    border-left: 4px solid var(--surface-border);
  }
  details {
    margin: 8px 0;
  }
  summary {
    cursor: pointer;
    color: var(--fg-link);
  }
  hr {
    margin: 12px 0;
    border: 0;
    border-top: 1px solid var(--surface-border);
  }
  table {
    margin: 8px 0;
    border-collapse: collapse;
    white-space: normal;
  }
  :is(th, td) {
    padding: 4px 10px;
    border: 1px solid var(--surface-border);
    text-align: left;
    vertical-align: top;
    white-space: pre-wrap;
  }
</style>
