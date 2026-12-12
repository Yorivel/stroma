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
   */
  import Select from '$lib/components/Select.svelte';
  import { navigate } from '$lib/keys';
  import { scrollbar } from '$lib/scrollbar';
  import type { SettingInfo, SettingValues } from '$lib/types';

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

  function treeKeydown(e: KeyboardEvent) {
    if (e.target !== tree) return; // (keys in a control are the control's)
    const at = rows.findIndex((r) => r.key === focusedKey);
    if (e.key === 'Enter' && at >= 0) {
      tree?.querySelector<HTMLElement>(`[data-key="${rows[at].key}"] .setting-control`)?.focus();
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
        >
          <div class="setting-item-contents">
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
