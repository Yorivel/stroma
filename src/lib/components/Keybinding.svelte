<script lang="ts">
  /*
   * A shortcut as VS Code's key caps (base/browser/ui/keybindingLabel: keybindingLabel.css; the keybindingLabel.*
   * colours): "Ctrl+Shift+P" becomes three caps joined by "+", a chord's two presses ("Ctrl+K Ctrl+S") 6 px apart.
   * Used by the command palette, the empty editor's shortcuts and the Keyboard Shortcuts page (`highlight`: a search
   * matched it, keybindingsEditor.css); where they sit and how a row's hover changes them is up to the place.
   */
  let { keys, highlight = false }: { keys: string; highlight?: boolean } = $props();
</script>

<span class="monaco-keybinding">
  {#each keys.split(' ') as press, p}{#if p}<span class="monaco-keybinding-key-chord-separator"
      ></span>{/if}{#each press.split('+') as key, k}{#if k}<span class="monaco-keybinding-key-separator">
          +
        </span>{/if}<span class={['monaco-keybinding-key', { highlight }]}>{key}</span>{/each}{/each}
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
  .monaco-keybinding-key-chord-separator {
    width: 6px;
  }
  .monaco-keybinding-key.highlight {
    font-weight: bold;
    color: var(--list-highlight);
  }
  .monaco-keybinding-key:first-child {
    margin-left: 0;
  }
  .monaco-keybinding-key:last-child {
    margin-right: 0;
  }
</style>
