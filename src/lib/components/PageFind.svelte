<script lang="ts">
  /*
   * Find in a page (Ctrl+F; VS Code's extension page and release notes have theirs: extensionEditor.ts showFind): the
   * find box over the page's top right corner, the matches painted, the current one scrolled into view. The search
   * follows the page as it changes (its text still coming, another of its tabs).
   */
  import { tick, untrack, type Snippet } from 'svelte';
  import { matcher, type FindOptions } from '#lib/find.ts';
  import { finds } from '#lib/finds.ts';
  import { findIn, paint } from '#lib/pagefind.ts';
  import FindWidget from './FindWidget.svelte';

  let { children }: { children: Snippet } = $props();

  let box = $state<HTMLElement>();
  let content = $state<HTMLElement>();
  let finder = $state<FindWidget>();
  let width = $state(0);
  let open = $state(false);
  let query = $state('');
  let options = $state<FindOptions>({ matchCase: false, wholeWord: false, regex: false });
  let matches = $state.raw<Range[]>([]);
  let current = $state(-1);
  /** What had the keyboard before the box. */
  let before: Element | null = null;

  const search = $derived(open ? matcher(query, options) : { kind: 'empty' as const });

  $effect(() => {
    const page = content;
    if (!page || search.kind !== 'ok') {
      matches = [];
      current = -1;
      return;
    }
    const { regex } = search;
    const read = () => (matches = findIn(page, regex));
    read();
    untrack(() => go(0));
    const watch = new MutationObserver(() => {
      read();
      current = Math.min(Math.max(current, 0), matches.length - 1);
    });
    watch.observe(page, { childList: true, characterData: true, subtree: true });
    return () => watch.disconnect();
  });
  $effect(() => paint(matches, matches[current]));

  /** The match last gone to: the box may be closed since. */
  let lastMatch = -1;
  function go(index: number) {
    current = matches.length ? (index + matches.length) % matches.length : -1;
    if (current >= 0) lastMatch = current;
    matches[current]?.startContainer.parentElement?.scrollIntoView({ block: 'nearest' });
  }

  async function show() {
    if (!open) before = document.activeElement;
    open = true;
    await tick();
    finder?.focus();
  }
  /** F3 with the keyboard in the page: the box opens (its text as it was) and the keyboard stays (findController.ts). */
  async function next(by: -1 | 1) {
    if (!query) return show();
    const from = lastMatch;
    if (!open) {
      open = true;
      await tick();
    }
    go(from + by);
  }
  function close() {
    open = false;
    if (before instanceof HTMLElement && before.isConnected && box?.contains(before)) before.focus();
    else content?.querySelector<HTMLElement>('[tabindex]')?.focus({ preventScroll: true });
  }
</script>

<div class="page-find" bind:this={box} bind:clientWidth={width} {@attach finds({ open: show, next })}>
  <FindWidget
    bind:this={finder}
    {open}
    bind:query
    bind:options
    total={matches.length}
    {current}
    invalid={search.kind === 'invalid'}
    areaWidth={width}
    onnext={() => go(current + 1)}
    onprevious={() => go(current - 1)}
    onclose={close}
  />
  <div class="content" bind:this={content}>{@render children()}</div>
</div>

<style>
  .page-find {
    position: relative;
    flex: 1;
    height: 100%;
    min-width: 0;
    min-height: 0;
    overflow: hidden;
  }
  .content {
    height: 100%;
    display: flex;
    flex-direction: column;
  }
</style>
