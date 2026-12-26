<script lang="ts">
  /*
   * A page of the guide in the editor, as VS Code's Markdown preview: a link to another page turns to it in the same tab, Go
   * Back and Go Forward turn through the pages read, Ctrl+F finds in it. Each page keeps its scroll place; a link opens its
   * page at the top, or at the section it names.
   */
  import { tick } from 'svelte';
  import Breadcrumbs from './Breadcrumbs.svelte';
  import Markdown from './Markdown.svelte';
  import PageFind from './PageFind.svelte';
  import { takesFocus } from '#lib/focus.ts';
  import { anchorOf, guideCrumbs, guidePage, guidePicture, linkedPlace } from '#lib/guide.ts';
  import { keepsScroll } from '#lib/place.ts';
  import { scrollbar } from '#lib/scrollbar.ts';

  let {
    file,
    to = $bindable(null),
    onopen,
    onlink,
  }: {
    /** The page's path in the guide. */
    file: string;
    /** The section to go to once the page is there ('' its top); null: where it was left. */
    to?: string | null;
    /** Turns to a place in the guide. */
    onopen: (place: string) => void;
    /** Opens a link in the browser. */
    onlink: (url: string) => void;
  } = $props();

  let page = $state<HTMLElement>();

  $effect(() => {
    const anchor = to;
    if (anchor === null) return;
    void [file, page];
    void tick().then(() => {
      if (!page) return;
      const heading = [...page.querySelectorAll('[data-anchor]')].find((h) => h.getAttribute('data-anchor') === anchor);
      if (anchor && heading) heading.scrollIntoView({ block: 'start' });
      else page.scrollTop = 0;
      to = null;
      page.focus({ preventScroll: true });
    });
  });
</script>

<Breadcrumbs items={guideCrumbs(file, onopen)} />
{#key file}
  <PageFind>
    <!-- (focusable, so PageDown and Space scroll it) -->
    <div
      class="guide"
      tabindex="-1"
      bind:this={page}
      {@attach scrollbar()}
      {@attach keepsScroll(`guide|${file}`)}
      {@attach takesFocus()}
    >
      <Markdown
        source={guidePage(file) ?? ''}
        {onlink}
        onpage={(href) => onopen(linkedPlace(file, href))}
        {anchorOf}
        pictureOf={(src) => guidePicture(file, src)}
      />
    </div>
  </PageFind>
{/key}

<style>
  .guide {
    flex: 1;
    min-height: 0;
    overflow: auto;
    outline: none;
    background: var(--editor-bg);
    color: var(--editor-fg);
    font-size: 13px;
    user-select: text;
  }
</style>
