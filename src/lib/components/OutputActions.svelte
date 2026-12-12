<script lang="ts">
  /*
   * The Output view's actions in the panel's strip (contrib/output/browser/output.contribution.ts, outputView.ts, the
   * view filter: browser/parts/views/viewFilter.ts, views.css; measured live, 1.150): the filter box (200 px, 150 to
   * 400 when focused, 24 px, 12 px text, "More Filters..." inside it: the levels shown), the channel picker
   * (Stroma's own log is its only channel), Clear Output, Turn Auto Scrolling Off / On and the "..." menu. VS Code's
   * "..." holds Open Output in Editor and the like; Stroma's opens the log file and its folder, which is what those
   * are for here. Left out: Set Log Level (the core logs at one level) and the filter's categories (one source).
   */
  import Menu from './Menu.svelte';
  import Select from './Select.svelte';
  import { hover } from '$lib/hover';
  import { toolbar } from '$lib/keys';
  import { LOG_LEVELS, type LogLevel, type OutputState } from '$lib/output.svelte';
  import { invoke } from '@tauri-apps/api/core';
  import type { MenuEntry } from '$lib/types';

  let { output, filterBox = $bindable() }: { output: OutputState; filterBox?: HTMLInputElement } = $props();

  const LEVEL_LABELS: Record<LogLevel, string> = {
    trace: 'Trace',
    debug: 'Debug',
    info: 'Info',
    warning: 'Warning',
    error: 'Error',
  };

  /** A level is hidden: the funnel shows as checked (views.css, inputOption.active*). */
  const filtered = $derived(LOG_LEVELS.some((l) => !output.levels[l]));

  let menu = $state<{ entries: MenuEntry[]; x: number; y: number; alignRight: boolean; keyboard: boolean } | null>(
    null,
  );

  /** Opens a menu under its button: the filter's from the button's left edge, "..."'s from its right (measured). */
  function openMenu(e: MouseEvent, entries: MenuEntry[], alignRight: boolean) {
    if (menu) {
      menu = null;
      return;
    }
    const r = (e.currentTarget as HTMLElement).getBoundingClientRect();
    menu = { entries, x: alignRight ? r.right : r.left, y: r.bottom, alignRight, keyboard: e.detail === 0 };
  }

  const levelEntries = (): MenuEntry[] =>
    LOG_LEVELS.map((level) => ({
      label: LEVEL_LABELS[level],
      checked: output.levels[level],
      run: () => (output.levels = { ...output.levels, [level]: !output.levels[level] }),
    }));

  const moreEntries = (): MenuEntry[] => [
    { label: 'Open Log File', run: () => invoke('open_log_file') },
    { label: 'Open Logs Folder', run: () => invoke('open_logs_folder') },
  ];
</script>

<div class="viewpane-filter-container">
  <div class="viewpane-filter monaco-inputbox">
    <input
      placeholder="Filter (e.g. text, !excludeText, text1,text2)"
      aria-label="Filter (e.g. text, !excludeText, text1,text2)"
      spellcheck="false"
      bind:value={output.filter}
      bind:this={filterBox}
    />
    <div class="viewpane-filter-controls" use:toolbar>
      <button
        class="icon-button small codicon codicon-filter"
        class:checked={filtered}
        class:active={menu?.entries.length === LOG_LEVELS.length}
        aria-label="More Filters..."
        use:hover={{ text: 'More Filters...' }}
        onpointerdown={(e) => e.preventDefault()}
        onclick={(e) => openMenu(e, levelEntries(), false)}
      ></button>
    </div>
  </div>
</div>
<span class="contents" use:toolbar={{ label: 'Output actions' }}>
  <div class="channel">
    <Select
      compact
      width={170}
      label="Output Channels"
      options={[{ value: 'stroma', label: 'Stroma' }]}
      value="stroma"
      onchange={() => {}}
    />
  </div>
  <button
    class="icon-button"
    aria-label="Clear Output"
    use:hover={{ text: 'Clear Output' }}
    onclick={() => (output.clearedAt = output.lines.at(-1)?.time ?? output.clearedAt)}
  >
    <span class="codicon codicon-clear-all"></span>
  </button>
  <button
    class="icon-button"
    aria-label={output.autoScroll ? 'Turn Auto Scrolling Off' : 'Turn Auto Scrolling On'}
    aria-pressed={!output.autoScroll}
    use:hover={{ text: output.autoScroll ? 'Turn Auto Scrolling Off' : 'Turn Auto Scrolling On' }}
    onclick={() => (output.autoScroll = !output.autoScroll)}
  >
    <span class="codicon codicon-{output.autoScroll ? 'lock' : 'unlock'}"></span>
  </button>
  <button
    class="icon-button"
    class:active={!!menu && menu.entries.length !== LOG_LEVELS.length}
    aria-label="Views and More Actions..."
    aria-haspopup="menu"
    use:hover={{ text: 'Views and More Actions...' }}
    onclick={(e) => openMenu(e, moreEntries(), true)}
  >
    <span class="codicon codicon-ellipsis"></span><!-- (VS Code's toolbar-more: the same glyph) -->
  </button>
</span>

{#if menu}
  <Menu
    entries={menu.entries}
    x={menu.x}
    y={menu.y}
    alignRight={menu.alignRight}
    selectFirst={menu.keyboard}
    onclose={() => (menu = null)}
  />
{/if}

<style>
  /* The filter (views.css:302-382): 200 px wide (150 at least, 400 while focused), the strip's 4 px before the next
     action (views.css's 10 px margin doesn't apply in Modern UI: measured);
     the box 24 px with 12 px text, the input 4 px 25 px 4 px 6 px (room for the funnel), the funnel (20 px) flush
     with its right end. */
  .viewpane-filter-container {
    display: flex;
    width: 200px; /* (a width, not a basis: the strip is as wide as its actions' widths) */
    min-width: 150px;
    margin-top: 2px; /* (VS Code's filter and channel picker sit 1 px under the buttons' centre line: measured) */
  }
  .channel {
    display: flex;
    margin-top: 2px;
  }
  .viewpane-filter-container:focus-within {
    width: 400px;
  }
  .viewpane-filter {
    position: relative;
    flex: 1;
    height: 24px;
    font-size: 12px;
    align-items: center;
  }
  .viewpane-filter input {
    height: 100%;
    padding: 4px 25px 4px 6px;
    font: inherit;
  }
  .viewpane-filter-controls {
    position: absolute;
    top: 0;
    bottom: 0;
    right: 0;
    display: flex;
    align-items: center;
  }
  .viewpane-filter-controls .icon-button {
    color: var(--fg-icon);
  }
  .icon-button.active {
    background: var(--toolbar-active);
  }
  .viewpane-filter-controls .icon-button.checked {
    color: var(--toggle-on-fg);
    background: var(--toggle-on-bg);
    box-shadow: inset 0 0 0 1px var(--toggle-on-border);
  }
</style>
