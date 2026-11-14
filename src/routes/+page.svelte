<script lang="ts">
  /*
   * The window: puts the parts together and holds the app's state. The game's data comes from the core (commands.rs);
   * every change goes to the core, which saves it and answers with the new view, so what shows is what is saved.
   */
  import { invoke } from '@tauri-apps/api/core';
  import { getVersion } from '@tauri-apps/api/app';
  import { getCurrentWindow } from '@tauri-apps/api/window';
  import ActivityBar from '$lib/components/ActivityBar.svelte';
  import Breadcrumbs from '$lib/components/Breadcrumbs.svelte';
  import EditorTabs from '$lib/components/EditorTabs.svelte';
  import type { MenuEntry } from '$lib/components/Menu.svelte';
  import ModList from '$lib/components/ModList.svelte';
  import Notifications from '$lib/components/Notifications.svelte';
  import QuickInput from '$lib/components/QuickInput.svelte';
  import Sash from '$lib/components/Sash.svelte';
  import SideBar from '$lib/components/SideBar.svelte';
  import StatusBar from '$lib/components/StatusBar.svelte';
  import TitleBar from '$lib/components/TitleBar.svelte';
  import Welcome from '$lib/components/Welcome.svelte';
  import { hover } from '$lib/hover';
  import { log } from '$lib/log';
  import type { Candidate, Game, GameView, Notice, PickItem, Tab, View } from '$lib/types';

  let notices = $state<Notice[]>([]);
  let games = $state<Game[]>([]);
  /** The open game's mod list, or null while no game is set up. */
  let current = $state<GameView | null>(null);
  let loading = $state(true);

  /** Calls a core command; a failure becomes an error notification (and is logged by the core). */
  async function call<T>(command: string, args?: Record<string, unknown>): Promise<T | null> {
    try {
      return await invoke<T>(command, args);
    } catch (e) {
      notices = [...notices, { id: `error-${Date.now()}`, message: String(e), suggestion: '', error: true }];
      return null;
    }
  }

  async function refresh() {
    games = (await call<Game[]>('games')) ?? [];
    const name = current?.game.name ?? games[0]?.name;
    current = name ? await call<GameView>('game_view', { game: name }) : null;
    loading = false;
  }

  // The window lost focus: the title bar and frame dim, as VS Code's do (app.css, :root.window-inactive).
  $effect(() => {
    const off = getCurrentWindow().onFocusChanged(({ payload: focused }) =>
      document.documentElement.classList.toggle('window-inactive', !focused),
    );
    return () => {
      off.then((f) => f());
    };
  });

  // At start: where Stroma.exe was put (notices, once until dismissed), and the games.
  $effect(() => {
    invoke<Notice[]>('workspace_notices')
      .then((found) => (notices = [...notices, ...found]))
      .catch((e) => log.warn(`workspace notices: ${e}`));
    refresh();
  });

  // --- The mod list's edits (each answers with the saved view)
  async function edit(command: string, args: Record<string, unknown>) {
    if (!current) return;
    const next = await call<GameView>(command, { game: current.game.name, ...args });
    if (next) current = next;
  }

  // --- Quick input: adding a game, naming and deleting profiles
  let quickOpen = $state(false);
  let quickTitle = $state('');
  let quickPlaceholder = $state('');
  let quickItems = $state<PickItem[] | null>(null);
  let quickValue = $state('');
  let quickValidate = $state<((v: string) => string | null) | undefined>(undefined);
  let quickPick = $state<((item: PickItem) => void) | undefined>(undefined);
  let quickSubmit = $state<((value: string) => void) | undefined>(undefined);

  function openQuick(o: {
    title?: string;
    placeholder: string;
    items?: PickItem[];
    value?: string;
    validate?: (v: string) => string | null;
    pick?: (item: PickItem) => void;
    submit?: (value: string) => void;
  }) {
    quickTitle = o.title ?? '';
    quickPlaceholder = o.placeholder;
    quickItems = o.items ?? null;
    quickValue = o.value ?? '';
    quickValidate = o.validate;
    quickPick = o.pick;
    quickSubmit = o.submit;
    quickOpen = true;
  }

  async function addGame() {
    const found = await call<Candidate[]>('game_candidates');
    if (!found) return;
    openQuick({
      placeholder: found.length ? 'Pick a game to add' : 'No installed Steam games found',
      items: found.map((c) => ({
        id: String(c.appId),
        label: c.name,
        description: c.managed ? 'Added' : c.supported ? 'Supported' : undefined,
        disabled: c.managed,
      })),
      pick: async (item) => {
        const game = await call<Game>('add_game', { appId: Number(item.id) });
        if (!game) return;
        games = (await call<Game[]>('games')) ?? games;
        current = await call<GameView>('game_view', { game: game.name });
      },
    });
  }

  /** The command center: Stroma's commands in the quick pick (VS Code opens Quick Open there). */
  function commands() {
    const list: { item: PickItem; run: () => void }[] = [
      { item: { id: 'add-game', label: 'Add a Game...' }, run: addGame },
      ...(current ? [{ item: { id: 'new-profile', label: 'New Profile...' }, run: newProfile }] : []),
      {
        item: { id: 'toggle-sidebar', label: 'Toggle Primary Side Bar', description: 'Ctrl+B' },
        run: () => (sidebarVisible = !sidebarVisible),
      },
    ];
    openQuick({
      placeholder: 'Type the name of a command to run.',
      items: list.map((c) => c.item),
      pick: (item) => list.find((c) => c.item.id === item.id)?.run(),
    });
  }

  const BAD_NAME = /[<>:"/\\|?*]/;
  function profileName(taken: string[], keep?: string) {
    return (v: string) => {
      const name = v.trim();
      if (!name) return 'Give it a name.';
      if (BAD_NAME.test(name)) return 'A name can\'t contain < > : " / \\ | ? or *.';
      if (taken.some((t) => t.toLowerCase() === name.toLowerCase() && t !== keep)) return `"${name}" exists already.`;
      return null;
    };
  }

  function newProfile() {
    if (!current) return;
    const from = current.game.profile;
    openQuick({
      title: 'New Profile',
      placeholder: `Name of the new profile (a copy of ${from})`,
      validate: profileName(current.profiles.map((p) => p.name)),
      submit: (name) => edit('create_profile', { name, copyOf: from }),
    });
  }

  function renameProfile(old: string) {
    if (!current) return;
    openQuick({
      title: `Rename ${old}`,
      placeholder: 'New name',
      value: old,
      validate: profileName(
        current.profiles.map((p) => p.name),
        old,
      ),
      submit: (name) => name !== old && edit('rename_profile', { old, new: name }),
    });
  }

  function deleteProfile(profile: string) {
    openQuick({
      title: `Delete the profile ${profile}? Its load order goes; the mods themselves stay.`,
      placeholder: 'Delete or cancel',
      items: [
        { id: 'delete', label: `Delete ${profile}` },
        { id: 'cancel', label: 'Cancel' },
      ],
      pick: (item) => item.id === 'delete' && edit('delete_profile', { profile }),
    });
  }

  // --- Layout
  let view = $state<View>('mods');
  let sidebarVisible = $state(true);
  /** The side bar's width: VS Code's default 300 and minimum 170 (sidebarPart.ts, layout.ts); the editor keeps room. */
  const SIDEBAR_DEFAULT = 300;
  let sidebarWidth = $state(SIDEBAR_DEFAULT);
  let windowWidth = $state(window.innerWidth);
  const tabs = $derived<Tab[]>(
    current
      ? [{ id: 'modlist', label: 'Mod List', icon: 'layers' }]
      : [{ id: 'welcome', label: 'Welcome', icon: 'home' }],
  );
  let tabsState = $state<Tab[]>([]);
  let activeTab = $state('modlist');
  $effect(() => {
    tabsState = tabs;
    activeTab = tabs[0].id;
  });

  // Back/forward through the tabs shown, like VS Code's editor history. Closed tabs are skipped.
  let history = $state<string[]>([]);
  let historyPos = $state(0);
  $effect(() => {
    if (activeTab !== history[historyPos]) {
      history = [...history.slice(0, historyPos + 1), activeTab];
      historyPos = history.length - 1;
    }
  });
  function step(direction: -1 | 1) {
    for (let i = historyPos + direction; i >= 0 && i < history.length; i += direction) {
      if (tabsState.some((t) => t.id === history[i])) {
        historyPos = i;
        activeTab = history[i];
        return;
      }
    }
  }
  const isOpen = (id: string) => tabsState.some((t) => t.id === id);
  const canGoBack = $derived(history.slice(0, historyPos).some(isOpen));
  const canGoForward = $derived(history.slice(historyPos + 1).some(isOpen));

  /** App shortcuts. The browser's own (F5, Ctrl+F, ...) are off in the core (desktop.rs). */
  function onKeydown(e: KeyboardEvent) {
    const key = e.key.toLowerCase();
    if (e.ctrlKey && !e.shiftKey && !e.altKey && key === 'b') {
      e.preventDefault();
      sidebarVisible = !sidebarVisible;
    } else if (import.meta.env.DEV && (e.key === 'F12' || (e.ctrlKey && e.shiftKey && key === 'i'))) {
      e.preventDefault();
      invoke('open_devtools');
    }
  }

  // --- The menu bar
  let modList = $state<ModList>();
  async function about() {
    const version = await getVersion().catch(() => '?');
    notices = [
      ...notices,
      { id: `about-${Date.now()}`, message: `Stroma ${version}`, suggestion: 'Mod manager.', info: true },
    ];
  }
  const menus = $derived<{ label: string; key: number; entries: MenuEntry[] }[]>([
    {
      label: 'File',
      key: 0,
      entries: [
        { label: 'Add a Game...', run: addGame },
        'separator',
        { label: 'Exit', keybinding: 'Alt+F4', run: () => getCurrentWindow().close() },
      ],
    },
    {
      label: 'Edit',
      key: 0,
      entries: [{ label: 'Find', keybinding: 'Ctrl+F', disabled: !current, run: () => modList?.openFind() }],
    },
    {
      label: 'Mods',
      key: 0,
      entries: [
        { label: 'New Profile...', disabled: !current, run: newProfile },
        { label: 'Refresh', run: refresh },
      ],
    },
    {
      label: 'View',
      key: 0,
      entries: [
        { label: 'Command Palette...', run: commands },
        'separator',
        {
          label: 'Primary Side Bar',
          keybinding: 'Ctrl+B',
          checked: sidebarVisible,
          run: () => (sidebarVisible = !sidebarVisible),
        },
      ],
    },
    { label: 'Help', key: 0, entries: [{ label: 'About Stroma', run: about }] },
  ]);

  // The status bar is VS Code's "no folder open" purple until a game is set up, then its blue (app.css, has-game).
  $effect(() => {
    document.documentElement.classList.toggle('has-game', current !== null);
  });

  const mods = $derived(current?.entries.filter((e) => !e.isSeparator) ?? []);
  const enabled = $derived(mods.filter((m) => m.enabled).length);
  const gameLabel = $derived(
    current ? `${current.game.name}${current.game.buildId ? ` (build ${current.game.buildId})` : ''}` : 'No game',
  );
</script>

<svelte:window onkeydown={onKeydown} bind:innerWidth={windowWidth} />

<Notifications bind:notices />
<QuickInput
  bind:open={quickOpen}
  bind:value={quickValue}
  title={quickTitle}
  placeholder={quickPlaceholder}
  items={quickItems}
  validate={quickValidate}
  onpick={quickPick}
  onsubmit={quickSubmit}
/>

<div class="app">
  <TitleBar
    bind:sidebarVisible
    {canGoBack}
    {canGoForward}
    label={current?.game.name ?? 'Search'}
    onback={() => step(-1)}
    onforward={() => step(1)}
    onsearch={commands}
    {menus}
  />
  <div class="body">
    <ActivityBar bind:active={view} bind:sidebarVisible />
    {#if sidebarVisible}
      <SideBar
        profiles={current?.profiles ?? []}
        activeProfile={current?.game.profile ?? ''}
        width={sidebarWidth}
        onswitch={(profile) => edit('switch_profile', { profile })}
        onnewprofile={newProfile}
        onrenameprofile={renameProfile}
        ondeleteprofile={deleteProfile}
        onaddgame={addGame}
        onrefresh={refresh}
      />
    {/if}
    <!-- (kept while the side bar is hidden: dragging it out opens the side bar again, as in VS Code) -->
    <Sash
      bind:size={sidebarWidth}
      collapsed={!sidebarVisible}
      oncollapse={(hidden) => (sidebarVisible = !hidden)}
      min={170}
      max={Math.max(170, windowWidth - 600)}
      defaultSize={SIDEBAR_DEFAULT}
      label="side bar"
    />
    <main class="editor">
      <EditorTabs bind:tabs={tabsState} bind:active={activeTab}>
        {#snippet actions()}
          {#if current}
            <!-- VS Code puts Run here; launching comes with the game support (milestone M3). -->
            <button
              aria-label="Launch {current.game.name}"
              use:hover={{ text: `Launch ${current.game.name}` }}
              onclick={() => log.info(`launch requested: ${current?.game.name} (not wired yet)`)}
            >
              <span class="codicon codicon-play"></span>
            </button>
          {/if}
        {/snippet}
      </EditorTabs>
      {#if current && activeTab === 'modlist'}
        <Breadcrumbs
          items={[{ label: current.game.name }, { label: current.game.profile }, { label: 'Mod List', icon: 'layers' }]}
        />
        <ModList
          bind:this={modList}
          entries={current.entries}
          ontoggle={(name, on) => edit('set_mod_enabled', { name, enabled: on })}
          onmove={(from, to) => edit('move_entry', { from, to })}
        />
      {:else if !current && !loading}
        <Welcome onaddgame={addGame} />
      {/if}
    </main>
  </div>
  <StatusBar
    profile={current?.game.profile ?? '—'}
    game={gameLabel}
    {enabled}
    total={mods.length}
    conflicts={0}
    updates={0}
  />
</div>

<style>
  /* The shell shows between the parts, each a card on it (floatingPanels.css:24-29): 4 px at the sides and above the
     status bar, none under the title bar. The activity bar and the side bar are cards of their own. */
  .app {
    height: 100vh;
    display: flex;
    flex-direction: column;
    background: var(--shell);
  }
  .body {
    flex: 1;
    display: flex;
    min-height: 0;
    padding: 0 var(--gutter) var(--gutter);
  }
  /* The editor card (modernUI/editorBorder.css): a real 1 px border, 8 px corners. */
  .editor {
    position: relative;
    flex: 1;
    min-width: 0;
    display: flex;
    flex-direction: column;
    background: var(--editor-bg);
    border: 1px solid var(--surface-border);
    border-radius: var(--radius-l);
    overflow: hidden;
  }
</style>
