<script lang="ts">
  /*
   * VS Code's split button (base/browser/ui/button/button.ts ButtonWithDropdown, button.css; the Source Control view's
   * Commit): the action, a line 4 px short of each edge, and an arrow opening the menu of the other actions.
   */
  import { hover } from '#lib/hover.ts';
  import { menuButton } from '#lib/menubutton.ts';

  let {
    label,
    icon,
    tip = label,
    moreLabel = 'More Actions...',
    disabled = false,
    wide = false,
    tabindex,
    onclick,
    onmore,
  }: {
    label: string;
    icon?: string;
    /** The action's hover (what it does, or why it can't). */
    tip?: string;
    moreLabel?: string;
    /** The action can't run now; its arrow still opens. */
    disabled?: boolean;
    /** It fills its row, its label centred (the Profiles editor's New Profile button, the Storage page's Add Game). */
    wide?: boolean;
    /** Of both its buttons (in a list's row: Tab goes into the active one's only). */
    tabindex?: number;
    onclick: () => void;
    onmore: (button: HTMLElement, keyboard: boolean) => void;
  } = $props();
</script>

<div class={['monaco-button-dropdown', { wide }]}>
  <!-- (the hover on a box around it: a disabled button has none of its own) -->
  <span class="box" {@attach hover({ text: tip })}>
    <button class="monaco-button primary action" {tabindex} {disabled} {onclick}>
      {#if icon}<span class="codicon codicon-{icon}"></span>{/if}{label}
    </button>
  </span>
  <div class="monaco-button-dropdown-separator"><div></div></div>
  <button
    class="monaco-button primary monaco-dropdown-button"
    {tabindex}
    aria-label={moreLabel}
    aria-haspopup="menu"
    {@attach hover({ text: moreLabel })}
    {@attach menuButton(onmore)}
  >
    <span class="codicon codicon-chevron-down"></span>
  </button>
</div>

<style>
  .monaco-button-dropdown {
    display: flex;
    flex-shrink: 0;
  }
  .wide {
    flex-grow: 1;
  }
  .wide .box,
  .wide .action {
    flex: 1;
    justify-content: center;
  }
  /* (a disabled action is see-through: over a picture, the editor's colour under it) */
  .box {
    display: flex;
    border-radius: var(--radius-s) 0 0 var(--radius-s);
    background: var(--editor-bg);
  }
  .action {
    display: flex;
    align-items: center;
    gap: 4px;
    border-radius: var(--radius-s) 0 0 var(--radius-s);
  }
  .monaco-dropdown-button {
    display: flex;
    align-items: center;
    padding: 0 4px;
    border-radius: 0 var(--radius-s) var(--radius-s) 0;
  }
  /* (button.css: the line between the two halves, 4 px short of each edge, on the button's colour) */
  .monaco-button-dropdown-separator {
    padding: 4px 0;
    background: var(--button-bg);
    cursor: default;
  }
  .monaco-button-dropdown-separator > div {
    height: 100%;
    width: 1px;
    background: var(--button-separator);
  }
  .codicon {
    font-size: 16px;
  }
</style>
