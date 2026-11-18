<script lang="ts">
  /*
   * A shortcut as VS Code's key caps (base/browser/ui/keybindingLabel: keybindingLabel.css; the keybindingLabel.*
   * colours): "Ctrl+Shift+P" becomes three caps joined by "+". Used by the command palette and the empty editor's
   * shortcuts; where they sit and how a row's hover changes them is up to the place that shows them.
   */
  let { keys }: { keys: string } = $props();
</script>

<span class="monaco-keybinding">
  {#each keys.split('+') as key, k}{#if k}<span class="monaco-keybinding-key-separator">+</span>{/if}<span
      class="monaco-keybinding-key">{key}</span
    >{/each}
</span>

<style>
  .monaco-keybinding {
    display: flex;
    align-items: center;
    line-height: 10px;
  }
  .monaco-keybinding-key {
    display: inline-flex;
    align-items: center;
    justify-content: center;
    box-sizing: content-box; /* (as VS Code's: the 12 px minimum is the key's text, without padding) */
    min-width: 12px;
    margin: 0 2px;
    padding: 3px 5px;
    font-size: 11px;
    border: 1px solid var(--keybinding-border);
    border-bottom-color: var(--keybinding-bottom-border);
    border-radius: 3px;
    background: var(--keybinding-bg);
    box-shadow: inset 0 -1px 0 var(--widget-shadow);
    color: var(--keybinding-fg);
  }
  .monaco-keybinding-key:first-child {
    margin-left: 0;
  }
  .monaco-keybinding-key:last-child {
    margin-right: 0;
  }
</style>
