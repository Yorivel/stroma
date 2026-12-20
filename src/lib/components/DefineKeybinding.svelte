<script lang="ts">
  /*
   * VS Code's "press desired key combination" box (contrib/preferences/browser/keybindingWidgets.ts
   * DefineKeybindingWidget, keybindings.css; measured live, 1.150): 400 px inside 10 px padding, the editor widget's
   * background, its border and 8 px corners, the large shadow; centred on the page as VS Code places it (its 110 px
   * starting height). The message, then a box showing the key as Keybindings.toml writes it ("ctrl+b"), the key caps
   * under it (a chord's: "Ctrl+K chord to Ctrl+S"), and how many other commands have the key ("2 existing commands have this keybinding": a click shows
   * them). A press is the key; a second press makes it a chord, a third starts again. Enter takes it, Escape or the
   * focus leaving puts it away unchanged.
   */
  import Keybinding from './Keybinding.svelte';
  import { keyLabel, pressOf } from '#lib/keybindings.ts';
  import { onMount } from 'svelte';

  let {
    existing,
    onaccept,
    oncancel,
    onshowsame,
  }: {
    /** How many other shortcuts have this key. */
    existing: (key: string) => number;
    onaccept: (key: string) => void;
    oncancel: () => void;
    /** The "existing commands" link: show the shortcuts with this key. */
    onshowsame: (key: string) => void;
  } = $props();

  let input = $state<HTMLInputElement>();
  /** The presses so far (one, or a chord's two). */
  let presses = $state<string[]>([]);
  const key = $derived(presses.join(' '));
  const others = $derived(key ? existing(key) : 0);
  let done = false;

  onMount(() => input?.focus());

  function keydown(e: KeyboardEvent) {
    e.preventDefault();
    e.stopPropagation(); // (the window's shortcuts and the modal's Escape don't get these)
    const plain = !e.ctrlKey && !e.shiftKey && !e.altKey && !e.metaKey;
    if (e.key === 'Escape' && plain) return finish(false);
    if (e.key === 'Enter' && plain && key) return finish(true);
    const press = pressOf(e);
    if (press) presses = presses.length === 1 ? [presses[0], press] : [press];
  }

  function finish(accept: boolean) {
    if (done) return;
    done = true;
    if (accept) onaccept(key);
    else oncancel();
  }
</script>

<div class="defineKeybindingWidget" role="dialog" aria-label="Press desired key combination and then press ENTER.">
  <div class="message">Press desired key combination and then press ENTER.</div>
  <div class="monaco-inputbox">
    <input
      bind:this={input}
      value={key}
      readonly
      aria-label="Press desired key combination and then press ENTER."
      onkeydown={keydown}
      onblur={() => finish(false)}
    />
  </div>
  <!-- (a chord as VS Code shows it: its presses' caps with "chord to" between) -->
  <div class="output">
    {#each presses as press, p (p)}{#if p}chord to{/if}<Keybinding keys={keyLabel(press)} />{/each}
  </div>
  <div class="existing">
    {#if others}
      <!-- (a press would take the focus and close the box: VS Code's link acts on mousedown too) -->
      <button
        class="existingText"
        onpointerdown={(e) => {
          e.preventDefault();
          done = true;
          onshowsame(key);
        }}
      >
        {others === 1 ? '1 existing command has' : `${others} existing commands have`} this keybinding
      </button>
    {/if}
  </div>
</div>

<style>
  .defineKeybindingWidget {
    position: absolute;
    z-index: 10;
    width: 400px;
    min-height: 110px; /* (VS Code's fixed 110 px; it grows here rather than letting the link spill out) */
    padding: 10px;
    box-sizing: content-box;
    background: var(--widget-bg);
    border: 1px solid var(--widget-resize); /* (editorWidget.border) */
    border-radius: var(--radius-l);
    box-shadow: var(--shadow-lg);
    text-align: center;
  }
  .monaco-inputbox,
  .output,
  .existing {
    margin-top: 10px;
  }
  /* (keybindings.css: a 30 px box, the key centred at 14 px) */
  .monaco-inputbox {
    height: 30px;
  }
  .monaco-inputbox input {
    padding: 4px 6px 4px 10px;
    font-size: 14px;
    text-align: center;
    caret-color: transparent;
  }
  .output {
    display: flex;
    justify-content: center;
    align-items: center;
  }
  .output :global(.monaco-keybinding) {
    margin: 0 4px;
  }
  .existingText {
    color: inherit;
    text-decoration: underline;
    cursor: pointer;
  }
</style>
