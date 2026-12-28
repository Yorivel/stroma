<script lang="ts">
  /*
   * The LOOT's Messages tab (loot.ts): what LOOT's list says of the plugins that are on, those that need a look first, in the
   * release notes' look (ReleaseNotes.svelte). Its links lead to the plugins, their mods and the pages it names.
   */
  import { tick } from 'svelte';
  import Markdown from './Markdown.svelte';
  import PageFind from './PageFind.svelte';
  import { takesFocus } from '#lib/focus.ts';
  import { linkOf, lootBlocks, type LootAdvice, type LootLink } from '#lib/loot.ts';
  import { scrollbar } from '#lib/scrollbar.ts';

  let {
    advice,
    profile,
    ownerOf,
    checking,
    to = $bindable(null),
    onopen,
    onlink,
  }: {
    advice: LootAdvice;
    profile: string;
    /** The mod a plugin is of, when it can be shown. */
    ownerOf: (plugin: string) => string | null;
    /** A newer list is being asked for. */
    checking: boolean;
    /** The plugin to go to; null: where it was left. */
    to?: string | null;
    onopen: (link: LootLink) => void;
    /** Opens a link in the browser. */
    onlink: (url: string) => void;
  } = $props();

  const blocks = $derived(lootBlocks(advice, profile, ownerOf, checking));
  let page = $state<HTMLElement>();

  $effect(() => {
    const plugin = to;
    if (plugin === null || !page) return;
    void tick().then(() => {
      // (a heading is the plugin and its mod: "a.esp of A Mod")
      const heading = [...(page?.querySelectorAll('h3') ?? [])].find(
        (h) => h.querySelector('a')?.textContent?.trim() === plugin,
      );
      heading?.scrollIntoView({ block: 'start' });
      to = null;
      page?.focus({ preventScroll: true });
    });
  });
</script>

<!-- (focusable, so PageDown and Space scroll it) -->
<PageFind>
  <div
    class="loot-messages"
    tabindex="-1"
    bind:this={page}
    aria-busy={checking}
    {@attach scrollbar()}
    {@attach takesFocus()}
  >
    <Markdown {blocks} {onlink} onpage={(href) => onopen(linkOf(href))}>
      {#snippet before()}<h1>LOOT's Messages</h1>{/snippet}
    </Markdown>
  </div>
</PageFind>

<style>
  .loot-messages {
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
