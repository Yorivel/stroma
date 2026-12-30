<script lang="ts">
  /*
   * A piece of a part of the window on the Theme Designer's page (ThemeDesigner.svelte), for the parts that aren't always on
   * the screen: a menu, a message, a badge. Made with the same colours as the real ones, so whoever changes one sees it.
   */
  let { part, statusBar }: { part: string; statusBar: { background: string; text: string } } = $props();
</script>

<!-- (a picture of the window: nothing in it can be used) -->
{#if part === 'activity-bar'}
  <div class="sample bar sample-activity-bar" aria-hidden="true">
    <span class="view open codicon codicon-layers"></span>
    <span class="view codicon codicon-search"><i>3</i></span>
    <span class="view codicon codicon-settings-gear"></span>
  </div>
{:else if part === 'side-bars'}
  <div class="sample side sample-side-bars" aria-hidden="true">
    <span class="title">Downloads</span>
    <span class="section"><b class="codicon codicon-chevron-down"></b>Finished</span>
    <span class="entry">A mod <em>1.2</em></span>
  </div>
{:else if part === 'menus'}
  <div class="sample menus sample-menus" aria-hidden="true">
    <div class="menu">
      <span>Enable</span>
      <span class="on">Rename...</span>
      <hr />
      <span>Delete</span>
    </div>
    <div class="beside">
      <span class="tip">A tooltip</span>
      <span class="message"><b class="codicon codicon-info"></b>A message or a question</span>
    </div>
  </div>
{:else if part === 'buttons'}
  <div class="sample controls" aria-hidden="true">
    <span class="monaco-button primary">Install</span>
    <span class="monaco-button secondary">Cancel</span>
    <span class="field">Text</span>
    <span class="field hint">Search</span>
    <span class="choice">Choice<b class="codicon codicon-chevron-down"></b></span>
    <span class="box codicon codicon-check"></span>
    <span class="switch codicon codicon-regex"></span>
    <span class="badge">12</span>
    <span class="key">Ctrl</span>
  </div>
{:else if part === 'selection'}
  <div class="sample rows" aria-hidden="true">
    <span class="picked">The picked row</span>
    <span class="hovered">The row under the pointer</span>
    <span class="other">The picked row of another list</span>
    <span class="focused">What the keyboard is on</span>
  </div>
{:else if part === 'status-bar'}
  <!-- (its own colours: in the real one a game's may show) -->
  <div
    class="sample status-sample sample-status-bar"
    style:--status-bg={statusBar.background}
    style:--status-fg={statusBar.text}
    aria-hidden="true"
  >
    <span><b class="codicon codicon-check"></b>Ready</span>
    <span>41 mods</span>
  </div>
{:else if part === 'signs'}
  <div class="sample signs" aria-hidden="true">
    <span class="link">A link</span>
    <span class="wins">Wins</span>
    <span class="loses">Loses</span>
    <span class="warns"><b class="codicon codicon-warning"></b>Warning</span>
    <span class="fails"><b class="codicon codicon-error"></b>Error</span>
    <span class="hints"><b class="codicon codicon-info"></b>Hint</span>
  </div>
{/if}

<style>
  .sample {
    display: flex;
    font-size: 12px;
    line-height: 16px;
    border-radius: var(--radius-s);
    user-select: none;
  }
  .sample .codicon {
    font-size: 14px;
  }
  .bar {
    width: max-content;
    gap: 4px;
    padding: 4px;
    background: var(--activity-bg);
  }
  .bar .view {
    position: relative;
    padding: 6px;
    color: var(--activity-fg);
    border-radius: var(--radius-s);
  }
  .bar .view:hover {
    background: var(--activity-hover-bg);
    color: var(--activity-focus-fg);
  }
  .bar .view.open {
    background: var(--activity-active-bg);
    color: var(--activity-active-fg);
  }
  .bar i {
    position: absolute;
    right: 0;
    bottom: 0;
    min-width: 14px;
    border-radius: 7px;
    background: var(--activity-badge-bg);
    color: var(--activity-badge-fg);
    font: 9px/14px var(--font, inherit);
    text-align: center;
  }
  .side {
    flex-direction: column;
    max-width: 240px;
    padding: 6px 0;
    background: var(--surface);
    border: 1px solid var(--surface-border);
  }
  .side > span {
    padding: 3px 12px;
  }
  .side .title {
    color: var(--fg-side-title);
  }
  .side .section {
    display: flex;
    align-items: center;
    gap: 4px;
    border-top: 1px solid var(--section-border);
    font-weight: 600;
  }
  .side .section b {
    color: var(--fg-icon);
  }
  .side em {
    font-style: normal;
    color: var(--fg-description);
  }
  .menus {
    flex-wrap: wrap;
    gap: 12px;
  }
  .menu {
    display: flex;
    flex-direction: column;
    width: 140px;
    padding: 4px;
    background: var(--menu-bg);
    border: 1px solid var(--menu-border);
    border-radius: var(--radius-m, 6px);
  }
  .menu span {
    padding: 3px 12px;
    border-radius: var(--radius-s);
  }
  .menu .on {
    background: var(--list-selected);
    color: var(--list-selected-fg);
  }
  .menu hr {
    width: 100%;
    margin: 4px 0;
    border: 0;
    border-top: 1px solid var(--menu-separator);
  }
  .beside {
    display: flex;
    flex-direction: column;
    align-items: flex-start;
    gap: 8px;
  }
  .tip,
  .message {
    padding: 4px 8px;
    background: var(--widget-bg);
    border: 1px solid var(--hover-border);
    border-radius: var(--radius-s);
  }
  .message {
    display: flex;
    align-items: center;
    gap: 6px;
    padding: 8px 12px;
    border-color: var(--widget-border);
  }
  .message b,
  .hints b {
    color: var(--info);
  }
  .controls,
  .signs {
    flex-wrap: wrap;
    align-items: center;
    gap: 8px 10px;
  }
  .field,
  .choice {
    min-width: 72px;
    padding: 3px 6px;
    background: var(--input-bg);
    border: 1px solid var(--input-border);
    border-radius: var(--radius-s);
  }
  .field.hint {
    color: var(--input-placeholder);
  }
  .choice {
    display: flex;
    justify-content: space-between;
    background: var(--dropdown-bg);
    border-color: var(--dropdown-border);
    color: var(--dropdown-fg);
  }
  .box {
    padding: 1px;
    background: var(--checkbox-bg);
    border: 1px solid var(--checkbox-border);
    border-radius: 3px;
    color: var(--checkbox-fg);
  }
  .switch {
    padding: 2px;
    background: var(--toggle-on-bg);
    border: 1px solid var(--toggle-on-border);
    border-radius: 3px;
    color: var(--toggle-on-fg);
  }
  .badge {
    padding: 1px 6px;
    border-radius: 9px;
    background: var(--badge-bg);
    color: var(--badge-fg);
    font-size: 11px;
  }
  .key {
    padding: 0 5px;
    background: var(--keybinding-bg);
    border: 1px solid var(--keybinding-border);
    border-bottom-color: var(--keybinding-bottom-border);
    border-radius: 3px;
    color: var(--keybinding-fg);
    font-size: 11px;
  }
  .rows {
    flex-direction: column;
    max-width: 300px;
  }
  .rows span {
    padding: 3px 12px;
  }
  .picked {
    background: var(--list-selected);
    color: var(--list-selected-fg);
  }
  .hovered {
    background: var(--list-hover);
  }
  .other {
    background: var(--list-selected-inactive);
  }
  .focused {
    outline: 1px solid var(--focus);
    outline-offset: -1px;
  }
  .status-sample {
    justify-content: space-between;
    max-width: 300px;
    padding: 3px 10px;
    background: var(--status-bg);
    color: var(--status-fg);
  }
  .status-sample b,
  .signs b {
    margin-right: 4px;
    vertical-align: -2px;
  }
  .link {
    color: var(--fg-link);
  }
  .wins {
    color: var(--git-added);
  }
  .loses,
  .fails {
    color: var(--error);
  }
  .warns {
    color: var(--warning);
  }
</style>
