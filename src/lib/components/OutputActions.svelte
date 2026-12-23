<script lang="ts">
  /*
   * The Output view's actions in the panel's strip (contrib/output/browser/output.contribution.ts, outputView.ts, the
   * view filter: browser/parts/views/viewFilter.ts, views.css; measured live, 1.150): the filter box (200 px, 150 to
   * 400 when focused, 24 px, 12 px text, "More Filters..." inside it: the levels shown), the channel picker
   * (Stroma's own log, and each game's of its last run), Clear Output, Turn Auto Scrolling Off / On, Set Log Level... (the gear:
   * the levels, the current one ticked, and Set As Default, the `log-level` setting) and the "..." menu. VS Code's
   * "..." holds Open Output in Editor and the like; Stroma's opens the log file and its folder, which is what those
   * are for here. As in VS Code, a channel whose level can't be set has no gear: a game's. Left out: the filter's categories (one source).
   */
  import { menuButton } from '#lib/menubutton.ts';
  import Menu from './Menu.svelte';
  import OutputFilter from './OutputFilter.svelte';
  import Select from './Select.svelte';
  import { hover } from '#lib/hover.ts';
  import { toolbar } from '#lib/keys.ts';
  import { STROMA, type OutputState } from '#lib/output.svelte.ts';
  import { invoke } from '@tauri-apps/api/core';
  import type { MenuEntry, SettingValues } from '#lib/types.ts';

  type Level = SettingValues['log-level'];

  let {
    output,
    games,
    filterBox = $bindable(),
    filterInHeader = true,
    defaultLevel,
    onsetdefault,
  }: {
    output: OutputState;
    /** The games with a log, for the channel picker. */
    games: { id: string; name: string }[];
    filterBox?: HTMLInputElement;
    /** The filter is in the title (else the view shows it: OutputFilter.svelte). */
    filterInHeader?: boolean;
    /** The level Stroma starts with (the `log-level` setting). */
    defaultLevel: Level;
    /** Set As Default: makes the level logged now the one Stroma starts with. */
    onsetdefault: (level: Level) => void;
  } = $props();

  /** The gear's or the "..." menu, from the button's right edge (measured). */
  let menu = $state<{ of: 'gear' | 'more'; entries: MenuEntry[]; x: number; y: number; keyboard: boolean } | null>(
    null,
  );
  function openMenu(button: HTMLElement, keyboard: boolean, of: 'gear' | 'more', entries: MenuEntry[]) {
    if (menu) {
      menu = null;
      return;
    }
    const r = button.getBoundingClientRect();
    menu = { of, entries, x: r.right, y: r.bottom, keyboard };
  }

  /** VS Code's levels and their names in the gear's menu (logLevelActions, setLogLevel). */
  const LEVELS: [Level, string][] = [
    ['trace', 'Trace'],
    ['debug', 'Debug'],
    ['info', 'Info'],
    ['warning', 'Warning'],
    ['error', 'Error'],
    ['off', 'Off'],
  ];
  /** The level logged now (only this menu changes it while Stroma runs), read once from the core. */
  let level = $state<Level>('info');
  invoke<Level>('log_level').then((now) => (level = now));
  const levelEntries = (): MenuEntry[] => [
    ...LEVELS.map(([value, label]) => ({
      label,
      checked: value === level,
      run: () => invoke('set_log_level', { level: value }).then(() => (level = value)),
    })),
    'separator',
    { label: 'Set As Default', disabled: level === defaultLevel, run: () => onsetdefault(level) },
  ];

  /** The game whose log is shown (null: Stroma's). */
  const game = $derived(output.channel === STROMA ? null : output.channel);
  const moreEntries = (): MenuEntry[] => [
    { label: 'Open Log File', run: () => invoke('open_log_file', { game }) },
    { label: 'Open Logs Folder', run: () => invoke('open_logs_folder', { game }) },
  ];
</script>

{#if filterInHeader}<OutputFilter {output} bind:filterBox />{/if}
<span class="contents" {@attach toolbar({ label: 'Output actions' })}>
  <div class="channel shrinks">
    <Select
      compact
      width="fill"
      label="Output Channels"
      options={[{ value: STROMA, label: 'Stroma' }, ...games.map((g) => ({ value: g.id, label: g.name }))]}
      value={output.channel}
      onchange={(channel) => (output.channel = channel)}
    />
  </div>
  <button
    class="icon-button"
    aria-label="Clear Output"
    {@attach hover({ text: 'Clear Output' })}
    onclick={() => output.clear()}
  >
    <span class="codicon codicon-clear-all"></span>
  </button>
  <button
    class="icon-button"
    aria-label={output.autoScroll ? 'Turn Auto Scrolling Off' : 'Turn Auto Scrolling On'}
    aria-pressed={!output.autoScroll}
    {@attach hover({ text: output.autoScroll ? 'Turn Auto Scrolling Off' : 'Turn Auto Scrolling On' })}
    onclick={() => (output.autoScroll = !output.autoScroll)}
  >
    <span class="codicon codicon-{output.autoScroll ? 'lock' : 'unlock'}"></span>
  </button>
  {#if !game}
    <button
      class={['icon-button', { active: menu?.of === 'gear' }]}
      aria-label="Set Log Level..."
      aria-haspopup="menu"
      {@attach hover({ text: 'Set Log Level...' })}
      {@attach menuButton((b, keyboard) => openMenu(b, keyboard, 'gear', levelEntries()))}
    >
      <span class="codicon codicon-gear"></span>
    </button>
  {/if}
  <button
    class={['icon-button', { active: menu?.of === 'more' }]}
    aria-label="Views and More Actions..."
    aria-haspopup="menu"
    {@attach hover({ text: 'Views and More Actions...' })}
    {@attach menuButton((b, keyboard) => openMenu(b, keyboard, 'more', moreEntries()))}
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
  }
</style>
