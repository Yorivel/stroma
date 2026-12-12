<script lang="ts">
  /*
   * VS Code's Settings editor (contrib/preferences/browser/settingsEditor2.ts, settingsTree.ts, media/
   * settingsEditor2.css; Modern UI's tabs.css and roundedCorners.css), measured live in 1.150 (2026-12-12). It shows
   * Settings.toml through the core's one list of settings; the file stays the source of truth.
   *
   * The header: the search box (26 px, "Search settings") and below it the "User" tab, a pill as Modern UI draws it
   * (VS Code shows "User" alone with no folder open; Stroma has nothing else). No table of contents until there are
   * enough settings to need one (#21): the rows take the whole width, laid out as VS Code's narrow layout (its rows
   * leave 33 px on the left for the gear).
   * Each row: "Category: Title" in semibold, the description, the control under it. The row under the pointer gets
   * the row hover colour; a clicked or keyboard-focused row the focused colour, outlined while the list has the focus.
   * Up / Down / Home / End move between rows; Enter puts the focus into the row's control. A change applies at once.
   *
   * A setting that differs from its default has the modified bar on its left (2 px, settings.modifiedItemIndicator;
   * VS Code marks what the file sets, but Stroma's file always holds every setting, so "modified" is "not the
   * default"). Left of each row a gear ("More Actions...", Shift+F9) shows on the hovered or focused row; it and a
   * right-click on the row open the row's menu: Reset Setting; Copy Setting ID, Copy Setting as TOML (VS Code's
   * "... as JSON"; its "as URL" and "Apply Setting to all Profiles" have nothing to do here).
   */
  import Menu from '$lib/components/Menu.svelte';
  import Select from '$lib/components/Select.svelte';
  import { hover } from '$lib/hover';
  import { navigate } from '$lib/keys';
  import { log } from '$lib/log';
  import { scrollbar } from '$lib/scrollbar';
  import type { MenuEntry, SettingInfo, SettingValues } from '$lib/types';

  let {
    list,
    values,
    defaults,
    onchange,
  }: {
    /** Every setting, in the page's order (the core's list). */
    list: SettingInfo[];
    values: SettingValues;
    defaults: SettingValues;
    /** A setting changed in the page: the value as Settings.toml has it. */
    onchange: (key: keyof SettingValues, value: unknown) => void;
  } = $props();

  let tree = $state<HTMLDivElement>();
  /** The focused row (VS Code's tree focus): its key. */
  let focusedKey = $state<string | null>(null);

  const rows = $derived(list);

  /** Not the default (compared as values: a list with the same ids is the same). */
  const isModified = (key: keyof SettingValues) => JSON.stringify(values[key]) !== JSON.stringify(defaults[key]);

  /** `key = value` as Settings.toml writes it (strings and lists of strings are all Stroma's settings take). */
  function asToml(key: keyof SettingValues): string {
    const value = values[key];
    const text = (v: unknown) => JSON.stringify(v); // (a JSON string is a TOML basic string)
    return `${key} = ${Array.isArray(value) ? `[${value.map(text).join(', ')}]` : text(value)}`;
  }

  async function copy(text: string) {
    try {
      await navigator.clipboard.writeText(text);
    } catch (e) {
      log.warn(`copying a setting failed: ${e}`);
    }
  }

  /** The row's menu (the gear's, Shift+F9's or a right-click's): where it opens and for which setting. */
  let menu = $state<{ key: keyof SettingValues; x: number; y: number; atPointer: boolean } | null>(null);

  function menuEntries(key: keyof SettingValues): MenuEntry[] {
    return [
      { label: 'Reset Setting', run: () => onchange(key, defaults[key]) },
      'separator',
      { label: 'Copy Setting ID', run: () => copy(key) },
      { label: 'Copy Setting as TOML', run: () => copy(asToml(key)) },
    ];
  }

  /** Opens the row's menu under its gear, its left edge on the gear's (as VS Code's, measured live). */
  function openMenu(key: keyof SettingValues) {
    const gear = tree?.querySelector(`[data-key="${key}"] .setting-toolbar`)?.getBoundingClientRect();
    if (gear) menu = { key, x: gear.left, y: gear.bottom, atPointer: false };
  }

  function treeKeydown(e: KeyboardEvent) {
    const at = rows.findIndex((r) => r.key === focusedKey);
    if (e.key === 'F9' && e.shiftKey && at >= 0) {
      e.preventDefault();
      openMenu(rows[at].key);
      return;
    }
    if (e.target !== tree) return; // (keys in a control are the control's)
    if (e.key === 'Enter' && at >= 0) {
      tree?.querySelector<HTMLElement>(`[data-key="${rows[at].key}"] .setting-control :is(button, input)`)?.focus();
      e.preventDefault();
      return;
    }
    const to = navigate(e.key, at, rows.length, { orientation: 'vertical', wrap: false, start: 'first' });
    if (to === null) return;
    e.preventDefault();
    focusedKey = rows[to].key;
    tree?.querySelector(`[data-key="${focusedKey}"]`)?.scrollIntoView({ block: 'nearest' });
  }
</script>

<div class="settings-editor">
  <div class="settings-header">
    <div class="search-container monaco-inputbox">
      <input placeholder="Search settings" aria-label="Search settings" spellcheck="false" />
    </div>
    <div class="settings-header-controls">
      <div class="settings-tabs-widget" role="tablist">
        <button class="action-label checked" role="tab" aria-selected="true">User</button>
      </div>
    </div>
  </div>

  <div class="settings-body" use:scrollbar>
    <!-- svelte-ignore a11y_no_noninteractive_tabindex -->
    <div class="settings-tree" role="tree" aria-label="Settings" tabindex="0" bind:this={tree} onkeydown={treeKeydown}>
      {#each rows as setting (setting.key)}
        <!-- svelte-ignore a11y_click_events_have_key_events -->
        <div
          class="setting-item"
          class:focused={focusedKey === setting.key}
          data-key={setting.key}
          role="treeitem"
          aria-selected={focusedKey === setting.key}
          tabindex="-1"
          onpointerdown={(e) => {
            focusedKey = setting.key;
            // (a press on the row itself, not its control: the list takes the focus, as VS Code's tree does)
            if (!(e.target as Element).closest('.setting-control')) {
              e.preventDefault();
              tree?.focus();
            }
          }}
          oncontextmenu={(e) => {
            e.preventDefault();
            menu = { key: setting.key, x: e.clientX, y: e.clientY, atPointer: true };
          }}
        >
          <div class="setting-item-contents" class:is-configured={isModified(setting.key)}>
            <div class="setting-item-modified-indicator"></div>
            <button
              class="setting-toolbar icon-button codicon codicon-gear"
              class:active={menu?.key === setting.key}
              tabindex="-1"
              aria-label="More Actions... (Shift+F9)"
              use:hover={{ text: 'More Actions... (Shift+F9)' }}
              onpointerdown={(e) => e.preventDefault()}
              onclick={() => (menu?.key === setting.key ? (menu = null) : openMenu(setting.key))}
            ></button>
            <div class="setting-item-title">
              <span class="setting-item-category">{`${setting.category}: `}</span><span class="setting-item-label"
                >{setting.title}</span
              >
            </div>
            <div class="setting-item-description">{setting.description}</div>
            <div class="setting-item-value">
              {#if setting.kind.type === 'choice'}
                <div class="setting-control">
                  <Select
                    label={setting.key}
                    options={setting.kind.choices}
                    value={String(values[setting.key])}
                    defaultValue={String(defaults[setting.key])}
                    onchange={(value) => onchange(setting.key, value)}
                  />
                </div>
              {/if}
            </div>
          </div>
        </div>
      {/each}
    </div>
  </div>
</div>

{#if menu}
  <Menu
    entries={menuEntries(menu.key)}
    x={menu.x}
    y={menu.y}
    atPointer={menu.atPointer}
    onclose={() => {
      menu = null;
      tree?.focus();
    }}
  />
{/if}

<style>
  .settings-editor {
    height: 100%;
    display: flex;
    flex-direction: column;
    overflow: hidden;
  }

  /* The header (settingsEditor2.css:22-160): 11 px down, then 3 px; 24 px at the sides. */
  .settings-header {
    flex: none;
    margin-top: 11px;
    padding: 3px 24px 0;
  }
  /* The search box: an input box 26 px tall (its 1 px border, 2 px 6 px, a 20 px line). */
  .search-container {
    position: relative;
    height: 26px;
    padding: 2px 6px;
    border: 1px solid transparent;
  }
  .search-container input {
    line-height: 20px;
    padding: 0;
  }
  /* The "User" tab: Modern UI's pill (tabs.css:1198-1223), no line under the row. */
  .settings-header-controls {
    display: flex;
    margin-top: 10px;
  }
  .settings-tabs-widget .action-label {
    padding: 2px 8px;
    font-size: 13px;
    font-weight: 600;
    line-height: 18.2px;
    color: var(--fg);
    opacity: 0.9;
    border-radius: var(--radius-s);
  }
  .settings-tabs-widget .action-label:not(.checked):hover {
    background: var(--pill-hover-bg);
    color: var(--pill-hover-fg);
    opacity: 1;
  }
  .settings-tabs-widget .action-label.checked {
    background: var(--pill-active-bg);
    color: var(--pill-active-fg);
    opacity: 1;
  }

  /* The rows (settingsEditor2.css:172, 395-470): 14 px under the header; VS Code's narrow layout without the table
     of contents (33 px left, 24 px right), each row 12 px 14 px 18 px inside, 6 px corners (Modern UI). */
  .settings-body {
    flex: 1;
    min-height: 0;
    margin-top: 14px;
    position: relative;
  }
  .settings-tree:focus {
    outline: none;
  }
  .setting-item {
    max-width: 1400px;
    margin: auto;
    box-sizing: border-box;
    padding: 0 24px 0 33px;
    line-height: 1.4em;
    cursor: default;
  }
  .setting-item-contents {
    position: relative;
    padding: 12px 14px 18px;
    border-radius: var(--radius-m);
    outline-offset: -1px;
    white-space: normal;
  }
  .setting-item:not(.focused) .setting-item-contents:hover {
    background: var(--settings-row-hover);
  }
  .setting-item.focused .setting-item-contents {
    background: var(--settings-row-focus);
  }
  .settings-tree:focus-within .setting-item.focused .setting-item-contents {
    outline: 1px solid var(--settings-row-focus-border);
  }
  /* The modified bar (settingsEditor2.css:415-428): 2 px, 5 px in, from 15 px below the top to 18 px above the
     bottom. */
  .setting-item-modified-indicator {
    display: none;
  }
  .is-configured > .setting-item-modified-indicator {
    display: block;
    position: absolute;
    left: 5px;
    top: 15px;
    bottom: 18px;
    box-sizing: content-box;
    width: 6px;
    border-left: 2px solid var(--settings-modified);
  }
  /* The gear (settingsEditor2.css:255-285): 22 px, 22 px left of the row, 8 px down; hidden but on the hovered or
     focused row, over it, or while its menu is open; it fades in 0.3 s (with motion). */
  .setting-toolbar {
    position: absolute;
    left: -22px;
    top: 8px;
    opacity: 0;
  }
  .setting-item:hover .setting-toolbar,
  .setting-item.focused .setting-toolbar,
  .setting-toolbar.active {
    opacity: 1;
  }
  @media (prefers-reduced-motion: no-preference) {
    .setting-toolbar {
      transition: opacity 0.3s;
    }
  }
  .setting-item-title {
    display: inline-block; /* (sized to its text; its line box adds VS Code's 4 px under it) */
    padding-bottom: 2px;
    overflow: hidden;
    text-overflow: ellipsis;
  }
  .setting-item-category,
  .setting-item-label {
    font-weight: 600;
    user-select: text;
  }
  .setting-item-category {
    opacity: 0.9;
  }
  .setting-item-label {
    color: var(--settings-header-fg);
  }
  .setting-item-description {
    margin-top: -1px;
    opacity: 0.9;
    user-select: text;
  }
  .setting-item-value {
    margin-top: 9px;
    display: flex;
  }
</style>
