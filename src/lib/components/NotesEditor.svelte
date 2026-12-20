<script lang="ts">
  /*
   * The user's notes on a mod: plain text, its web addresses underlined and followed with Ctrl+click, as in VS Code's
   * editor (editor/contrib/links). The text box lies over the same text drawn again with only its links' underlines
   * showing, so both wrap alike. Saved a moment after the last key and on leaving the box; the
   * text shown stays the user's own while it is open.
   */
  import { onDestroy, onMount, untrack } from 'svelte';
  import { LINKS, pieces, ranges } from '#lib/find.ts';
  import { scrollbar } from '#lib/scrollbar.ts';

  let {
    notes,
    onsave,
    onlink,
  }: {
    notes: string;
    onsave: (notes: string) => void;
    onlink: (url: string) => void;
  } = $props();

  const SAVE_DELAY_MS = 500;
  let text = $state(untrack(() => notes));
  let saved = untrack(() => notes);
  let timer = 0;
  let box = $state<HTMLTextAreaElement>();
  let overLink = $state(false);

  function save() {
    clearTimeout(timer);
    if (text === saved) return;
    saved = text;
    onsave(text);
  }
  onMount(() => box?.focus()); // (the Notes tab is one box: opening it is to type in it)
  onDestroy(save);

  /** The web address drawn under the pointer (beneath the text box). */
  const linkAt = (e: MouseEvent): string | null =>
    document.elementsFromPoint(e.clientX, e.clientY).find((el) => el.classList.contains('note-link'))?.textContent ??
    null;
</script>

<div class="box">
  <div class="scroll" {@attach scrollbar()}>
    <div class="sheet">
      <div class="drawn" aria-hidden="true">
        {#each pieces(text, ranges(text, LINKS)) as piece}{#if piece.match}<span class="note-link">
              {piece.text}
            </span>{:else}{piece.text}{/if}{/each}{'\n'}
      </div>
      <textarea
        class={{ 'over-link': overLink }}
        aria-label="Notes"
        placeholder="Write down what you want to remember about this mod."
        spellcheck="false"
        bind:this={box}
        bind:value={text}
        oninput={() => {
          clearTimeout(timer);
          timer = window.setTimeout(save, SAVE_DELAY_MS);
        }}
        onblur={save}
        onpointermove={(e) => (overLink = e.ctrlKey && !!linkAt(e))}
        onclick={(e) => {
          const url = e.ctrlKey ? linkAt(e) : null;
          if (url) onlink(url);
        }}></textarea>
    </div>
  </div>
</div>

<style>
  .box {
    flex: 1;
    min-height: 0;
    display: flex;
    background: var(--input-bg);
    border-radius: var(--radius-s);
    box-shadow: inset 0 0 0 1px var(--input-border);
  }
  .box:focus-within {
    outline: 1px solid var(--focus);
    outline-offset: -1px;
  }
  .scroll {
    flex: 1;
    overflow: hidden auto;
  }
  /* (as tall as its text, at least the box: the text box over it never scrolls by itself) */
  .sheet {
    position: relative;
    min-height: 100%;
  }
  .drawn,
  textarea {
    box-sizing: border-box;
    padding: 8px;
    font: inherit;
    line-height: 18px;
    white-space: pre-wrap;
    overflow-wrap: anywhere;
  }
  textarea {
    position: absolute;
    inset: 0;
    width: 100%;
    height: 100%;
    resize: none;
    border: 0;
    outline: none;
    overflow: hidden;
    background: none;
    color: var(--fg);
    user-select: text;
  }
  textarea::placeholder {
    color: var(--input-placeholder);
  }
  textarea::selection {
    background: var(--input-selection);
  }
  textarea.over-link {
    cursor: pointer;
  }
  .drawn {
    color: transparent;
  }
  .note-link {
    text-decoration: underline var(--fg);
    text-underline-position: under;
  }
</style>
