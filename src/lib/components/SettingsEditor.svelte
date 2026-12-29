<script lang="ts">
  /*
   * VS Code's Settings editor (contrib/preferences/browser/settingsEditor2.ts, settingsTree.ts, media/
   * settingsEditor2.css; Modern UI's tabs.css and roundedCorners.css), measured live in 1.150 (2026-12-12). It shows
   * Settings.toml through the core's one list of settings; the file stays the source of truth.
   *
   * The header: the search box (26 px, "Search settings") and below it the tabs, pills as Modern UI draws them: All Games
   * (VS Code's "User": Settings.toml) and, while a game is open, its name (VS Code's "Workspace"): what is set for it and
   * its profile (workbench/gamesettings.ts). Left / Right move between them. In a search the other tab says how many it has.
   * Below, on the left, the table of contents (tocTree.ts, 200 px, a sash beside it; gone below 700 px): a row per
   * category, the one in view in bold. It follows the scrolling; a click or Up / Down brings a category to the top,
   * Enter goes on into its settings. Each category has its heading, which stays at the top while its settings scroll.
   * In a search the headings go, the table keeps the categories with something found and how many, and a click on one
   * shows only its settings, until the search changes.
   * Each row: "Category: Title" in semibold, the description, the control under it. The row under the pointer gets
   * the row hover colour; a clicked or keyboard-focused row the focused colour, outlined while the list has the focus.
   * Up / Down / Home / End move between rows; Enter puts the focus into the row's control, or with Space ticks its box. A change applies at once.
   *
   * A setting Settings.toml sets (even to its default, by hand) has the modified bar on its left (2 px,
   * settings.modifiedItemIndicator; VS Code's "modified" is "set in the file"). Left of each row a gear ("More
   * Actions...", Shift+F9) shows on the hovered or focused row; it and a right-click on the row open the row's menu:
   * Reset Setting (takes its line out of the file); Copy Setting ID, Copy Setting as TOML (VS Code's "... as JSON";
   * its "as URL" and "Apply Setting to all Profiles" have nothing to do here). Escape on a menu closes the modal too,
   * as VS Code 1.150's does (checked live).
   *
   * Search (settingsEditor2.ts, preferencesSearch.ts): it has the focus when the page opens. Every word typed must
   * appear in the setting's id, category, title, description or values, or the words it goes by elsewhere. A search in
   * plain words also finds what is set somewhere else in Stroma, as the last group, "Elsewhere", with a link there; with
   * nothing in this tab but something in the other, it offers that one. `@modified` keeps the settings the file sets
   * and `@id:a,b` the ones with those ids. The count ("1 Setting Found", "No Settings Found") shows left of
   * Clear (codicon clear-all, enabled with text) and Filter (a menu: Modified, Setting ID...). With nothing found, the
   * page says so, with "Clear Filters" when a filter is part of it. Escape takes the text out first, then closes the
   * modal; Down goes to the rows, Up from the first row back to it; Ctrl+F puts the focus in it.
   *
   * Dismissed Notices: VS Code's list widget (settingsWidgets.ts, media/settingsWidgets.css) without its Add button:
   * a 24 px row per dismissed notice, by its title (an id Stroma doesn't know, typed into the file, shows as it is);
   * a hovered or selected row shows its action on the right, "Show Again" (VS Code's remove icon, codicon close),
   * which takes the notice off the list: it shows again the next time Stroma starts. Up / Down move the selection.
   */
  import { finds } from '#lib/finds.ts';
  import { menuButton } from '#lib/menubutton.ts';
  import Menu from '#lib/components/Menu.svelte';
  import Sash from '#lib/components/Sash.svelte';
  import Select from '#lib/components/Select.svelte';
  import { isMenuKey } from '#lib/contextmenu.svelte.ts';
  import { copyText, reveal } from '#lib/dom.ts';
  import { hover } from '#lib/hover.ts';
  import { navigate } from '#lib/keys.ts';
  import { ListState } from '#lib/list.svelte.ts';
  import { scrollbar } from '#lib/scrollbar.ts';
  import { byCategory, groupInView, isFound, isListed, type PlacedSetting, type SettingRow } from '#lib/settings.ts';
  import { roveItems } from '#lib/keys.ts';
  import type { MenuEntry, SettingInfo, SettingValues } from '#lib/types.ts';
  import { onMount, tick, untrack } from 'svelte';

  let {
    list,
    values,
    set,
    defaults,
    onchange,
    game = null,
    elsewhere = [],
    at = null,
  }: {
    /** Every setting, in the page's order (the core's list). */
    list: SettingInfo[];
    values: SettingValues;
    /** The settings Settings.toml sets: the modified ones (VS Code's "modified" is "set in the file"). */
    set: (keyof SettingValues)[];
    defaults: SettingValues;
    /** A setting changed in the page: the value as Settings.toml has it. */
    onchange: (key: keyof SettingValues, value: unknown) => void;
    /** The open game and what is set for it; null: none is open. */
    game?: { name: string; settings: PlacedSetting[] } | null;
    /** What is set somewhere else, for the search. */
    elsewhere?: PlacedSetting[];
    /** The game's setting to open the page at; '': its tab, null: All Games. */
    at?: string | null;
  } = $props();

  // svelte-ignore state_referenced_locally (where it opens)
  let opening = game?.settings.some((s) => s.key === at) ? at : null;
  type Scope = 'all' | 'game';
  // svelte-ignore state_referenced_locally (where it opens)
  let picked = $state<Scope>(at === null ? 'all' : 'game');
  /** The tab shown: the game's only while there is one. */
  const scope = $derived<Scope>(game ? picked : 'all');
  const scopes = $derived<Scope[]>(game ? ['all', 'game'] : ['all']);
  const scopeName = (of: Scope) => (of === 'game' && game ? game.name : 'All Games');
  const rowsOf = (of: Scope): SettingRow[] => (of === 'game' ? (game?.settings ?? []) : list);

  let tree = $state<HTMLDivElement>();
  /** The settings as a list (settingsTree.ts): Enter goes into the active one's control. */
  const rowList = new ListState({
    keys: () => rows.map((r) => r.key),
    page: () => 3,
    reveal: (index) => reveal(tree, `[data-key="${rows[index].key}"]`),
    onopen: (key) => {
      const row = rows.find((r) => r.key === key);
      if (row && isSwitch(row)) toggle(row);
      else intoControl(key);
    },
  });
  const intoControl = (key: string) =>
    tree
      ?.querySelector<HTMLElement>(`[data-key="${key}"] .setting-control :is(button, input, [role='listitem'])`)
      ?.focus();
  const isSwitch = (row: SettingRow) => row.kind.type === 'switch' || row.kind.type === 'bool';

  let query = $state('');
  let searchBox = $state<HTMLInputElement>();
  let searchContainer = $state<HTMLDivElement>();
  onMount(() => {
    if (!opening) searchBox?.focus();
  });

  /** The query in parts: its words, and its filters (`@modified`, `@id:a,b`). */
  const parsed = $derived.by(() => {
    const words: string[] = [];
    let modified = false;
    let ids: string[] | null = null;
    for (const part of query.trim().split(/\s+/).filter(Boolean)) {
      const lower = part.toLowerCase();
      if (lower === '@modified') modified = true;
      else if (lower.startsWith('@id:')) ids = [...(ids ?? []), ...lower.slice(4).split(',').filter(Boolean)];
      else words.push(lower);
    }
    return { words, modified, ids, filtered: modified || ids !== null };
  });

  const matches = (setting: SettingRow) =>
    (!parsed.modified || isModified(setting)) &&
    (!parsed.ids || parsed.ids.includes(setting.key)) &&
    isFound(setting, parsed.words);
  const searching = $derived(query.trim() !== '');
  /** What the tab has of it; and in a search by words what is set somewhere else. */
  const found = $derived([
    ...rowsOf(scope).filter(matches),
    ...(parsed.words.length && !parsed.filtered ? elsewhere.filter(matches) : []),
  ]);
  const other = $derived<Scope>(scope === 'game' ? 'all' : 'game');
  /** How many the other tab has of it. */
  const otherFound = $derived(searching ? rowsOf(other).filter(matches).length : 0);
  const count = $derived(
    !searching
      ? ''
      : found.length === 0
        ? 'No Settings Found'
        : `${found.length} Setting${found.length === 1 ? '' : 's'} Found`,
  );

  // The table of contents beside the settings (settingsEditor2.ts: TOC_MIN_WIDTH, TOC_RESET_WIDTH, EDITOR_MIN_WIDTH).
  const TOC = { start: 200, min: 100, settings: 500 };
  let tocWidth = $state(TOC.start);
  let pageWidth = $state(0);
  const tocMost = $derived(Math.max(TOC.min, pageWidth - TOC.settings));
  const narrow = $derived(pageWidth > 0 && pageWidth < TOC.start + TOC.settings);
  const groups = $derived(byCategory(found));
  /** The categories; the active one is the one in view, in a search the only one shown (none: all are). */
  const toc = new ListState({
    keys: () => groups.map((g) => g.name),
    labels: () => groups.map((g) => g.name),
    reveal: (index) => reveal(tocList, `[data-index="${index}"]`),
    onmoved: (name) => showGroup(name),
    onopen: () => {
      const first = shown.find((g) => g.name === toc.focused)?.settings[0];
      if (!first) return;
      rowList.focus(first.key);
      tree?.focus({ preventScroll: true });
    },
  });
  let tocList = $state<HTMLDivElement>();
  const shown = $derived(
    searching && !narrow && toc.focused !== null ? groups.filter((g) => g.name === toc.focused) : groups,
  );
  const rows = $derived(shown.flatMap((g) => g.settings));

  /** What scrolls, and where it was put for a category: the table of contents follows only what the user scrolls. */
  let body = $state<HTMLDivElement>();
  let putAt = -1;
  function scrollTo(top: number) {
    if (!body) return;
    body.scrollTop = top;
    putAt = body.scrollTop;
  }
  const headings = () => [...(tree?.querySelectorAll<HTMLElement>('.settings-group') ?? [])];
  /** Where each category starts in what scrolls. */
  function tops(): number[] {
    const start = tree?.getBoundingClientRect().top ?? 0;
    return headings().map((group) => group.getBoundingClientRect().top - start);
  }

  /** The category was picked in the table of contents: its heading goes to the top; in a search only it shows. */
  function showGroup(name: string) {
    scrollTo(searching ? 0 : (tops()[groups.findIndex((g) => g.name === name)] ?? 0));
  }
  function scrolled() {
    if (searching || !body || body.scrollTop === putAt) return;
    putAt = -1;
    const at = groupInView(tops(), body.scrollTop, body.scrollHeight - body.clientHeight);
    if (groups[at] && toc.focused !== groups[at].name) toc.focus(groups[at].name);
  }
  // (another search starts at the top, with all it found)
  $effect(() => {
    void [query, scope];
    untrack(() => {
      toc.focused = searching ? null : (groups[0]?.name ?? null);
      const start = opening;
      opening = null;
      void tick().then(() => {
        scrollTo(0);
        if (!start) return;
        rowList.focus(start);
        intoControl(start);
      });
    });
  });

  /** The selected row of the Dismissed Notices list (VS Code's list widget selection): its id. */
  let selectedNotice = $state<string | null>(null);

  /** A dismissed notice's title (the id itself for one Stroma doesn't know). */
  function noticeTitle(setting: SettingInfo, id: string): string {
    return (setting.kind.type === 'notices' && setting.kind.notices.find((n) => n.id === id)?.title) || id;
  }

  function showAgain(id: string) {
    onchange(
      'dismissed-notices',
      values['dismissed-notices'].filter((n) => n !== id),
    );
    selectedNotice = null;
  }

  /** Up / Down in the list move the selection and the focus with it (settingsWidgets.ts selectNextRow). */
  function noticesKeydown(e: KeyboardEvent) {
    const ids = values['dismissed-notices'];
    const to = navigate(e.key, ids.indexOf(selectedNotice ?? ''), ids.length, {
      orientation: 'vertical',
      wrap: false,
      homeEnd: false,
      start: 'first',
    });
    if (to === null) return;
    e.preventDefault();
    e.stopPropagation(); // (the rows' own keys, not the page's)
    selectedNotice = ids[to];
    (e.currentTarget as HTMLElement).querySelectorAll<HTMLElement>('.setting-list-row')[to]?.focus();
  }

  /** "Clear Filters": the query without its filters. */
  function clearFilters() {
    query = parsed.words.join(' ');
    searchBox?.focus();
  }

  function searchKeydown(e: KeyboardEvent) {
    if (e.key === 'Escape' && query) {
      e.preventDefault(); // (the text goes; with none, Escape closes the window)
      query = '';
    } else if (e.key === 'ArrowDown' && rows.length) {
      e.preventDefault();
      rowList.focus(rows[0].key);
      tree?.focus({ preventScroll: true }); // (the list itself is taller than the view: focusing it mustn't scroll)
    }
  }

  /** The filter menu, right-aligned under the search box (as VS Code's, measured live). */
  let filterMenu = $state<{ x: number; y: number } | null>(null);
  function openFilterMenu(button: HTMLElement) {
    const right = button.getBoundingClientRect().right;
    filterMenu = { x: right, y: searchContainer?.getBoundingClientRect().bottom ?? 0 };
  }
  /** Adds a filter to the query (VS Code's filter menu adds the tag and puts the focus back in the box). */
  function addFilter(tag: string) {
    query = `${tag}${tag.endsWith(':') ? '' : ' '}${query.trim() ? query.trim() + ' ' : ''}`.trimStart();
    searchBox?.focus();
  }

  /** Set by the user: in the file, or for the game otherwise than it comes. */
  const isModified = (row: SettingRow) => (isListed(row) ? set.includes(row.key) : !!row.reset);

  /** Another tab: the search stays, for what it finds there. */
  function showScope(of: Scope) {
    picked = of;
    rowList.focused = null;
  }
  const checked = (row: SettingRow) =>
    row.kind.type === 'switch' ? row.kind.on : isListed(row) && values[row.key] === true;
  function toggle(row: SettingRow) {
    if (row.kind.type === 'switch') {
      if (!(row as PlacedSetting).disabled) row.kind.toggle();
    } else if (isListed(row)) onchange(row.key, !values[row.key]);
  }

  /** `key = value` as Settings.toml writes it (strings and lists of strings are all Stroma's settings take). */
  function asToml(key: keyof SettingValues): string {
    const value = values[key];
    const text = (v: unknown) => JSON.stringify(v); // (a JSON string is a TOML basic string)
    return `${key} = ${Array.isArray(value) ? `[${value.map(text).join(', ')}]` : text(value)}`;
  }

  /** The row's menu (the gear's, Shift+F9's or a right-click's): where it opens and for which setting. */
  let menu = $state<{ row: SettingRow; x: number; y: number; atPointer: boolean } | null>(null);

  function menuEntries(row: SettingRow): MenuEntry[] {
    if (!isListed(row))
      return row.category === 'Elsewhere' && row.kind.type === 'action'
        ? [{ label: row.kind.label, run: row.kind.run }]
        : [{ label: 'Reset Setting', disabled: !row.reset || !!row.disabled, run: () => row.reset?.() }];
    const { key } = row;
    return [
      { label: 'Reset Setting', run: () => onchange(key, defaults[key]) },
      'separator',
      { label: 'Copy Setting ID', run: () => copyText(key) },
      // (none for the ones kept in Windows: Settings.toml doesn't take them)
      ...(key.startsWith('windows-') ? [] : [{ label: 'Copy Setting as TOML', run: () => copyText(asToml(key)) }]),
    ];
  }

  /** Opens the row's menu under its gear, its left edge on the gear's (as VS Code's, measured live). */
  function openMenu(row: SettingRow) {
    const gear = tree?.querySelector(`[data-key="${row.key}"] .setting-toolbar`)?.getBoundingClientRect();
    if (gear) menu = { row, x: gear.left, y: gear.bottom, atPointer: false };
  }

  function treeKeydown(e: KeyboardEvent) {
    const active = rows.find((r) => r.key === rowList.focused);
    if (active && ((e.key === 'F9' && e.shiftKey) || isMenuKey(e))) openMenu(active);
    else if (e.target !== tree)
      return; // (keys in a control are the control's)
    else if (e.key === 'ArrowUp' && active && active === rows[0]) searchBox?.focus();
    else if (e.key === ' ' && active && isSwitch(active)) toggle(active);
    else return void rowList.keydown(e);
    e.preventDefault();
  }
</script>

<div
  class="settings-editor"
  bind:clientWidth={pageWidth}
  {@attach finds(() => {
    searchBox?.focus();
    searchBox?.select();
  })}
>
  <div class="settings-header">
    <div class="search-container monaco-inputbox" bind:this={searchContainer}>
      <input
        placeholder="Search settings"
        aria-label="Search settings"
        spellcheck="false"
        bind:value={query}
        bind:this={searchBox}
        onkeydown={searchKeydown}
      />
      <div class="search-container-widgets">
        <span class="settings-count-widget" aria-live="polite">{count}</span>
        <button
          class="icon-button codicon codicon-clear-all"
          aria-label="Clear Settings Search Input"
          disabled={!query}
          {@attach hover({ text: 'Clear Settings Search Input' })}
          onpointerdown={(e) => e.preventDefault()}
          onclick={() => {
            query = '';
            searchBox?.focus();
          }}
        ></button>
        <button
          class={['icon-button codicon codicon-filter', { active: !!filterMenu }]}
          aria-label="Filter Settings"
          {@attach hover({ text: 'Filter Settings' })}
          {@attach menuButton((b) => (filterMenu ? (filterMenu = null) : openFilterMenu(b)))}
        ></button>
      </div>
    </div>
    <div class="settings-header-controls">
      <div
        class="settings-tabs-widget"
        role="tablist"
        aria-label="Settings of"
        tabindex="-1"
        onkeydown={(e) =>
          roveItems(e, [...e.currentTarget.querySelectorAll<HTMLElement>('.pill-tab')], { orientation: 'horizontal' })}
      >
        {#each scopes as of (of)}
          <button
            class={['pill-tab', { checked: scope === of }]}
            role="tab"
            aria-selected={scope === of}
            tabindex={scope === of ? 0 : -1}
            onclick={() => showScope(of)}
          >
            <span class="pill-name">{scopeName(of)}</span>{#if of !== scope && otherFound}{` (${otherFound})`}{/if}
          </button>
        {/each}
      </div>
    </div>
  </div>

  <div class="settings-halves">
    {#if !narrow && groups.length}
      <div class="settings-toc-container" style:width="{Math.min(tocWidth, tocMost)}px">
        <div
          class="settings-toc"
          role="tree"
          aria-label="Settings Table of Contents"
          aria-activedescendant={toc.focused === null
            ? undefined
            : `settings-toc-${groups.findIndex((g) => g.name === toc.focused)}`}
          tabindex="0"
          bind:this={tocList}
          onkeydown={(e) => toc.keydown(e)}
          {@attach scrollbar()}
        >
          {#each groups as group, i (group.name)}
            <!-- svelte-ignore a11y_click_events_have_key_events (the list takes the keys) -->
            <div
              id="settings-toc-{i}"
              class={['settings-toc-entry', { selected: toc.focused === group.name }]}
              role="treeitem"
              tabindex="-1"
              aria-selected={toc.focused === group.name}
              data-index={i}
              onpointerdown={(e) => {
                e.preventDefault();
                tocList?.focus({ preventScroll: true });
              }}
              onclick={() => {
                toc.focus(group.name);
                showGroup(group.name);
              }}
            >
              <span class="settings-toc-label">{group.name}</span>{#if searching}<span class="settings-toc-count">
                  ({group.settings.length})
                </span>{/if}
            </div>
          {/each}
        </div>
        <div class="split-sash">
          <Sash
            bind:size={tocWidth}
            min={TOC.min}
            max={tocMost}
            defaultSize={TOC.start}
            label="table of contents"
            grip={false}
          />
        </div>
      </div>
    {/if}
    <div class={['settings-body', { narrow }]} bind:this={body} onscroll={scrolled} {@attach scrollbar()}>
      {#if searching && !rows.length}
        <div class="no-results-message">
          {#if otherFound}
            Nothing in {scopeName(scope)}{' - '}<button class="link" onclick={() => showScope(other)}>
              Show {otherFound} in {scopeName(other)}
            </button>
          {:else}No Settings Found{/if}{#if parsed.filtered}{' - '}<button class="link" onclick={clearFilters}>
              Clear Filters
            </button>{/if}
        </div>
      {/if}
      <!-- svelte-ignore a11y_no_noninteractive_tabindex -->
      <div
        class="settings-tree"
        role="tree"
        aria-label="Settings"
        aria-activedescendant={rowList.focused === null ? undefined : `setting-${rowList.focused}`}
        tabindex="0"
        bind:this={tree}
        onkeydown={treeKeydown}
        onfocus={() => (rowList.focused ??= rows[0]?.key ?? null)}
      >
        {#each shown as group (group.name)}
          <div class="settings-group" role="group" aria-label={group.name}>
            {#if !searching}
              <div class="settings-group-title" aria-hidden="true">{group.name}</div>
            {/if}
            {#each group.settings as setting (setting.key)}
              <!-- svelte-ignore a11y_click_events_have_key_events -->
              <div
                id="setting-{setting.key}"
                class={['setting-item', { focused: rowList.focused === setting.key }]}
                data-key={setting.key}
                role="treeitem"
                aria-selected={rowList.focused === setting.key}
                tabindex="-1"
                onpointerdown={(e) => {
                  rowList.focused = setting.key; // (not scrolled: a press mustn't move the row away under the pointer)
                  // (a press on the row itself, not its control: the list takes the focus, as VS Code's tree does)
                  if (!(e.target as Element).closest('.setting-control')) {
                    e.preventDefault();
                    tree?.focus({ preventScroll: true });
                  }
                }}
                oncontextmenu={(e) => {
                  e.preventDefault();
                  menu = { row: setting, x: e.clientX, y: e.clientY, atPointer: true };
                }}
              >
                <div
                  class={[
                    'setting-item-contents',
                    {
                      'is-configured': isModified(setting),
                      bool: setting.kind.type === 'bool' || setting.kind.type === 'switch',
                      why: !isListed(setting) && !!setting.disabled,
                    },
                  ]}
                >
                  <div class="setting-item-modified-indicator"></div>
                  <button
                    class={[
                      'setting-toolbar icon-button codicon codicon-gear',
                      { active: menu?.row.key === setting.key },
                    ]}
                    tabindex="-1"
                    aria-label="More Actions... (Shift+F9)"
                    {@attach hover({ text: 'More Actions... (Shift+F9)' })}
                    {@attach menuButton(() => (menu?.row.key === setting.key ? (menu = null) : openMenu(setting)))}
                  ></button>
                  <div class="setting-item-title">
                    <span class="setting-item-category">{`${setting.category}: `}</span><span
                      class="setting-item-label"
                    >
                      {setting.title}
                    </span>
                  </div>
                  {#if setting.kind.type === 'bool' || setting.kind.type === 'switch'}
                    {const off = $derived(!isListed(setting) && !!setting.disabled)}
                    <!-- (VS Code's boolean row: the checkbox before the description, which toggles it too) -->
                    <!-- svelte-ignore a11y_click_events_have_key_events, a11y_no_static_element_interactions -->
                    <div class={['setting-item-value-description', { off }]} onclick={() => toggle(setting)}>
                      <span
                        class="monaco-checkbox setting-value-checkbox setting-control"
                        role="checkbox"
                        tabindex="-1"
                        aria-checked={checked(setting)}
                        aria-disabled={off}
                        aria-label={setting.title}
                      >
                        <span class={['codicon codicon-check', { unchecked: !checked(setting) }]}></span>
                      </span>
                      <div class="setting-item-description">{setting.description}</div>
                    </div>
                  {:else}
                    <div class="setting-item-description">{setting.description}</div>
                  {/if}
                  {#if !isListed(setting) && setting.disabled}
                    <div class="setting-item-why">{setting.disabled}</div>
                  {/if}
                  {#if !isListed(setting) && setting.hint}
                    <div class="setting-item-hint">
                      {setting.hint.text}
                      <button class="link" onclick={setting.hint.run}>{setting.hint.label}</button>
                    </div>
                  {/if}
                  <div class="setting-item-value">
                    {#if setting.kind.type === 'action'}
                      <div class="setting-control placed">
                        {#if setting.kind.now}<span class="setting-now">{setting.kind.now}</span>{/if}
                        <button class="monaco-button secondary" onclick={setting.kind.run}>{setting.kind.label}</button>
                      </div>
                    {:else if setting.kind.type === 'color'}
                      {const { color, artwork, set: setColor, attempt } = $derived(setting.kind)}
                      <div class="setting-control placed">
                        <input
                          type="color"
                          aria-label={setting.title}
                          value={color ?? artwork ?? '#0078d4'}
                          oninput={(e) => attempt(e.currentTarget.value)}
                          onchange={(e) => setColor(e.currentTarget.value)}
                          onblur={() => attempt(null)}
                        />
                        <span class="setting-now">{color ?? (artwork ? "The artwork's" : 'None in the artwork')}</span>
                        {#if color}
                          <button class="monaco-button secondary" onclick={() => setColor(null)}>
                            Use the Artwork's Color
                          </button>
                        {/if}
                      </div>
                    {:else if setting.kind.type === 'choice' && isListed(setting)}
                      <div class="setting-control">
                        <Select
                          label={setting.key}
                          options={setting.kind.choices}
                          value={String(values[setting.key])}
                          defaultValue={String(defaults[setting.key])}
                          onchange={(value) => onchange(setting.key, value)}
                        />
                      </div>
                    {:else if setting.kind.type === 'notices' && isListed(setting)}
                      <!-- svelte-ignore a11y_no_noninteractive_element_interactions -->
                      <div
                        class="setting-control setting-list-widget"
                        role={values['dismissed-notices'].length ? 'list' : 'note'}
                        onkeydown={noticesKeydown}
                      >
                        {#each values['dismissed-notices'] as id, i (i)}
                          <!-- svelte-ignore a11y_click_events_have_key_events -->
                          <div
                            class={['setting-list-row', { selected: selectedNotice === id }]}
                            role="listitem"
                            tabindex="-1"
                            onpointerdown={(e) => {
                              selectedNotice = id;
                              e.currentTarget.focus();
                              e.preventDefault();
                            }}
                          >
                            <div class="setting-list-value">{noticeTitle(setting, id)}</div>
                            <div class="setting-list-actions">
                              <button
                                class="action-label codicon codicon-close"
                                tabindex="-1"
                                aria-label="Show Again"
                                {@attach hover({ text: 'Show Again' })}
                                onpointerdown={(e) => e.stopPropagation()}
                                onclick={() => showAgain(id)}
                              ></button>
                            </div>
                          </div>
                        {:else}
                          <div class="setting-list-empty">
                            None. A notice you answer with "Don't Show Again" is listed here.
                          </div>
                        {/each}
                      </div>
                    {/if}
                  </div>
                </div>
              </div>
            {/each}
          </div>
        {/each}
      </div>
    </div>
  </div>
</div>

{#if filterMenu}
  <Menu
    entries={[
      { label: 'Modified', run: () => addFilter('@modified') },
      'separator',
      { label: 'Setting ID...', run: () => addFilter('@id:') },
    ]}
    x={filterMenu.x}
    y={filterMenu.y}
    alignRight
    passEscape
    onclose={() => (filterMenu = null)}
  />
{/if}

{#if menu}
  <Menu
    entries={menuEntries(menu.row)}
    x={menu.x}
    y={menu.y}
    atPointer={menu.atPointer}
    passEscape
    onclose={() => {
      menu = null;
      tree?.focus({ preventScroll: true });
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
  /* Its count and buttons at the right end (settingsEditor2.css:41-70): the buttons 22 px, 1 px from the box's edge;
     the count 10 px, in the description colour, 3 px from Clear; the text stops 14 px short of the count. */
  .search-container {
    display: flex;
    align-items: center;
  }
  .search-container input {
    flex: 1;
    margin-right: 14px;
  }
  .search-container-widgets {
    display: flex;
    align-items: center;
    margin-right: -6px;
  }
  /* (VS Code's count badge, `.monaco-count-badge.long`: at least 18 px, its own line height) */
  .settings-count-widget {
    display: inline-block;
    box-sizing: border-box;
    min-width: 19px;
    min-height: 18px;
    margin-right: 3px;
    padding: 2px 4px 3px;
    font-size: 10px;
    line-height: normal;
    color: var(--fg-description);
    white-space: nowrap;
  }
  .settings-count-widget:empty {
    visibility: hidden;
  }
  .search-container-widgets .icon-button {
    color: var(--fg-icon); /* (icon.foreground, as every workbench codicon: checked live) */
  }
  .search-container-widgets .icon-button:disabled {
    color: var(--fg-disabled);
    cursor: default;
  }
  /* "No Settings Found" (settingsEditor2.css:162-170, 207): 20 px down, 24 px in, the editor's text colour. */
  .no-results-message {
    margin-top: 6px;
    padding: 0 24px;
    line-height: 18.2px;
    color: var(--editor-fg);
  }
  .no-results-message .link {
    color: var(--fg-link);
    text-decoration: underline;
    cursor: pointer;
  }
  /* The tabs: pills (app.css .pill-tab), no line under the row; a game's long name is cut. */
  .settings-tabs-widget {
    display: flex;
    gap: 4px;
    min-width: 0;
    height: 22px;
  }
  .settings-tabs-widget .pill-tab {
    display: flex;
    white-space: pre;
    min-width: 0;
  }
  .pill-name {
    overflow: hidden;
    text-overflow: ellipsis;
  }
  .settings-header-controls {
    display: flex;
    height: 24px; /* (VS Code's action bar row: 24 px, the pill 22) */
    margin-top: 10px;
  }
  /* The table of contents and the settings, 14 px under the header (measured live in 1.150). */
  .settings-halves {
    flex: 1;
    min-height: 0;
    position: relative;
    display: flex;
    margin-top: 14px;
  }
  /* (its rows 22 px, 24 px in, the text 30 px further: VS Code's tree leaves room for a fold mark there) */
  .settings-toc-container {
    flex: none;
    position: relative;
  }
  .settings-toc {
    height: 100%;
    margin-left: 24px;
    overflow: hidden auto;
    outline: none;
  }
  .settings-toc-entry {
    height: 22px;
    line-height: 22px;
    padding-left: 30px;
    border-radius: var(--radius-s);
    white-space: nowrap;
    overflow: hidden;
    text-overflow: ellipsis;
    cursor: pointer;
  }
  .settings-toc-entry:hover {
    /* (settings.settingsHeaderHoverForeground: the headings' colour at 70 %) */
    color: color-mix(in srgb, var(--settings-header-fg) 70%, transparent);
  }
  .settings-toc-entry.selected {
    font-weight: bold;
    color: var(--settings-header-fg);
  }
  .settings-toc:focus-visible .settings-toc-entry.selected,
  .settings-toc:focus .settings-toc-entry.selected {
    outline: 1px solid var(--focus);
    outline-offset: -1px;
  }
  .settings-toc-count {
    margin-left: 3px;
    opacity: 0.8;
  }
  .split-sash {
    position: absolute;
    top: 0;
    bottom: 0;
    right: -2px;
    z-index: 2;
    display: flex;
  }
  /* The rows (settingsEditor2.css:172, 395-470): 24 px at the sides, 33 px on the left without the table of contents
     (room for the gear); each row 12 px 14 px 18 px inside, 6 px corners (Modern UI). */
  .settings-body {
    flex: 1;
    min-width: 0;
    position: relative;
    overflow: hidden auto; /* (the list scrolls here, under the header: not the editor, which a focus would move) */
  }
  /* A category's heading: 42 px, 26 px semibold; it stays at the top while its settings scroll (VS Code's sticky
     scroll), in the page's own colour. */
  .settings-group-title {
    position: sticky;
    top: 0;
    z-index: 1;
    box-sizing: border-box;
    height: 42px;
    max-width: 1400px;
    margin: 0 auto;
    padding: 10px 34px 10px 39px;
    font-size: 26px;
    font-weight: 600;
    line-height: 18.2px;
    color: var(--settings-header-fg);
    background: var(--editor-bg);
    cursor: default;
  }
  .narrow .settings-group-title {
    padding-left: 48px;
  }
  .settings-tree:focus {
    outline: none;
  }
  .setting-item {
    max-width: 1400px;
    margin: auto;
    box-sizing: border-box;
    padding: 0 24px;
    scroll-margin-top: 42px; /* (its heading lies over the first of what scrolls) */
    line-height: 1.4em;
    cursor: default;
  }
  .narrow .setting-item {
    padding-left: 33px;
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
  /* The list widget (settingsWidgets.css): a 1 px inset, rows 24 px, the text 2 px in and 40 px clear of the
     actions; hover in the list's hover colour, the selected row in the active selection colours with the focus ring
     while it has the focus, the inactive selection colour when not. The actions (16 x 20, 2 px padding, 4 px corners)
     show on the hovered or selected row, at its right end, 2 px apart. */
  .setting-list-widget {
    flex: 1;
    min-width: 0;
    padding: 1px;
    margin-bottom: 1px;
  }
  .setting-list-row {
    position: relative;
    display: flex;
    max-height: 24px;
  }
  .setting-list-row:hover {
    background: var(--list-hover);
  }
  .setting-list-row.selected:focus {
    color: var(--list-selected-fg);
    background: var(--list-selected);
    outline: 1px solid var(--focus);
    outline-offset: -1px;
  }
  .setting-list-row.selected:not(:focus) {
    background: var(--list-selected-inactive);
  }
  .setting-list-value {
    flex: 1;
    min-width: 0;
    box-sizing: border-box;
    margin: 0 3px 0 2px;
    padding-right: 40px;
    line-height: 24px;
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
  }
  .setting-list-actions {
    display: none;
    position: absolute;
    right: 0;
    top: 0;
    height: 24px;
    align-items: center;
  }
  .setting-list-row:hover .setting-list-actions,
  .setting-list-row.selected .setting-list-actions {
    display: flex;
  }
  .setting-list-actions .action-label {
    width: 20px;
    height: 24px;
    padding: 2px;
    margin-right: 2px;
    display: flex;
    align-items: center;
    justify-content: center;
    color: inherit;
    border-radius: var(--radius-s);
  }
  .setting-list-actions .action-label:hover {
    background: var(--toolbar-hover);
  }
  .setting-list-empty {
    margin: 0 3px 0 2px;
    line-height: 24px;
    color: var(--fg-description);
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
  /* A boolean setting (settingsEditor2.css:648-674): no value row, 26 px below; the 18 px checkbox 9 px before the
     description, its tick hidden while off; the description toggles it too. */
  .setting-item-contents.bool {
    padding-bottom: 26px;
  }
  .bool > .setting-item-value {
    display: none;
  }
  .bool.is-configured > .setting-item-modified-indicator {
    bottom: 23px;
  }
  .setting-item-value-description {
    display: flex;
    margin-top: -1px; /* (the description's -1 px, which VS Code's block row takes over) */
    cursor: pointer;
  }
  .setting-item-value-description.off {
    cursor: default;
  }
  .off .setting-value-checkbox {
    opacity: 0.4;
  }
  /* Why a setting of the game can't be changed now, and what else to know about it. */
  .setting-item-why,
  .setting-item-hint {
    margin-top: 6px;
    color: var(--fg-description);
  }
  .setting-item-why {
    margin-left: 27px; /* (under the description, past the checkbox) */
  }
  .setting-item-hint .link {
    color: var(--fg-link);
    text-decoration: underline;
    cursor: pointer;
  }
  /* A button or a color, with what it is set to beside it. */
  .placed {
    display: flex;
    flex-wrap: wrap;
    align-items: center;
    gap: 8px 10px;
    min-width: 0;
  }
  .setting-now {
    user-select: text;
    overflow-wrap: anywhere;
  }
  .placed input[type='color'] {
    width: 44px;
    height: 26px;
    padding: 2px;
    box-sizing: border-box;
    border: 1px solid var(--dropdown-border);
    border-radius: var(--radius-s);
    background: transparent;
    cursor: pointer;
  }
  .setting-item-value-description .setting-item-description {
    flex: 1;
    margin-top: 0;
  }
  .setting-value-checkbox {
    --checkbox-size: 18px;
    margin-right: 9px;
  }
  .setting-value-checkbox .unchecked::before {
    opacity: 0;
  }
</style>
