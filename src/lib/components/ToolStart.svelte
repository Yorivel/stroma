<script lang="ts">
  /**
   * The Tools view's title item (#65), as VS Code's Run and Debug start item (debugActionViewItems.ts
   * StartDebugActionViewItem, media/debugViewlet.css): a green ▷ that runs the chosen tool, joined to a dropdown naming
   * it (12 px, a 10 px chevron at 75%), both in a select box's colours and border. The dropdown opens the menu of tools
   * under it, as VS Code's action widget does; F1-style keys: Enter or Space opens it, the arrows too.
   */
  import { contextMenu } from '#lib/contextmenu.svelte.ts';
  import { hover } from '#lib/hover.ts';
  import type { MenuEntry } from '#lib/types.ts';

  let {
    label,
    runLabel,
    cannot,
    choices,
    onrun,
  }: {
    /** The chosen tool's name. */
    label: string;
    /** The ▷'s tooltip ("Launch Cyberpunk 2077", "Run WolvenKit"). */
    runLabel: string;
    /** Why the chosen tool can't run now, else null (the ▷ greys). */
    cannot: string | null;
    /** The dropdown's menu: each tool, ticked when chosen, then Add Tool.... */
    choices: () => MenuEntry[];
    onrun: () => void;
  } = $props();

  let dropdown = $state<HTMLButtonElement>();
  let open = $state(false);

  function show(keyboard: boolean) {
    if (!dropdown) return;
    const r = dropdown.getBoundingClientRect();
    open = true;
    contextMenu.show(choices(), r.left, r.bottom, keyboard);
  }
  $effect(() => {
    if (!contextMenu.open) open = false;
  });
</script>

<div class="start">
  <button
    class="run"
    aria-label={runLabel}
    disabled={!!cannot}
    {@attach hover({ text: cannot ?? runLabel })}
    onclick={onrun}
  >
    <span class="codicon codicon-debug-start"></span>
  </button>
  <button
    bind:this={dropdown}
    class="configuration"
    aria-haspopup="true"
    aria-expanded={open}
    aria-label="Tool to run: {label}"
    {@attach hover({ text: label })}
    onclick={(e) => show(e.detail === 0)}
    onkeydown={(e) => {
      if (e.key === 'ArrowDown' || e.key === 'ArrowUp') {
        e.preventDefault();
        show(true);
      }
    }}
  >
    <span class="label">{label}</span>
    <span class="codicon codicon-chevron-down"></span>
  </button>
</div>

<style>
  /* (debugViewlet.css .start-debug-action-item, and the border and colours the view item sets itself) */
  .start {
    display: flex;
    align-items: center;
    flex-shrink: 1;
    min-width: 0;
    line-height: 20px;
    border: 1px solid var(--select-border);
    border-radius: var(--radius-s);
    background: var(--select-bg);
    overflow: hidden;
  }
  .run {
    flex-shrink: 0;
    display: flex;
    align-items: center;
    width: 18px;
    height: 22px;
    margin-left: 1px;
    padding: 0 1px 0 2px;
    border-radius: var(--radius-s) 0 0 var(--radius-s);
    color: var(--debug-start);
  }
  .run:hover:not(:disabled) {
    background: var(--toolbar-hover);
  }
  .run:disabled {
    opacity: 0.5;
  }
  .run .codicon {
    line-height: inherit;
  }
  .configuration {
    display: flex;
    align-items: center;
    gap: 4px;
    flex: 1;
    min-width: 0;
    height: 22px;
    padding: 0 4px 0 6px;
    border-left: 1px solid var(--select-border);
    border-radius: 0 var(--radius-s) var(--radius-s) 0;
    color: var(--dropdown-fg);
    outline-offset: -1px;
  }
  .configuration:focus-visible {
    outline: 1px solid var(--focus);
  }
  .label {
    flex: 1;
    min-width: 0;
    overflow: hidden;
    white-space: nowrap;
    text-overflow: ellipsis;
    font-size: 12px;
    text-align: left;
  }
  .codicon-chevron-down {
    flex-shrink: 0;
    font-size: 10px;
    opacity: 0.75;
  }
</style>
