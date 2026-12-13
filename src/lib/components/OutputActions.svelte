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
  import OutputFilter from './OutputFilter.svelte';
  import Select from './Select.svelte';
  import { hover } from '$lib/hover';
  import { toolbar } from '$lib/keys';
  import type { OutputState } from '$lib/output.svelte';
  import { invoke } from '@tauri-apps/api/core';
  import type { MenuEntry } from '$lib/types';

  let {
    output,
    filterBox = $bindable(),
    filterInHeader = true,
  }: {
    output: OutputState;
    filterBox?: HTMLInputElement;
    /** The filter is in the title (else the view shows it: OutputFilter.svelte). */
    filterInHeader?: boolean;
  } = $props();

  /** The "..." menu, from the button's right edge (measured). */
  let menu = $state<{ entries: MenuEntry[]; x: number; y: number; keyboard: boolean } | null>(null);
  function openMenu(e: MouseEvent, entries: MenuEntry[]) {
    if (menu) {
      menu = null;
      return;
    }
    const r = (e.currentTarget as HTMLElement).getBoundingClientRect();
    menu = { entries, x: r.right, y: r.bottom, keyboard: e.detail === 0 };
  }

  const moreEntries = (): MenuEntry[] => [
    { label: 'Open Log File', run: () => invoke('open_log_file') },
    { label: 'Open Logs Folder', run: () => invoke('open_logs_folder') },
  ];
</script>

{#if filterInHeader}<OutputFilter {output} bind:filterBox />{/if}
<span class="contents" use:toolbar={{ label: 'Output actions' }}>
  <div class="channel shrinks">
    <Select
      compact
      width="fill"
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
    class:active={!!menu}
    aria-label="Views and More Actions..."
    aria-haspopup="menu"
    use:hover={{ text: 'Views and More Actions...' }}
    onclick={(e) => openMenu(e, moreEntries())}
  >
    <span class="codicon codicon-ellipsis"></span><!-- (VS Code's toolbar-more: the same glyph) -->
  </button>
</span>

{#if menu}
  <Menu
    entries={menu.entries}
    x={menu.x}
    y={menu.y}
    alignRight
    selectFirst={menu.keyboard}
    onclose={() => (menu = null)}
  />
{/if}

<style>
  /* 170 px (measured live), down to its chevron when the title is short of room (EditorTabs' `.shrinks`); its
     content doesn't count toward the title's size, so the tabs keep theirs. */
  .channel {
    display: flex;
    flex-basis: 170px;
    contain: inline-size;
    overflow: hidden;
    margin-top: 2px;
  }
</style>
