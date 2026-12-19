<script lang="ts">
  /*
   * The workbench: puts the window's parts together and holds the app's state. The game's data comes from the core (commands/);
   * every change goes to the core, which saves it and answers with the new view, so what shows is what is saved.
   * Every action is a command (lib/commands.ts), defined once below: the menus, the command palette and the keyboard
   * all take it from there.
   */
  import { Channel, invoke } from '@tauri-apps/api/core';
  import { getVersion } from '@tauri-apps/api/app';
  import { listen } from '@tauri-apps/api/event';
  import { getCurrentWindow } from '@tauri-apps/api/window';
  import { getCurrentWebview } from '@tauri-apps/api/webview';
  import { onMount, tick, untrack } from 'svelte';
  import { placeView, viewDrag, type PanePart, type ViewDragged, type ViewDrop } from '$lib/viewdrag.svelte';
  import {
    containerOf,
    defaultLayout,
    isBuiltIn,
    isMovable,
    locationOf,
    moveContainer,
    movableViews,
    moveViews,
    newContainer,
    restoreLayout,
    savedLayout,
    type Layout,
    type Location,
  } from '$lib/views';
  import ViewPanes from '$lib/components/ViewPanes.svelte';
  import ActivityBar from '$lib/components/ActivityBar.svelte';
  import Breadcrumbs from '$lib/components/Breadcrumbs.svelte';
  import EditorTabs from '$lib/components/EditorTabs.svelte';
  import KeyboardShortcutsEditor from '$lib/components/KeyboardShortcutsEditor.svelte';
  import Modal from '$lib/components/Modal.svelte';
  import StorageEditor from '$lib/components/StorageEditor.svelte';
  import { modPageOf } from '$lib/bbcode';
  import { copyText } from '$lib/dom';
  import { isTextFile } from '$lib/textfiles';
  import InstallDialog from '$lib/components/InstallDialog.svelte';
  import FomodDialog from '$lib/components/FomodDialog.svelte';
  import SortFiles from '$lib/components/SortFiles.svelte';
  import ModList from '$lib/components/ModList.svelte';
  import ConflictsTree from '$lib/components/ConflictsTree.svelte';
  import ToolStart from '$lib/components/ToolStart.svelte';
  import ToolsView from '$lib/components/ToolsView.svelte';
  import CollectionsView from '$lib/components/CollectionsView.svelte';
  import CollectionPage from '$lib/components/CollectionPage.svelte';
  import ExplorerTree from '$lib/components/ExplorerTree.svelte';
  import { fileCount, packedWinners, shownPath, type ConflictRow, type FileRow, type LocationRow } from '$lib/tree';
  import Notifications from '$lib/components/Notifications.svelte';
  import { NotificationsModel } from '$lib/notifications.svelte';
  import { bytes, currentFiles, nameProblem, plural } from '$lib/format';
  import { collectionChanges } from '$lib/collections';
  import OutputActions from '$lib/components/OutputActions.svelte';
  import OutputView from '$lib/components/OutputView.svelte';
  import ModPage from '$lib/components/ModPage.svelte';
  import ModWindow from '$lib/components/ModWindow.svelte';
  import NexusTab from '$lib/components/NexusTab.svelte';
  import Panel from '$lib/components/Panel.svelte';
  import QuickInput from '$lib/components/QuickInput.svelte';
  import Sash from '$lib/components/Sash.svelte';
  import SettingsEditor from '$lib/components/SettingsEditor.svelte';
  import Dialog from '$lib/components/Dialog.svelte';
  import ApiKeyForm from '$lib/components/ApiKeyForm.svelte';
  import AccountTiers from '$lib/components/AccountTiers.svelte';
  import Banner from '$lib/components/Banner.svelte';
  import SideBar from '$lib/components/SideBar.svelte';
  import StatusBar from '$lib/components/StatusBar.svelte';
  import TitleBar from '$lib/components/TitleBar.svelte';
  import ReleaseNotes from '$lib/components/ReleaseNotes.svelte';
  import { age, changelogSection, isMajorMinorUpdate, releaseDate } from '$lib/markdown';
  import CHANGELOG from '../../../CHANGELOG.md?raw';
  import Menu from '$lib/components/Menu.svelte';
  import { contextMenu } from '$lib/contextmenu.svelte';
  import Home from '$lib/components/Home.svelte';
  import { HOME_ORDERS, HOME_VIEWS, launchProblem, ordered } from '$lib/home';
  import {
    BY_PRIORITY,
    COLUMN_IDS,
    COLUMNS,
    DEFAULT_COLUMNS,
    shownColumns,
    toggleColumn,
    type Flags,
    type Sort,
  } from '$lib/modcolumns';
  import GameCheck from '$lib/components/GameCheck.svelte';
  import GameRunning from '$lib/components/GameRunning.svelte';
  import Onboarding from '$lib/components/Onboarding.svelte';
  import { menuEntry, paletteItems, ShortcutDispatcher, shownKey, type Command } from '$lib/commands';
  import { findHistory, TabHistory } from '$lib/history.svelte';
  import { hover } from '$lib/hover';
  import { pressOf, resolve, type KeybindingEdit, type UserKeybinding } from '$lib/keybindings';
  import { log } from '$lib/log';
  import { OutputState } from '$lib/output.svelte';
  import { WindowProgress, type ProgressTask } from '$lib/progress.svelte';
  import { choose, confirm, unlisten, windowReady } from '$lib/tauri';
  import type {
    AccountView,
    Tool,
    ToolsList,
    NexusLimits,
    NexusLinks,
    ActivityBadge,
    ModUpdates,
    ModListState,
    Candidate,
    CollectionCard,
    CollectionDetails,
    CollectionsFound,
    CollectionMember,
    CollectionMemberState,
    CollectionPlan,
    InstalledCollection,
    ModConflicts,
    GamePlace,
    Choice,
    ColorTheme,
    Download,
    DownloadUpdate,
    DownloadsView,
    TrackedMod,
    TextView,
    Entry,
    FileView,
    ModWindowTab,
    NexusSubTab,
    ModFile,
    Game,
    GameUpdate,
    GameView,
    HomeGame,
    InstallReport,
    MenuBarMenu,
    NexusFound,
    NexusPage,
    MenuEntry,
    ModalPlace,
    Notice,
    PartsView,
    PendingInstall,
    FomodAnswer,
    FomodQuestion,
    FomodState,
    PanelAlignment,
    PickItem,
    QuickRequest,
    Severity,
    SettingInfo,
    SettingsView,
    SettingValues,
    Tab,
    TitleBarShown,
    UiState,
    UpdateState,
    VanillaReport,
    GameCheckState,
    VersionUpdate,
    RunningGame,
    LibraryView,
    LocatedFolder,
    Place,
    GameSizes,
    StorageGame,
  } from '$lib/types';
  import { unmet, type Requirement, type RequirementAction } from '$lib/types';

  // --- Notifications (the toasts, the centre and the bell share one model)
  const notifications = new NotificationsModel();
  /** The bell's place by the notifications' position (notificationsStatus.ts: the title bar's at the top right). */
  const BELL_SIDE = { 'bottom-right': 'right', 'bottom-left': 'left', 'top-right': null } as const;
  let noticeCount = 0;

  /** Shows a notification of the interface's own. The core's errors are phrases in lower case (they also go into
   *  log lines): shown, they start with a capital, as every notification does. */
  function notify(severity: Severity, message: string, suggestion = '', action?: Notice['action'], mods?: string[]) {
    message = message.charAt(0).toUpperCase() + message.slice(1);
    notifications.add({ id: `ui-${++noticeCount}`, message, suggestion, severity, action, mods });
  }

  // --- Updates (the core's update.rs, VS Code's update service): the title bar's button, the Manage gear's badge and
  // its menu entry follow the core's state (`update-state` events).
  let update = $state<UpdateState>({ state: 'none' });
  /** Whether this build looks for updates (and `update-mode` isn't none): the Manage menu offers the check then. */
  let updatesEnabled = $state(false);
  /** "Developer: Simulate Update" is driving the button (nothing is downloaded or installed). */
  let simulatedUpdate = false;

  async function loadUpdateState() {
    const view = await call<{ state: UpdateState; enabled: boolean }>('update_state');
    if (view && !simulatedUpdate) {
      update = view.state;
      updatesEnabled = view.enabled;
    }
  }
  $effect(() => {
    loadUpdateState();
    return unlisten(
      listen<UpdateState>('update-state', (e) => {
        if (!simulatedUpdate) update = e.payload;
      }),
    );
  });

  /** "Check for Updates...": finding none, the core says so in Windows' dialog. */
  function checkForUpdates() {
    invoke('check_for_updates').catch((e) => notify('error', String(e)));
  }

  /** The update button: download what is available, or restart into what is ready. */
  function onupdate() {
    if (simulatedUpdate) return simulateStep();
    if (update.state === 'available') invoke('download_update').catch((e) => notify('error', String(e)));
    else if (update.state === 'ready') invoke('restart_to_update').catch((e) => notify('error', String(e)));
  }

  /** The simulation's steps: it downloads over three seconds and installs nothing. */
  function simulateStep() {
    if (update.state === 'available') {
      update = { state: 'downloading', progress: 0 };
      const timer = window.setInterval(() => {
        if (update.state !== 'downloading') clearInterval(timer);
        else if (update.progress >= 100) {
          clearInterval(timer);
          update = { state: 'ready' };
        } else update = { state: 'downloading', progress: update.progress + 5 };
      }, 150);
    } else if (update.state === 'ready') {
      update = { state: 'restarting' };
      window.setTimeout(() => {
        update = { state: 'none' };
        simulatedUpdate = false;
        notify('info', 'Simulated update finished: nothing was installed.');
      }, 2000);
    }
  }

  /** What the title bar's button shows (updateTitleBarEntry.ts): an update from the moment it is found, its download
   *  included (VS Code hides a background one; on a slow connection that left an update found and nothing to see).
   *  Checks stay out of sight. Nothing when `update-title-bar` is off (below). */
  const titleUpdate = $derived<UpdateState>(update.state === 'checking' ? { state: 'none' } : update);

  /** The Manage gear's badge (update.ts updateBadge). */
  const updateBadge = $derived.by((): ActivityBadge | null => {
    switch (update.state) {
      case 'available':
      case 'ready':
        return { kind: 'number', description: 'New Stroma update available.' };
      case 'checking':
        return { kind: 'progress', description: 'Checking for Stroma updates...' };
      case 'downloading':
        return { kind: 'progress', description: 'Downloading Stroma update...' };
      case 'restarting':
        return { kind: 'progress', description: 'Updating Stroma...' };
      default:
        return null;
    }
  });

  /** The update entry of the Manage and Help menus (update.ts's global activity actions; its Help menu's). */
  const updateEntry = $derived.by((): MenuEntry | null => {
    if (!updatesEnabled && !simulatedUpdate) return null;
    switch (update.state) {
      case 'none':
        return { label: 'Check for Updates...', run: checkForUpdates };
      case 'checking':
        return { label: 'Checking for Updates...', disabled: true, run: () => {} };
      case 'available':
        return { label: 'Download Update (1)', run: onupdate };
      case 'downloading':
        return { label: 'Downloading Update...', disabled: true, run: () => {} };
      case 'ready':
        return { label: 'Restart to Update (1)', run: onupdate };
      case 'restarting':
        return { label: 'Installing Update...', disabled: true, run: () => {} };
    }
  });

  // --- Work in the background (the core's progress.rs: 7-Zip being set up): the status bar's progress item.
  const progress = new WindowProgress();
  $effect(() => {
    invoke<ProgressTask[]>('progress_tasks').then(
      (tasks) => progress.set(tasks),
      () => {},
    );
    return unlisten(listen<ProgressTask[]>('progress', (e) => progress.set(e.payload)));
  });

  // --- The core's data
  let games = $state<Game[]>([]);
  // A profile's tab (#29): an editor tab is one game's profile, as a file's tab in VS Code; each keeps its view.
  const PROFILE_TAB = 'profile:';
  /** A profile tab's id: its game and its profile (`|` can't be in a folder's name). */
  const profileTabId = (game: string, profile: string) => `${PROFILE_TAB}${game}|${profile}`;
  /** The game and profile of a profile tab's id; null for the other tabs. */
  function profileOf(id: string): { game: string; profile: string } | null {
    if (!id.startsWith(PROFILE_TAB)) return null;
    const bar = id.lastIndexOf('|');
    return { game: id.slice(PROFILE_TAB.length, bar), profile: id.slice(bar + 1) };
  }
  /** The views of the open profiles (and the one shown without a tab), by tab id. */
  let views = $state<Record<string, GameView>>({});
  /** The profile shown: the active tab's, or the last one shown while another kind of tab is in front (the side bar
   *  and the status bar keep showing its game). */
  let profileTab = $state('');
  /** The shown profile's mod list, or null while no game is set up. */
  const current = $derived<GameView | null>(views[profileTab] ?? null);
  /** Whether a game is set up (not with every edit or tab, as `current` changes). */
  const hasGame = $derived(games.length > 0);
  let loading = $state(true);

  /** Calls a core command; a failure becomes an error notification (and is logged by the core). */
  async function call<T>(command: string, args?: Record<string, unknown>): Promise<T | null> {
    try {
      return await invoke<T>(command, args);
    } catch (e) {
      notify('error', String(e));
      return null;
    }
  }

  /** How many views have been asked for: an answer shows only if it is the latest (answers may arrive out of order). */
  let viewsAsked = 0;

  // --- Settings (Settings.toml): the values the interface follows, the defaults and the list the Settings page shows
  /** Until the core answers: the defaults (as the core's own). */
  const SETTINGS_BEFORE_READ: SettingValues = {
    'color-theme': 'dark-plus',
    'startup-editor': 'home',
    'home-view': 'banners',
    'home-order': 'recent',
    'update-mode': 'default',
    'update-show-release-notes': true,
    'update-show-outdated-build-reminder': true,
    'update-title-bar': true,
    'dismissed-notices': [],
    'notifications-position': 'bottom-right',
    'lock-while-running': true,
    'game-notice': true,
    'log-level': 'info',
    'windows-nexus-links': false,
    'windows-archive-menu': false,
  };
  let settings = $state<SettingValues>({ ...SETTINGS_BEFORE_READ });
  /** The settings Settings.toml sets (the Settings page's modified ones). */
  let settingsSet = $state.raw<(keyof SettingValues)[]>([]);
  let settingDefaults = $state<SettingValues>({ ...SETTINGS_BEFORE_READ });
  let settingList = $state.raw<SettingInfo[]>([]);

  /** Reads the settings from the core (at start-up). */
  async function loadSettings() {
    const view = await call<SettingsView>('settings');
    if (!view) return;
    takeSettings(view);
    settingDefaults = view.defaults;
    settingList = view.list;
  }

  /** The settings as the core has them now. */
  function takeSettings(view: SettingsView) {
    settings = view.values;
    settingsSet = view.set;
  }

  /** Something in Settings.toml that doesn't fit, with the button that opens the file to fix it. */
  function showSettingsProblem(problem: string) {
    notify('warning', problem, '', { label: 'Open Settings (TOML)', run: () => call('open_settings_file') });
  }

  // Settings.toml edited outside Stroma: the core reads it again and sends the settings when they changed, and what
  // doesn't fit (once each).
  $effect(() => unlisten(listen<SettingsView>('settings-changed', (e) => takeSettings(e.payload))));
  $effect(() => unlisten(listen<string[]>('settings-problems', (e) => e.payload.forEach(showSettingsProblem))));

  /** Changes a setting: it shows at once and is remembered in Settings.toml (only its line). If the file can't take
   *  it (a mistake in it), the setting shows as it was again, as VS Code shows what the file has. */
  async function changeSetting<K extends keyof SettingValues>(key: K, value: SettingValues[K], asked = false) {
    if (key === 'windows-nexus-links' && value && !asked && !(await mayTakeLinks())) return;
    const was = settings[key];
    settings[key] = value;
    try {
      takeSettings(await invoke<SettingsView>('set_setting', { key, value }));
    } catch (e) {
      settings[key] = was;
      notify('error', String(e));
    }
  }

  /** Shows the core's answer with a game's view in profile tab `tab` (the shown one; its id follows the answer's
   *  profile, as after a rename); a failure (already notified) keeps what shows. */
  async function showView(answer: Promise<GameView | null>, tab = profileTab) {
    const asked = ++viewsAsked;
    const view = await answer;
    if (!view) return;
    const id = profileTabId(view.game.id, view.game.profile);
    const { [tab]: _old, ...others } = views;
    views = { ...(id === tab ? views : others), [id]: view };
    if (id !== tab) {
      tabs = tabs.map((t) => (t.id === tab ? { ...t, id } : t));
      if (activeTab === tab) activeTab = id;
    }
    checkUpdate(view.game);
    if (asked !== viewsAsked) return;
    profileTab = id;
    void loadConflicts(view.game.id, view.game.profile, asked);
    void loadTools(view.game.id, asked);
  }

  /** The games whose update check ran this session (Refresh runs it again: Steam may have updated one meanwhile). */
  let updateChecked = new Set<string>();
  /** After Steam updated a game (#11, core: games/update.rs): the mods that replace files the update changed, said
   *  once per update; the files are in Output. Nothing to say when no mod touches them (logged). */
  function checkUpdate(game: Game) {
    if (!game.install || updateChecked.has(game.id)) return;
    updateChecked.add(game.id);
    invoke<GameUpdate | null>('game_update', { game: game.id })
      .then((update) => {
        if (!update?.mods.length) return;
        // (the notes the core left on those mods show in the list)
        if (current?.game.id === game.id)
          void showView(call<GameView>('game_view', { game: game.id, profile: current.game.profile }));
        const names = update.mods.map((m) => m.name);
        const mods = names.length === 1 ? '1 mod replaces' : `${names.length} mods replace`;
        notify(
          'warning',
          `${game.name} was updated. ${mods} files the update changed or removed: ${names.join(', ')}.`,
          'Look for updates of these mods, or check that they still work. The mod list marks them until their files change.',
          { label: 'Show Output', run: () => void openView('output') },
        );
      })
      .catch((e) => log.warn(`update check, ${game.name}: ${e}`));
  }

  /** A profile tab's view from the core; its profile gone (deleted outside Stroma), the game's profile in use. */
  async function viewOf(id: string): Promise<GameView | null> {
    const p = profileOf(id);
    if (!p) return null;
    try {
      return await invoke<GameView>('game_view', p);
    } catch (e) {
      log.warn(`profile tab ${id}: ${e}`);
      return call<GameView>('game_view', { game: p.game });
    }
  }

  /** Opens a game's profile in its tab (switching to it when it is open, as VS Code does with a file); a `preview`
   *  takes the preview tab's place. */
  function openProfile(game: string, profile: string, preview = false) {
    const id = profileTabId(game, profile);
    openTab({ id, label: views[id]?.game.name ?? '', icon: 'layers' }, preview);
  }

  // The active tab a profile's: it is the one shown. As it was last until it is read again: what changed meanwhile
  // in another of the game's tabs (a new profile, an installed mod) is in it too.
  $effect(() => {
    const id = activeTab;
    untrack(() => {
      if (!profileOf(id) || id === profileTab) return;
      if (views[id]) profileTab = id;
      void showView(viewOf(id), id);
    });
  });

  // The tabs' titles: the game's name, and the profile after it (dimmed) when the game has another tab open (as VS
  // Code tells files of the same name apart).
  $effect(() => {
    const titled = tabs.map((t) => {
      const p = profileOf(t.id);
      if (!p) return t;
      const label = views[t.id]?.game.name ?? games.find((g) => g.id === p.game)?.name ?? t.label;
      const twin = tabs.some((o) => o !== t && profileOf(o.id)?.game === p.game);
      return { ...t, label, description: twin ? p.profile : undefined };
    });
    untrack(() => {
      if (titled.some((t, i) => t.label !== tabs[i].label || t.description !== tabs[i].description)) tabs = titled;
    });
  });

  /** The open game's conflicts (M4, core: conflicts.rs), read again with every view it shows; none known while a
   *  game isn't installed (only logged: the mod list works without it). */
  let conflicts = $state<ModConflicts[]>([]);
  /** What the core calls the files the game and its mods wrote, as if they were a mod after all others. */
  const OUTPUT = 'Game Output';
  /** How many mods win files of others: the status bar's count. */
  const overwriting = $derived(conflicts.filter((m) => m.wins.length).length);
  let conflictsTree = $state<ConflictsTree>();

  // --- The Tools view (#65, core: library/tools.rs): the game, then the programs the user runs for it, read with its
  // view as its conflicts are.
  let toolsList = $state<ToolsList>({ gameExe: null, tools: [] });
  /** Whose tools `toolsList` holds. */
  let toolsGame = '';
  /** What the Tools view's ▷ and the editor title's run: -1 the game, else a tool's index. */
  let chosenTool = $state(-1);
  let toolsView = $state<ToolsView>();
  /** The editor title's chevron menu is open. */
  let runChoicesOpen = $state(false);
  $effect(() => {
    if (!contextMenu.open) runChoicesOpen = false;
  });
  /** Each mod's counts, for the mod list's flags. */
  const conflictCounts = $derived(
    Object.fromEntries(
      conflicts.map((m) => [m.name, { wins: fileCount(m.wins), loses: fileCount(m.loses), overridden: m.overridden }]),
    ),
  );

  // --- The mod list's table (#53, lib/modcolumns.ts)
  /** Its columns (once for every game) and each profile's folded separators, by tab id (State.toml's mod-list). */
  let listState = $state<ModListState>({ ...DEFAULT_COLUMNS, folded: {} });
  const listColumns = $derived(shownColumns(listState.columns));
  /** Each tab's sorting, until it closes. */
  let sorts = $state<Record<string, Sort>>({});
  /** The shown tab's (by a column since hidden: the load order again). */
  const listSort = $derived.by(() => {
    const sort = sorts[profileTab] ?? BY_PRIORITY;
    return sort.by === 'on' || sort.by === 'name' || listColumns.includes(sort.by) ? sort : BY_PRIORITY;
  });
  const listFolded = $derived(Object.fromEntries((listState.folded[profileTab] ?? []).map((name) => [name, true])));
  /** Keeps a profile's folded separators (those of its list; none: no entry). */
  function setFolded(folded: Record<string, boolean>) {
    const names = Object.keys(folded).filter((name) => folded[name]);
    const { [profileTab]: _, ...others } = listState.folded;
    listState.folded = names.length ? { ...others, [profileTab]: names } : others;
  }
  /** The list's separators. Collapse All / Expand All fold or open them all: the tab's title actions, the menus. */
  const listSeparators = $derived(current?.entries.filter((e) => e.isSeparator).map((e) => e.name) ?? []);
  const allFolded = $derived(listSeparators.every((name) => listFolded[name]));
  const noneFolded = $derived(!listSeparators.some((name) => listFolded[name]));
  const foldAll = (fold: boolean) => setFolded(fold ? Object.fromEntries(listSeparators.map((n) => [n, true])) : {});
  const foldEntries = (): MenuEntry[] => [
    { label: 'Collapse All', keybinding: 'Ctrl+LeftArrow', disabled: allFolded, run: () => foldAll(true) },
    { label: 'Expand All', disabled: noneFolded, run: () => foldAll(false) },
  ];
  /** The columns to tick: the header's right-click menu and View > Mod List Columns. */
  const columnsMenu = (): MenuEntry[] => [
    ...COLUMN_IDS.map((id) => ({
      label: COLUMNS[id].label,
      checked: listColumns.includes(id),
      run: () => (listState.columns = toggleColumn(listColumns, id)),
    })),
    'separator',
    { label: 'Reset Columns', run: () => (listState = { ...listState, ...DEFAULT_COLUMNS }) },
  ];
  /** What each mod's flags say, by name: its update on Nexus Mods (unless its updates are ignored), what to check,
   *  its conflicts, and the account's marks. */
  const modFlags = $derived.by(() => {
    const updates = new Map(
      Object.values(downloadUpdates)
        .filter((u) => u.update.kind === 'available' && u.updates !== 'ignore')
        .map((u) => [u.modName, u.file?.version ?? '']),
    );
    const flags: Record<string, Flags> = {};
    for (const e of current?.entries ?? []) {
      if (e.isSeparator) continue;
      flags[e.name] = {
        update: downloadsGame === current?.game.id ? updates.get(e.name) : undefined,
        check: !!e.updateNote || e.missing,
        broken: !!e.trouble,
        needs: unmet(e),
        conflicts: conflictCounts[e.name],
        tracked: e.nexusId != null && trackedIds.has(e.nexusId),
        endorsed: e.nexusId != null && !!endorsed?.has(e.nexusId),
      };
    }
    flags[OUTPUT] = { check: false, broken: false, conflicts: conflictCounts[OUTPUT], tracked: false, endorsed: false };
    return flags;
  });
  /** The mods' sizes (walked while the Size column shows, again when the installed mods change). */
  let modSizes = $state<Record<string, number>>({});
  $effect(() => {
    const mods = installedMods;
    if (!mods || !listColumns.includes('size')) return;
    const game: string = JSON.parse(mods)[0];
    modSizes = {};
    invoke<Record<string, number>>('mod_sizes', { game })
      .then((sizes) => installedMods === mods && (modSizes = sizes))
      .catch((e) => log.warn(`mod sizes of ${game}: ${e}`));
  });
  /** The mod list's "Show Conflicts" (its flag, its menu): the Conflicts view, at the mod. */
  async function showConflicts(name: string) {
    sideView = 'conflicts';
    sidebarVisible = true;
    await tick();
    conflictsTree?.reveal(name);
  }

  // --- The modal (VS Code 1.147's): the Settings editor (#21) or the Keyboard Shortcuts page (#22)
  let modal = $state<'settings' | 'keybindings' | 'storage' | 'mod' | null>(null);
  // --- The mod window (#54, ModWindow.svelte), and Game Output's files (#53)
  /** The mod whose window is open (null: Game Output's), and the open tab. */
  let openMod = $state<{ name: string | null; tab: ModWindowTab; file: string | null }>({
    name: null,
    tab: 'files',
    file: null,
  });
  let modWindow = $state<{ saveAll: () => Promise<boolean> }>();
  /** Its text files with changes that aren't saved. */
  let unsavedTexts = $state<string[]>([]);
  const windowMod = $derived(
    modal === 'mod' ? (current?.entries.find((e) => !e.isSeparator && e.name === openMod.name) ?? null) : null,
  );
  /** Its files (null: being read). */
  let modFiles = $state.raw<FileView[] | null>(null);

  function openModWindow(mod: Entry | null, tab: ModWindowTab = 'files') {
    openMod = { name: mod?.name ?? null, tab, file: null };
    modFiles = null;
    unsavedTexts = [];
    pageTrail = [];
    nexusSubTab = 'description';
    modal = 'mod';
    if (mod?.nexusId != null) readPage(mod.nexusId);
  }
  /** Reads what a mod page on Nexus Mods says of itself, unless it was read. */
  function readPage(id: number) {
    const game = current?.game.id;
    if (nexusPages[id] || !game) return;
    invoke<NexusPage[]>('nexus_pages', { game, ids: [id], fresh: false })
      .then((pages) => (nexusPages = { ...nexusPages, ...Object.fromEntries(pages.map((p) => [p.modId, p])) }))
      .catch((e) => log.warn(`Nexus Mods page ${id}: ${e}`));
  }

  // --- The window's Nexus Mods tab (NexusTab.svelte)
  /** The mod pages followed from links in it, the open one last. */
  let pageTrail = $state<number[]>([]);
  let nexusSubTab = $state<NexusSubTab>('description');
  /** The page that shows: the last followed, else the mod's own. */
  const tabPageId = $derived(pageTrail.at(-1) ?? windowMod?.nexusId ?? null);
  /** Pages' descriptions (BBCode), by page id. */
  let descriptions = $state<Record<number, string>>({});
  /** The page's mod as the Downloads view has it, or made up from the installed mods when it isn't there. */
  const tabDownload = $derived.by((): Download | null => {
    if (tabPageId === null) return null;
    const listed = [...(downloads?.downloads ?? []), ...(trackedRows ?? [])].find((d) => d.modId === tabPageId);
    if (listed) return listed;
    const installed = current?.entries.filter((e) => !e.isSeparator && e.nexusId === tabPageId) ?? [];
    return {
      key: `page:${tabPageId}`,
      modId: tabPageId,
      name: installed[0]?.name ?? `Mod ${tabPageId}`,
      archives: [],
      installed: installed.map((e) => ({ name: e.name, version: e.version, fileId: null })),
    };
  });
  $effect(() => {
    const id = tabPageId;
    const game = current?.game.id;
    if (modal !== 'mod' || openMod.tab !== 'nexus' || id === null || !game) return;
    untrack(() => {
      readPage(id);
      void readPageFiles(id);
      if (descriptions[id] !== undefined) return;
      invoke<string | null>('nexus_description', { game, modId: id })
        .then((text) => (descriptions = { ...descriptions, [id]: text ?? '' }))
        .catch((e) => notify('error', String(e)));
    });
  });
  /** A link in the page: another mod of the game opens here, the rest in the browser. */
  function followLink(url: string) {
    const to = nexusDomain ? modPageOf(url, nexusDomain) : null;
    const sub: NexusSubTab | null =
      to?.tab === 'files'
        ? 'files'
        : to?.tab === 'logs'
          ? 'changelog'
          : !to?.tab || to.tab === 'description'
            ? 'description'
            : null;
    if (!to || !sub) return void call('open_link', { url });
    if (to.modId !== tabPageId) pageTrail = [...pageTrail, to.modId];
    nexusSubTab = sub;
  }

  // --- The mod window's files, notes and texts (#54), and Game Output's files (#53)
  // (read as the window opens, and after every change; a mod gone closes it)
  $effect(() => {
    if (modal !== 'mod' || !current) return;
    void textsSaved;
    const { name } = openMod;
    if (name !== null && !windowMod) return void (modal = null);
    if (openMod.tab === 'notes') return;
    let gone = false;
    void call<FileView[]>('mod_files', { game: current.game.id, name }).then((files) => {
      if (!gone) modFiles = files ?? [];
    });
    return () => (gone = true);
  });

  /** How often a text file was saved: its size in the list is read again. */
  let textsSaved = $state(0);
  /** Saves a text file of the window's mod; changed by something else since it was read: only if the user says so.
   *  Its new stamp; null: not saved. */
  async function writeText(path: string, text: string, view: TextView): Promise<string | null> {
    const file = { game: current?.game.id, name: openMod.name, path };
    const save = (stamp: string | null) =>
      invoke<string | null>('save_mod_text', { ...file, text, encoding: view.encoding, stamp });
    try {
      let stamp = await save(view.stamp);
      if (stamp === null) {
        const sure = await confirm(
          `'${shownPath(path).split('\\').pop()}' has changed since you opened it. Do you want to overwrite it?`,
          'What changed in it meanwhile is lost then.',
          '&Overwrite',
          'warning',
        );
        if (sure) stamp = await save(null);
      }
      if (stamp !== null) textsSaved += 1;
      return stamp;
    } catch (e) {
      notify('error', String(e));
      return null;
    }
  }

  /** Before the mod window goes: text files with changes are saved or given up, as the user says (VS Code's question).
   *  Whether it can go. */
  async function canLeaveMod(): Promise<boolean> {
    if (modal !== 'mod' || !unsavedTexts.length) return true;
    const names = unsavedTexts.map((path) => shownPath(path).split('\\').pop());
    const one = names.length === 1;
    const choice = await choose(
      one
        ? `Do you want to save the changes you made to ${names[0]}?`
        : `Do you want to save the changes to the following ${names.length} files?`,
      `${one ? '' : `${names.join('\n')}\n\n`}Your changes will be lost if you don't save them.`,
      [one ? '&Save' : '&Save All', "Do&n't Save"],
      'warning',
    );
    if (choice === null || (choice === 0 && !(await modWindow?.saveAll()))) return false;
    unsavedTexts = [];
    return true;
  }
  /** Closes the mod window, if it can go; whether it did. */
  async function closeMod(): Promise<boolean> {
    if (!(await canLeaveMod())) return false;
    if (modal === 'mod') modal = null;
    return true;
  }
  // (closing Stroma asks too while there are texts to lose, and writes the layout a change hasn't written yet)
  const textsToLose = $derived(modal === 'mod' && unsavedTexts.length > 0);
  $effect(() =>
    unlisten(
      getCurrentWindow().onCloseRequested(async (e) => {
        if (textsToLose && !(await canLeaveMod())) return e.preventDefault();
        await saveUi();
      }),
    ),
  );

  /** Keeps a mod's notes. The answer shows without the rest of the view being read again: nothing else changed. */
  async function saveNotes(name: string, notes: string) {
    if (!current) return;
    const tab = profileTab;
    const args = { game: current.game.id, profile: current.game.profile, name, notes };
    const view = await call<GameView>('set_mod_notes', args);
    if (view && views[tab]) views[tab] = view;
  }

  const hideFiles = (files: FileView[], hidden: boolean) =>
    void edit('hide_mod_files', { name: openMod.name, paths: files.map((f) => f.path), hidden });

  const revealFile = (path: string) =>
    void call('reveal_mod_file', { game: current?.game.id, name: openMod.name, path });

  /** The right-click menu of a file in the window: what its eye does, or where Game Output's file can go. */
  function fileMenu(row: FileRow, selected: FileRow[]): MenuEntry[] {
    const files = selected.map((r) => r.file);
    const hidden = files.every((f) => f.hidden);
    const { path, dir } = row.file;
    const text = openMod.name !== null && openMod.tab !== 'text' && !dir && isTextFile(shownPath(path));
    // (a program among a mod's files: run beside the game as a tool, seeing the mods)
    const program = openMod.name !== null && !dir && !row.file.hidden && /\.(exe|bat|cmd)$/i.test(path);
    const cannot = program ? toolProblem(MOD_PROGRAM) : null;
    return [
      ...(program
        ? [
            { label: 'Run', disabled: !!cannot, run: () => void modProgram(path, false) },
            { label: 'Add to Tools', run: () => void modProgram(path, true) },
            'separator' as const,
          ]
        : []),
      ...(text
        ? [
            { label: 'Edit', keybinding: 'Enter', run: () => (openMod = { ...openMod, tab: 'text', file: path }) },
            'separator' as const,
          ]
        : []),
      ...(openMod.name === null
        ? outputEntries(files.map((f) => f.path))
        : [
            {
              label: hidden ? 'Show to the Game' : 'Hide from the Game',
              disabled: isRunning,
              run: () => hideFiles(files, !hidden),
            },
          ]),
      'separator',
      { label: 'Reveal in File Explorer', keybinding: 'Shift+Alt+R', run: () => revealFile(row.file.path) },
      { label: 'Copy Relative Path', run: () => void copyText(shownPath(row.file.path)) },
    ];
  }

  /** What can be done with files of Game Output (none: all of them). */
  function outputEntries(paths: string[]): MenuEntry[] {
    return [
      { label: 'Create Mod from Files...', disabled: isRunning, run: () => modFromOutput(paths) },
      { label: 'Move Files to Mod...', disabled: isRunning, run: () => outputToMod(paths) },
      'separator',
      {
        label: paths.length ? 'Delete' : 'Delete All Files...',
        keybinding: paths.length ? undefined : 'Del',
        disabled: isRunning,
        run: () => void deleteOutput(paths),
      },
    ];
  }
  const outputMenu = (): MenuEntry[] => [
    { label: 'Show Files', keybinding: 'Enter', run: () => openModWindow(null) },
    ...(conflictCounts[OUTPUT] ? [{ label: 'Show Conflicts', run: () => void showConflicts(OUTPUT) }] : []),
    {
      label: 'Open in File Explorer',
      run: () => void call('reveal_mod_file', { game: current?.game.id, name: null, path: '' }),
    },
    'separator',
    ...outputEntries([]),
  ];

  function modFromOutput(paths: string[]) {
    const names = current?.entries.filter((e) => !e.isSeparator).map((e) => e.name) ?? [];
    quick = {
      title: 'Create Mod from Files',
      placeholder: 'Name of the mod',
      prompt: 'The files move out of Game Output into a new mod, which goes to the end of the list and is on.',
      validate: (value) => nameProblem('mod', value, names)?.join('') ?? null,
      onsubmit: (name) => void edit('output_to_mod', { paths, name: name.trim(), new: true }),
    };
  }

  function outputToMod(paths: string[]) {
    const list = current?.entries.filter((e) => !e.isSeparator && !e.missing) ?? [];
    quick = {
      placeholder: 'Move the files to which mod? Files it already has are replaced.',
      items: list.map((e) => ({
        id: e.name,
        label: e.name,
        icon: 'package',
        description: e.enabled ? undefined : 'off in this profile',
      })),
      onpick: (item) => void edit('output_to_mod', { paths, name: item.id, new: false }),
    };
  }

  async function deleteOutput(paths: string[]) {
    const sure = await confirm(
      paths.length === 1
        ? `Are you sure you want to delete '${shownPath(paths[0]).split('\\').pop()}'?`
        : paths.length
          ? `Are you sure you want to delete the ${paths.length} selected files and folders?`
          : 'Are you sure you want to delete all files in Game Output?',
      "The files the game and its mods wrote can include mods' settings. They go to the Recycle Bin; where it is off, " +
        'they are gone for good.',
      '&Delete',
    );
    if (sure) await edit('delete_output', { paths });
  }

  /** "Update to ..." of a mod with an update (its window, its menu, its flag in the list); empty without one. */
  function modUpdate(name: string) {
    const newer = modFlags[name]?.update;
    const download = downloads?.downloads.find((d) => d.installed.some((i) => i.name === name));
    if (!download || newer === undefined) return [];
    return [{ label: `Update to ${newer || 'the Newest File'}`, run: () => void updateDownload(download) }];
  }

  /** The window's buttons: what VS Code's extension page has for an installed extension. */
  const windowActions = $derived.by(() => {
    if (openMod.name === null)
      return outputEntries([]).flatMap((e) =>
        typeof e === 'object' && e.run ? [{ label: e.label, disabled: e.disabled, run: e.run }] : [],
      );
    const mod = windowMod;
    if (!mod) return [];
    const download = downloads?.downloads.find((d) => d.installed.some((i) => i.name === mod.name));
    const archive = download?.archives.find((a) => a.installed.includes(mod.name));
    return [
      ...modUpdate(mod.name).map((update) => ({ ...update, prominent: true })),
      { label: mod.enabled ? 'Disable' : 'Enable', run: () => setEnabled([mod], !mod.enabled) },
      ...(archive
        ? [
            {
              label: 'Reinstall',
              disabled: isRunning,
              run: () => void installMods([`${downloads?.folder ?? ''}\\${archive.file}`], mod.name),
            },
          ]
        : []),
      { label: 'Uninstall', disabled: isRunning, run: () => void deleteEntries([mod]) },
    ];
  });
  /** The window's Manage menu, while open. */
  let windowGear = $state<{ x: number; y: number; keyboard: boolean } | null>(null);
  /** The window's Manage menu: the mod list's for this mod, but what is in the window itself or is about the list. */
  function windowMenu(mod: Entry): MenuEntry[] {
    const nexus = nexusEntries(mod, true).slice(1);
    return [
      ...(mod.parts ? [{ label: 'Choose Parts...', run: () => configureParts(mod) }] : []),
      ...optionsEntries(mod).map((e) =>
        e === 'separator'
          ? e
          : { ...e, run: () => void closeMod().then((closed) => void (closed && changeOptions(mod))) },
      ),
      { ...fixFiles(mod), run: () => void closeMod().then((closed) => void (closed && sortFiles({ name: mod.name }))) },
      'separator',
      ...nexus,
      ...(nexus.length ? ['separator' as const] : []),
      { label: 'Show in Mod List', run: () => void showInModList(mod.name) },
      { label: 'Reveal in File Explorer', run: () => revealMod(mod) },
      'separator',
      { label: 'Rename...', run: () => void showInModList(mod.name).then(() => modList?.rename(mod)) },
    ];
  }

  /** The Conflicts view's "Show in Mod List" (Enter, a double click): the mod selected in the mod list. */
  async function showInModList(name: string) {
    if (!(await closeMod())) return;
    if (current) openProfile(current.game.id, current.game.profile);
    await tick();
    await modList?.reveal(name);
  }

  // --- The Conflicts view's rows (M4, core: conflicts.rs)
  /** A Conflicts row's right-click menu, as the Explorer's for a file (#42): its mod in the mod list; the file (or the
   *  mod's folder) in Explorer; a file's path in the game's folder to copy (VS Code's Copy Relative Path). */
  function conflictMenu(row: ConflictRow): MenuEntry[] | null {
    const output = row.mod === OUTPUT;
    const path = row.path;
    const entries: MenuEntry[] = [
      ...(output ? [] : [{ label: 'Show in Mod List', run: () => void showInModList(row.mod) }, 'separator' as const]),
      ...(output ? [] : winEntries(row.mod, row.winners ?? [])),
      ...(path || !output
        ? [{ label: 'Reveal in File Explorer', keybinding: 'Shift+Alt+R', run: () => revealConflict(row) }]
        : []),
      ...(path ? ['separator' as const, { label: 'Copy Relative Path', run: () => void copyText(path) }] : []),
    ];
    return entries.length ? entries : null;
  }

  /** Who wins the files inside archives (#58): the game's own order says, not the mod list's, so a mod that loses some
   *  can be let win, and one let win left to the game's order again. */
  function winEntries(name: string, winners: string[]): MenuEntry[] {
    const winsOver = current?.entries.find((e) => !e.isSeparator && e.name === name)?.winsOver ?? [];
    const over = winners.filter((w) => w !== OUTPUT);
    const entries = [
      ...(over.length
        ? [{ label: 'Let This Mod Win', run: () => void edit('let_mod_win', { name, over, win: true }) }]
        : []),
      ...(winsOver.length
        ? [{ label: "Use the Game's Order", run: () => void edit('let_mod_win', { name, over: winsOver, win: false }) }]
        : []),
    ];
    return entries.length ? [...entries, 'separator'] : [];
  }

  /** A Conflicts row in Explorer: a file as its mod has it (the part it comes from), else the mod's folder. */
  function revealConflict(row: ConflictRow) {
    if (!current) return;
    const game = current.game;
    if (row.path) void call('reveal_conflict', { game: game.id, profile: game.profile, name: row.mod, path: row.path });
    else if (row.mod !== OUTPUT) void call('reveal_mod', { game: game.id, name: row.mod });
  }

  /** Keys on a Conflicts row, the Explorer's: Shift+Alt+R reveals it. */
  function conflictKey(e: KeyboardEvent, row: ConflictRow): boolean {
    if (pressOf(e) !== 'shift+alt+r') return false;
    revealConflict(row);
    return true;
  }

  // (the game's list of its own paths arrived (#62): the Conflicts view names the packed files it only counted)
  $effect(() =>
    unlisten(
      listen('packed-names', () => {
        if (current) void loadConflicts(current.game.id, current.game.profile, viewsAsked);
      }),
    ),
  );

  async function loadConflicts(game: string, profile: string, asked: number) {
    try {
      const found = await invoke<ModConflicts[]>('conflicts', { game, profile });
      if (asked === viewsAsked) conflicts = found;
    } catch (e) {
      log.warn(`conflicts of ${game}: ${e}`);
      if (asked === viewsAsked) conflicts = [];
    }
  }

  // --- The Tools view's actions (#65, #56): run, add, change
  async function loadTools(game: string, asked: number) {
    const found = await call<ToolsList>('tools', { game });
    if (!found || asked !== viewsAsked) return;
    if (game !== toolsGame) chosenTool = -1;
    toolsGame = game;
    toolsList = found;
    if (chosenTool >= found.tools.length) chosenTool = -1;
  }

  /** Saves the open game's tools as they are now (renamed, reordered, added, removed). */
  async function saveTools(tools: Tool[]) {
    if (!current) return;
    const chosen = toolsList.tools[chosenTool];
    const before = toolsList;
    toolsList = { ...toolsList, tools };
    // (the chosen tool stays chosen where it moved; gone, the game is)
    chosenTool = chosen ? tools.findIndex((t) => t.name === chosen.name) : -1;
    if ((await call('save_tools', { game: current.game.id, tools })) === null) toolsList = before;
  }

  /** Why the game (-1) or a tool can't run now, else null: a tool that sees the mods waits for the game to end (its
   *  mods are prepared again for it). */
  /** toolProblem's index for a mod's program (which sees the mods). */
  const MOD_PROGRAM = -2;
  function toolProblem(index: number): string | null {
    if (!current) return null;
    const game = current.game;
    if (index === -1) return launchProblem(game, running) ?? null;
    if (!game.install) return `${game.name} isn't installed on this PC`;
    const run = runs.find((r) => r.game === game.id);
    if ((index === MOD_PROGRAM || toolsList.tools[index]?.seesMods) && run)
      return run.tool
        ? `${run.tool} is running with ${game.name}'s mods: another tool that sees them starts once it has ended`
        : `${game.name} is running: a tool that sees the mods starts once it has ended (or turn off Sees the Mods)`;
    return null;
  }
  const toolName = (index: number) => (index < 0 ? (current?.game.name ?? '') : (toolsList.tools[index]?.name ?? ''));
  const toolRunLabel = (index: number) => `${index < 0 ? 'Launch' : 'Run'} ${toolName(index)}`;

  /** Runs the game (its Launch) or tool `index`, with the mods if it sees them. */
  async function runTool(index: number) {
    if (!current) return;
    if (index < 0) return void launchGame(current.game);
    tellToolNotes(toolName(index), await call<string[]>('run_tool', { game: current.game.id, index }));
  }

  /** Runs a program that isn't among the tools (a mod's). */
  async function runProgram(tool: Tool) {
    if (!current) return;
    tellToolNotes(tool.name, await call<string[]>('run_program', { game: current.game.id, tool }));
  }

  /** What couldn't be used of the mods a tool sees. */
  function tellToolNotes(name: string, notes: string[] | null) {
    if (!current || !notes?.length) return;
    notify(
      'warning',
      notes.length === 1
        ? `Not all of ${current.game.name}'s mods could be used. ${notes[0]}`
        : `${notes.length} things of ${current.game.name}'s mods couldn't be used. ${name} starts without them.`,
      '',
      { label: 'Show Output', run: () => void openView('output') },
    );
  }

  /** Add Tool...: a program picked from the disk, named after its file, then its name typed in its row. */
  async function addTool() {
    if (!current) return;
    const exe = await call<string | null>('pick_tool', { game: current.game.id });
    if (!exe) return;
    const name =
      exe
        .split(/[\\/]/)
        .pop()
        ?.replace(/\.[^.]*$/, '') || 'Tool';
    await appendTool({ name, exe, arguments: '', startIn: '', seesMods: true });
    await tick();
    toolsView?.rename(toolsList.tools.length - 1);
  }

  /** Adds a tool at the end (its name numbered when taken) and chooses it. */
  async function appendTool(tool: Tool) {
    const taken = (name: string) => toolsList.tools.some((t) => t.name.toLowerCase() === name.toLowerCase());
    let name = tool.name;
    for (let n = 2; taken(name); n++) name = `${tool.name} ${n}`;
    const tools = [...toolsList.tools, { ...tool, name }];
    await saveTools(tools);
    chosenTool = tools.length - 1;
  }

  /** A program among the open mod's files: Run (seeing the mods, as a tool) or Add to Tools. */
  async function modProgram(path: string, add: boolean) {
    if (!current || openMod.name === null) return;
    const tool = await call<Tool>('mod_program', { game: current.game.id, name: openMod.name, path });
    if (!tool) return;
    if (!add) return void runProgram(tool);
    await appendTool(tool);
    notify('info', `${tool.name} was added to ${current.game.name}'s tools.`, '', {
      label: 'Show Tools',
      run: () => void closeMod().then((closed) => void (closed && showTools())),
    });
  }

  const changeTool = (index: number, change: Partial<Tool>) =>
    saveTools(toolsList.tools.map((t, i) => (i === index ? { ...t, ...change } : t)));

  async function changeToolProgram(index: number) {
    if (!current) return;
    const exe = await call<string | null>('pick_tool', { game: current.game.id });
    if (exe) await changeTool(index, { exe });
  }

  /** The tool's arguments or start folder, typed (VS Code's input box). */
  function editTool(index: number, field: 'arguments' | 'startIn') {
    const tool = toolsList.tools[index];
    if (!tool) return;
    quick =
      field === 'arguments'
        ? {
            title: `Arguments of ${tool.name}`,
            placeholder: 'Arguments (none)',
            value: tool.arguments,
            prompt: 'As typed after the program in a command prompt; quotes keep spaces together.',
            onsubmit: (value) => void changeTool(index, { arguments: value }),
          }
        : {
            title: `Start Folder of ${tool.name}`,
            placeholder: "The program's own folder",
            value: tool.startIn,
            prompt:
              "Where it starts. %GAME%\\... is in the game's folder, a relative path in the game's library folder; empty: the program's own folder.",
            onsubmit: (value) => void changeTool(index, { startIn: value }),
          };
  }

  /** Choose Output Mod... (#56): where what the tool writes goes, Game Output or one of the mods. */
  function chooseToolOutput(index: number) {
    const tool = toolsList.tools[index];
    if (!tool || !current) return;
    quick = {
      title: `Output of ${tool.name}`,
      placeholder: 'Select where what it writes goes',
      items: [
        { id: '', label: 'Game Output', description: 'As the game: Stroma collects it there' },
        ...current.entries.filter((e) => !e.isSeparator).map((e) => ({ id: e.name, label: e.name })),
      ],
      active: tool.output ?? '',
      onpick: (item) => void changeTool(index, { output: item.id || undefined }),
    };
  }

  // --- The Collections view (#64): the game's Nexus Mods collections; one opened shows in the editor.
  let collectionsView = $state<CollectionsView>();
  /** The opened collections' tabs (`collection:<game>|<slug>`): the list's card at once, the details once read. */
  let collectionTabs = $state<
    Record<string, { game: string; card: CollectionCard; details?: CollectionDetails | null }>
  >({});

  async function showCollections() {
    sideView = 'collections';
    sidebarVisible = true;
    await tick();
    collectionsView?.focus();
  }

  /** Opens `card` (a collection of `game`) in a preview tab, reading its details the first time. */
  async function openCollection(game: string, card: CollectionCard) {
    const id = `collection:${game}|${card.slug}`;
    collectionTabs[id] ??= { game, card };
    openTab({ id, label: card.name, icon: 'extensions' }, true);
    if (downloadsGame !== game) void loadDownloads(); // (each mod's state comes from the game's downloads)
    if (collectionTabs[id].details !== undefined) return;
    const details = await call<CollectionDetails | null>('collection', { game, slug: card.slug });
    collectionTabs[id] = { ...collectionTabs[id], details };
  }

  /** Opens the collection `slug` of `game` known only by its slug: its details read first (again when `fresh`). */
  async function openCollectionSlug(game: string, slug: string, fresh = false) {
    const known = collectionTabs[`collection:${game}|${slug}`];
    if (known && !fresh) return openCollection(game, known.card);
    const details = await call<CollectionDetails | null>('collection', { game, slug });
    if (!details) return notify('error', 'Nexus Mods has no such collection.');
    collectionTabs[`collection:${game}|${slug}`] = { game, card: details, details };
    await openCollection(game, details);
  }

  /** A collection's link: its page in the game's profile (Install works on the open game). */
  async function openCollectionLink(game: Game, slug: string) {
    if (current?.game.id !== game.id) openProfile(game.id, game.profile);
    await openCollectionSlug(game.id, slug, true);
  }

  // --- Collections' revisions (#64): which one each profile was installed from, checked for newer ones as mods'
  // updates are (when the view shows), and what a newer one changes, seen on its page before it is applied.
  let installedCollections = $state<InstalledCollection[]>([]);
  async function loadInstalledCollections() {
    const game = current?.game.id;
    if (!game) return;
    if (game !== installedCollectionsGame) installedCollections = [];
    installedCollectionsGame = game;
    installedCollections = (await call<InstalledCollection[]>('installed_collections', { game })) ?? [];
  }
  /** The game the records are of (another's are dropped at once). */
  let installedCollectionsGame = '';
  // (each time the view shows, or shows another game)
  $effect(() => {
    const game = current?.game.id;
    if (sideView === 'collections' && game) untrack(() => void loadInstalledCollections());
  });

  /** The open profile's record of the collection `slug` of `game`. */
  function collectionRecord(game: string, slug: string): InstalledCollection | undefined {
    if (current?.game.id !== game) return undefined;
    return installedCollections.find((c) => c.slug === slug && c.profile === current?.game.profile);
  }

  /** Earlier revisions' mods (`game|slug|revision`), read when a page needs them; null when Nexus couldn't say. */
  let oldRevisions = $state<Record<string, CollectionMember[] | null>>({});
  const oldRevisionKey = (game: string, slug: string, revision: number) => `${game}|${slug}|${revision}`;
  $effect(() => {
    const open = collectionTabs[activeTab];
    const record = open?.details && collectionRecord(open.game, open.details.slug);
    if (!open?.details || !record || record.revision >= open.details.revision) return;
    const key = oldRevisionKey(open.game, record.slug, record.revision);
    untrack(async () => {
      if (key in oldRevisions) return;
      oldRevisions[key] = null;
      const args = { game: open.game, slug: record.slug, revision: record.revision };
      oldRevisions[key] = (await call<CollectionMember[] | null>('collection_revision', args)) ?? null;
    });
  });

  /** An installed collection's Update in the view: its profile opened, then its latest revision's page. */
  async function reviewCollectionUpdate(c: InstalledCollection) {
    if (!current) return;
    const game = current.game.id;
    if (c.profile !== current.game.profile) openProfile(game, c.profile);
    await openCollectionSlug(game, c.slug, true);
  }

  /** Update (#64): the latest revision applied to the open profile. Its mods gone and the files it replaces are
   *  turned off, then the new and changed ones installed as Install does (new optional ones asked; a changed
   *  optional one taken when its old file was in use). */
  async function updateCollection(game: string, details: CollectionDetails) {
    const record = collectionRecord(game, details.slug);
    const old = record && oldRevisions[oldRevisionKey(game, details.slug, record.revision)];
    if (!current || !record || !old) return;
    const changes = collectionChanges(old, details.members);
    const installedName = (m: CollectionMember) => {
      const s = memberState(m);
      return s.kind === 'installed' ? [s.name] : [];
    };
    const fresh = details.members.filter((m) => changes.added.has(m.fileId) || changes.changed.has(m.fileId));
    const wanted = fresh.filter((m) => {
      const was = changes.changed.get(m.fileId);
      return !m.optional || (was !== undefined && installedName(was).length > 0);
    });
    const asked = await askOptional(
      details.name,
      fresh.filter((m) => m.optional && changes.added.has(m.fileId)),
    );
    if (!asked) return;
    const off = [...changes.removed, ...changes.changed.values()].flatMap(installedName);
    if (off.length) await edit('set_mod_enabled', { names: off, enabled: false });
    await installMembers(game, details, [...wanted, ...asked]);
    const why = `Outdated: ${details.name} revision ${details.revision} no longer uses it`;
    await cleanUpUnusedMods(Object.fromEntries(off.map((n) => [n, why])));
  }

  /** Where a collection's mod stands for the open game: by its file's id among the downloads' installed mods and
   *  archives (another file of its page installed: `other`). */
  function memberState(m: CollectionMember): CollectionMemberState {
    const d = downloads?.downloads.find((x) => x.modId === m.modId);
    const installed = d?.installed.find((i) => i.fileId === m.fileId);
    if (installed) return { kind: 'installed', name: installed.name, version: installed.version };
    const archive = d?.archives.find((a) => a.fileId === m.fileId);
    if (archive && downloads) return { kind: 'downloaded', file: `${downloads.folder}\\${archive.file}` };
    return d?.installed.length ? { kind: 'other', name: d.installed[0].name } : { kind: 'missing' };
  }

  /** A row's button on a collection's Mods tab: its archive installed, or its file got (Premium: downloaded and
   *  installed; a free account: its file on Nexus Mods, whose Mod Manager Download brings it here). */
  function getMember(m: CollectionMember) {
    const state = memberState(m);
    if (state.kind === 'downloaded') void installMods([state.file]);
    else void getFile(m.modId, m.fileId);
  }

  /** The quick pick as a question: the item picked, or null when it was cancelled. */
  function pickOne(request: Omit<QuickRequest, 'onpick' | 'oncancel'>): Promise<PickItem | null> {
    return new Promise((resolve) => {
      quick = { ...request, onpick: resolve, oncancel: () => resolve(null) };
    });
  }

  /** Install (#64): into a new profile named after the collection or the one in use (asked), then its optional mods
   *  asked one by one (as a FOMOD installer's steps). The mods installed already are turned on, downloaded ones
   *  installed and the rest downloaded (Premium) or left to their row's button (a free account: Nexus asks for each
   *  file's page); each installer is given the collection's choices, and the list is put in the collection's order. */
  async function installCollection(game: string, details: CollectionDetails) {
    if (current?.game.id !== game) return;
    // (the revision's choices and order need a signed-in account: without one, the list alone)
    const plan = account?.account
      ? await call<CollectionPlan | null>('collection_plan', { game, slug: details.slug })
      : null;
    const names = new Set(current.profiles.map((p) => p.name.toLowerCase()));
    let name = details.name.replace(/[<>:"/\\|?*]/g, '').trim() || 'Collection';
    for (let n = 2; names.has(name.toLowerCase()); n++) name = `${details.name} (${n})`;
    const recommended = plan?.newProfile ?? true;
    const where = await pickOne({
      title: `Install ${details.name}`,
      placeholder: 'Where should its mods go?',
      items: [
        { id: 'new', label: `New Profile: ${name}`, icon: 'add', description: recommended ? 'Recommended' : undefined },
        { id: 'current', label: `Current Profile: ${current.game.profile}`, icon: 'layers' },
      ],
    });
    if (!where) return;
    const asked = await askOptional(
      details.name,
      details.members.filter((m) => m.optional),
    );
    if (!asked) return;
    if (where.id === 'new') await profileChange('create_profile', { name });
    await installMembers(game, details, [...details.members.filter((m) => !m.optional), ...asked], plan);
  }

  /** A collection's optional mods asked one by one (as a FOMOD installer's steps): those taken, or null when it was
   *  cancelled. */
  async function askOptional(collection: string, optional: CollectionMember[]): Promise<CollectionMember[] | null> {
    const taken: CollectionMember[] = [];
    for (const [i, m] of optional.entries()) {
      const take = await pickOne({
        title: `${collection}: Optional Mod ${i + 1} of ${optional.length}`,
        placeholder: m.name,
        items: [
          { id: 'yes', label: `Install ${m.name}`, icon: 'check', description: `${m.author} · ${bytes(m.size)}` },
          { id: 'no', label: 'Skip It', icon: 'close' },
        ],
      });
      if (!take) return null;
      if (take.id === 'yes') taken.push(m);
    }
    return taken;
  }

  /** Install's and Update's work in the open profile: `wanted` installed (downloaded ones installed, the rest got),
   *  each installer given the collection's choices, all of them turned on and put in its order, and the revision
   *  recorded. `plan` is read when not given (it needs a signed-in account: without one, the list alone). */
  async function installMembers(
    game: string,
    details: CollectionDetails,
    wanted: CollectionMember[],
    plan?: CollectionPlan | null,
  ) {
    if (current?.game.id !== game) return;
    const profile = current.game.profile;
    if (plan === undefined)
      plan = account?.account
        ? await call<CollectionPlan | null>('collection_plan', { game, slug: details.slug })
        : null;
    const answersOf = (m: CollectionMember) => plan?.answers[m.fileId];
    const states = wanted.map((m) => [m, memberState(m)] as const);
    const downloaded = states.flatMap(([m, s]) => (s.kind === 'downloaded' ? [[m, s.file] as const] : []));
    if (downloaded.length) {
      const given = Object.fromEntries(
        downloaded.flatMap(([m, file]) => (answersOf(m) ? [[file, answersOf(m)!]] : [])),
      );
      await installMods(
        downloaded.map(([, file]) => file),
        undefined,
        given,
      );
    }
    const missing = states.filter(([, s]) => s.kind === 'missing' || s.kind === 'other').map(([m]) => m);
    if (account?.account?.premium) {
      for (const m of missing) await getFile(m.modId, m.fileId, undefined, answersOf(m));
    } else if (missing.length) {
      notify(
        'info',
        `${plural(missing.length, 'mod')} of ${details.name} to download from Nexus Mods`,
        "Nexus Mods asks free accounts to download each file from its page: the collection's Mods tab has a " +
          'Download button for each, and Mod Manager Download installs it here.',
      );
    }
    await loadDownloads();
    const on = wanted.flatMap((m) => {
      const s = memberState(m);
      return s.kind === 'installed' ? [s.name] : [];
    });
    if (on.length) await edit('set_mod_enabled', { names: on, enabled: true });
    if (plan?.before.length) {
      const nameOf = (fileId: number) => {
        const m = details.members.find((x) => x.fileId === fileId);
        const s = m && memberState(m);
        return s?.kind === 'installed' ? s.name : null;
      };
      const pairs = plan.before.flatMap(([a, b]) => {
        const [first, second] = [nameOf(a), nameOf(b)];
        return first && second ? [[first, second]] : [];
      });
      if (pairs.length) await edit('put_mods_before', { pairs });
    }
    const record = { game, profile, slug: details.slug, name: details.name, revision: details.revision };
    await call('record_collection', record);
    await loadInstalledCollections();
  }

  /** A collection's right-click menu in the Collections view: Open (`open`), what `more` adds, its page's links. */
  function collectionMenu(game: string, slug: string, open: () => void, more: MenuEntry[] = []): MenuEntry[] {
    const domain = games.find((g) => g.id === game)?.nexusDomain;
    const url = domain ? `https://www.nexusmods.com/games/${domain}/collections/${slug}` : null;
    return [
      { label: 'Open', run: open },
      ...more,
      'separator',
      { label: 'Open on Nexus Mods', disabled: !url, run: () => url && void call('open_link', { url }) },
      { label: 'Copy Link', disabled: !url, run: () => url && void copyText(url) },
    ];
  }

  async function showTools() {
    sideView = 'tools';
    sidebarVisible = true;
    await tick();
    toolsView?.focus();
  }

  /** Tools: Select and Run...: the game and its tools in the quick pick; the one picked is chosen and runs. */
  function selectAndRunTool() {
    if (!current) return;
    quick = {
      placeholder: 'Select what to run',
      items: [-1, ...toolsList.tools.map((_, i) => i)].map((i) => ({
        id: String(i),
        label: toolName(i),
        icon: i < 0 ? 'game' : 'tools',
        description: i < 0 ? (toolsList.gameExe ?? undefined) : toolsList.tools[i].exe,
      })),
      active: String(chosenTool),
      onpick: (item) => {
        chosenTool = Number(item.id);
        if (!toolProblem(chosenTool)) void runTool(chosenTool);
        else notify('info', toolProblem(chosenTool) ?? '');
      },
    };
  }

  /** The menu of what to run (the Tools view's dropdown, the editor title's chevron): ticked, the one chosen. */
  const toolChoices = (): MenuEntry[] => [
    ...[-1, ...toolsList.tools.map((_, i) => i)].map(
      (i): MenuEntry => ({ label: toolName(i), checked: i === chosenTool, run: () => (chosenTool = i) }),
    ),
    'separator',
    { label: 'Add Tool...', run: () => void addTool() },
  ];

  /** Reads the games and the shown profile's view again; the others are read when they show next. A game gone
   *  closes its tabs; with the shown one gone, the first game shows. */
  async function refresh() {
    updateChecked = new Set();
    const list = await call<Game[]>('games');
    if (list) games = list;
    const there = (id: string) => games.some((g) => g.id === profileOf(id)?.game);
    for (const t of tabs) if (profileOf(t.id) && !there(t.id)) closeTab(t.id);
    const shown = there(profileTab) ? profileTab : '';
    views = shown && views[shown] ? { [shown]: views[shown] } : {};
    if (shown) await showView(viewOf(shown), shown);
    else if (games.length) await showView(call<GameView>('game_view', { game: games[0].id }), '');
    else {
      viewsAsked++;
      profileTab = '';
    }
    loading = false;
  }

  // --- Installing mods (#5): Install Mod from File... and archives dropped on the window
  /** Installs archives into the open game (none given: Windows' file picker), then says so as VS Code's Install from
   *  VSIX... does. A failure is notified and the view read again (the archives before it may be in). */
  /** The installed mod that the archive at `path` is the update of: it takes that mod's place, whatever its name. */
  function updatedBy(path: string): string | undefined {
    const file = path.slice(path.lastIndexOf('\\') + 1);
    const id = downloads?.downloads.flatMap((d) => d.archives).find((a) => a.file === file)?.fileId;
    return id == null ? undefined : Object.values(downloadUpdates).find((u) => u.file?.fileId === id)?.modName;
  }

  async function installMods(files?: string[], replace?: string, answers?: Record<string, FomodAnswer[]>) {
    if (!current) return;
    if (files?.length === 1) replace ??= updatedBy(files[0]);
    const game = current.game.id;
    const profile = current.game.profile;
    editorTabs?.keep(profileTab);
    const done = await call<InstallReport>('install_mods', { game, profile, files, replace, answers });
    if (!done) return refresh();
    await showView(Promise.resolve(done.view));
    let installed = done.installed;
    const unhidden = { ...done.unhidden };
    // (those waiting for an answer, one after the other)
    for (const pending of done.pending) {
      const placed = await answerPending(game, profile, pending);
      if (placed === null) return refresh();
      if (!placed) continue;
      installed += placed.installed;
      Object.assign(unhidden, placed.unhidden);
    }
    if (installed) notify('info', `Completed installing mod${installed > 1 ? 's' : ''}.`);
    tellUnhidden(unhidden);
    if (downloads) await loadDownloads();
  }

  /** The hidden files updated mods don't have any more. */
  function tellUnhidden(unhidden: InstallReport['unhidden']) {
    for (const [name, files] of Object.entries(unhidden))
      notify(
        'info',
        `${name} no longer has ${files.length === 1 ? 'a file' : `${files.length} files`} you had hidden from the game: ${files.join(', ')}.`,
        'The others are still hidden.',
      );
  }

  /** Asks what an archive waits for, then installs it: how its files are sorted, when the game would get nothing from
   *  them (#55), and which parts to use. False: cancelled (its unpacked files are dropped); null: it failed. */
  async function answerPending(
    game: string,
    profile: string,
    pending: PendingInstall,
  ): Promise<InstallReport | false | null> {
    const { id, title, replaces } = pending;
    // (a dialog opens at once; Nexus answers into it while it is open. A mod installed already is known)
    if (!replaces)
      void call<NexusFound | null>('nexus_lookup', { game, id }).then((found) => {
        if (dialog?.title === title) dialog.nexus = found ?? null;
      });
    const answered = await (async (): Promise<{ choice: Choice | null; answers?: FomodAnswer[] } | null> => {
      if (pending.fomod) {
        const answers = await askFomod(pending, pending.fomod);
        return answers && { choice: null, answers };
      }
      let parts = pending.parts;
      if (pending.sort) {
        const sorted = await askSorting(game, pending);
        if (!sorted) return null;
        parts = sorted.parts;
      }
      // (a mod that is replaced keeps its profiles' choices)
      if (!parts || replaces) return { choice: null };
      const choice = await ask({ ...pending, parts, verb: 'Install', nexus: 'busy' });
      return choice && { choice };
    })();
    if (!answered) {
      await call('cancel_install', { id });
      return false;
    }
    const { choice, answers } = answered;
    const placed = await call<InstallReport>('finish_install', { game, profile, id, choice, answers });
    if (placed) await showView(Promise.resolve(placed.view));
    return placed;
  }

  /** A FOMOD installer's questions (FomodDialog.svelte, #61), while they are asked. */
  let fomodAsk = $state<{
    pending: PendingInstall;
    question: FomodQuestion;
    answer: (answers: FomodAnswer[] | null) => void;
  } | null>(null);
  function askFomod(pending: PendingInstall, question: FomodQuestion): Promise<FomodAnswer[] | null> {
    return new Promise((resolve) => {
      fomodAsk = {
        pending,
        question,
        answer: (answers) => {
          fomodAsk = null;
          resolve(answers);
        },
      };
    });
  }

  /** Change Options... (#61): a mod's installer asks again, from the answers it was given; the mod is installed anew. */
  async function changeOptions(mod: Entry) {
    if (!current) return;
    const { id: game, profile } = current.game;
    const pending = await call<PendingInstall>('change_options', { game, name: mod.name });
    if (!pending) return;
    const placed = await answerPending(game, profile, pending);
    if (placed === null) return refresh();
    if (!placed || !placed.installed) return;
    notify('info', `The options of ${mod.name} are changed.`);
    tellUnhidden(placed.unhidden);
  }

  /** A mod's Change Options... (#61), when it has an installer: greyed out once its archive is gone. */
  const optionsEntries = (mod: Entry): MenuEntry[] =>
    mod.options == null
      ? []
      : [
          {
            label: mod.options ? 'Change Options...' : 'Change Options... (Archive Gone)',
            disabled: !mod.options || isRunning,
            run: () => void changeOptions(mod),
          },
        ];

  /** The window that sorts an archive's files (SortFiles.svelte), while it is open. */
  let sorting = $state<{
    game: string;
    pending: PendingInstall;
    asked: boolean;
    answer: (laid: { parts: PartsView | null } | null) => void;
  } | null>(null);
  /** Opened by the user, not by an archive Stroma can't place. */
  let sortAsked = false;
  function askSorting(game: string, pending: PendingInstall): Promise<{ parts: PartsView | null } | null> {
    return new Promise((resolve) => {
      sorting = {
        game,
        pending,
        asked: sortAsked,
        answer: (laid) => {
          sorting = null;
          resolve(laid);
        },
      };
    });
  }

  /** "Fix Files..." on an installed mod (`name`), "Choose Files..." on a downloaded `archive`: its files to sort. */
  async function sortFiles(of: { name: string } | { archive: string }) {
    if (!current) return;
    const { id: game, profile } = current.game;
    const pending = await call<PendingInstall>('sort_files', { game, ...of });
    if (!pending) return;
    sortAsked = true;
    const placed = await answerPending(game, profile, pending).finally(() => (sortAsked = false));
    if (placed === null) return refresh();
    if (!placed || !placed.installed) return;
    notify('info', 'name' in of ? `The files of ${of.name} are sorted.` : 'Completed installing mod.');
    tellUnhidden(placed.unhidden);
    if (downloads) await loadDownloads();
  }

  // --- Downloads (#10): the Downloads view's contents, read while it shows
  let downloads = $state.raw<DownloadsView | null>(null); // (raw: only ever replaced whole; read without proxies)
  /** The Nexus pages of the downloads, by page id (kept by the core for the run; Refresh asks Nexus again). */
  let nexusPages = $state.raw<Record<number, NexusPage>>({}); // (raw: only ever replaced whole; read without proxies)
  /** How many reads of Nexus pages for the Downloads view are under way (its rows show skeletons meanwhile). */
  let pageReads = $state(0);
  /** How many pages [`readPages`] asks for at a time: one request of the core's (nexus/pages.rs `BATCH`). */
  const PAGE_STEP = 50;
  /** [`nexus_pages`] for the Downloads view, counted in `pageReads`; the pages join `nexusPages` a step at a time,
   *  so a long list fills in as they come instead of all its rows at once (which froze the window). */
  async function readPages(game: string, ids: number[] | undefined, fresh: boolean) {
    pageReads += 1;
    try {
      const all = ids ?? [];
      for (let at = 0; at < all.length; at += PAGE_STEP) {
        const pages = await invoke<NexusPage[]>('nexus_pages', { game, ids: all.slice(at, at + PAGE_STEP), fresh });
        if (game !== current?.game.id) return;
        nexusPages = { ...nexusPages, ...Object.fromEntries(pages.map((p) => [p.modId, p])) };
      }
    } finally {
      pageReads -= 1;
    }
  }
  let selectedDownload = $state<string | null>(null);
  /** The installed downloads' updates, by download key. */
  let downloadUpdates = $state<Record<string, DownloadUpdate>>({});
  /** The game the Downloads view was read for. */
  let downloadsGame = '';

  /** Reads the game's downloads, then their Nexus pages (`fresh`: asked again). Nexus out of reach leaves the
   *  names the downloads' notes give, and is only logged. */
  async function loadDownloads(fresh = false) {
    const game = current?.game.id;
    if (!game) return;
    downloadsGame = game;
    if (fresh) {
      pageFiles = {};
      descriptions = {};
    }
    const view = await call<DownloadsView>('downloads', { game });
    if (!view || game !== current?.game.id) return;
    downloads = view;
    const ids = [...new Set(view.downloads.flatMap((d) => (d.modId === null ? [] : [d.modId])))];
    void loadTracked(game, false); // (the account's lists cost requests: only the Tracked section's Refresh reads them again)
    if (!ids.length) return;
    try {
      await readPages(game, ids, fresh);
      const updates = await invoke<DownloadUpdate[]>('download_updates', { game, fresh });
      downloadUpdates = Object.fromEntries(updates.map((u) => [u.key, u]));
      // (the requirements the pages list go into the mods' Mod.toml: the list's warnings show them)
      if ((await invoke<boolean>('note_requirements', { game })) && current?.game.id === game)
        void showView(call<GameView>('game_view', { game, profile: current.game.profile }));
    } catch (e) {
      console.warn(`Nexus Mods: ${e}`);
    }
  }

  // --- Tracked mods (#47, core: nexus/tracked.rs): the account's tracked mods of the game, a section of Downloads
  /** The game's tracked mods (null: no one signed in, or not read). */
  let tracked = $state<TrackedMod[] | null>(null);
  const trackedIds = $derived(new Set(tracked?.map((t) => t.modId) ?? []));
  /** Tracked mods as the Downloads view's rows: the same row as in the other sections where the mod is downloaded,
   *  else one without archives (DownloadList offers it from Nexus Mods). */
  const trackedRows = $derived.by(() => {
    if (!tracked) return null;
    // (looked up by map: a search per tracked mod made each batch of pages cost tracked x downloads)
    const downloadOf = new Map(downloads?.downloads.map((d) => [d.modId, d]));
    const versionOf = new Map(current?.entries.flatMap((e) => (e.isSeparator ? [] : [[e.name, e.version]])));
    return tracked.map(
      (t): Download => ({
        modId: t.modId,
        name: nexusPages[t.modId]?.name ?? `Mod ${t.modId}`,
        archives: [],
        installed: t.installed.map((name) => ({ name, version: versionOf.get(name) ?? null, fileId: null })),
        ...downloadOf.get(t.modId),
        key: `tracked:${t.modId}`,
      }),
    );
  });
  /** The tracked mods that aren't installed, as the list's rows ("Tracked, Not Installed"). */
  const availableMods = $derived(
    trackedRows
      ?.filter((d) => !d.installed.length)
      .map((d): Entry => {
        const page = d.modId === null ? undefined : nexusPages[d.modId];
        return {
          name: page?.name ?? d.name,
          isSeparator: false,
          enabled: true,
          priority: null,
          version: page?.version ?? null,
          missing: false,
          parts: null,
          nexusId: d.modId,
          author: page?.author ?? null,
        };
      }) ?? null,
  );
  const trackedRow = (mod: Entry) => trackedRows?.find((d) => d.modId === mod.nexusId);
  /** The rows' updates, by key: the downloads', and the tracked rows' of the same mods. */
  const rowUpdates = $derived({
    ...downloadUpdates,
    ...Object.fromEntries(
      (downloads?.downloads ?? [])
        .filter((d) => downloadUpdates[d.key] && d.modId !== null)
        .map((d) => [`tracked:${d.modId}`, downloadUpdates[d.key]]),
    ),
  });

  async function loadTracked(game: string, fresh: boolean) {
    try {
      const found = await invoke<TrackedMod[] | null>('nexus_tracked', { game, fresh });
      if (game !== current?.game.id) return;
      tracked = found;
      const ids = found?.map((t) => t.modId).filter((id) => !nexusPages[id]) ?? [];
      if (ids.length || fresh) {
        await readPages(
          game,
          found?.map((t) => t.modId),
          fresh,
        );
      }
    } catch (e) {
      tracked = null;
      log.warn(`tracked mods: ${e}`);
    }
  }

  /** The game's mods the account endorsed (page ids; null: no one signed in, or not read). */
  let endorsed = $state<Set<number> | null>(null);
  async function loadEndorsed(game: string, fresh = false) {
    try {
      const found = await invoke<number[] | null>('nexus_endorsed', { game, fresh });
      if (game === current?.game.id) endorsed = found ? new Set(found) : null;
    } catch (e) {
      endorsed = null;
      log.warn(`endorsements: ${e}`);
    }
  }

  /** Endorses a mod page on Nexus Mods (or abstains), then reads the endorsements again. Nexus says why it refuses
   *  (a mod never downloaded from it). */
  async function setEndorsed(modId: number, version: string | null, endorse: boolean) {
    const game = current?.game.id;
    if (!game) return;
    try {
      await invoke('nexus_endorse', { game, modId, version, endorse });
    } catch (e) {
      return void notify('error', `Couldn't ${endorse ? 'endorse' : 'abstain from'} the mod: ${e}`);
    }
    await loadEndorsed(game);
  }

  // --- The games on Nexus Mods: a plugin names its game; the others are looked up once and kept (core: nexus/games.rs)
  /** The shown game's name on Nexus Mods (null: not there, or not known yet). From the games' list, which learns it
   *  first. */
  const nexusDomain = $derived(games.find((g) => g.id === current?.game.id)?.nexusDomain ?? null);
  /** The games asked about this run. */
  const nexusSought = new Set<string>();
  async function findOnNexus(game: Game) {
    nexusSought.add(game.id);
    try {
      const domain = await invoke<string | null>('nexus_find_game', { game: game.id });
      if (!domain) return;
      games = games.map((g) => (g.id === game.id ? { ...g, nexusDomain: domain } : g));
      if (downloadsGame === game.id && current?.game.id === game.id) void loadDownloads();
    } catch (e) {
      log.warn(`${game.name} on Nexus Mods: ${e}`);
    }
  }
  $effect(() => {
    const unknown = games.filter((g) => !g.nexusDomain && !nexusSought.has(g.id));
    untrack(() => unknown.forEach((g) => void findOnNexus(g)));
  });

  // (the mod list's marks: read for the game shown once Nexus's name for it is known, and again when someone signs in
  // or out)
  let marksFor = '';
  $effect(() => {
    const who = account?.account?.name;
    const game = current?.game.id;
    const marks = `${who}|${game}|${nexusDomain}`;
    untrack(() => {
      if (!who) [tracked, endorsed, marksFor] = [null, null, ''];
      else if (game && marksFor !== marks) {
        marksFor = marks;
        void loadTracked(game, false);
        void loadEndorsed(game);
      }
    });
  });

  /** The Tracked section's Refresh: the account's lists asked of Nexus again (two requests of its allowance). */
  function refreshAccountLists() {
    const game = current?.game.id;
    if (!game) return;
    void loadTracked(game, true);
    void loadEndorsed(game, true);
  }

  /** Tracks or untracks a mod page on Nexus Mods; the list kept this run follows (no request to read it again). */
  async function setTracked(modId: number, track: boolean) {
    const game = current?.game.id;
    if (!game) return;
    try {
      await invoke('nexus_track', { game, modId, track });
    } catch (e) {
      return void notify('error', `Couldn't ${track ? 'track' : 'untrack'} the mod: ${e}`);
    }
    await loadTracked(game, false);
  }

  /** Tracks every installed mod's Nexus page the account doesn't track yet, asked first with the count: each is a
   *  request of the account's allowance. One refused (a page taken down) leaves the others tracked. */
  async function trackAllInstalled() {
    const game = current?.game.id;
    if (!game || !tracked) return;
    const pages = new Set(current?.entries.flatMap((e) => (e.nexusId ? [e.nexusId] : [])));
    const ids = [...pages].filter((id) => !trackedIds.has(id));
    /** The installed mods of these pages, by name as the list has them. */
    const named = (pages: number[]) =>
      current?.entries.filter((e) => e.nexusId && pages.includes(e.nexusId)).map((e) => e.name) ?? [];
    if (!ids.length)
      return void notify(
        'info',
        'Every installed mod from Nexus Mods is tracked already.',
        '',
        undefined,
        named([...pages]),
      );
    const n = ids.length === 1 ? '1 installed mod' : `${ids.length} installed mods`;
    const sure = await confirm(
      `Track ${n} on Nexus Mods?`,
      ids.length === 1
        ? "It costs a request of your account's API allowance."
        : `Each costs a request of your account's API allowance (${ids.length} in all).`,
      '&Track',
    );
    if (!sure) return;
    const refused: string[] = [];
    const done: number[] = [];
    for (const modId of ids) {
      try {
        await invoke('nexus_track', { game, modId, track: true });
        done.push(modId);
      } catch (e) {
        refused.push(`${modId}: ${e}`);
      }
    }
    await loadTracked(game, false);
    if (refused.length) {
      log.warn(`tracking installed mods, refused: ${refused.join('; ')}`);
      const left = ids.filter((id) => !done.includes(id));
      notify(
        'warning',
        `Nexus Mods refused to track ${left.length} of ${ids.length} mods; the others are tracked.`,
        '',
        undefined,
        named(left),
      );
    } else notify('info', `Tracked ${n} on Nexus Mods.`, '', undefined, named(done));
  }

  /** What the button of a mod not downloaded yet says: Premium accounts install it from here, free ones get it on its
   *  page (Nexus gives them no download without the page's key). */
  const getLabel = $derived.by(() => (account?.account?.premium ? 'Install' : 'Download'));

  /** A Nexus file: downloaded and installed (Premium; `replace`: over that mod, not asked), else its page, where Mod
   *  Manager Download brings it back. Without `fileId`, all the mod's files. */
  async function getFile(modId: number, fileId?: number, replace?: string, answers?: FomodAnswer[]) {
    const game = current?.game;
    if (!game || !nexusDomain) return;
    if (fileId !== undefined && account?.account?.premium) {
      const path = await downloadFile(game, `nxm://${nexusDomain}/mods/${modId}/files/${fileId}`);
      if (path) await installMods([path], replace, answers && { [path]: answers });
      return;
    }
    const url = `https://www.nexusmods.com/${nexusDomain}/mods/${modId}?tab=files`;
    void call('open_link', { url: fileId === undefined ? url : `${url}&file_id=${fileId}` });
  }

  /** A mod not downloaded yet: its main file, asked which when its page has several. */
  async function getMod(modId: number) {
    if (!account?.account?.premium) return getFile(modId);
    const files = pageFiles[modId] ?? (await call<ModFile[]>('nexus_files', { game: current?.game.id, modId }));
    if (!files) return;
    const main = files.filter((f) => f.category === 'MAIN');
    const offered = main.length ? main : currentFiles(files);
    if (!offered.length) return void notify('info', 'The mod has no files to download on Nexus Mods.');
    if (offered.length === 1) return getFile(modId, offered[0].fileId);
    quick = {
      placeholder: 'Which file should be installed?',
      items: offered.map((f) => ({ id: `${f.fileId}`, label: f.name, icon: 'archive', description: f.version ?? '' })),
      onpick: (item) => void getFile(modId, Number(item.id)),
    };
  }

  /** The downloads being updated, by key: a second click while one is on its way does nothing. */
  const updating = new Set<string>();
  /** "Update to ...": the update's archive when it is downloaded, else (a Premium account) downloaded from Stroma, then
   *  installed in the mod's place (`installMods`); a free account gets its file on Nexus Mods, where Mod
   *  Manager Download brings it back (Nexus gives free accounts no download without its page's key).
   *  `auto`: Auto Update's (Premium: no page to open). */
  async function updateDownload(d: Download, auto = false) {
    const checked = rowUpdates[d.key];
    const file = checked?.file;
    if (!file || updating.has(d.key)) return;
    updating.add(d.key);
    try {
      const archive = d.archives.find((a) => a.fileId === file.fileId);
      if (archive) await installMods([`${downloads?.folder ?? ''}\\${archive.file}`], checked.modName);
      else if (d.modId !== null && (!auto || account?.account?.premium))
        await getFile(d.modId, file.fileId, checked.modName);
    } finally {
      updating.delete(d.key);
    }
  }
  // (read when the view opens, and again for another game)
  $effect(() => {
    if (sidebarVisible && sideShown === 'downloads' && current && current.game.id !== downloadsGame)
      void loadDownloads();
  });
  // A game with mods from Nexus Mods has their updates read when it shows, for the mod list's flags and Auto Update, as
  // VS Code checks in the background (Nexus's files: no API requests spent).
  $effect(() => {
    const game = current?.game.id;
    const nexus = nexusDomain && current?.entries.some((e) => e.nexusId != null);
    if (game && nexus && game !== downloadsGame) untrack(() => void loadDownloads());
  });
  // Auto Update: a mod set to it updates once its update is found (each file once a run).
  const autoUpdated = new Set<string>();
  $effect(() => {
    const found = Object.values(downloadUpdates);
    if (!account?.account?.premium) return;
    untrack(() => {
      for (const u of found) {
        if (u.updates !== 'auto' || u.update.kind !== 'available' || autoUpdated.has(`${u.key}:${u.update.fileId}`))
          continue;
        autoUpdated.add(`${u.key}:${u.update.fileId}`);
        const d = downloads?.downloads.find((x) => x.key === u.key);
        if (d) void updateDownload(d, true);
      }
    });
  });

  // The installed mods changed (installed, deleted, renamed, updated, gone from the folder): what the downloads and the
  // tracked mods say of them is read again, so their rows and the open page follow the mod list.
  const installedMods = $derived(
    current &&
      JSON.stringify([
        current.game.id,
        ...current.entries.flatMap((e) => (e.isSeparator ? [] : [`${e.name}|${e.version ?? ''}`])).sort(),
      ]),
  );
  let installedSeen = '';
  $effect(() => {
    const now = installedMods;
    untrack(() => {
      const game = current?.game.id;
      const before = installedSeen;
      installedSeen = now ?? '';
      // (another game's are read as it shows)
      if (!game || !before || before === now || JSON.parse(before)[0] !== game) return;
      if (downloadsGame === game) void loadDownloads();
      else if (tracked) void loadTracked(game, false);
    });
  });

  const archivePath = (d: Download) => `${downloads?.folder ?? ''}\\${d.archives[0]?.file ?? ''}`;
  /** The download whose page the Secondary Side Bar shows: the selected one. */
  const openDownload = $derived(
    [...(downloads?.downloads ?? []), ...(trackedRows ?? [])].find((d) => d.key === selectedDownload) ?? null,
  );
  /** The pages' files, by page id (read as a page opens; the core keeps them for the run). */
  let pageFiles = $state<Record<number, ModFile[]>>({});
  /** The page's open tab, kept from one download to the next. */
  let pageTab = $state<'details' | 'changelog'>('details');
  async function readPageFiles(modId: number) {
    const game = current?.game.id;
    if (!game || pageFiles[modId]) return;
    try {
      const files = await invoke<ModFile[]>('nexus_files', { game, modId });
      pageFiles = { ...pageFiles, [modId]: files };
    } catch (e) {
      log.warn(`Nexus Mods files: ${e}`);
    }
  }
  $effect(() => {
    const modId = openDownload?.modId;
    if (modId != null && partVisible(partOf('download'))) void readPageFiles(modId);
  });
  /** The page's Manage menu, while open (under its gear). */
  let pageMenu = $state<{ x: number; y: number; keyboard: boolean } | null>(null);
  function openOnNexus(d: Download) {
    if (d.modId !== null) openNexusPage(d.modId);
  }
  /** A mod page of the open game on Nexus Mods, in the browser. */
  function openNexusPage(modId: number) {
    if (nexusDomain) void call('open_link', { url: `https://www.nexusmods.com/${nexusDomain}/mods/${modId}` });
  }
  /** A download's or tracked mod's Manage menu (also its right-click menu): install it (again), its updates, its Nexus
   *  page, its installed mod, its archive in File Explorer, and deleting it. */
  function downloadMenu(d: Download): MenuEntry[] {
    const page = d.modId !== null && nexusDomain;
    const id = d.modId;
    const checked = rowUpdates[d.key];
    const mod = d.installed[0]?.name;
    return [
      ...(d.archives.length
        ? [
            { label: mod ? 'Reinstall' : 'Install', run: () => installMods([archivePath(d)]) },
            { label: 'Choose Files...', run: () => void sortFiles({ archive: archivePath(d) }) },
            'separator' as const,
          ]
        : !mod && id !== null
          ? [{ label: getLabel, disabled: !page, run: () => void getMod(id) }, 'separator' as const]
          : []),
      ...(checked ? [...updateEntries(checked.modName, checked.updates), 'separator' as const] : []),
      { label: 'Open on Nexus Mods', disabled: !page, run: () => openOnNexus(d) },
      ...(tracked && page && id !== null
        ? [
            trackedIds.has(id)
              ? { label: 'Untrack', run: () => void setTracked(id, false) }
              : { label: 'Track', run: () => void setTracked(id, true) },
          ]
        : []),
      ...(mod ? [{ label: 'Show in Mod List', run: () => void showInModList(mod) }] : []),
      ...(d.archives.length
        ? [
            {
              label: 'Reveal in File Explorer',
              run: () => void call('reveal_download', { game: current?.game.id, file: d.archives[0].file }),
            },
            'separator' as const,
            { label: 'Delete', run: () => deleteDownload(d) },
          ]
        : []),
    ];
  }

  /** Deletes a download's archives, asked first as the Explorer asks; its installed mods stay. */
  async function deleteDownload(d: Download) {
    const name = (d.modId === null ? undefined : nexusPages[d.modId])?.name ?? d.name;
    const n = d.archives.length;
    const sure = await confirm(
      `Are you sure you want to delete '${name}'?`,
      `${n === 1 ? 'Its archive goes' : `Its ${n} archives go`} to the Recycle Bin${
        d.installed.length ? '; the mods installed from it stay' : ''
      }.`,
      '&Move to Recycle Bin',
    );
    if (!sure) return;
    await call('delete_download', { game: current?.game.id, files: d.archives.map((a) => a.file) });
    await loadDownloads();
  }
  // --- "Mod Manager Download" links (#10, core: nexus/download.rs) and "Install with Stroma" on archives (#36)
  /** Downloads each link and installs each archive Stroma was given (the core keeps them until taken: what was given
   *  at start waits for the window). Archives go into the game shown; with none shown, Stroma says to open one. */
  async function takeGiven() {
    const given = await invoke<{ links: string[]; archives: string[] }>('take_given');
    if (given.archives.length) {
      if (current) await installMods(given.archives);
      else notify('info', 'Open a game to install the archive into, then choose Install with Stroma again.');
    }
    for (const link of given.links) await downloadLink(link);
  }

  // Which program opens Nexus Mods' links (#46, core: shell.rs): asked during setup, in Settings (Windows: Nexus Mods
  // Links) and after connecting a Nexus account. Another program's links are only taken when the user says so.
  /** Whether Stroma may take the links: yes when nobody or Stroma has them, else as the user answers. */
  async function mayTakeLinks(): Promise<boolean> {
    const links = await call<NexusLinks>('nexus_links');
    if (!links?.other) return true;
    return confirm(
      `Open Nexus Mods links with Stroma instead of ${links.other}?`,
      `Mod Manager Download links open with ${links.other} now. Turning this off in Settings gives them back to it.`,
      'Use &Stroma',
    );
  }

  /** After connecting a Nexus account: offers to open its links with Stroma, naming the program that has them. */
  async function offerLinks() {
    const links = await call<NexusLinks>('nexus_links');
    if (!links || links.ours) return;
    notify(
      'info',
      'Open Nexus Mods links with Stroma?',
      links.other
        ? `Mod Manager Download links open with ${links.other} now; Settings gives them back to it later.`
        : "Mod Manager Download on Nexus Mods then downloads into the game's downloads.",
      { label: 'Use Stroma', run: () => void changeSetting('windows-nexus-links', true, true) },
    );
  }

  /** Downloads the file a link names into the downloads of the game it is for (asked when several games are), with
   *  the progress in a notification, then offers to install it. A collection's link (Nexus's "Download with Mod
   *  Manager" on a collection, #64) opens its page instead, in the game's profile. */
  async function downloadLink(link: string) {
    const domain = /^nxm:\/\/([^/?#]+)/i.exec(link)?.[1].toLowerCase() ?? '';
    const found = games.filter((g) => g.nexusDomain === domain);
    if (!found.length)
      return notify(
        'error',
        `No game here takes Nexus Mods' "${domain}" downloads.`,
        'Add the game first, then download again.',
      );
    const game =
      found.length === 1
        ? found[0]
        : await new Promise<Game | undefined>((done) => {
            quick = {
              placeholder: 'Which game should the download go to?',
              items: found.map((g) => ({ id: g.id, label: g.name, icon: 'layers', description: g.library })),
              onpick: (item) => done(found.find((g) => g.id === item.id)),
              oncancel: () => done(undefined),
            };
          });
    if (!game) return;
    const collection = /^nxm:\/\/[^/]+\/collections\/([^/?#]+)/i.exec(link)?.[1];
    if (collection) return void openCollectionLink(game, collection);
    const path = await downloadFile(game, link);
    if (!path) return;
    const name = path.split('\\').pop() ?? path;
    const here = current?.game.id === game.id;
    notify(
      'info',
      `Downloaded ${name}${here ? '' : ` for ${game.name}`}.`,
      '',
      here ? { label: 'Install', run: () => void installMods([path]) } : undefined,
    );
  }

  /** Downloads a link's file into the game's downloads, its progress in a notification; the file's path (null when
   *  cancelled or refused: said already). */
  async function downloadFile(game: Game, link: string): Promise<string | null> {
    const path = await withProgress(`download:${game.id}`, 'Downloading', (progress) =>
      call<string | null>('download_nxm', { game: game.id, link, progress }),
    );
    if (path && downloadsGame === game.id) void loadDownloads();
    return path ?? null;
  }

  /** "Change Downloads Folder..." (the folder picker), or with `reset` back to the game's own Downloads\. */
  async function chooseDownloadsFolder(reset = false) {
    const view = await call<DownloadsView>(reset ? 'reset_downloads_folder' : 'choose_downloads_folder', {
      game: current?.game.id,
    });
    if (view) {
      downloads = view;
      await loadDownloads();
    }
  }

  /** The install dialog's question, while it is open; `answer` closes it. */
  type DialogQuestion = Pick<PendingInstall, 'title' | 'version' | 'author' | 'description'> & {
    parts: PartsView;
    verb: 'Install' | 'Save';
    nexus?: 'busy' | NexusFound | null;
  };
  let dialog = $state<(DialogQuestion & { answer: (c: Choice | null) => void }) | null>(null);
  /** Opens the install dialog and waits for its answer. */
  function ask(question: DialogQuestion): Promise<Choice | null> {
    return new Promise((resolve) => {
      dialog = {
        ...question,
        answer: (choice) => {
          dialog = null;
          resolve(choice);
        },
      };
    });
  }

  /** The ⚙ on a mod with parts: the dialog again, with this profile's choice, and Save. */
  async function configureParts(entry: Entry) {
    if (!entry.parts) return;
    const choice = await ask({
      title: entry.name,
      version: entry.version,
      author: null,
      description: null,
      parts: entry.parts,
      verb: 'Save',
    });
    if (choice) await edit('choose_parts', { name: entry.name, choice });
  }

  // --- The mod list's menu and its actions (#42: the Explorer's menu, groups and keys, checked live)
  /** The mods under a separator, up to the next one. */
  function groupMods(label: string): Entry[] {
    const list = current?.entries ?? [];
    const at = list.findIndex((e) => e.isSeparator && e.name === label);
    const next = list.findIndex((e, i) => i > at && e.isSeparator);
    return at < 0 ? [] : list.slice(at + 1, next < 0 ? undefined : next);
  }

  function modMenu(at: Entry | null, selected: Entry[]): MenuEntry[] {
    const addSeparator = { label: 'New Separator...', run: () => newSeparator(at) };
    const filterMods = menuEntry(command('filter-mods'), bindings);
    if (!at)
      return [
        menuEntry(command('install-mod'), bindings),
        menuEntry(command('clean-up-unused'), bindings),
        addSeparator,
        'separator',
        filterMods,
        'separator',
        ...foldEntries(),
        'separator',
        {
          label: 'Reveal in File Explorer',
          run: () => void call('reveal_mod', { game: current?.game.id, name: null }),
        },
      ];
    // (the mods acted on: the selection's, a separator's own mods counted in)
    const mods = selected.flatMap((e) => (e.isSeparator ? groupMods(e.name) : [e])).filter((e) => !e.isSeparator);
    const allOn = mods.length > 0 && mods.every((m) => m.enabled);
    const several = selected.length > 1 || at.isSeparator;
    return [
      ...(several
        ? []
        : [
            { label: 'Open', keybinding: 'Enter', run: () => openModWindow(at) },
            { label: 'Edit Notes', run: () => openModWindow(at, 'notes') },
            'separator' as const,
          ]),
      {
        label: `${allOn ? 'Disable' : 'Enable'}${several ? ' All' : ''}`,
        keybinding: several ? undefined : 'Space',
        disabled: !mods.length,
        run: () => setEnabled(mods, !allOn),
      },
      ...(at.parts && selected.length === 1 ? [{ label: 'Choose Parts...', run: () => configureParts(at) }] : []),
      ...(several || at.missing ? [] : [...optionsEntries(at), fixFiles(at), ...toolEntries(at)]),
      'separator',
      addSeparator,
      filterMods,
      ...(at.isSeparator
        ? ['separator' as const, ...foldEntries()]
        : [
            { label: 'Move To', run: () => {}, submenu: moveToEntries(selected.filter((e) => !e.isSeparator)) },
            ...(selected.length === 1 ? requirementEntries(at) : []),
            ...nexusEntries(at, selected.length === 1),
            'separator' as const,
            ...(conflictCounts[at.name] ? [{ label: 'Show Conflicts', run: () => void showConflicts(at.name) }] : []),
            ...(selected.length === 1
              ? winEntries(at.name, packedWinners(conflicts.find((c) => c.name === at.name)?.loses ?? []))
              : []),
            ...(at.updateNote && selected.length === 1
              ? [{ label: 'Dismiss Update Note', run: () => void edit('dismiss_update_note', { name: at.name }) }]
              : []),
            { label: 'Reveal in File Explorer', keybinding: 'Shift+Alt+R', run: () => revealMod(at) },
          ]),
      'separator',
      { label: 'Rename...', keybinding: 'F2', run: () => void modList?.rename(at) },
      { label: 'Delete', keybinding: 'Del', run: () => deleteEntries(selected) },
    ];
  }

  /** A mod's "Fix Files..." (#55). */
  const fixFiles = (mod: Entry) => ({
    label: 'Fix Files...',
    disabled: isRunning,
    run: () => void sortFiles({ name: mod.name }),
  });

  /** A mod's tool entries (#65): Mark as Tool... asks where its files go; a tool's menu changes that or unmarks it. */
  function toolEntries(mod: Entry): MenuEntry[] {
    const ask = () => {
      quick = {
        title: mod.tool ? 'Change Tool Files' : 'Mark as Tool',
        placeholder: `Where do ${mod.name}'s files go?`,
        items: [
          {
            id: 'game',
            label: 'Into the Game',
            description: 'As its layout says: a tool that must sit beside the game',
          },
          { id: 'own', label: 'Nowhere', description: 'It runs from its own folder; the game gets none of its files' },
        ],
        active: mod.tool ?? 'own',
        onpick: (item) => void edit('set_mod_tool', { name: mod.name, tool: item.id }),
      };
    };
    return mod.tool
      ? [
          { label: 'Change Tool Files...', disabled: isRunning, run: ask },
          {
            label: 'Unmark as Tool',
            disabled: isRunning,
            run: () => void edit('set_mod_tool', { name: mod.name, tool: null }),
          },
        ]
      : [{ label: 'Mark as Tool...', disabled: isRunning, run: ask }];
  }

  /** A mod's Nexus Mods entries (#47): its page; tracking and endorsing it while someone is signed in. */
  // A mod's updates (#46): VS Code's Auto Update (its extension menu's "0_update" group; Premium only here, as a
  // free account's update needs the file's page) and Ignore Updates (the update isn't shown; the row says so).
  // Mod.toml keeps the choice, and an update keeps it.
  function updateEntries(name: string, updates: ModUpdates | null | undefined): MenuEntry[] {
    const set = (to: ModUpdates) => async () => {
      await edit('set_mod_updates', { name, updates: updates === to ? null : to });
      if (downloads) await loadDownloads();
    };
    return [
      ...(account?.account?.premium ? [{ label: 'Auto Update', checked: updates === 'auto', run: set('auto') }] : []),
      { label: 'Ignore Updates', checked: updates === 'ignore', run: set('ignore') },
    ];
  }

  function nexusEntries(mod: Entry, one: boolean): MenuEntry[] {
    const id = mod.nexusId;
    if (!one || id === null || id === undefined || !nexusDomain) return [];
    const isTracked = trackedIds.has(id);
    const isEndorsed = !!endorsed?.has(id);
    return [
      'separator',
      { label: 'Open on Nexus Mods', run: () => openNexusPage(id) },
      ...(tracked ? [{ label: isTracked ? 'Untrack' : 'Track', run: () => void setTracked(id, !isTracked) }] : []),
      ...(endorsed
        ? [
            {
              label: isEndorsed ? 'Abstain from Endorsing' : 'Endorse',
              run: () => void setEndorsed(id, mod.version, !isEndorsed),
            },
          ]
        : []),
      'separator',
      ...modUpdate(mod.name),
      ...updateEntries(mod.name, mod.updates),
    ];
  }

  /** Does something about a requirement of mod `name`'s (the mod page's buttons, the mod list's menu). */
  function runRequirement(name: string, r: Requirement, action: RequirementAction) {
    const installed = current?.entries.find((e) => !e.isSeparator && e.name === r.installed);
    if (action === 'switch-on' && installed) setEnabled([installed], true);
    else if (action === 'get' && r.nexusId != null) void getMod(r.nexusId);
    else if (action === 'open' && r.url) void call('open_link', { url: r.url });
    else if ((action === 'ignore' || action === 'warn') && r.nexusId != null)
      void edit('ignore_requirement', { name, nexusId: r.nexusId, ignore: action === 'ignore' });
  }

  /** A download's installed mod in the open profile (its page's requirements stand as they do for it). */
  const profileModOf = (d: Download): Entry | undefined =>
    current?.entries.find((e) => !e.isSeparator && d.installed.some((i) => i.name === e.name));

  /** A mod's menu entries for its requirements that are switched off: Switch On each, and Ignore Requirements
   *  (ticked: not warned about). None when it has none. */
  function requirementEntries(mod: Entry): MenuEntry[] {
    const off = (mod.requirements ?? []).filter((r) => (r.state === 'off' && !r.optional) || r.state === 'ignored');
    if (!off.length) return [];
    const fixes = unmet(mod).map((r) => ({
      label: `Switch On ${r.name}`,
      run: () => runRequirement(mod.name, r, 'switch-on'),
    }));
    const ignore = off.map((r) => ({
      label: r.name,
      checked: r.state === 'ignored',
      run: () => runRequirement(mod.name, r, r.state === 'ignored' ? 'warn' : 'ignore'),
    }));
    return ['separator', ...fixes, { label: 'Ignore Requirements', run: () => {}, submenu: ignore }];
  }

  function setEnabled(mods: Entry[], enabled: boolean) {
    const names = mods.filter((m) => m.enabled !== enabled).map((m) => m.name);
    if (names.length) void edit('set_mod_enabled', { names, enabled });
  }

  const revealMod = (entry: Entry) => void call('reveal_mod', { game: current?.game.id, name: entry.name });

  function renameEntry(entry: Entry, name: string) {
    void edit(entry.isSeparator ? 'rename_separator' : 'rename_mod', { old: entry.name, new: name });
  }

  /** New Separator...: a new row above the row it was asked on (the end of the list from the empty area), named in
   *  place (#42). */
  function newSeparator(above: Entry | null) {
    if (!current) return;
    const list = current.entries;
    void modList?.newSeparator(above ? list.indexOf(above) : list.length);
  }

  /** Moves mods, in their order, to where `place` says in the list as it is (the index they go before). */
  async function moveMods(mods: Entry[], place: (list: Entry[]) => number) {
    const at = (list: Entry[], name: string) => list.findIndex((e) => !e.isSeparator && e.name === name);
    let after: string | null = null;
    for (const mod of mods) {
      const now = current?.entries ?? [];
      const from = at(now, mod.name);
      const to = after === null ? place(now) : at(now, after) + 1;
      if (from >= 0 && from !== to && from !== to - 1) await edit('move_entry', { from, to });
      after = mod.name;
    }
  }

  /** Move To's submenu: the top (first in the first separator's group), the bottom, or after a mod or separator. */
  const moveToEntries = (mods: Entry[]): MenuEntry[] => [
    { label: 'Top', run: () => void moveMods(mods, (list) => (list[0]?.isSeparator ? 1 : 0)) },
    { label: 'Bottom', run: () => void moveMods(mods, (list) => list.length) },
    'separator',
    { label: 'Mod or Separator...', run: () => moveAfter(mods) },
  ];

  /** Move To > Mod or Separator...: the mods go right after the one picked (first in a separator's group). */
  function moveAfter(mods: Entry[]) {
    const list = current?.entries ?? [];
    const moving = new Set(mods.map((m) => m.name));
    let group = '';
    const items = list.flatMap((e) => {
      if (e.isSeparator) group = e.name;
      if (!e.isSeparator && moving.has(e.name)) return [];
      return [
        e.isSeparator
          ? { id: `s:${e.name}`, label: e.name, icon: 'symbol-namespace' }
          : { id: `m:${e.name}`, label: e.name, description: group },
      ];
    });
    quick = {
      placeholder: `Move ${mods.length === 1 ? mods[0].name : `${mods.length} mods`} after which mod or separator?`,
      items,
      onpick: (item) =>
        moveMods(mods, (now) => {
          const separator = item.id.startsWith('s:');
          return now.findIndex((e) => e.isSeparator === separator && e.name === item.id.slice(2)) + 1;
        }),
    };
  }

  /** Delete: separators go at once (their mods stay); mods are asked about first, as the Explorer asks
   *  (fileActions.ts getMoveToTrashMessage), and go to the Recycle Bin. */
  async function deleteEntries(list: Entry[]) {
    const mods = list.filter((e) => !e.isSeparator).map((e) => e.name);
    if (mods.length && !(await sureToDelete(mods))) return;
    for (const e of list)
      await edit(
        e.isSeparator ? 'remove_separator' : 'delete_mod',
        e.isSeparator ? { label: e.name } : { name: e.name },
      );
  }

  /** The question before mods go to the Recycle Bin (`why`: a line on why these, first). */
  function sureToDelete(mods: string[], why = '') {
    return confirm(
      mods.length === 1
        ? `Are you sure you want to delete '${mods[0]}'?`
        : `Are you sure you want to delete the following ${mods.length} mods?`,
      `${why ? why + '\n\n' : ''}${mods.length > 1 ? mods.join('\n') + '\n\n' : ''}${
        mods.length === 1 ? 'It leaves' : 'They leave'
      } every profile. You can restore from the Recycle Bin.`,
      '&Move to Recycle Bin',
    );
  }

  /** Clean Up Unused Mods: the mods no profile has on, as VS Code's multi-select quick pick, each with its Keep box
   *  unticked; those an update left behind (`outdated`: name, why) first and said so. What isn't kept goes to the
   *  Recycle Bin, after the question. After a collection's update (`outdated` given) it shows only when one of those
   *  is unused. */
  async function cleanUpUnusedMods(outdated?: Record<string, string>) {
    if (!current) return;
    const names = await call<string[]>('unused_mods', { game: current.game.id });
    if (!names) return;
    const old = (n: string) => outdated?.[n];
    if (outdated && !names.some(old)) return;
    if (!names.length) return notify('info', 'Every mod is on in a profile: none to clean up.');
    const sorted = [...names.filter(old), ...names.filter((n) => !old(n))];
    const kept = await new Promise<PickItem[] | null>((resolve) => {
      quick = {
        title: `Clean Up Unused Mods: ${plural(names.length, 'mod')} not used in any profile`,
        placeholder: 'Tick the mods to keep. The rest go to the Recycle Bin.',
        items: sorted.map((n) => ({
          id: n,
          label: n,
          icon: old(n) ? 'history' : 'package',
          description: old(n) ?? 'Not on in any profile',
        })),
        canPickMany: true,
        matchOnDescription: true,
        onaccept: resolve,
        oncancel: () => resolve(null),
      };
    });
    if (!kept) return;
    const gone = sorted.filter((n) => !kept.some((k) => k.id === n));
    if (!gone.length || !(await sureToDelete(gone, 'No profile has these mods on.'))) return;
    for (const name of gone) await edit('delete_mod', { name });
  }

  /** Files are dragged over the window while a game is open: the editor area shows it takes them (VS Code's editor
   *  drop overlay, editorDropTarget.ts). */
  let dropping = $state(false);
  $effect(() =>
    unlisten(
      getCurrentWebview().onDragDropEvent(({ payload }) => {
        if (payload.type === 'enter') dropping = !!current;
        else if (payload.type === 'leave') dropping = false;
        else if (payload.type === 'drop') {
          dropping = false;
          if (current) installMods(payload.paths);
        }
      }),
    ),
  );

  /** A change to the open game: the core saves it and answers with the new view. */
  async function edit(command: string, args: Record<string, unknown>) {
    editorTabs?.keep(profileTab); // (an edit keeps a preview tab, as VS Code's first change to a previewed file)
    if (current)
      await showView(call<GameView>(command, { game: current.game.id, profile: current.game.profile, ...args }));
  }

  // Restart to Update: the new Stroma quit before taking over (handoff.rs), so this one stays and says so.
  $effect(() => unlisten(listen<string>('handoff-failed', (e) => notify('error', e.payload))));
  // A library's marker opened from Explorer while Stroma runs (core: commands::open_paths): its games show.
  $effect(() => unlisten(listen<string>('library-added', (e) => libraryAdded(e.payload))));
  // "Mod Manager Download" links and archives Stroma was started with, or handed by a second start (#10, #36): taken
  // once the games are read (the core keeps them until then).
  $effect(() => unlisten(listen('given', () => !loading && void takeGiven())));
  $effect(() => {
    if (!loading) untrack(() => void takeGiven());
  });
  $effect(() => unlisten(listen<string>('open-failed', (e) => notify('error', e.payload))));

  // At start: where Stroma.exe was put (notices, once until dismissed), and the games.
  onMount(() => {
    invoke<Notice[]>('library_notices')
      .then((found) => notifications.add(...found))
      .catch((e) => log.warn(`library notices: ${e}`));
    // (what didn't fit in Settings.toml: its default is used meanwhile)
    invoke<string[]>('settings_problems')
      .then((found) => found.forEach(showSettingsProblem))
      .catch((e) => log.warn(`settings problems: ${e}`));
    // (the window shows once the workbench is as it was left: never half-built)
    Promise.all([restoreUiState(), refresh()]).finally(windowReady);
    // (Restart to Update: the Stroma taken over from has quit, its games are free: read them again, the active tab's
    // too when it was refused meanwhile)
    void listen('handed-over', async () => {
      await refresh();
      if (profileOf(activeTab) && !views[activeTab]) void showView(viewOf(activeTab), activeTab);
    });
  });

  // The status bar is VS Code's "no folder open" purple until a game is set up, then its blue (app.css, has-game).
  $effect(() => {
    document.documentElement.classList.toggle('has-game', hasGame);
  });

  // --- Quick input: adding a game, naming and deleting profiles, the command palette
  let quick = $state.raw<QuickRequest | null>(null);

  // --- Customize Layout (layoutActions.ts CustomizeLayoutAction): a quick pick of the layout's switches without a
  // field, open until closed (Escape, its Close button, the command again). A row or its eye runs the switch; the list
  // follows the layout while open, the row last picked staying active. Restore Defaults resets what VS Code's does
  // (menu bar, activity bar, status bar, the quick input's place), not the parts shown.
  const CUSTOMIZE_LAYOUT = 'Customize Layout';
  /** The gap between the cards and the window's edges (app.css --gutter). A card on the window's outer edge takes it
   *  out of its own size, as VS Code's (paneCompositePart.ts getFloatingInset: the secondary side bar; the side bar
   *  with the activity bar hidden). */
  const GUTTER = 4;
  /** The row last picked: active again when the list is redrawn. */
  let layoutPicked: string | undefined;
  /** The quick input's Center place: a quarter down the window, centred (quickInputController.ts setAlignment). */
  const quickInputCentre = () => ({ top: Math.round(window.innerHeight * 0.25) / window.innerHeight, centre: 0.5 });
  const isQuickInputCentre = (p: typeof palettePlace) =>
    !!p &&
    Math.abs(p.top - quickInputCentre().top) * window.innerHeight < 1 &&
    Math.abs(p.centre - 0.5) * window.innerWidth < 1;
  /** The switches: a visibility toggle (an eye) or an option of a group (a tick when in force). */
  type LayoutRow = { id: string; label: string; icon: string; on: boolean; run: () => void; group?: string };
  const layoutRows = (): (LayoutRow & { toggle?: boolean })[] => {
    const toggle = (id: string, label: string, icon: string, on: boolean, group?: string) => ({
      id,
      label,
      icon,
      on,
      group,
      toggle: true,
      run: command(id).run,
    });
    // (the side bars' icons follow their sides: layoutActions.ts' contextual icons)
    const [primary, secondary] = sidebarRight ? ['right', 'left'] : ['left', 'right'];
    return [
      toggle('toggle-menu-bar', 'Menu Bar', 'layout-menubar', titleBar['menu-bar'], 'Visibility'),
      {
        ...toggle('activity-bar-hide', 'Activity Bar', `layout-activitybar-${primary}`, activityBarVisible),
        id: 'toggle-activity-bar', // (workbench.action.toggleActivityBarVisibility: not in the palette)
        run: () => (activityBarVisible = !activityBarVisible),
      },
      toggle('toggle-sidebar', 'Primary Side Bar', `layout-sidebar-${primary}`, sidebarVisible),
      toggle('toggle-secondary-side-bar', 'Secondary Side Bar', `layout-sidebar-${secondary}`, secondaryVisible),
      toggle('toggle-panel', 'Panel', 'layout-panel', panelVisible),
      toggle('toggle-statusbar', 'Status Bar', 'layout-statusbar', statusBarVisible),
      {
        id: 'move-sidebar-left',
        group: 'Primary Side Bar Position',
        label: 'Left',
        icon: 'layout-sidebar-left',
        on: !sidebarRight,
        run: () => (sidebarRight = false),
      },
      {
        id: 'move-sidebar-right',
        label: 'Right',
        icon: 'layout-sidebar-right',
        on: sidebarRight,
        run: () => (sidebarRight = true),
      },
      ...(['left', 'right', 'center', 'justify'] as const).map((value, i) => ({
        id: `align-panel-${value}`,
        group: i === 0 ? 'Panel Alignment' : undefined,
        label: value[0].toUpperCase() + value.slice(1),
        icon: `layout-panel-${value}`,
        on: panelAlignment === value,
        run: command(`align-panel-${value}`).run,
      })),
      {
        id: 'quick-input-top',
        group: 'Quick Input Position',
        label: 'Top',
        icon: 'arrow-up',
        on: !palettePlace,
        run: () => (palettePlace = null),
      },
      {
        id: 'quick-input-center',
        label: 'Center',
        icon: 'circle',
        on: isQuickInputCentre(palettePlace),
        run: () => (palettePlace = quickInputCentre()),
      },
    ];
  };
  const layoutItems = (): PickItem[] =>
    layoutRows().map((r) => {
      const ariaLabel = r.toggle
        ? `${r.label} (${r.on ? 'Select to Hide' : 'Select to Show'})`
        : `${r.label}${r.on ? ' (Active)' : ''}`;
      return {
        id: r.id,
        label: r.label,
        icon: r.icon,
        keybinding: keyOf(r.id),
        separator: r.group,
        checked: !r.toggle && r.on,
        ariaLabel,
        button: r.toggle ? { icon: r.on ? 'eye' : 'eye-closed', tooltip: ariaLabel } : undefined,
      };
    });
  function pickLayout(item: PickItem) {
    layoutPicked = item.id;
    layoutRows()
      .find((r) => r.id === item.id)
      ?.run();
  }
  const layoutRequest = (): QuickRequest => ({
    title: CUSTOMIZE_LAYOUT,
    placeholder: '',
    hideInput: true,
    keepOpen: true,
    ignoreFocusOut: true,
    items: layoutItems(),
    active: layoutPicked,
    buttons: [
      { icon: 'discard', tooltip: 'Restore Defaults', run: restoreLayoutDefaults },
      { icon: 'close', tooltip: 'Close', run: () => (quick = null) },
    ],
    onpick: pickLayout,
    onbutton: pickLayout,
  });
  function customizeLayout() {
    if (quick?.title === CUSTOMIZE_LAYOUT) {
      quick = null;
      return;
    }
    layoutPicked = undefined;
    quick = layoutRequest();
  }
  function restoreLayoutDefaults() {
    titleBar = { ...titleBar, 'menu-bar': true };
    activityBarVisible = true;
    sidebarRight = false;
    panelAlignment = 'center';
    panelPosition = 'bottom'; // (VS Code resets workbench.panel.defaultLocation)
    statusBarVisible = true;
    palettePlace = null;
  }
  // Open, it follows the layout (VS Code redraws it when a layout context key changes).
  $effect(() => {
    layoutItems();
    untrack(() => quick?.title === CUSTOMIZE_LAYOUT && (quick = layoutRequest()));
  });

  // --- The Nexus Mods account (#32): VS Code's Accounts item and menu (globalCompositeBar.ts). Without Nexus's sign-in
  // (until Nexus registers Stroma) signing in takes a personal API key instead, as VS Code's GitHub sign-in falls back
  // to a personal access token (github-authentication flows.ts PatFlow): Nexus's page in the browser, then the key's
  // form where the user looks on coming back (ApiKeyForm: in the welcome step, else a dialog; the quick input at the
  // window's top edge was easy to miss, the user found, 12-15). Nexus tolerates personal keys while an app is in testing or for personal
  // use only (API Acceptable Use Policy): the key path goes before Stroma is public (docs/ROADMAP.md).
  let account = $state<AccountView | null>(null);
  // Signed in from before: the sign-in is checked with Nexus once (the account as it is now, and the API's limits for
  // the status bar). A refused one (a replaced or revoked key), then or at any later request, puts VS Code's sign-in
  // request on the Accounts item: its "1" badge and the menu's "Sign in again..." (no pop-up, the user chose 12-15).
  call<AccountView>('nexus_account').then(async (v) => {
    if (!v) return;
    account = v;
    if (v.account) account = (await call<AccountView>('nexus_refresh')) ?? account;
  });
  $effect(() =>
    unlisten(listen<boolean>('nexus-refused', (e) => account && (account = { ...account, refused: e.payload }))),
  );
  const accountsBadge = $derived<ActivityBadge | null>(
    account?.account && account.refused ? { kind: 'number', description: 'Sign in requested' } : null,
  );
  /** Nexus's API Access page, where a personal API key is made and copied. */
  const API_ACCESS_PAGE = 'https://www.nexusmods.com/users/myaccount?tab=api';

  async function signIn() {
    if (account?.available) {
      connected(await call<AccountView>('nexus_sign_in'));
      return;
    }
    keyAsk = { key: '', error: null, busy: false };
    await call('open_link', { url: API_ACCESS_PAGE });
  }

  /** The API key asked for (ApiKeyForm's state, in the welcome step or the dialog), null when not. */
  let keyAsk = $state<{ key: string; error: string | null; busy: boolean } | null>(null);

  /** Sign In with the key typed: Nexus's refusal shows under the input, which stays for another try. */
  async function useKey() {
    if (!keyAsk || keyAsk.busy) return;
    keyAsk.busy = true;
    keyAsk.error = null;
    try {
      const view = await invoke<AccountView>('nexus_use_api_key', { key: keyAsk.key.trim() });
      keyAsk = null;
      connected(view);
    } catch (e) {
      if (keyAsk) keyAsk = { ...keyAsk, error: String(e), busy: false };
    }
  }

  /** The account after a sign-in: once connected, Stroma says what it can do with it (the welcome step shows that
   *  itself, else the account dialog) and offers to open its links (#46). */
  function connected(view: AccountView | null) {
    account = view ?? account;
    if (!view?.account) return;
    if (!onboarding) accountShown = true;
    void offerLinks();
  }
  /** The account dialog (AccountTiers) shows. */
  let accountShown = $state(false);

  // The Nexus Mods API's requests left, in the status bar while signed in (core: nexus/client.rs Limits): read once,
  // then from each answer that changes them (`nexus-limits`). Nexus allows a number a day, then a number an hour.
  let nexusLimits = $state<NexusLimits | null>(null);
  call<NexusLimits>('nexus_limits').then((l) => l && (nexusLimits = l));
  $effect(() => unlisten(listen<NexusLimits>('nexus-limits', (e) => (nexusLimits = e.payload))));
  /** "<n> of <total>" with Nexus's count, as written. */
  const ofTotal = (left: number, total: number | null) =>
    total === null ? left.toLocaleString() : `${left.toLocaleString()} of ${total.toLocaleString()}`;
  /** A reset time as the user's clock says it ("" when Nexus's text isn't a time). Nexus writes
   *  "2026-12-16 00:35:21 +0000" (the day's count is a rolling 24 hours, not midnight). */
  function resetAt(text: string | null): string {
    const iso = text
      ?.trim()
      .replace(' ', 'T')
      .replace(/ ?([+-]\d{2}):?(\d{2})$/, '$1:$2');
    const at = iso ? new Date(iso) : null;
    return at && !Number.isNaN(at.getTime())
      ? `, resets ${at.toLocaleString(undefined, { weekday: 'short', hour: '2-digit', minute: '2-digit' })}`
      : '';
  }
  const apiItem = $derived.by(() => {
    const l = nexusLimits;
    if (!account?.account || !l || l.dailyRemaining === null) return null;
    // (the day's requests used up: the hour's are what is left)
    const left = l.dailyRemaining > 0 || l.hourlyRemaining === null ? l.dailyRemaining : l.hourlyRemaining;
    // (three lines: the hover breaks them, app.css .workbench-hover)
    const hour =
      l.hourlyRemaining === null
        ? ''
        : `\nThis hour: ${ofTotal(l.hourlyRemaining, l.hourlyLimit)}${resetAt(l.hourlyReset)}`;
    return {
      text: `Nexus API ${left.toLocaleString()}`,
      tip: `Nexus Mods API requests left\nToday: ${ofTotal(l.dailyRemaining, l.dailyLimit)}${resetAt(l.dailyReset)}${hour}`,
      run: () => (accountShown = true),
    };
  });

  async function signOut() {
    const name = account?.account?.name;
    if (!name || !(await confirm(`Sign out of '${name}'?`, '', '&Sign Out'))) return;
    account = (await call<AccountView>('nexus_sign_out')) ?? account;
  }

  /** The Accounts menu: "Loading..." until the core answers, the account's submenu once signed in, else the sign-in. */
  const accountsMenu = $derived<MenuEntry[]>(
    !account
      ? [{ label: 'Loading...', disabled: true, run: () => {} }]
      : account.account
        ? [
            {
              label: `${account.account.name} (Nexus Mods)`,
              run: () => {},
              submenu: [
                { label: 'Account Status...', run: () => (accountShown = true) },
                'separator',
                { label: 'Sign Out', run: signOut },
              ],
            },
            // (VS Code's sign-in request: its own group under the accounts, "(1)" for the badge it counts)
            ...(account.refused
              ? ['separator' as const, { label: 'Sign in again to use Nexus Mods (1)', run: signIn }]
              : []),
          ]
        : [{ label: 'Sign in with Nexus Mods', disabled: account.signingIn, run: signIn }],
  );

  // --- Colour theme (Settings.toml `color-theme`): Dark+ is app.css's :root, the others set <html data-theme>
  const colorTheme = $derived(settings['color-theme']);
  function showTheme(theme: ColorTheme) {
    if (theme === 'dark-plus') delete document.documentElement.dataset.theme;
    else document.documentElement.dataset.theme = theme;
  }
  $effect(() => showTheme(colorTheme));

  /** VS Code's "Preferences: Color Theme" (themes.ts SelectColorThemeAction): its groups, the current theme active,
   *  each theme previewed as it becomes active, the old one back on Escape; a pick is remembered. */
  function pickColorTheme() {
    const was = colorTheme;
    quick = {
      placeholder: 'Select Color Theme',
      active: was,
      items: [
        { id: 'light-plus', label: 'Light+', separator: 'light themes' },
        { id: 'dark-plus', label: 'Dark+', separator: 'dark themes' },
        { id: 'dark-hc', label: 'Dark High Contrast', separator: 'high contrast themes' },
        { id: 'light-hc', label: 'Light High Contrast' },
      ],
      onactive: (item) => showTheme(item.id as ColorTheme),
      onpick: (item) => changeSetting('color-theme', item.id as ColorTheme),
      oncancel: () => showTheme(was),
    };
  }

  // --- Libraries (#36): where the games' mods live. Opening a library's marker in Explorer adds it too (the core's
  // `library-added`).
  function libraryAdded(dir: string) {
    void refresh();
    notify('info', `Added the library ${dir}.`);
  }

  /** "Add Library...": Windows' folder picker; the library picked (or, asked first, made there) is added. */
  async function addLibrary() {
    const dir = await call<string | null>('add_library');
    if (dir) libraryAdded(dir);
  }

  /** "Find Libraries": the libraries where Stroma makes them on this PC's drives that it doesn't know yet (`quiet`:
   *  nothing said when there are none: the first start's own look). */
  async function findLibraries(quiet = false) {
    const found = await call<string[]>('find_libraries');
    found?.forEach(libraryAdded);
    if (found && !found.length && !quiet) notify('info', "Found no other Stroma libraries on this PC's drives.");
  }

  // --- The game-file check's card (GameCheck.svelte): the window locked while it reads or moves a game's files.
  let gameCheck = $state<GameCheckState | null>(null);
  $effect(() =>
    unlisten(
      listen<[number, number]>('vanilla-progress', ({ payload }) => {
        if (gameCheck?.phase === 'checking') gameCheck.progress = payload;
      }),
    ),
  );
  $effect(() =>
    unlisten(
      listen<[number, string]>('prepare-progress', ({ payload: [prepared, doing] }) => {
        if (gameCheck?.phase === 'checking') [gameCheck.prepared, gameCheck.doing] = [prepared, doing];
      }),
    ),
  );

  /** Check Game Files (quick, or reading every file: `full`): its card shows how far, then what it found. */
  async function checkGameFiles(game: Game, full = false) {
    gameCheck = { game, launch: false, full, phase: 'checking', progress: null };
    const report = await call<VanillaReport | null>('check_game_files', { game: game.id, full });
    gameCheck = report ? { ...gameCheck, phase: 'result', report } : null;
  }

  /** The card's Clean Up...: the core asks first (and checks again); declined, the card shows the result again. */
  async function cleanUpGameFiles() {
    const check = gameCheck;
    if (!check) return;
    gameCheck = { ...check, phase: 'cleaning' };
    const moved = await call<number | null>('clean_up_game_files', { game: check.game.id });
    if (moved === null || moved === undefined) gameCheck = check;
    else if (moved === 0)
      // (as Steam installed it by now: the check before the clean-up found nothing)
      gameCheck = {
        ...check,
        launch: false,
        phase: 'result',
        report: { changed: [], missing: [], extra: [], checked: check.report?.checked ?? 0 },
      };
    else gameCheck = { ...check, launch: false, phase: 'cleaned', moved };
  }

  // --- Running a game (M3): the tab strip's ▷; the status bar is VS Code's debugging orange while it runs.
  /** The games starting or running now, however they were started (core: running.rs). */
  let runs = $state<RunningGame[]>([]);
  const running = $derived(runs.map((r) => r.game));
  /** The games whose lock was opened (Unlock), for the rest of their run. */
  let unlocked = $state<string[]>([]);
  /** The run that locks the window (GameRunning.svelte). */
  const lockedBy = $derived(settings['lock-while-running'] ? runs.find((r) => !unlocked.includes(r.game)) : undefined);
  const isRunning = $derived(!!current && running.includes(current.game.id));
  $effect(() => {
    document.documentElement.classList.toggle('game-running', isRunning);
  });
  function takeRuns(now: RunningGame[]) {
    runs = now;
    unlocked = unlocked.filter((id) => now.some((r) => r.game === id));
  }
  $effect(() => {
    const listening = listen<RunningGame[]>('games-running', (e) => takeRuns(e.payload));
    // (asked once listening, so a change between isn't missed)
    void listening.then(() => call<RunningGame[]>('running_games')).then((now) => now && takeRuns(now));
    return unlisten(listening);
  });
  $effect(() =>
    unlisten(
      listen<{
        game: string;
        ended: { removed: number; output: string[] } | null;
        error: string | null;
        loader: string[];
        tool: string | null;
      }>('game-ended', ({ payload }) => {
        const name = payload.tool ?? games.find((g) => g.id === payload.game)?.name ?? 'The game';
        const written = payload.ended?.output.length ?? 0;
        const here = current?.game.id === payload.game;
        if (here && written) void showView(viewOf(profileTab)); // (Game Output's row)
        if (payload.error) notify('error', `${name} ended, but its session couldn't be ended: ${payload.error}`);
        else if (written)
          notify(
            'info',
            `${name} ended. ${plural(written, 'file')} it wrote ${written === 1 ? 'is' : 'are'} in Game Output.`,
            'The log lists them.',
            here ? { label: 'Show Files', run: () => openModWindow(null) } : undefined,
          );
        for (const said of payload.loader) notify('error', `${name}: ${said}.`);
      }),
    ),
  );

  /** Launch: the card shows the check before it; Steam asked to start the game (or the launch refused), it goes, and
   *  the running game's takes its place. A game updated since its mods were last played is asked about first
   *  (`updated`: the user said to go on). */
  async function launchGame(game: Game, updated = false) {
    // (its button says it already; the keys and menus come here)
    const problem = launchProblem(game, running);
    if (problem) return notify('info', problem);
    gameCheck = { game, launch: true, full: false, phase: 'checking', progress: null };
    const answer = await call<
      | { kind: 'started'; notes: string[] }
      | { kind: 'cancelled' }
      | { kind: 'updated'; update: VersionUpdate }
      | { kind: 'notVanilla'; report: VanillaReport }
    >('launch_game', { game: game.id, profile: game.profile, updated });
    if (answer?.kind === 'updated') gameCheck = { ...gameCheck, phase: 'updated', update: answer.update };
    else gameCheck = answer?.kind === 'notVanilla' ? { ...gameCheck, phase: 'result', report: answer.report } : null;
    if (answer?.kind === 'started' && answer.notes.length)
      notify(
        'warning',
        answer.notes.length === 1
          ? `Not all of ${game.name}'s mods could be used. ${answer.notes[0]}`
          : `${answer.notes.length} things of ${game.name}'s mods couldn't be used. The game starts without them.`,
        '',
        { label: 'Show Output', run: () => void openView('output') },
      );
  }

  /** Play Vanilla (#44): the game without its mods (its folder DLL starts nothing). */
  const playVanilla = (game: Game) => void call('play_vanilla', { game: game.id });

  // --- The Storage page (#39): read when it opens; each game's sizes after, one by one (they walk every file).
  let storage = $state<LibraryView[]>([]);
  let storageSizes = $state<Record<string, GameSizes | undefined>>({});

  async function openStorage() {
    modal = 'storage';
    await loadStorage();
  }

  /** Reads the libraries; each game's sizes after (with `known`, only those not counted yet this run). */
  async function loadStorage(known = false) {
    const libraries = await call<LibraryView[]>('storage');
    if (!libraries) return;
    storage = libraries;
    for (const game of libraries.flatMap((l) => l.games))
      if (!known || !(game.id in storageSizes)) void countSizes(game);
  }

  // --- The Explorer view (#48, core: locations.rs): every library, its games and their folders, and Stroma's own.
  let locations = $state<LocatedFolder[]>([]);
  /** What the user folded or unfolded there, kept while the view is away. */
  let locationsFolded = $state<Record<string, boolean>>({});
  let explorer = $state<ExplorerTree>();

  async function loadLocations() {
    const [found] = await Promise.all([call<LocatedFolder[]>('locations'), loadStorage(true)]);
    if (found) locations = found;
  }
  // (read when the view opens and, while it shows, when the games, the profiles or the mods change)
  $effect(() => {
    void [games, current?.profiles, current?.entries.length];
    if (sidebarVisible && sideShown === 'explorer') untrack(() => void loadLocations());
  });

  /** A breadcrumb's picker: the open game's folders, or its profiles. Folded anew each time it opens. */
  let pickerFolded = $state<Record<string, boolean>>({});
  function pickerLocations(of: string): LocatedFolder[] {
    const folders = locations
      .flatMap((l) => l.children)
      .find(({ place }) => place.kind === 'game' && place.game === current?.game.id)?.children;
    return (of === 'game' ? folders : folders?.find((l) => l.place.kind === 'profiles')?.children) ?? [];
  }

  async function showExplorer() {
    sideView = 'explorer';
    sidebarVisible = true;
    await tick();
    explorer?.focus();
  }

  /** A row's tooltip: where it is; a library's free space and a game's sizes with it. */
  function locationTitle({ place, path, missing }: LocatedFolder): string {
    const lines = [path ?? 'Not found on this PC'];
    if (missing && path) lines.push(place.kind === 'library' ? 'Not connected' : "This folder isn't there");
    if (place.kind === 'library') {
      const drive = storage.find((l) => l.id === place.library)?.drive;
      if (drive) lines.push(`${bytes(drive.free)} free of ${bytes(drive.total)}`);
    } else if (place.kind === 'game') {
      const s = storageSizes[place.game];
      lines.push(s ? `Mods ${bytes(s.mods)} · Downloads ${bytes(s.downloads)}` : 'Counting sizes...');
      if (s) lines.push(`Profiles ${bytes(s.profiles)} · Total ${bytes(s.total)}`);
    }
    return lines.join('\n');
  }

  const revealLocation = (place: Place) => void call('reveal_location', { place });

  /** A click on a folder that opens in Stroma as a preview: a profile, in its tab. */
  function pickLocation({ location: { place } }: LocationRow) {
    if (place.kind === 'profile') openProfile(place.game, place.name, true);
  }

  /** Enter or a double click: what Stroma has for the folder (a game's or a profile's mod list, its downloads, the log),
   *  else the folder in File Explorer. One with folders under it only folds. */
  async function openLocation({ location, foldable }: Pick<LocationRow, 'location'> & { foldable?: boolean }) {
    const { place } = location;
    if (place.kind === 'profile') openProfile(place.game, place.name);
    else if (place.kind === 'game' || place.kind === 'mods' || place.kind === 'downloads') {
      const game = games.find((g) => g.id === place.game);
      if (!game) return;
      openProfile(game.id, current?.game.id === game.id ? current.game.profile : game.profile);
      if (place.kind === 'downloads') sideView = 'downloads';
    } else if (place.kind === 'logs') await openView('output', true);
    else if (!foldable && !location.missing) revealLocation(place);
  }

  /** A folder's right-click menu: a library's and a game's as on the Storage page, with the terminal beside Reveal in
   *  File Explorer; a profile's launch; every folder's Reveal, terminal and Copy Path (VS Code's Explorer's order). */
  function locationMenu(row: Pick<LocationRow, 'location'>): MenuEntry[] | null {
    const { place, path, missing } = row.location;
    const terminal: MenuEntry = {
      label: 'Open in External Terminal',
      disabled: missing,
      run: () => void call('open_terminal', { place }),
    };
    const library = storage.find((l) =>
      place.kind === 'library' ? l.id === place.library : place.kind === 'game' && place.game.startsWith(`${l.id}/`),
    );
    if (library) {
      const game = place.kind === 'game' ? library.games.find((g) => g.id === place.game) : undefined;
      if (place.kind === 'game' && !game) return null;
      const entries = game ? storageGameMenu(library, [game]) : libraryMenu(library);
      const reveal = entries.findIndex((e) => typeof e === 'object' && e.label === 'Reveal in File Explorer');
      // (with the keys they have here: locationKey)
      const keys: Record<string, string> = { 'Reveal in File Explorer': 'Shift+Alt+R', 'Copy Path': 'Shift+Alt+C' };
      return entries
        .toSpliced(reveal + 1, 0, terminal)
        .map((e) => (typeof e === 'object' && keys[e.label] ? { ...e, keybinding: keys[e.label] } : e));
    }
    const opens = {
      profile: 'Open Mod List',
      mods: 'Open Mod List',
      downloads: 'Show Downloads',
      logs: 'Show Output',
    } as Partial<Record<Place['kind'], string>>;
    const open = opens[place.kind];
    return [
      ...(open ? [{ label: open, run: () => void openLocation(row) }, 'separator' as const] : []),
      {
        label: 'Reveal in File Explorer',
        keybinding: 'Shift+Alt+R',
        disabled: missing,
        run: () => revealLocation(place),
      },
      terminal,
      'separator',
      { label: 'Copy Path', keybinding: 'Shift+Alt+C', disabled: !path, run: () => path && void copyText(path) },
    ];
  }

  /** Keys on a folder, VS Code's Explorer's: Shift+Alt+R reveals it, Shift+Alt+C copies its path. */
  function locationKey(e: KeyboardEvent, { location }: Pick<LocationRow, 'location'>): boolean {
    const key = pressOf(e);
    if (key === 'shift+alt+r' && !location.missing) revealLocation(location.place);
    else if (key === 'shift+alt+c' && location.path) void copyText(location.path);
    else return false;
    return true;
  }

  async function countSizes(game: StorageGame) {
    storageSizes = { ...storageSizes, [game.id]: undefined };
    const sizes = await call<GameSizes>('storage_sizes', { game: game.id });
    if (sizes) storageSizes = { ...storageSizes, [game.id]: sizes };
  }

  /** A long task in a notification, as VS Code's withProgress with a Cancel (the core's task `id`, cancel_task): it
   *  shows once the core reports (after its own dialogs), says "<title>: <done> of <total>" with the bar, and goes
   *  when the task ends. */
  async function withProgress<T>(id: string, title: string, run: (progress: Channel<[number, number]>) => Promise<T>) {
    const notice = `progress-${id}`;
    const progress = new Channel<[number, number]>();
    let ended = false; // (the channel's last messages can come after the command's answer)
    progress.onmessage = ([done, total]) => {
      if (ended) return;
      const change = { message: `${title}: ${bytes(done)} of ${bytes(total)}`, progress: total ? done / total : null };
      if (notifications.all.some((n) => n.id === notice)) notifications.update(notice, change);
      else
        notifications.add({
          id: notice,
          severity: 'info',
          suggestion: '',
          ...change,
          action: { label: 'Cancel', run: () => void call('cancel_task', { id }) },
        });
    };
    try {
      return await run(progress);
    } finally {
      ended = true;
      notifications.clear(notice);
    }
  }

  /** "Back Up..." (one game or several) and "Back Up All Games...": what goes in with the mods (a multi-select
   *  pick), then the core's save dialog for one game, or a folder asked once for several (one zip each, #43). */
  function backUpGames(list: StorageGame[]) {
    if (!list.length) return;
    const [game] = list;
    const one = list.length === 1;
    const sum = (of: (g: StorageGame) => number | undefined) =>
      list.reduce<number | undefined>((total, g) => {
        const n = of(g);
        return total === undefined || n === undefined ? undefined : total + n;
      }, 0);
    const profiles = list.reduce((n, g) => n + g.profiles, 0);
    const downloads = sum((g) => storageSizes[g.id]?.downloads);
    quick = {
      title: one ? `Back Up ${game.name}` : `Back Up ${list.length} Games`,
      placeholder: one ? 'What goes in with its mods?' : 'What goes in with their mods?',
      canPickMany: true,
      items: [
        { id: 'profiles', label: 'Profiles', description: plural(profiles, 'profile'), picked: true },
        { id: 'downloads', label: 'Downloads', description: downloads === undefined ? undefined : bytes(downloads) },
      ],
      onaccept: async (picked) => {
        const include = {
          profiles: picked.some((p) => p.id === 'profiles'),
          downloads: picked.some((p) => p.id === 'downloads'),
        };
        if (one) {
          const file = await withProgress(`backup:${game.id}`, `Backing up ${game.name}`, (progress) =>
            call<string | null>('back_up_game', { game: game.id, ...include, progress }),
          );
          if (file) notify('info', `Backed up ${game.name} to ${file}.`);
          return;
        }
        const files = await withProgress('backup:all', `Backing up ${list.length} games`, (progress) =>
          call<string[] | null>('back_up_games', { games: list.map((g) => g.id), ...include, progress }),
        );
        if (files?.length) {
          const folder = files[0].slice(0, files[0].lastIndexOf('\\'));
          notify('info', `Backed up ${plural(files.length, 'game')} to ${folder}.`);
        }
      },
    };
  }

  /** "Back Up All Games...": every game of every connected library (the Storage page's list, read first if needed). */
  async function backUpAllGames() {
    if (!storage.length) await loadStorage();
    backUpGames(storage.filter((l) => l.connected).flatMap((l) => l.games));
  }

  /** "Make Default for This Drive": Add Game puts this drive's new games in this library (one per drive, #43). */
  async function toggleDriveDefault(library: LibraryView) {
    await call('set_drive_default', { library: library.id, on: !library.driveDefault });
    await loadStorage(true);
  }

  /** "Move to Library...": the libraries to move to (those without room for it on another drive disabled), or a
   *  folder of the user's own; then the move, with its progress when it copies. */
  function moveGame(game: StorageGame, from: LibraryView) {
    const size = storageSizes[game.id]?.total;
    const room = (l: LibraryView) =>
      size === undefined || !l.drive || l.drive.root === from.drive?.root || l.drive.free > size;
    const others = storage.filter((l) => l.connected && l.id !== from.id);
    const run = async (target: { library?: string; own?: string }, dir: string) => {
      const id = await withProgress(`move:${game.id}`, `Moving ${game.name}`, (progress) =>
        call<string | null>('move_game', { game: game.id, library: target.library, own: target.own, progress }),
      );
      if (!id) return;
      await Promise.all([loadStorage(), refresh()]);
      notify('info', `Moved ${game.name} to ${games.find((g) => g.id === id)?.library ?? dir}.`);
    };
    quick = {
      title: `Move ${game.name}${size === undefined ? '' : ` (${bytes(size)})`} to`,
      placeholder: 'Pick a library',
      items: [
        ...others.map((l) => ({
          id: l.id,
          label: l.dir,
          icon: 'library',
          disabled: !room(l),
          description: [
            l.own ? 'own folder' : '',
            l.drive ? `${bytes(l.drive.free)} free` : '',
            room(l) ? '' : 'not enough room',
          ]
            .filter(Boolean)
            .join(' · '),
        })),
        { id: 'own', label: 'Choose a Folder of Your Own...', icon: 'folder-opened' },
      ],
      onpick: async (item) => {
        if (item.id !== 'own') return void run({ library: item.id }, item.label);
        const dir = await call<string | null>('pick_own_folder', { game: game.name });
        if (dir) void run({ own: dir }, dir);
      },
    };
  }

  /** "Import Backup...": the backup picked, then the library (asked unless `into` is given), then the copy. */
  async function importBackup(into?: LibraryView) {
    const picked = await call<[string, string] | null>('pick_backup');
    if (!picked) return;
    const [file, name] = picked;
    const run = async (library: LibraryView) => {
      const id = await withProgress(`import:${file}`, `Importing ${name}`, (progress) =>
        call<string | null>('import_backup', { file, library: library.id, progress }),
      );
      if (!id) return;
      await Promise.all([loadStorage(), refresh()]);
      notify('info', `Imported ${name} into ${library.dir}.`);
    };
    if (into) return void run(into);
    const libraries = storage.filter((l) => l.connected);
    quick = {
      title: `Import "${file.split('\\').pop()}" into`,
      placeholder: 'Pick a library',
      items: libraries.map((l) => ({
        id: l.id,
        label: l.dir,
        icon: 'library',
        description: [l.own ? 'own folder' : '', l.drive ? `${bytes(l.drive.free)} free` : '']
          .filter(Boolean)
          .join(' · '),
      })),
      onpick: (item) => {
        const library = libraries.find((l) => l.id === item.id);
        if (library) void run(library);
      },
    };
  }

  /** A profile tab's menu (#42): its game's launch and check, and its folder in the library, as a file's tab offers
   *  Reveal in File Explorer. */
  function tabActions(id: string): MenuEntry[] {
    const game = views[id]?.game;
    if (!game) return [];
    const [library, folder] = [game.id.slice(0, game.id.indexOf('/')), game.id.slice(game.id.indexOf('/') + 1)];
    return [
      {
        label: 'Launch Game',
        keybinding: game.id === current?.game.id ? keyOf('launch-game') : undefined,
        disabled: running.includes(game.id),
        run: () => void launchGame(game),
      },
      { label: 'Play Vanilla', disabled: running.includes(game.id), run: () => playVanilla(game) },
      { label: 'Check Game Files', run: () => void checkGameFiles(game) },
      'separator',
      { label: 'Reveal in File Explorer', run: () => revealFolder(library, folder) },
      'separator',
      { label: 'Remove from Stroma...', disabled: running.includes(game.id), run: () => void removeGame(game) },
    ];
  }

  /** A library's or a game's folder in Explorer. */
  const revealFolder = (library: string, game?: string) => void call('open_library_folder', { library, game });

  const libraryMenu = (library: LibraryView): MenuEntry[] => [
    { label: 'Reveal in File Explorer', disabled: !library.connected, run: () => revealFolder(library.id) },
    { label: 'Copy Path', run: () => void copyText(library.dir) },
    'separator',
    {
      label: 'Make Default for This Drive',
      checked: library.driveDefault,
      // (a drive's own StromaLibrary is its default whenever no other library is: nothing to turn off)
      disabled: !library.connected || (library.driveDefault && !library.own),
      run: () => void toggleDriveDefault(library),
    },
    'separator',
    {
      label: 'Back Up All Games...',
      disabled: !library.connected || !library.games.length,
      run: () => backUpGames(library.games),
    },
    { label: 'Import Backup Here...', disabled: !library.connected, run: () => void importBackup(library) },
    'separator',
    { label: 'Forget Library...', run: () => void forgetLibrary(library) },
  ];

  /** "Forget Library...": the core asks first; then the page and the games are read again. */
  async function forgetLibrary(library: LibraryView) {
    if (!(await call<boolean>('forget_library', { library: library.id }))) return;
    await Promise.all([loadStorage(), refresh()]);
  }

  const storageGameMenu = (library: LibraryView, picked: StorageGame[]): MenuEntry[] => [
    {
      label: 'Launch',
      disabled: picked.length !== 1 || running.includes(picked[0].id),
      run: () => {
        const game = games.find((g) => g.id === picked[0]?.id);
        if (game) void launchGame(game);
      },
    },
    {
      label: 'Play Vanilla',
      disabled: picked.length !== 1 || running.includes(picked[0].id),
      run: () => {
        const game = games.find((g) => g.id === picked[0]?.id);
        if (game) playVanilla(game);
      },
    },
    'separator',
    {
      label: 'Reveal in File Explorer',
      disabled: picked.length !== 1,
      run: () => revealFolder(library.id, picked[0].name),
    },
    {
      label: 'Copy Path',
      disabled: picked.length !== 1,
      run: () => void copyText(`${library.dir}\\${picked[0].name}`),
    },
    'separator',
    {
      label: 'Check Game Files',
      disabled: picked.length !== 1,
      run: () => {
        const game = games.find((g) => g.id === picked[0]?.id);
        if (game) void checkGameFiles(game);
      },
    },
    { label: 'Recount Sizes', run: () => picked.forEach((g) => void countSizes(g)) },
    'separator',
    { label: 'Back Up...', disabled: !picked.length, run: () => backUpGames(picked) },
    { label: 'Move to Library...', disabled: picked.length !== 1, run: () => moveGame(picked[0], library) },
    { label: 'Remove from Stroma...', disabled: picked.length !== 1, run: () => void removeGame(picked[0]) },
  ];

  /** "Remove from Stroma...": the core asks first; then the page and the games are read again. */
  async function removeGame(game: { id: string }) {
    if (!(await call<boolean>('remove_game', { game: game.id }))) return;
    await Promise.all([modal === 'storage' ? loadStorage() : undefined, refresh()]);
  }

  /** Open Profile... (#29): every game's profiles, the game as each one's description (as Quick Open names a file's
   *  folder), then Add a Game...; the pick opens in its tab (an open one switches to it). */
  async function pickProfile() {
    const found = await call<HomeGame[]>('home');
    if (!found) return;
    const items: PickItem[] = found.flatMap(({ game, profiles }) =>
      profiles.map((p) => ({
        id: `${game.id}|${p.name}`,
        label: p.name,
        icon: 'layers',
        description: game.name,
      })),
    );
    items.push({ id: 'add-game', label: 'Add a Game...', icon: 'add', separator: games.length ? '' : undefined });
    quick = {
      placeholder: 'Select a profile to open',
      items,
      matchOnDescription: true,
      onpick: (item) => {
        if (item.id === 'add-game') return void addGame();
        const bar = item.id.lastIndexOf('|');
        openProfile(item.id.slice(0, bar), item.id.slice(bar + 1));
      },
    };
  }

  async function addGame() {
    const found = await call<Candidate[]>('game_candidates');
    if (!found) return;
    quick = {
      placeholder: found.length ? 'Pick a game to add' : 'No installed Steam games found',
      items: found.map((c) => ({
        id: String(c.appId),
        label: c.name,
        description:
          [
            c.managed ? 'Added' : c.supported ? 'Supported' : '',
            c.antiCheat ? `${c.antiCheat[0].toUpperCase()}${c.antiCheat.slice(1)} may ban for mods` : '',
          ]
            .filter(Boolean)
            .join(' · ') || undefined,
        disabled: c.managed,
      })),
      onpick: (item) => askPlace(Number(item.id), item.label),
    };
  }

  /** Add Game's second question: where the game's mods live, its drive's library (the default) or a folder of the
   *  user's own (core: libraries::own_folder), which another PC has to add by hand (its notice says so once). */
  async function askPlace(appId: number, name: string) {
    const place = await call<GamePlace>('game_place', { appId });
    if (!place) return;
    const free = place.free === null ? '' : ` · ${bytes(place.free)} free`;
    quick = {
      title: `Where should ${name}'s mods live?`,
      placeholder: 'Pick a place',
      items: [
        { id: 'default', label: place.dir, icon: 'library', description: `Recommended: the game's drive${free}` },
        {
          id: 'own',
          label: 'Choose a Folder of Your Own...',
          icon: 'folder-opened',
          description: 'Another PC has to add it by hand',
        },
      ],
      onpick: async (item) => {
        let own: string | null = null;
        if (item.id === 'own') {
          own = (await call<string | null>('pick_own_folder', { game: name })) ?? null;
          if (!own) return;
        }
        const game = await call<Game | null>('add_game', { appId, own });
        if (!game) return;
        const list = await call<Game[]>('games');
        if (list) games = list;
        const view = await call<GameView>('game_view', { game: game.id });
        if (view) {
          views = { ...views, [profileTabId(game.id, view.game.profile)]: view };
          openProfile(game.id, view.game.profile);
        }
        // (its folder checked at once: a game modded by other means is told before its first launch)
        void checkGameFiles(game);
        // (a folder of one's own: its notice, unless dismissed; the other libraries' were told at start)
        if (own) {
          const found = await call<Notice[]>('library_notices');
          notifications.add(...(found ?? []).filter((n) => n.message.includes(game.library)));
        }
      },
    };
  }

  /** New Profile...: its name typed in the side bar's Profiles, where the active profile's copy goes. */
  async function newProfile() {
    sideView = 'mods';
    sidebarVisible = true;
    await tick();
    sideBar?.newProfile();
  }
  let sideBar = $state<ReturnType<typeof SideBar>>();

  /** As VS Code's Profiles editor asks (its native dialog, userDataProfilesEditorModel.ts removeProfile). */
  async function deleteProfile(profile: string) {
    const sure = await confirm(
      `Are you sure you want to delete the profile '${profile}'?`,
      // (not "to the Recycle Bin": Windows may be set to delete at once; VS Code's has no detail at all)
      'The mods themselves stay.',
      '&Delete',
    );
    if (sure) await profileChange('delete_profile', { profile }, profile);
  }

  /** A profile created, renamed or deleted: a change to the game, not to a tab's profile. A new profile opens in its
   *  tab; a renamed one's tab follows it (`old` -> `renamed`); a deleted one's (`old`) closes. */
  async function profileChange(command: string, args: Record<string, unknown>, old?: string, renamed?: string) {
    if (!current) return;
    const game = current.game.id;
    const view = await call<GameView>(command, { game, ...args });
    if (!view) return;
    const before = old && profileTabId(game, old);
    if (before && renamed) {
      const after = profileTabId(game, renamed);
      // (its view moves along first: the tab never shows without one)
      if (views[before]) views = { ...views, [after]: views[before] };
      tabs = tabs.map((t) => (t.id === before ? { ...t, id: after } : t));
      if (profileTab === before) profileTab = after;
      if (activeTab === before) activeTab = after;
    } else if (before) closeTab(before);
    if (before)
      recentProfiles = renamed
        ? recentProfiles.map((r) => (r === before ? profileTabId(game, renamed) : r))
        : recentProfiles.filter((r) => r !== before);
    if (before && listState.folded[before]) {
      const { [before]: names, ...others } = listState.folded;
      listState.folded = renamed ? { ...others, [profileTabId(game, renamed)]: names } : others;
    }
    // (the game's other tabs: read again when they show; the shown one's stays until its answer is in)
    views = Object.fromEntries(
      Object.entries(views).filter(([id]) => profileOf(id)?.game !== game || id === profileTab),
    );
    if (command === 'create_profile') {
      views = { ...views, [profileTabId(game, view.game.profile)]: view };
      openProfile(game, view.game.profile);
    } else {
      const shown = profileOf(profileTab)?.game === game && profileTab !== before;
      await showView(shown ? viewOf(profileTab) : Promise.resolve(view), profileTab);
    }
  }

  /** A profile picked in the side bar: its tab. */
  function switchProfile(profile: string, preview = false) {
    if (current) openProfile(current.game.id, profile, preview);
  }

  async function about() {
    const version = await getVersion().catch(() => '?');
    notify('info', `Stroma ${version}`, 'Mod manager.');
  }

  /** The command center opens the command palette: Stroma's commands in the quick pick. */
  function openPalette() {
    quick = {
      placeholder: 'Type the name of a command to run.',
      items: paletteItems(commands, bindings),
      onpick: (item) => command(item.id).run(),
    };
  }

  // --- Layout
  let sidebarVisible = $state(true);
  /** The side bar's view (the activity bar's open item). */
  /** The side bar's open container (src/lib/views.ts). */
  let sideView = $state('mods');
  /** The side bar's width: VS Code's default 300 and minimum 170 (sidebarPart.ts, layout.ts). */
  const SIDEBAR_DEFAULT = 300;
  const SIDEBAR_MIN = 170;
  /** The editor always keeps this much of the window when the side bar is dragged wider. */
  const EDITOR_ROOM = 600;
  let sidebarWidth = $state(SIDEBAR_DEFAULT);
  let windowWidth = $state(window.innerWidth);

  // The secondary side bar right of the editor (VS Code's auxiliary bar, auxiliaryBarPart.ts): starts hidden, at least
  // 170 px wide as the side bar; the editor keeps EDITOR_ROOM when either side bar is dragged wider.
  /** Shows `node` as the element's only child (a drag image made outside Svelte). */
  function holds(box: HTMLElement, node: HTMLElement) {
    box.replaceChildren(node);
    return { update: (next: HTMLElement) => next !== box.firstChild && box.replaceChildren(next) };
  }

  const SECONDARY_DEFAULT = 300;
  let secondaryVisible = $state(false);
  let secondaryWidth = $state(SECONDARY_DEFAULT);
  /** Maximized (VS Code's setAuxiliaryBarMaximized, layout.ts): it takes the editor's place with the side bar and the
   * panel hidden; this is what showed before, given back on Restore. Showing the side bar or the panel, or hiding the
   * secondary side bar, restores first, as VS Code's setSideBarHidden / setPanelHidden do. */
  let secondaryMaximized = $state<{ sidebar: boolean; panel: boolean } | null>(null);
  function maximizeSecondary(on: boolean) {
    if (on === !!secondaryMaximized) return;
    if (on) {
      secondaryMaximized = { sidebar: sidebarVisible, panel: panelVisible };
      sidebarVisible = false;
      panelVisible = false;
      secondaryVisible = true;
    } else {
      const was = secondaryMaximized!;
      secondaryMaximized = null;
      sidebarVisible ||= was.sidebar;
      panelVisible ||= was.panel;
    }
  }
  $effect(() => {
    if (secondaryMaximized && (sidebarVisible || panelVisible || !secondaryVisible)) maximizeSecondary(false);
  });

  // The panel under the editor (#24): VS Code's starts hidden, 300 px, at least 77 (panelPart.ts, measured live); the
  // editor keeps at least EDITOR_MIN_HEIGHT above it when it is dragged taller.
  const PANEL_DEFAULT = 300;
  const PANEL_MIN = 77;
  const EDITOR_MIN_HEIGHT = 100;
  let panelVisible = $state(false);
  let panelHeight = $state(PANEL_DEFAULT);
  let panelMaximized = $state(false);
  let panelAlignment = $state<PanelAlignment>('center');
  /** Where the panel is; left or right it is a column beside the editor, `panelWidth` wide (at least 300). */
  let panelPosition = $state<UiState['panel-position']>('bottom');
  const PANEL_MIN_WIDTH = 300;
  let panelWidth = $state(PANEL_MIN_WIDTH);
  const panelAcross = $derived(panelPosition === 'bottom' || panelPosition === 'top');
  /** Maximize Panel's place: VS Code's for a centred panel or one that isn't at the bottom (layoutActions.ts). */
  const canMaximize = $derived(panelAlignment === 'center' || panelPosition !== 'bottom');
  let bodyHeight = $state(0);

  // --- The body's grid (VS Code's workbench grid, layout.ts): the parts as columns, mirrored with the side bar on the
  // right; the panel under the columns its alignment covers (center: the editor's; left / right: out to that side;
  // justify: all; never the activity bar's), the columns it doesn't cover running down past it. Maximized, it takes
  // the editor's place.
  const grid = $derived.by(() => {
    const cols = [
      activityBarVisible && 'act',
      sidebarVisible && 'side',
      's1',
      'ed',
      secondaryVisible && 's2',
      secondaryVisible && 'aux',
    ].filter((c) => c !== false);
    if (sidebarRight) cols.reverse();
    // (left or right of the editor: a column of its own, with its sash between it and the editor)
    if (panelVisible && !panelMaximized && !panelAcross) {
      const at = cols.indexOf('ed');
      cols.splice(
        panelPosition === 'left' ? at : at + 1,
        0,
        ...(panelPosition === 'left' ? ['pan', 'hs'] : ['hs', 'pan']),
      );
    }
    const ed = cols.indexOf('ed');
    const covered = (i: number) =>
      cols[i] !== 'act' &&
      (i === ed ||
        panelAlignment === 'justify' ||
        (panelAlignment === 'left' && i < ed) ||
        (panelAlignment === 'right' && i > ed));
    const split = panelVisible && !panelMaximized && panelAcross;
    const rows = !split ? ['top'] : panelPosition === 'top' ? ['pan', 'hs', 'top'] : ['top', 'hs', 'pan'];
    const cell = (row: string, c: string, i: number) =>
      row === 'top'
        ? panelVisible && panelMaximized && c === 'ed'
          ? 'pan'
          : secondaryMaximized && (c === 'ed' || c === 's2')
            ? 'aux'
            : c
        : covered(i)
          ? row
          : c;
    // (beside the activity bar the panel keeps the gap that the side bar, joined to it, doesn't: measured live)
    const act = cols.indexOf('act');
    const nextToActivity = act >= 0 && split && covered(act + (sidebarRight ? -1 : 1));
    // Where the sashes meet (gridview.ts links each sash's ends to the crossing sashes, measured live): the panel's,
    // across, ends on the vertical sash beside the columns it covers; a covered vertical sash ends on the panel's.
    const corners: Partial<Record<SashId, { start?: SashId; end?: SashId }>> = {};
    if (split) {
      const span = cols.flatMap((c, i) => (covered(i) ? [i] : []));
      const crossing = (c: string | undefined) => (c === 's1' || c === 's2' ? c : undefined);
      corners.hs = { start: crossing(cols[span[0] - 1]), end: crossing(cols[span[span.length - 1] + 1]) };
      for (const i of span) {
        const c = crossing(cols[i]);
        if (c) corners[c] = panelPosition === 'top' ? { start: 'hs' } : { end: 'hs' };
      }
    }
    return {
      corners,
      areas: rows.map((row) => `"${cols.map((c, i) => cell(row, c, i)).join(' ')}"`).join(' '),
      columns: cols.map((c) => (c === 'ed' ? 'minmax(0, 1fr)' : 'auto')).join(' '),
      rows: rows.map((r) => (r === 'top' ? 'minmax(0, 1fr)' : 'auto')).join(' '),
      panelGap: nextToActivity ? (sidebarRight ? 'right' : 'left') : null,
    };
  });
  /** The sashes between the parts, for their corners: the side bar's, the panel's, the secondary side bar's. */
  type SashId = 's1' | 'hs' | 's2';
  let sashNodes = $state<Partial<Record<SashId, HTMLElement>>>({});
  const crossing = (id: SashId, at: 'start' | 'end') => {
    const other = grid.corners[id]?.[at];
    return other ? sashNodes[other] : undefined;
  };
  const output = new OutputState();
  onMount(() => output.follow());
  let outputView = $state<OutputView>();
  let outputFilter = $state<HTMLInputElement>();
  /** The Output view is narrow: its filter is at its top, not in its title (OutputView.svelte). */
  let outputNarrow = $state(false);

  /** Shows or hides the panel; shown by a command, the focus goes into its view (VS Code's toggle does that). */
  async function setPanel(visible: boolean) {
    panelVisible = visible;
    if (!visible) panelMaximized = false;
    else if (shownViews(shownView('panel')).includes('output')) {
      await tick();
      outputView?.focus();
    }
  }

  // --- Where the views are (VS Code's view containers, src/lib/views.ts): the side bar's containers are the activity
  // bar's items, the panel's and the secondary side bar's are their tabs; each part shows one. A tab, an item or a
  // pane's header drags (lib/viewdrag.svelte.ts) to another part, along its own, or onto a container's content.
  const VIEW_LABELS: Record<string, string> = { output: 'Output', download: 'Download' };
  /** A moved view's activity bar icon (VS Code's: the view's own; Download's is Stroma's). */
  const VIEW_ICONS: Record<string, string> = { output: 'output', download: 'package' };
  /** The view's command, whose shortcut its activity bar item names ("Output (Ctrl+Shift+U)"). */
  const VIEW_COMMANDS: Record<string, string> = {
    output: 'output',
    explorer: 'explorer',
    tools: 'tools',
    collections: 'collections',
  };
  const BUILT_IN_ITEMS: Record<string, { label: string; icon: string }> = {
    explorer: { label: 'Explorer', icon: 'files' },
    mods: { label: 'Mods', icon: 'layers' },
    downloads: { label: 'Downloads', icon: 'cloud-download' },
    conflicts: { label: 'Conflicts', icon: 'git-compare' },
    saves: { label: 'Saves', icon: 'save' },
    tools: { label: 'Tools', icon: 'debug-alt' },
    collections: { label: 'Collections', icon: 'extensions' },
  };
  /** The built-in containers that show a tree of their own, not sections. */
  const TREES = ['explorer', 'conflicts', 'tools', 'collections'];
  let layout = $state<Layout>(defaultLayout());
  /** The container the panel and the secondary side bar show. */
  let viewActive = $state<Record<PanePart, string>>({ panel: 'output', secondary: 'download' });
  /** A view that has something to show (a download's page only while a download is open). */
  const viewPresent = (id: string) => id !== 'download' || !!openDownload;
  /** A container's views that show (a built-in one's sections with them). */
  const shownViews = (c: string) => (layout.views[c] ?? []).filter((v) => !isMovable(v) || viewPresent(v));
  const containerPresent = (c: string) => isBuiltIn(c) || shownViews(c).length > 0;
  /** A container's name: a built-in one's, else its first view's (a container takes its view's name). */
  const containerLabel = (c: string) =>
    BUILT_IN_ITEMS[c]?.label ?? VIEW_LABELS[c.replace(/-\d+$/, '')] ?? VIEW_LABELS[layout.views[c]?.[0]] ?? c;
  const partViews = (part: PanePart): Tab[] =>
    layout.order[part].filter(containerPresent).map((id) => ({ id, label: containerLabel(id) }));
  /** Where a view is. */
  const partOf = (view: string): Location => locationOf(layout, containerOf(layout, view));
  const partVisible = (at: Location) =>
    at === 'panel' ? panelVisible : at === 'secondary' ? secondaryVisible : sidebarVisible;
  /** The container a part shows: its active one, or its first while that has nothing to show. */
  const shownView = (part: PanePart) => {
    const views = partViews(part);
    return views.find((v) => v.id === viewActive[part])?.id ?? views[0]?.id ?? '';
  };
  /** The side bar's: the open one while it is there, else Mods. */
  const sideShown = $derived(layout.order.sidebar.includes(sideView) && containerPresent(sideView) ? sideView : 'mods');
  /** The view shows now: its part shown, its container open there. */
  function viewShowing(view: string) {
    const c = containerOf(layout, view);
    const at = locationOf(layout, c);
    return partVisible(at) && (at === 'sidebar' ? sideShown === c : shownView(at) === c);
  }
  const activityItems = $derived(
    layout.order.sidebar.filter(containerPresent).map((id) => {
      const view = layout.views[id]?.[0] ?? '';
      const command = VIEW_COMMANDS[BUILT_IN_ITEMS[id] ? id : view];
      return BUILT_IN_ITEMS[id]
        ? { id, ...BUILT_IN_ITEMS[id], keybinding: command ? keyOf(command) : undefined }
        : {
            id,
            label: containerLabel(id),
            icon: VIEW_ICONS[view] ?? 'window',
            keybinding: command ? keyOf(command) : undefined,
          };
    }),
  );
  function hidePart(at: Location) {
    if (at === 'panel') void setPanel(false);
    else if (at === 'secondary') secondaryVisible = false;
    else sidebarVisible = false;
  }
  /** Opens a view where it is, showing its part and its pane (VS Code's openView); with `focus`, into the view. */
  async function openView(id: string, focus = false) {
    const c = containerOf(layout, id);
    const at = locationOf(layout, c);
    if (at === 'sidebar') {
      sideView = c;
      sidebarVisible = true;
    } else {
      viewActive[at] = c;
      if (at === 'panel') panelVisible = true;
      else secondaryVisible = true;
    }
    if (sections[`view:${id}`] === false) sections = { ...sections, [`view:${id}`]: true };
    if (focus && id === 'output') {
      await tick();
      outputView?.focus();
    }
  }
  // The panel and the secondary side bar hide when their last view goes (dragged away, its download's page closed:
  // paneCompositePart.ts onDidDeregister) and at start with none to show (layout.ts initLayoutState). Opened by hand
  // without a view, one stays, to drop a view into.
  const hadViews = { panel: true, secondary: true };
  $effect(() => {
    if (!restored) return;
    for (const at of ['panel', 'secondary'] as const) {
      const has = layout.order[at].some(containerPresent);
      if (hadViews[at] && !has) untrack(() => partVisible(at) && hidePart(at));
      hadViews[at] = has;
    }
  });
  /** What is dropped (compositeBar.ts, viewPaneContainer.ts drops): moved and opened. */
  function moveView(dragged: ViewDragged, drop: ViewDrop) {
    if (drop.part === 'editor') {
      const order = placeView(
        tabs.map((t) => t.id),
        dragged.id,
        drop,
      );
      if (order.join('\n') === tabs.map((t) => t.id).join('\n')) return;
      // (a moved preview is kept, as VS Code's: checked live 2026-12-15)
      tabs = order
        .map((t) => tabs.find((u) => u.id === t)!)
        .map((t) => (t.id === dragged.id ? { ...t, preview: false } : t));
      return;
    }
    const was = layout;
    const views = dragged.kind === 'view' ? [dragged.id] : movableViews(layout, dragged.id);
    if (drop.part === 'pane') layout = moveViews(layout, views, drop.container ?? '', drop.target, drop.before);
    else {
      const to: Location = drop.part === 'activity' ? 'sidebar' : drop.part;
      layout =
        dragged.kind === 'container'
          ? moveContainer(layout, dragged.id, to, drop.target, drop.before)
          : newContainer(layout, dragged.id, to, drop.target, drop.before);
    }
    if (layout === was || (dragged.kind === 'container' && isBuiltIn(dragged.id))) return;
    const shown = views.find(viewPresent);
    if (shown) void openView(shown);
  }
  viewDrag.onmove = moveView;
  /** The drop overlay glides once it has been placed (VS Code adds its transition a tick later: no first slide). */
  const settled = (node: HTMLElement) => void setTimeout(() => node.classList.add('moving'));
  viewDrag.onopen = (id, part) => {
    if (part === 'editor') activeTab = id;
    else if (part === 'activity') {
      sideView = id;
      sidebarVisible = true;
    } else if (part !== 'pane') viewActive[part] = id;
  };
  /** The side bar's own containers stay on the activity bar; nothing drops onto its own content. */
  viewDrag.takes = (dragged, part, container) => {
    if (part === 'editor') return true;
    if (dragged.kind === 'container' && isBuiltIn(dragged.id)) return part === 'activity';
    if (part === 'pane') return !!container && !(dragged.kind === 'container' && container === dragged.id);
    return true;
  };
  /** View: Reset View Locations (layoutActions.ts): every view back where it starts. */
  function resetViewLocations() {
    layout = defaultLayout();
    viewActive = { panel: 'output', secondary: 'download' };
    if (!isBuiltIn(sideView)) sideView = 'mods';
  }

  // --- How the app was left (State.toml, issue #20): read at start, written shortly after any of it changes
  let sections = $state<Record<string, boolean>>({});
  let hiddenSections = $state<string[]>([]);
  let statusBarVisible = $state(true);
  let hiddenStatusItems = $state<string[]>([]);
  let titleBar = $state<TitleBarShown>({
    'menu-bar': true,
    'command-center': true,
    navigation: true,
    'layout-controls': true,
    'hidden-layout-controls': [],
  });
  let activityBarVisible = $state(true);
  /** The side bar (with the activity bar) right of the editor; the secondary side bar then on the left. */
  let sidebarRight = $state(false);
  let palettePlace = $state<{ top: number; centre: number } | null>(null);
  let modalPlace = $state<ModalPlace>();
  /** The tabs as they were left, until the games are known (then they replace the default tabs once). */
  let savedTabs: { tabs: string[]; active: string } | null = null;
  /** Nothing is written before what was saved has been read (it would overwrite it with the defaults). */
  let restored = $state(false);
  /** Bumped when the find history changes (it isn't reactive itself). */
  let searches = $state(0);
  /** Writes are this long after the last change: a drag doesn't write on every frame. */
  const SAVE_DELAY_MS = 500;

  /** This build's version, and the one that ran last (State.toml): a major or minor change opens the release notes. */
  let appVersion = $state('');
  let lastVersion: string | undefined;
  /** The first start's onboarding is open (Onboarding.svelte). */
  let onboarding = $state(false);

  async function restoreUiState() {
    appVersion = await getVersion().catch(() => '');
    const ui = await call<UiState>('ui_state');
    if (ui) {
      sidebarWidth = ui['side-bar-width'];
      sidebarVisible = ui['side-bar-visible'];
      sidebarRight = ui['side-bar-position'] === 'right';
      sideView = ui['side-bar-view'];
      panelVisible = ui['panel-visible'];
      panelHeight = ui['panel-height'];
      panelAlignment = ui['panel-alignment'];
      panelPosition = ui['panel-position'];
      panelWidth = ui['panel-width'];
      panelMaximized = ui['panel-maximized'] && canMaximize;
      secondaryVisible = ui['secondary-side-bar'].visible;
      secondaryWidth = ui['secondary-side-bar'].width;
      const before = ui['secondary-side-bar'].maximized;
      if (before && secondaryVisible && !sidebarVisible && !panelVisible)
        secondaryMaximized = { sidebar: before['side-bar'], panel: before.panel };
      layout = restoreLayout({
        order: { sidebar: ui.views['side-bar'], panel: ui.views.panel, secondary: ui.views['secondary-side-bar'] },
        views: ui.views.containers ?? {},
      });
      titleBar = ui['title-bar'];
      activityBarVisible = ui['activity-bar'].visible;
      sections = ui.sections;
      hiddenSections = ui['hidden-sections'];
      statusBarVisible = ui['status-bar'].visible;
      hiddenStatusItems = ui['status-bar']['hidden-items'];
      palettePlace = ui.palette ?? null;
      modalPlace = ui.modal;
      findHistory.restore(ui['find-history']);
      recentProfiles = ui.recent;
      homeOrder = ui['home-order'];
      listState = ui['mod-list'];
      // (0.11 saved its columns before there were notes: the new one shows, as it does for everyone)
      if (ui['last-version']?.startsWith('0.11.') && !listState.columns.includes('notes'))
        listState.columns = toggleColumn(shownColumns(listState.columns), 'notes');
      if (ui.tabs) savedTabs = { tabs: ui.tabs, active: ui['active-tab'] ?? '' };
      lastVersion = ui['last-version'];
      // (no version ran before with this user data: a new install, VS Code's storage isNew -> its onboarding)
      onboarding = !lastVersion;
      // (and the libraries already on this PC's drives: a reinstall, or libraries brought from another PC)
      if (onboarding) void findLibraries(true);
      reminderShown = ui['outdated-build-reminder-shown'];
      notifications.doNotDisturb = ui.notifications['do-not-disturb'];
    }
    await loadSettings();
    findHistory.onchange = () => searches++;
    restored = true;
  }

  $effect(() => {
    void searches; // (the find history changed)
    const ui: UiState = {
      'side-bar-width': sidebarWidth,
      'side-bar-visible': sidebarVisible,
      'side-bar-position': sidebarRight ? 'right' : 'left',
      'side-bar-view': sideView,
      'panel-visible': panelVisible,
      'panel-height': panelHeight,
      'panel-maximized': panelMaximized,
      'panel-alignment': panelAlignment,
      'panel-position': panelPosition,
      'panel-width': panelWidth,
      'secondary-side-bar': {
        visible: secondaryVisible,
        width: secondaryWidth,
        maximized: secondaryMaximized
          ? { 'side-bar': secondaryMaximized.sidebar, panel: secondaryMaximized.panel }
          : undefined,
      },
      views: (({ order, views }) => ({
        'side-bar': order.sidebar,
        panel: order.panel,
        'secondary-side-bar': order.secondary,
        containers: views,
      }))(savedLayout(layout)),
      'title-bar': titleBar,
      'activity-bar': { visible: activityBarVisible },
      'mod-list': $state.snapshot(listState),
      sections,
      'hidden-sections': hiddenSections,
      'status-bar': { visible: statusBarVisible, 'hidden-items': hiddenStatusItems },
      tabs: tabs.map((t) => t.id),
      'active-tab': activeTab,
      ...(palettePlace ? { palette: palettePlace } : {}),
      ...(modalPlace ? { modal: modalPlace } : {}),
      'find-history': findHistory.values(),
      recent: recentProfiles,
      'home-order': homeOrder,
      ...(appVersion ? { 'last-version': appVersion } : {}),
      ...(reminderShown !== undefined ? { 'outdated-build-reminder-shown': reminderShown } : {}),
      notifications: { 'do-not-disturb': notifications.doNotDisturb },
    };
    if (!restored || loading) return;
    unsavedUi = ui;
    const timer = window.setTimeout(saveUi, SAVE_DELAY_MS);
    return () => clearTimeout(timer);
  });
  /** The layout changed and isn't written yet (a change within SAVE_DELAY_MS of closing would be lost). */
  let unsavedUi: UiState | null = null;
  async function saveUi() {
    const ui = unsavedUi;
    unsavedUi = null;
    if (ui) await call('save_ui_state', { ui });
  }

  // --- Editor tabs
  let editorTabs = $state<ReturnType<typeof EditorTabs>>();
  const HOME: Tab = { id: 'home', label: 'Home', logo: true }; // (as VS Code's Welcome carries its product logo)
  /** Home is a browser's new tab page: any number of tabs show it (the first "home", the others "home:2", ...). */
  const isHome = (id: string) => id === HOME.id || id.startsWith(HOME.id + ':');
  function homeTab(): Tab {
    const idOf = (n: number) => (n === 1 ? HOME.id : `${HOME.id}:${n}`);
    let n = 1;
    while (tabs.some((t) => t.id === idOf(n))) n++;
    return { ...HOME, id: idOf(n) };
  }
  /** New Tab (+, Ctrl+N): Home in a new tab beside the one shown. */
  const newTab = () => openTab(homeTab());
  /** View > Home: the Home tab shown, else the first one open, else a new one. */
  function showHome() {
    const open = isHome(activeTab) ? activeTab : tabs.find((t) => isHome(t.id))?.id;
    if (open) activeTab = open;
    else newTab();
  }
  /** This version's CHANGELOG section (built in), shown in the release notes tab. */
  const releaseNotes = $derived(appVersion ? changelogSection(CHANGELOG, appVersion) : null);

  // --- The reminder to update an outdated version (outdatedBuildReminder.ts): once this version is two months old
  // (its release date in the changelog; a development build has none), a banner says so when the window gets the
  // focus, at most once in 30 days; its actions follow the update state.
  const DAY = 86_400_000;
  const OUTDATED_BUILD_AGE = 60 * DAY;
  const REMINDER_INTERVAL = 30 * DAY;
  /** When the reminder last showed (State.toml). */
  let reminderShown = $state<number | undefined>(undefined);
  /** The reminder showing: its message. */
  let reminder = $state<string | null>(null);
  const builtOn = $derived(appVersion ? releaseDate(CHANGELOG, appVersion) : undefined);

  function showReminderIfDue() {
    const now = Date.now();
    if (builtOn === undefined || now - builtOn < OUTDATED_BUILD_AGE) return;
    if (!settings['update-show-outdated-build-reminder']) return;
    // (a time in the future doesn't count: the clock was changed)
    if (reminderShown !== undefined && reminderShown <= now && now - reminderShown < REMINDER_INTERVAL) return;
    reminderShown = now;
    reminder = `This version of Stroma is ${age(now - builtOn)} old. Update to get the latest features and fixes.`;
  }
  $effect(() => {
    if (!restored) return;
    untrack(() => document.hasFocus() && showReminderIfDue());
    window.addEventListener('focus', showReminderIfDue);
    return () => window.removeEventListener('focus', showReminderIfDue);
  });
  // (turned off: a reminder showing goes)
  $effect(() => {
    if (!settings['update-show-outdated-build-reminder']) reminder = null;
  });

  /** The reminder's actions for an update state; undefined for the passing ones (checking, downloading,
   *  restarting), which keep the actions shown. No download page: Stroma updates itself. */
  function reminderActionsFor(state: UpdateState['state']): { label: string; run: () => void }[] | undefined {
    if (!updatesEnabled) return [];
    switch (state) {
      case 'none':
        return [{ label: 'Check for Updates', run: checkForUpdates }];
      case 'available':
        return [{ label: 'Download Update', run: onupdate }];
      case 'ready':
        return [{ label: 'Restart to Update', run: onupdate }];
      default:
        return undefined;
    }
  }
  let reminderActions = $state.raw<{ label: string; run: () => void }[]>([]);
  $effect(() => {
    const actions = reminderActionsFor(update.state);
    if (actions) reminderActions = actions;
  });
  /** VS Code's "Release Notes: <version>" tab (releaseNotesEditor.ts; its product icon). */
  const RELEASE_NOTES = $derived<Tab>({ id: 'release-notes', label: `Release Notes: ${appVersion}`, logo: true });
  const knownTabs = () => [RELEASE_NOTES];
  /** A saved tab's id as this version knows it: the single "Mod List" tab of 0.1 became the shown profile's, the
   *  Welcome page (until 0.9) Home. */
  const savedTabId = (id: string) => {
    if (id === 'modlist' && current) return profileTabId(current.game.id, current.game.profile);
    return id === 'welcome' ? HOME.id : id;
  };
  let tabs = $state<Tab[]>([]);
  let activeTab = $state('');
  let modList = $state<ModList>();

  // At start, once the games and the saved state are known: the tabs as they were left (those that still fit: the mod
  // list needs a game); with none, Home's tab when the setting says so (VS Code's startupPage.ts: only when no
  // editor was restored), else no tab (Home shows without one).
  let startedUp = false;
  $effect(() => {
    if (loading || !restored) return;
    untrack(() => {
      if (startedUp) return;
      startedUp = true;
      const fits = (id: string) =>
        isHome(id) || games.some((g) => g.id === profileOf(id)?.game) || (id === RELEASE_NOTES.id && !!releaseNotes);
      const saved = savedTabs;
      savedTabs = null;
      tabs = [...new Set((saved?.tabs ?? []).map(savedTabId))]
        .filter(fits)
        .flatMap((id) =>
          profileOf(id)
            ? [{ id, label: '', icon: 'layers' }]
            : isHome(id)
              ? [{ ...HOME, id }]
              : knownTabs().filter((t) => t.id === id),
        );
      const active = saved && savedTabId(saved.active);
      activeTab = active && tabs.some((t) => t.id === active) ? active : (tabs[0]?.id ?? '');
      if (!tabs.length && settings['startup-editor'] === 'home') newTab();
      // (after an update to a new major or minor version: its notes, as VS Code's ProductContribution)
      if (
        settings['update-show-release-notes'] &&
        lastVersion &&
        releaseNotes &&
        isMajorMinorUpdate(lastVersion, appVersion)
      )
        openTab(RELEASE_NOTES);
    });
  });

  // A game gone (removed from Stroma): its profiles' tabs close (a game set up opens one: addGame).
  $effect(() => {
    if (loading) return;
    const ids = new Set(games.map((g) => g.id));
    untrack(() =>
      tabs
        .filter((t) => {
          const game = profileOf(t.id)?.game;
          return game !== undefined && !ids.has(game);
        })
        .forEach((t) => closeTab(t.id)),
    );
  });

  /** Shows a tab, opening it again if it was closed: right of the open one (VS Code's workbench.editor.openPositioning
   *  "right"). A `preview` takes the place of the preview tab there is (closing it); opened as no preview, an open
   *  preview is kept. */
  function openTab(tab: Tab, preview = false) {
    if (tabs.some((t) => t.id === tab.id)) {
      if (!preview) editorTabs?.keep(tab.id);
    } else {
      const at = tabs.findIndex((t) => t.id === activeTab) + 1 || tabs.length;
      const next = [...tabs.slice(0, at), { ...tab, preview }, ...tabs.slice(at)];
      tabs = preview ? next.filter((t) => !t.preview || t.id === tab.id) : next;
    }
    activeTab = tab.id;
  }

  function closeTab(id: string) {
    if (!tabs.some((t) => t.id === id)) return;
    tabs = tabs.filter((t) => t.id !== id);
    delete sorts[id];
    if (activeTab === id) activeTab = tabs.at(-1)?.id ?? '';
  }

  /** The profiles opened, by tab id, most recent first (ui state `recent`): a profile tab shown goes first. */
  let recentProfiles = $state<string[]>([]);
  $effect(() => {
    const id = activeTab;
    if (profileOf(id))
      untrack(() => recentProfiles[0] !== id && (recentProfiles = [id, ...recentProfiles.filter((r) => r !== id)]));
  });
  // --- The Home page (#52, Home.svelte): the games, in its tab and where no tab is open
  let homeGames = $state<HomeGame[] | null>(null);
  /** The supported games found on this PC, offered while no game is managed. */
  let candidates = $state<Candidate[]>([]);
  /** The games in the user's own order, by id (ui state `home-order`). */
  let homeOrder = $state<string[]>([]);
  const homeShown = $derived(!loading && (isHome(activeTab) || !tabs.length));
  const homeList = $derived(homeGames && ordered(homeGames, settings['home-order'], homeOrder));

  async function loadHome() {
    const found = await call<HomeGame[]>('home');
    if (!found) return;
    homeGames = found;
    if (!found.length)
      candidates = ((await call<Candidate[]>('game_candidates')) ?? []).filter((c) => c.supported && !c.managed);
    else void loadStorage(true); // (a game's menu names its library)
  }
  // (read as it shows, and while it does when the games or what runs change)
  $effect(() => {
    void [games, runs.length];
    if (homeShown) untrack(() => void loadHome());
  });

  /** How many of each game's mods have an update, by game, asked once a run (the open game's as Downloads has them). */
  let updatesOf = $state<Record<string, number>>({});
  const updatesAsked = new Set<string>();
  const countUpdates = (list: DownloadUpdate[]) =>
    list.filter((u) => u.update.kind === 'available' && u.updates !== 'ignore').length;
  $effect(() => {
    if (!homeShown || !account?.account) return;
    for (const { game } of homeGames ?? []) {
      if (!game.nexusDomain || updatesAsked.has(game.id)) continue;
      updatesAsked.add(game.id);
      invoke<DownloadUpdate[]>('download_updates', { game: game.id, fresh: false })
        .then((list) => (updatesOf = { ...updatesOf, [game.id]: countUpdates(list) }))
        .catch((e) => log.warn(`home, updates of ${game.name}: ${e}`));
    }
  });
  const homeUpdates = $derived({
    ...updatesOf,
    ...(current && downloadsGame === current.game.id && Object.keys(downloadUpdates).length
      ? { [current.game.id]: countUpdates(Object.values(downloadUpdates)) }
      : {}),
  });

  /** A game picked on Home: the Home tab it was picked on becomes the game's, as a browser tab goes to a page; one open
   *  already (without a profile asked for, the one shown last) is switched to, and that Home tab closes. */
  function openFromHome(game: Game, profile?: string) {
    const isOpen = (id: string) => tabs.some((t) => t.id === id);
    const last = recentProfiles.find((id) => profileOf(id)?.game === game.id && isOpen(id));
    const id = (!profile && last) || profileTabId(game.id, profile ?? game.profile);
    const tab: Tab = { id, label: game.name, icon: 'layers' };
    const home = isHome(activeTab) && isOpen(activeTab) ? activeTab : null;
    if (!home) return openTab(tab);
    tabs = isOpen(id) ? tabs.filter((t) => t.id !== home) : tabs.map((t) => (t.id === home ? tab : t));
    activeTab = id;
  }

  /** Launch on Home: the game stays on Home unless a check finds something: then it is opened behind the card. */
  async function launchFromHome(game: Game) {
    await launchGame(game);
    if (gameCheck?.game.id === game.id) openFromHome(game);
  }

  /** The profile a game is played with, chosen on Home. */
  async function useProfile(game: Game, profile: string) {
    if (await call<GameView>('switch_profile', { game: game.id, profile })) await reloadGames();
  }
  async function reloadGames() {
    const list = await call<Game[]>('games');
    if (list) games = list;
  }

  /** A game opened from Home with its view read, for what comes next in it. */
  async function showFromHome(game: Game) {
    openFromHome(game);
    const id = activeTab;
    await showView(viewOf(id), id);
  }
  async function attend(game: Game, what: 'updates' | 'notes') {
    await showFromHome(game);
    if (what === 'updates') {
      sideView = 'downloads';
      sidebarVisible = true;
      return;
    }
    const noted = current?.entries.find((e) => e.updateNote);
    if (noted) await showInModList(noted.name);
  }

  /** Home's row for the Explorer's menu and keys of a game. */
  const homeRow = (game: Game): { location: LocatedFolder } => ({
    location: {
      place: { kind: 'game', game: game.id },
      name: game.name,
      path: `${game.library}\\${game.name}`,
      missing: false,
      count: null,
      children: [],
    },
  });
  const homeLaunchMenu = ({ game, profiles }: HomeGame): MenuEntry[] => {
    const cannot = running.includes(game.id) || !game.install;
    return [
      {
        label: 'Launch Profile',
        disabled: cannot || !game.supported,
        run: () => {},
        submenu: profiles.map((p) => ({
          label: p.name,
          run: () => void launchFromHome({ ...game, profile: p.name }),
        })),
      },
      { label: 'Play Vanilla', disabled: cannot, run: () => playVanilla(game) },
      'separator',
      { label: 'Check Game Files', disabled: !game.install, run: () => void checkGameFiles(game) },
    ];
  };
  const setHomeView = (view: SettingValues['home-view']) => void changeSetting('home-view', view);
  /** Custom starts from the order the games have now. */
  function setHomeOrder(order: SettingValues['home-order']) {
    if (order === 'custom' && !homeOrder.length) homeOrder = homeList?.map((g) => g.game.id) ?? [];
    void changeSetting('home-order', order);
  }

  // Back / forward through the tabs shown (the title bar's arrows).
  const history = new TabHistory();
  $effect(() => history.visit(activeTab));
  const isOpen = (id: string) => tabs.some((t) => t.id === id);
  const canGoBack = $derived(history.can(-1, isOpen));
  const canGoForward = $derived(history.can(1, isOpen));
  function step(direction: -1 | 1) {
    const id = history.step(direction, isOpen);
    if (id) activeTab = id;
  }

  // --- Keyboard shortcuts (#22): the command table's keys with Keybindings.toml's entries over them
  let userKeybindings = $state.raw<UserKeybinding[]>([]);
  let keybindingsProblems = $state.raw<string[]>([]);
  let keybindingsEditor = $state<KeyboardShortcutsEditor>();
  /** Problems already told (each once, as Settings.toml's). */
  const toldProblems = new Set<string>();

  function takeKeybindings(view: { entries: UserKeybinding[]; problems: string[] }) {
    userKeybindings = view.entries;
    keybindingsProblems = view.problems;
  }
  // What doesn't fit in Keybindings.toml (the core's and the commands' and keys' it names): told once each, with the
  // button that opens the file.
  $effect(() => {
    for (const problem of [...keybindingsProblems, ...resolved.problems]) {
      if (toldProblems.has(problem)) continue;
      toldProblems.add(problem);
      notify('warning', problem, '', {
        label: 'Open Keyboard Shortcuts (TOML)',
        run: () => call('open_keybindings_file'),
      });
    }
  });
  onMount(() => {
    call<{ entries: UserKeybinding[]; problems: string[] }>('keybindings').then((v) => v && takeKeybindings(v));
  });
  $effect(() =>
    unlisten(
      listen<{ entries: UserKeybinding[]; problems: string[] }>('keybindings-changed', (e) =>
        takeKeybindings(e.payload),
      ),
    ),
  );

  /** A change from the Keyboard Shortcuts page, written to Keybindings.toml. */
  async function editKeybindings(change: KeybindingEdit) {
    const view = await call<{ entries: UserKeybinding[]; problems: string[] }>('edit_keybindings', { ...change });
    if (view) takeKeybindings(view);
  }

  /** The status bar's message (a chord waiting for its second key), as VS Code's status messages. */
  let statusMessage = $state('');
  let statusTimer = 0;
  const dispatcher = new ShortcutDispatcher((message, ms) => {
    statusMessage = message;
    clearTimeout(statusTimer);
    if (ms) statusTimer = window.setTimeout(() => (statusMessage = ''), ms);
  });

  // --- Commands
  const commands: Command[] = [
    // (a game is Stroma's workspace: VS Code's Open Folder key)
    { id: 'add-game', label: 'Add a Game...', icon: 'add', keys: ['Ctrl+K Ctrl+O'], run: addGame },
    // (a new tab is Home, where a game is picked; VS Code's New Text File key)
    { id: 'new-tab', label: 'New Tab', icon: 'add', keys: ['Ctrl+N'], run: newTab },
    { id: 'open-profile', label: 'Open Profile...', icon: 'layers', run: () => void pickProfile() },
    { id: 'add-library', label: 'Add Library...', icon: 'library', run: addLibrary },
    { id: 'find-libraries', label: 'Find Libraries', icon: 'search', run: () => findLibraries() },
    { id: 'storage', label: 'Open Storage', icon: 'database', inModal: true, run: openStorage },
    { id: 'back-up-all', label: 'Back Up All Games...', icon: 'archive', run: () => void backUpAllGames() },
    {
      // (VS Code's Run Without Debugging, Ctrl+F5)
      id: 'launch-game',
      label: 'Launch Game',
      icon: 'play',
      keys: ['Ctrl+F5'],
      enabled: () => hasGame && !isRunning,
      run: () => current && void launchGame(current.game),
    },
    {
      // (VS Code's Debug: Start Debugging runs the chosen configuration; F5 left unbound here: a stray press would
      // launch the game)
      id: 'run-tool',
      label: 'Tools: Run Chosen Tool',
      menuLabel: 'Run Chosen Tool',
      icon: 'debug-start',
      enabled: () => hasGame && !toolProblem(chosenTool),
      run: () => void runTool(chosenTool),
    },
    {
      // (Debug: Select and Start Debugging)
      id: 'select-and-run-tool',
      label: 'Tools: Select and Run...',
      menuLabel: 'Select and Run...',
      enabled: () => hasGame,
      run: selectAndRunTool,
    },
    {
      // (Debug: Add Configuration...)
      id: 'add-tool',
      label: 'Tools: Add Tool...',
      menuLabel: 'Add Tool...',
      icon: 'add',
      enabled: () => hasGame,
      run: () => void addTool(),
    },
    {
      id: 'play-vanilla',
      label: 'Play Vanilla',
      icon: 'play-circle',
      enabled: () => hasGame && !isRunning,
      run: () => current && playVanilla(current.game),
    },
    {
      id: 'remove-game',
      label: 'Remove Game from Stroma...',
      icon: 'trash',
      enabled: () => hasGame && !isRunning,
      run: () => current && void removeGame(current.game),
    },
    {
      id: 'check-game-files',
      label: 'Check Game Files',
      icon: 'verified',
      enabled: () => hasGame,
      run: () => current && void checkGameFiles(current.game),
    },
    {
      id: 'new-profile',
      label: 'New Profile...',
      icon: 'new-file',
      enabled: () => hasGame,
      run: () => void newProfile(),
    },
    {
      id: 'open-mod-list',
      label: 'Open Mod List',
      menuLabel: 'Mod List',
      icon: 'layers',
      enabled: () => hasGame,
      run: () => current && openProfile(current.game.id, current.game.profile),
    },
    { id: 'home', label: 'Home', icon: 'home', run: showHome },
    ...HOME_VIEWS.map(([id, label]) => ({
      id: `home-view-${id}`,
      label: `Home: View as ${label}`,
      run: () => setHomeView(id),
    })),
    ...HOME_ORDERS.map(([id, label]) => ({
      id: `home-order-${id}`,
      label: `Home: Order by ${label}`,
      run: () => setHomeOrder(id),
    })),
    { id: 'refresh', label: 'Refresh', run: refresh },
    {
      id: 'install-mod',
      label: 'Install Mod from File...', // (VS Code's Extensions: Install from VSIX...)
      enabled: () => hasGame,
      run: () => installMods(),
    },
    {
      id: 'clean-up-unused',
      label: 'Mods: Clean Up Unused Mods...',
      menuLabel: 'Clean Up Unused Mods...',
      enabled: () => hasGame,
      run: () => void cleanUpUnusedMods(),
    },
    {
      id: 'track-installed',
      label: 'Nexus Mods: Track All Installed Mods',
      menuLabel: 'Track All Installed Mods',
      enabled: () => hasGame && tracked !== null,
      run: () => void trackAllInstalled(),
    },
    {
      id: 'open-downloads-folder',
      label: 'Downloads: Open Downloads Folder',
      enabled: () => hasGame,
      run: () => void call('open_downloads_folder', { game: current?.game.id }),
    },
    {
      id: 'change-downloads-folder',
      label: 'Downloads: Change Downloads Folder...',
      menuLabel: 'Change Downloads Folder...',
      enabled: () => hasGame,
      run: () => chooseDownloadsFolder(),
    },
    {
      id: 'reset-downloads-folder',
      label: 'Downloads: Reset Downloads Folder',
      menuLabel: 'Reset Downloads Folder',
      enabled: () => hasGame && !!downloads?.chosen,
      run: () => chooseDownloadsFolder(true),
    },
    {
      id: 'find',
      label: 'Find',
      keys: ['Ctrl+F'],
      enabled: () => hasGame && activeTab === profileTab,
      run: () => modList?.openFind(),
    },
    {
      id: 'filter-mods',
      label: 'Mods: Filter Mods...',
      menuLabel: 'Filter Mods...',
      enabled: () => hasGame && activeTab === profileTab,
      run: () => void modList?.openFilters(),
    },
    {
      id: 'command-palette',
      label: 'Show All Commands', // (VS Code's workbench.action.showCommands; its menus say "Command Palette...")
      menuLabel: 'Command Palette...',
      icon: 'list-selection', // (the watermark's Show All Commands, editorGroupWatermark.ts)
      keys: ['Ctrl+Shift+P', 'F1'],
      run: openPalette,
    },
    {
      id: 'toggle-sidebar',
      label: 'Toggle Primary Side Bar',
      menuLabel: 'Primary Side Bar',
      icon: 'layout-sidebar-left',
      keys: ['Ctrl+B'],
      inTextFields: true,
      checked: () => sidebarVisible,
      run: () => (sidebarVisible = !sidebarVisible),
    },
    {
      id: 'toggle-panel',
      label: 'View: Toggle Panel Visibility', // (workbench.action.togglePanel)
      menuLabel: 'Panel',
      icon: 'layout-panel',
      keys: ['Ctrl+J'],
      inTextFields: true,
      checked: () => panelVisible,
      run: () => setPanel(!panelVisible),
    },
    {
      id: 'toggle-secondary-side-bar',
      label: 'View: Toggle Secondary Side Bar Visibility', // (workbench.action.toggleAuxiliaryBar)
      menuLabel: 'Secondary Side Bar',
      icon: 'layout-sidebar-right',
      keys: ['Ctrl+Alt+B'],
      inTextFields: true,
      checked: () => secondaryVisible,
      run: () => (secondaryVisible = !secondaryVisible),
    },
    {
      id: 'toggle-menu-bar',
      label: 'View: Toggle Menu Bar', // (workbench.action.toggleMenuBar)
      menuLabel: 'Menu Bar',
      checked: () => titleBar['menu-bar'],
      run: () => (titleBar = { ...titleBar, 'menu-bar': !titleBar['menu-bar'] }),
    },
    {
      id: 'move-sidebar-right',
      label: 'View: Move Primary Side Bar Right', // (workbench.action.moveSideBarRight)
      menuLabel: 'Move Primary Side Bar Right',
      enabled: () => !sidebarRight,
      run: () => (sidebarRight = true),
    },
    {
      id: 'move-sidebar-left',
      label: 'View: Move Primary Side Bar Left', // (workbench.action.moveSideBarLeft)
      menuLabel: 'Move Primary Side Bar Left',
      enabled: () => sidebarRight,
      run: () => (sidebarRight = false),
    },
    {
      id: 'toggle-sidebar-position',
      label: 'View: Toggle Primary Side Bar Position', // (workbench.action.toggleSidebarPosition)
      run: () => (sidebarRight = !sidebarRight),
    },
    ...(['left', 'right', 'center', 'justify'] as const).map((value) => {
      const name = value[0].toUpperCase() + value.slice(1);
      return {
        id: `align-panel-${value}`,
        label: `View: Set Panel Alignment to ${name}`, // (workbench.action.alignPanel<Name>)
        menuLabel: name,
        checked: () => panelAlignment === value,
        run: () => {
          panelAlignment = value;
          if (!canMaximize) panelMaximized = false;
        },
      };
    }),
    ...(['top', 'left', 'right', 'bottom'] as const).map((value) => {
      const name = value[0].toUpperCase() + value.slice(1);
      return {
        id: `move-panel-${value}`,
        // (workbench.action.positionPanel<Name>)
        label: `View: Move Panel ${value === 'top' || value === 'bottom' ? `To ${name}` : name}`,
        menuLabel: name,
        checked: () => panelPosition === value,
        run: () => {
          panelPosition = value;
          if (!canMaximize) panelMaximized = false;
        },
      };
    }),
    {
      id: 'activity-bar-default',
      label: 'View: Move Activity Bar to Side', // (workbench.action.activityBarLocation.default)
      menuLabel: 'Default',
      checked: () => activityBarVisible,
      run: () => (activityBarVisible = true),
    },
    {
      id: 'activity-bar-hide',
      label: 'View: Hide Activity Bar', // (workbench.action.activityBarLocation.hide)
      menuLabel: 'Hidden',
      checked: () => !activityBarVisible,
      run: () => (activityBarVisible = false),
    },
    {
      id: 'customize-layout',
      label: 'Customize Layout...', // (workbench.action.customizeLayout)
      icon: 'layout',
      run: () => customizeLayout(),
    },
    {
      id: 'toggle-statusbar',
      label: 'View: Toggle Status Bar Visibility', // (workbench.action.toggleStatusbarVisibility)
      menuLabel: 'Status Bar',
      inTextFields: true,
      checked: () => statusBarVisible,
      run: () => (statusBarVisible = !statusBarVisible),
    },
    {
      id: 'close-editor',
      label: 'View: Close Editor', // (workbench.action.closeActiveEditor)
      menuLabel: 'Close Editor',
      keys: ['Ctrl+F4', 'Ctrl+W'],
      inTextFields: true,
      enabled: () => tabs.length > 0,
      run: () => editorTabs?.closeActive(),
    },
    // (auxiliaryBarActions.ts; Restore's Ctrl+F4 / Ctrl+W outweigh Close Editor's while maximized: the last in force)
    {
      id: 'maximize-secondary-side-bar',
      label: 'View: Maximize Secondary Side Bar', // (workbench.action.maximizeAuxiliaryBar)
      enabled: () => !secondaryMaximized,
      run: () => maximizeSecondary(true),
    },
    {
      id: 'restore-secondary-side-bar',
      label: 'View: Restore Secondary Side Bar', // (workbench.action.restoreAuxiliaryBar)
      keys: ['Ctrl+F4', 'Ctrl+W'],
      inTextFields: true,
      enabled: () => !!secondaryMaximized,
      run: () => maximizeSecondary(false),
    },
    {
      id: 'toggle-maximized-secondary-side-bar',
      label: 'View: Toggle Maximized Secondary Side Bar', // (workbench.action.toggleMaximizedAuxiliaryBar)
      run: () => maximizeSecondary(!secondaryMaximized),
    },
    {
      id: 'keep-editor',
      label: 'View: Keep Editor', // (workbench.action.keepEditor; the tab menu's "Keep Open")
      keys: ['Ctrl+K Enter'],
      enabled: () => tabs.some((t) => t.id === activeTab && t.preview),
      run: () => editorTabs?.keep(),
    },
    {
      id: 'close-all-editors',
      label: 'View: Close All Editors', // (workbench.action.closeAllEditors)
      keys: ['Ctrl+K Ctrl+W'],
      enabled: () => tabs.length > 0,
      run: () => editorTabs?.closeAll(),
    },
    {
      id: 'explorer',
      label: 'View: Show Explorer', // (workbench.view.explorer; the View menu's "Explorer")
      menuLabel: 'Explorer',
      icon: 'files',
      keys: ['Ctrl+Shift+E'],
      inTextFields: true,
      run: () => void showExplorer(),
    },
    {
      id: 'tools',
      label: 'View: Show Tools', // (workbench.view.debug, Run and Debug; the View menu's "Run")
      menuLabel: 'Tools',
      icon: 'debug-alt',
      keys: ['Ctrl+Shift+D'],
      inTextFields: true,
      run: () => void showTools(),
    },
    {
      id: 'collections',
      label: 'View: Show Collections', // (workbench.view.extensions: Nexus's collections are its Marketplace)
      menuLabel: 'Collections',
      icon: 'extensions',
      keys: ['Ctrl+Shift+X'],
      inTextFields: true,
      run: () => void showCollections(),
    },
    {
      id: 'output',
      label: 'View: Toggle Output', // (workbench.action.output.toggleOutput; the View menu's "Output")
      menuLabel: 'Output',
      icon: 'output',
      keys: ['Ctrl+Shift+U'],
      inTextFields: true,
      run: () => (viewShowing('output') ? hidePart(partOf('output')) : openView('output', true)),
    },
    {
      id: 'reset-view-locations',
      label: 'View: Reset View Locations', // (workbench.action.resetViewLocations)
      run: resetViewLocations,
    },
    {
      id: 'settings',
      label: 'Preferences: Open Settings', // (VS Code's workbench.action.openSettings)
      keys: ['Ctrl+,'],
      inTextFields: true,
      inModal: true,
      run: () => (modal = 'settings'),
    },
    {
      id: 'keyboard-shortcuts',
      label: 'Preferences: Open Keyboard Shortcuts', // (VS Code's workbench.action.openGlobalKeybindings)
      keys: ['Ctrl+K Ctrl+S'],
      inTextFields: true,
      inModal: true,
      run: () => (modal = 'keybindings'),
    },
    {
      id: 'keybindings-file',
      label: 'Preferences: Open Keyboard Shortcuts (TOML)', // (VS Code's "... (JSON)")
      run: () => call('open_keybindings_file'),
    },
    {
      // (the Keyboard Shortcuts page's, while its table has the focus: keybindings.editor.addKeybinding)
      id: 'keybindings-add',
      label: 'Add Keybinding...',
      keys: ['Ctrl+K Ctrl+A'],
      inModal: true,
      enabled: () => modal === 'keybindings' && !!keybindingsEditor?.canAdd(),
      run: () => keybindingsEditor?.addToSelected(),
    },
    {
      id: 'settings-file',
      label: 'Preferences: Open User Settings (TOML)', // (VS Code's "... (JSON)"; Settings.toml in its own app)
      run: () => call('open_settings_file'),
    },
    {
      id: 'color-theme',
      label: 'Preferences: Color Theme', // (VS Code's workbench.action.selectTheme)
      keys: ['Ctrl+K Ctrl+T'],
      inTextFields: true,
      run: pickColorTheme,
    },
    {
      id: 'release-notes',
      label: 'Help: Show Release Notes', // (update.showCurrentReleaseNotes)
      menuLabel: 'Show Release Notes',
      enabled: () => !!releaseNotes,
      run: () => openTab(RELEASE_NOTES),
    },
    {
      id: 'check-for-updates',
      label: 'Stroma: Check for Updates...', // (update.checkForUpdate, under the product's name)
      enabled: () => updatesEnabled && (update.state === 'none' || update.state === 'available'),
      run: checkForUpdates,
    },
    { id: 'about', label: 'About Stroma', run: about },
    { id: 'exit', label: 'Exit', systemKey: 'Alt+F4', run: () => getCurrentWindow().close() },
    {
      // (The browser's own shortcuts for these are off: desktop.rs. Release builds have no developer tools.)
      id: 'developer-tools',
      label: 'Toggle Developer Tools',
      keys: ['F12', 'Ctrl+Shift+I'],
      inTextFields: true,
      inModal: true, // (VS Code holds it back there; kept for looking into a modal while building it)
      enabled: () => import.meta.env.DEV,
      run: () => invoke('open_devtools'),
    },
    // The notifications (notificationsCommands.ts: the palette's "Notifications: ..." commands).
    {
      id: 'show-notifications',
      label: 'Notifications: Show Notifications',
      keys: ['Ctrl+K Ctrl+Shift+N'],
      run: () => notifications.show(),
    },
    {
      id: 'hide-notifications',
      label: 'Notifications: Hide Notifications',
      enabled: () => notifications.centreVisible,
      run: () => notifications.hide(),
    },
    { id: 'clear-notifications', label: 'Notifications: Clear All Notifications', run: () => notifications.clearAll() },
    {
      id: 'toggle-do-not-disturb',
      label: 'Notifications: Toggle Do Not Disturb Mode',
      checked: () => notifications.doNotDisturb,
      run: () => notifications.setDoNotDisturb(!notifications.doNotDisturb),
    },
    {
      // (for checking the toasts against VS Code's: tools/parity/checks/notifications_bg.py)
      id: 'developer-test-notifications',
      label: 'Developer: Show Test Notifications',
      enabled: () => import.meta.env.DEV,
      run: () => {
        notify('info', 'Parity info message.');
        notify('warning', 'Parity warning message.');
        notify('error', 'Parity error message.');
      },
    },
    {
      // (shows the title bar's update button without a real update, through the states VS Code's goes through)
      id: 'developer-simulate-update',
      label: 'Developer: Simulate Update',
      enabled: () => import.meta.env.DEV,
      run: () => {
        simulatedUpdate = true;
        update = { state: 'available' };
      },
    },
  ];
  const commandById = new Map(commands.map((c) => [c.id, c]));

  /** The shortcuts in force: the table's keys with Keybindings.toml's entries over them (#22). */
  const resolved = $derived(resolve(new Map(commands.map((c) => [c.id, c.keys ?? []])), userKeybindings));
  const bindings = $derived(resolved.bindings);
  const keyOf = (id: string) => shownKey(bindings, id);

  function command(id: string): Command {
    const found = commandById.get(id);
    if (!found) throw new Error(`no command "${id}"`);
    return found;
  }

  // The title bar's layout toggles (layoutActions.ts: their icons show their side).
  const primaryToggle = $derived({
    label: 'Toggle Primary Side Bar',
    icon: sidebarRight ? 'layout-sidebar-right' : 'layout-sidebar-left',
    on: sidebarVisible,
    key: keyOf('toggle-sidebar'),
    run: () => (sidebarVisible = !sidebarVisible),
  });
  const panelToggle = $derived({
    label: 'Toggle Panel',
    icon: 'layout-panel',
    on: panelVisible,
    key: keyOf('toggle-panel'),
    run: () => setPanel(!panelVisible),
  });
  const secondaryToggle = $derived({
    label: 'Toggle Secondary Side Bar',
    icon: sidebarRight ? 'layout-sidebar-left' : 'layout-sidebar-right',
    on: secondaryVisible,
    key: keyOf('toggle-secondary-side-bar'),
    run: () => (secondaryVisible = !secondaryVisible),
  });

  /** A menu bar menu from command ids ('-' is a separator line). */
  const entries = (ids: (string | MenuEntry)[]): MenuEntry[] =>
    ids.map((id) => (typeof id !== 'string' ? id : id === '-' ? 'separator' : menuEntry(command(id), bindings)));
  const menu = (label: string, ids: (string | MenuEntry)[]): MenuBarMenu => ({ label, entries: entries(ids) });
  /** A submenu entry from command ids (VS Code's SubmenuItemAction: View > Appearance). */
  const submenu = (label: string, ids: (string | MenuEntry)[]): MenuEntry => ({
    label,
    run: () => {},
    submenu: entries(ids),
  });
  const menus = $derived([
    menu('File', ['new-tab', 'open-profile', '-', 'add-game', '-', 'add-library', 'find-libraries', '-', 'exit']),
    menu('Edit', ['find']),
    menu('Mods', [
      'open-mod-list',
      'new-profile',
      '-',
      'install-mod',
      'track-installed',
      'clean-up-unused',
      '-',
      'refresh',
    ]),
    // (VS Code's View > Appearance, with what Stroma has of it: its Full Screen, Zen Mode, Centered Layout, editor
    // and zoom items are left out)
    menu('View', [
      'command-palette',
      '-',
      submenu('Appearance', [
        'toggle-menu-bar',
        'toggle-sidebar',
        'toggle-secondary-side-bar',
        'toggle-statusbar',
        'toggle-panel',
        '-',
        sidebarRight ? 'move-sidebar-left' : 'move-sidebar-right',
        submenu('Activity Bar Position', ['activity-bar-default', 'activity-bar-hide']),
        submenu('Panel Position', ['move-panel-top', 'move-panel-left', 'move-panel-right', 'move-panel-bottom']),
        submenu('Align Panel', ['align-panel-center', 'align-panel-justify', 'align-panel-left', 'align-panel-right']),
      ]),
      '-',
      'home',
      'explorer',
      'tools',
      'collections',
      '-',
      'filter-mods',
      { label: 'Mod List Columns', run: () => {}, submenu: columnsMenu() },
      '-',
      'output',
    ]),
    // (VS Code's Run menu: Start Debugging, Run Without Debugging, ..., Add Configuration...)
    menu('Run', ['run-tool', 'launch-game', 'play-vanilla', '-', 'select-and-run-tool', '-', 'add-tool']),
    menu('Help', ['release-notes', '-', ...(updateEntry ? [updateEntry, '-'] : []), 'about']),
  ]);

  // --- The status bar
  const mods = $derived(current?.entries.filter((e) => !e.isSeparator) ?? []);
  const enabled = $derived(mods.filter((m) => m.enabled).length);
  const gameLabel = $derived(
    current ? `${current.game.name}${current.game.buildId ? ` (build ${current.game.buildId})` : ''}` : 'No game',
  );
</script>

<svelte:window
  onkeydown={(e) => dispatcher.dispatch(e, commands, bindings, modal !== null || dialog !== null)}
  bind:innerWidth={windowWidth}
/>

<Notifications
  model={notifications}
  position={settings['notifications-position']}
  statusBar={statusBarVisible}
  onposition={(position) => changeSetting('notifications-position', position)}
  onmod={showInModList}
/>
{#if contextMenu.open}
  <Menu
    entries={contextMenu.open.entries}
    x={contextMenu.open.x}
    y={contextMenu.open.y}
    atPointer={!contextMenu.open.keyboard}
    selectFirst={contextMenu.open.keyboard}
    onclose={() => contextMenu.close()}
  />
{/if}
{#if lockedBy && !gameCheck}
  {@const id = lockedBy.game}
  <!-- (before the check's card: following it at a launch, it finds the window covered and comes without a fade) -->
  <GameRunning
    name={games.find((g) => g.id === id)?.name ?? 'The game'}
    run={lockedBy}
    onunlock={() => (unlocked = [...unlocked, id])}
    onnever={() => changeSetting('lock-while-running', false)}
    onstopwaiting={() => void call('stop_waiting', { game: id })}
  />
{/if}
{#if gameCheck}
  <GameCheck
    check={gameCheck}
    oncancel={() => void call('cancel_task', { id: 'vanilla-check' })}
    oncleanup={() => void cleanUpGameFiles()}
    onfull={() => gameCheck && void checkGameFiles(gameCheck.game, true)}
    oncheckagain={() => gameCheck && void checkGameFiles(gameCheck.game)}
    onlaunch={() => gameCheck && void launchGame(gameCheck.game, true)}
    onvanilla={() => {
      if (gameCheck) playVanilla(gameCheck.game);
      gameCheck = null;
    }}
    onclose={() => (gameCheck = null)}
  />
{/if}
{#if onboarding}
  <Onboarding
    {account}
    theme={colorTheme}
    onsignin={signIn}
    bind:keyAsk
    onkeysubmit={useKey}
    onopenkeypage={() => void call('open_link', { url: API_ACCESS_PAGE })}
    onpicktheme={(theme) => changeSetting('color-theme', theme)}
    onlink={(url) => void call('open_link', { url })}
    ondone={() => {
      onboarding = false;
      keyAsk = null; // (skipped while the key was asked: no dialog takes over)
    }}
  />
{/if}
<QuickInput bind:request={quick} bind:place={palettePlace} />
{#if accountShown && account?.account}
  <Dialog
    title="Nexus Mods Account"
    width={520}
    buttons={[{ label: 'OK', run: () => (accountShown = false) }]}
    cancel={null}
    oncancel={() => (accountShown = false)}
  >
    {#snippet icon()}<span class="codicon codicon-account"></span>{/snippet}
    <AccountTiers account={account.account} onlink={(url) => void call('open_link', { url })} />
  </Dialog>
{/if}
{#if keyAsk && !onboarding}
  <Dialog
    title="Sign in with Nexus Mods"
    width={480}
    buttons={[{ label: 'Sign In', run: () => void useKey(), disabled: keyAsk.busy || !keyAsk.key.trim() }]}
    oncancel={() => (keyAsk = null)}
  >
    {#snippet icon()}<span class="codicon codicon-account"></span>{/snippet}
    <div class="dialog-message-detail">
      <ApiKeyForm
        bind:key={keyAsk.key}
        error={keyAsk.error}
        busy={keyAsk.busy}
        onsubmit={() => void useKey()}
        onopenpage={() => void call('open_link', { url: API_ACCESS_PAGE })}
      />
    </div>
  </Dialog>
{/if}
{#if sorting}
  {@const { game, pending, asked, answer } = sorting}
  <SortFiles {game} {pending} {asked} onanswer={answer} />
{/if}
{#if fomodAsk}
  {@const { pending, question, answer } = fomodAsk}
  <FomodDialog
    title={pending.title}
    author={pending.author}
    version={pending.version}
    {question}
    evaluate={(answers) => call<FomodState>('fomod_state', { id: pending.id, answers })}
    picture={(path) => call<string | null>('fomod_image', { id: pending.id, path })}
    onanswer={answer}
  />
{/if}
{#if dialog}
  <InstallDialog
    title={dialog.title}
    author={dialog.author}
    version={dialog.version}
    description={dialog.description}
    parts={dialog.parts}
    verb={dialog.verb}
    nexus={dialog.nexus}
    onlink={(url) => call('open_link', { url })}
    onanswer={dialog.answer}
  />
{/if}
{#if modal === 'settings'}
  <Modal
    title="Settings"
    icon="settings"
    actions={[{ icon: 'go-to-file', label: 'Open Settings (TOML)', run: () => call('open_settings_file') }]}
    bind:place={modalPlace}
    onclose={() => (modal = null)}
  >
    <SettingsEditor
      list={settingList}
      values={settings}
      set={settingsSet}
      defaults={settingDefaults}
      onchange={(key, value) => changeSetting(key, value as never)}
    />
  </Modal>
{:else if modal === 'storage'}
  <Modal title="Storage" icon="database" bind:place={modalPlace} onclose={() => (modal = null)}>
    <StorageEditor
      libraries={storage}
      sizes={storageSizes}
      onaddgame={addGame}
      addMenu={() => [
        { label: 'Add Library...', run: () => void addLibrary().then(() => loadStorage()) },
        { label: 'Find Libraries', run: () => void findLibraries().then(() => loadStorage()) },
        'separator',
        { label: 'Import Backup...', run: () => void importBackup() },
      ]}
      {libraryMenu}
      gameMenu={storageGameMenu}
      onremove={removeGame}
      onbackup={(game) => backUpGames([game])}
      onmove={moveGame}
    />
  </Modal>
{:else if modal === 'mod' && (windowMod || openMod.name === null)}
  {@const mod = windowMod}
  {#snippet nexusTab()}
    {#if tabDownload && tabPageId !== null}
      {@const d = tabDownload}
      {@const id = tabPageId}
      <NexusTab
        download={d}
        page={nexusPages[id]}
        pageUrl="https://www.nexusmods.com/{nexusDomain}/mods/{id}"
        description={descriptions[id]}
        files={pageFiles[id] ?? null}
        update={rowUpdates[d.key]}
        followed={pageTrail.length > 0}
        bind:subTab={nexusSubTab}
        {getLabel}
        onback={() => (pageTrail = pageTrail.slice(0, -1))}
        onlink={followLink}
        onbrowser={(url) => void call('open_link', { url })}
        oninstall={(a) => installMods([`${downloads?.folder ?? ''}\\${a.file}`])}
        onget={(file) => void (file ? getFile(id, file.fileId) : getMod(id))}
        onupdate={() => updateDownload(d)}
        requirements={profileModOf(d)?.requirements}
        onrequirement={(r, action) => {
          const mod = profileModOf(d);
          if (mod) runRequirement(mod.name, r, action);
        }}
      />
    {/if}
  {/snippet}
  <Modal
    title={mod?.name ?? OUTPUT}
    icon={mod ? 'extensions' : 'output'}
    bind:place={modalPlace}
    onclose={() => void closeMod()}
  >
    <ModWindow
      bind:this={modWindow}
      {mod}
      page={mod?.nexusId == null ? undefined : nexusPages[mod.nexusId]}
      pageUrl={mod?.nexusId != null && nexusDomain
        ? `https://www.nexusmods.com/${nexusDomain}/mods/${mod.nexusId}`
        : null}
      files={modFiles}
      conflicts={conflicts.find((m) => m.name === (mod?.name ?? OUTPUT))}
      running={isRunning}
      bind:tab={openMod.tab}
      bind:textFile={openMod.file}
      bind:unsaved={unsavedTexts}
      readText={(path) => invoke<TextView>('mod_text', { game: current?.game.id, name: openMod.name, path })}
      {writeText}
      actions={windowActions}
      manage={mod ? ({ x, y, keyboard }) => (windowGear = { x, y, keyboard }) : undefined}
      onlink={(url) => void call('open_link', { url })}
      onhide={(file) => hideFiles([file], !file.hidden)}
      onnotes={(notes) => mod && void saveNotes(mod.name, notes)}
      {fileMenu}
      {conflictMenu}
      onreveal={(row) => ('file' in row ? revealFile(row.file.path) : revealConflict(row))}
      nexus={tabDownload && nexusDomain ? nexusTab : undefined}
    />
    {#if windowGear && mod}
      <Menu
        entries={windowMenu(mod)}
        x={windowGear.x}
        y={windowGear.y}
        alignRight
        selectFirst={windowGear.keyboard}
        onclose={() => (windowGear = null)}
      />
    {/if}
  </Modal>
{:else if modal === 'keybindings'}
  <Modal
    title="Keyboard Shortcuts"
    icon="keyboard"
    actions={[
      { icon: 'go-to-file', label: 'Open Keyboard Shortcuts (TOML)', run: () => call('open_keybindings_file') },
    ]}
    bind:place={modalPlace}
    onclose={() => (modal = null)}
  >
    <KeyboardShortcutsEditor
      bind:this={keybindingsEditor}
      labels={new Map(commands.map((c) => [c.id, c.label]))}
      {bindings}
      user={userKeybindings}
      addKey={keyOf('keybindings-add')}
      onedit={editKeybindings}
    />
  </Modal>
{/if}

<!-- (VS Code's workbench is an application to screen readers: their keys go to it) -->
<div class="app" role="application">
  <TitleBar
    {canGoBack}
    {canGoForward}
    label={current?.game.name ?? 'Search'}
    onback={() => step(-1)}
    onforward={() => step(1)}
    onsearch={openPalette}
    {menus}
    update={settings['update-title-bar'] ? titleUpdate : { state: 'none' }}
    {onupdate}
    bell={settings['notifications-position'] === 'top-right' ? () => notifications.toggle() : undefined}
    bind:shown={titleBar}
    layout={[
      { label: 'Customize Layout...', icon: 'layout', run: customizeLayout },
      // (in the order of their parts, left to right: VS Code swaps the side bars' when the side bar moves right)
      ...(sidebarRight ? [secondaryToggle, panelToggle, primaryToggle] : [primaryToggle, panelToggle, secondaryToggle]),
    ]}
  />
  {#if reminder}<Banner message={reminder} actions={reminderActions} onclose={() => (reminder = null)} />{/if}
  <!-- (the side bar right of the editor: the row mirrored, as VS Code's grid) -->
  <div
    class="body"
    style:grid-template-areas={grid.areas}
    style:grid-template-columns={grid.columns}
    style:grid-template-rows={grid.rows}
    bind:clientHeight={bodyHeight}
  >
    {#if activityBarVisible}<ActivityBar
        items={activityItems}
        right={sidebarRight}
        active={sideShown}
        onactive={(id) => (sideView = id)}
        bind:sidebarVisible
        manage={[
          menuEntry(command('command-palette'), bindings),
          'separator',
          menuEntry(command('storage'), bindings, 'Storage'), // (where VS Code's Profiles is)
          menuEntry(command('settings'), bindings, 'Settings'),
          menuEntry(command('keyboard-shortcuts'), bindings, 'Keyboard Shortcuts'),
          menuEntry(command('color-theme'), bindings, 'Color Theme'),
          ...(updateEntry ? (['separator', updateEntry] as MenuEntry[]) : []),
        ]}
        badge={updateBadge}
        {accountsBadge}
        accounts={accountsMenu}
        avatar={account?.account?.avatar ?? null}
      />{/if}
    {#if sidebarVisible}
      <SideBar
        bind:this={sideBar}
        view={sideShown === 'downloads'
          ? 'downloads'
          : isBuiltIn(sideShown) && !TREES.includes(sideShown)
            ? 'mods'
            : 'container'}
        container={sideShown}
        panes={sideShown === 'mods' || sideShown === 'downloads'
          ? shownViews(sideShown)
          : isBuiltIn(sideShown) && !TREES.includes(sideShown)
            ? ['Profiles', 'Output', 'Saves', ...shownViews(sideShown)]
            : undefined}
        label={containerLabel(sideShown)}
        paneLabel={(v) => VIEW_LABELS[v] ?? v}
        paneBody={viewBody}
        paneActions={viewActions}
        {downloads}
        pages={nexusPages}
        loadingPages={pageReads > 0}
        bind:selectedDownload
        oninstalldownload={(d) => installMods([archivePath(d)])}
        {downloadMenu}
        downloadsMore={[
          menuEntry(command('change-downloads-folder'), bindings),
          menuEntry(command('reset-downloads-folder'), bindings),
          'separator',
          menuEntry(command('install-mod'), bindings),
          menuEntry(command('track-installed'), bindings),
        ]}
        onopendownloads={() => void call('open_downloads_folder', { game: current?.game.id })}
        onopendownload={() => void openView('download')}
        {getLabel}
        onget={(d) => d.modId !== null && void getMod(d.modId)}
        tracked={trackedRows}
        ontrackedrefresh={refreshAccountLists}
        updates={rowUpdates}
        onupdate={updateDownload}
        profiles={current?.profiles ?? []}
        activeProfile={current?.game.profile ?? ''}
        modCount={current?.entries.filter((e) => !e.isSeparator).length ?? 0}
        width={sidebarWidth - (sidebarRight || !activityBarVisible ? GUTTER : 0)}
        right={sidebarRight}
        alone={!activityBarVisible}
        hideKey={keyOf('toggle-sidebar')}
        layoutMenu={[
          submenu('Activity Bar Position', ['activity-bar-default', 'activity-bar-hide']),
          menuEntry(command(sidebarRight ? 'move-sidebar-left' : 'move-sidebar-right'), bindings),
        ]}
        onswitch={switchProfile}
        onnewprofile={(name, from) => void profileChange('create_profile', { name, copyOf: from })}
        onrenameprofile={(old, name) => void profileChange('rename_profile', { old, new: name }, old, name)}
        ondeleteprofile={deleteProfile}
        onaddgame={addGame}
        onrefresh={sideShown === 'downloads' ? () => loadDownloads(true) : refresh}
        more={sideShown === 'explorer'
          ? ['add-library', 'find-libraries', 'storage'].map((id) => menuEntry(command(id), bindings))
          : isBuiltIn(sideShown)
            ? [menuEntry(command('install-mod'), bindings), menuEntry(command('clean-up-unused'), bindings)]
            : []}
        bind:sections
        bind:hiddenSections
        onhide={() => (sidebarVisible = false)}
      >
        {#snippet titleActions()}{@render containerActions(sideShown)}{/snippet}
        {@render containerBody(sideShown, 'sidebar')}
      </SideBar>
    {/if}
    <!-- (kept while the side bar is hidden: dragging it out opens the side bar again, as in VS Code) -->
    <Sash
      part={sidebarRight ? 'right' : 'left'}
      bind:size={sidebarWidth}
      collapsed={!sidebarVisible}
      oncollapse={(hidden) => (sidebarVisible = !hidden)}
      min={SIDEBAR_MIN}
      max={Math.max(SIDEBAR_MIN, windowWidth - EDITOR_ROOM)}
      defaultSize={SIDEBAR_DEFAULT}
      label="side bar"
      bind:node={sashNodes.s1}
      start={crossing('s1', 'start')}
      end={crossing('s1', 'end')}
    />
    <main class="editor" class:hidden={(panelVisible && panelMaximized) || secondaryMaximized}>
      <div class="drop-overlay" class:dropping></div>
      <!-- (no tab open: no title row at all, tabs and actions both, as VS Code's empty group: editorgroupview.css:256) -->
      {#if tabs.length}<EditorTabs
          bind:this={editorTabs}
          bind:tabs
          bind:active={activeTab}
          {keyOf}
          dropPart="editor"
          {tabActions}
          onnew={newTab}
        >
          {#snippet actions()}
            {#if current && activeTab === profileTab}
              <!-- (where VS Code puts Run, on the profile's tab only (VS Code shows it for the editors it can run), its
                   chevron choosing what it runs (the Tools view's choice: the game or a tool); disabled while the
                   game runs, as Run is while debugging) -->
              {@const cannot = toolProblem(chosenTool)}
              <div class="split-button">
                <button
                  class="icon-button"
                  aria-label={toolRunLabel(chosenTool)}
                  disabled={!!cannot}
                  use:hover={{ text: cannot ?? toolRunLabel(chosenTool) }}
                  onclick={() => void runTool(chosenTool)}
                >
                  <span class="codicon codicon-play"></span>
                </button>
                <button
                  class="icon-button chevron"
                  class:active={runChoicesOpen}
                  aria-label="Run or Launch..."
                  aria-haspopup="true"
                  aria-expanded={runChoicesOpen}
                  use:hover={{ text: 'Run or Launch...' }}
                  onclick={(e) => {
                    const r = e.currentTarget.getBoundingClientRect();
                    runChoicesOpen = true;
                    contextMenu.show(toolChoices(), r.left, r.bottom, e.detail === 0);
                  }}
                >
                  <span class="codicon codicon-chevron-down"></span>
                </button>
              </div>
              <!-- (one place for both, as VS Code's Search view: Collapse All while a separator is open, Expand All once
                   all are collapsed; nothing to collapse: Collapse All, disabled. searchActionsTopBar.ts) -->
              {@const expand = allFolded && !noneFolded}
              {@const label = expand ? 'Expand All' : 'Collapse All'}
              <button
                class="icon-button"
                aria-label={label}
                disabled={!expand && allFolded}
                use:hover={{ text: label }}
                onclick={() => foldAll(!expand)}
              >
                <span class="codicon codicon-{expand ? 'expand-all' : 'collapse-all'}"></span>
              </button>
            {/if}
          {/snippet}
        </EditorTabs>{/if}
      {#if current && activeTab === profileTab}
        <Breadcrumbs
          items={[
            { label: current.game.name, picker: 'game' },
            { label: current.game.profile, picker: 'profiles' },
            { label: 'Mod List', icon: 'layers' },
          ]}
          onpicker={() => {
            pickerFolded = {};
            return loadLocations();
          }}
        >
          <!-- (VS Code's pickers list an item's folder: the game's folders, the profile's fellow profiles) -->
          {#snippet picker(of: string, close: () => void)}
            <ExplorerTree
              locations={pickerLocations(of)}
              bind:folded={pickerFolded}
              start={of === 'profiles' && current
                ? { kind: 'profile', game: current.game.id, name: current.game.profile }
                : 'first'}
              openGame={current?.game.id ?? ''}
              title={locationTitle}
              menu={locationMenu}
              onopen={(row) => {
                if (!row.foldable) close();
                void openLocation(row);
              }}
              onpick={(row) => {
                close();
                if (row.location.place.kind === 'profile') pickLocation(row);
                else void openLocation(row);
              }}
              onkey={locationKey}
            />
          {/snippet}
        </Breadcrumbs>
        <ModList
          bind:this={modList}
          entries={current.entries}
          ontoggle={(name, on) => edit('set_mod_enabled', { names: [name], enabled: on })}
          onmove={(from, to) => edit('move_entry', { from, to })}
          onparts={(name, choice) => edit('choose_parts', { name, choice })}
          onconfigure={configureParts}
          menu={modMenu}
          onrename={renameEntry}
          onnewseparator={(label, at) => void edit('add_separator', { label, at })}
          ondelete={deleteEntries}
          onreveal={revealMod}
          onconflicts={(e) => void showConflicts(e.name)}
          onupdate={(e) => modUpdate(e.name)[0]?.run()}
          onopen={openModWindow}
          output={current.output}
          {outputMenu}
          ondeleteoutput={() => !isRunning && void deleteOutput([])}
          flags={modFlags}
          {conflicts}
          columns={listColumns}
          widths={listState.widths}
          oncolumns={(columns) => (listState.columns = columns)}
          onwidths={(widths) => (listState.widths = widths)}
          {columnsMenu}
          sort={listSort}
          onsort={(sort) => (sorts[profileTab] = sort)}
          collapsed={listFolded}
          oncollapsed={setFolded}
          sizes={modSizes}
          available={availableMods}
          availableMenu={(mod) => downloadMenu(trackedRow(mod)!)}
          {getLabel}
          onget={(mod) => mod.nexusId != null && void getMod(mod.nexusId)}
        />
      {:else if homeShown}
        <Home
          games={homeList}
          {candidates}
          view={settings['home-view']}
          order={settings['home-order']}
          {running}
          updates={homeUpdates}
          shortcuts={['command-palette', 'toggle-sidebar'].map(command)}
          {keyOf}
          onview={setHomeView}
          onorder={setHomeOrder}
          onreorder={(ids) => {
            homeOrder = ids;
            setHomeOrder('custom');
          }}
          onopen={({ game }, profile) => openFromHome(game, profile)}
          onlaunch={({ game }) => void launchFromHome(game)}
          onprofile={({ game }, profile) => void useProfile(game, profile)}
          onnewprofile={({ game }) => void showFromHome(game).then(newProfile)}
          onattention={({ game }, what) => void attend(game, what)}
          onadd={(c) => void (c ? askPlace(c.appId, c.name) : addGame())}
          menu={({ game }) => locationMenu(homeRow(game)) ?? []}
          launchMenu={homeLaunchMenu}
          onkey={(e, { game }) => locationKey(e, homeRow(game))}
        />
      {:else if !loading && collectionTabs[activeTab]}
        {@const open = collectionTabs[activeTab]}
        {@const record = collectionRecord(open.game, open.card.slug)}
        {@const old = record && oldRevisions[oldRevisionKey(open.game, record.slug, record.revision)]}
        <CollectionPage
          card={open.card}
          details={open.details}
          standing={memberState}
          {getLabel}
          canInstall={current?.game.id === open.game}
          oninstall={() => open.details && installCollection(open.game, open.details)}
          onget={getMember}
          installed={record?.revision ?? null}
          changes={old && open.details && record && record.revision < open.details.revision
            ? collectionChanges(old, open.details.members)
            : null}
          onupdate={() => open.details && updateCollection(open.game, open.details)}
          nexusDomain={games.find((g) => g.id === open.game)?.nexusDomain ?? null}
          onlink={followLink}
        />
      {:else if !loading && activeTab === RELEASE_NOTES.id && releaseNotes}
        <ReleaseNotes version={appVersion} source={releaseNotes} />
      {/if}
    </main>
    {#if panelVisible}
      {#if !panelMaximized && panelAcross}
        <Sash
          part={panelPosition === 'top' ? 'above' : 'below'}
          bind:size={panelHeight}
          oncollapse={(hidden) => hidden && setPanel(false)}
          min={PANEL_MIN}
          max={Math.max(PANEL_MIN, bodyHeight - EDITOR_MIN_HEIGHT)}
          defaultSize={PANEL_DEFAULT}
          label="panel"
          bind:node={sashNodes.hs}
          start={crossing('hs', 'start')}
          end={crossing('hs', 'end')}
        />
      {:else if !panelMaximized}
        <Sash
          part={panelPosition === 'left' ? 'left' : 'right'}
          bind:size={panelWidth}
          oncollapse={(hidden) => hidden && setPanel(false)}
          min={PANEL_MIN_WIDTH}
          max={Math.max(PANEL_MIN_WIDTH, windowWidth - EDITOR_ROOM - (sidebarVisible ? sidebarWidth : 0))}
          defaultSize={PANEL_MIN_WIDTH}
          label="panel"
        />
      {/if}
      <div
        class="panel-place"
        style:height={panelMaximized || !panelAcross ? null : `${panelHeight}px`}
        style:width={panelMaximized || panelAcross ? null : `${panelWidth - GUTTER}px`}
        style:margin-left={grid.panelGap === 'left' ? `${GUTTER}px` : null}
        style:margin-right={grid.panelGap === 'right' ? `${GUTTER}px` : null}
      >
        <Panel
          part="panel"
          views={partViews('panel')}
          bind:active={viewActive.panel}
          maximized={panelMaximized}
          onmaximize={canMaximize ? () => (panelMaximized = !panelMaximized) : undefined}
          onclose={() => setPanel(false)}
          closeKey={keyOf('toggle-panel')}
          menu={[
            submenu('Panel Position', ['move-panel-top', 'move-panel-left', 'move-panel-right', 'move-panel-bottom']),
            submenu('Align Panel', [
              'align-panel-center',
              'align-panel-justify',
              'align-panel-left',
              'align-panel-right',
            ]),
            { label: 'Hide Panel', keybinding: keyOf('toggle-panel'), run: () => setPanel(false) },
          ]}
        >
          {#snippet actions()}{@render containerActions(shownView('panel'))}{/snippet}
          {@render containerBody(shownView('panel'), 'panel')}
        </Panel>
      </div>
    {/if}
    {#if secondaryVisible}
      {#if !secondaryMaximized}<Sash
          part={sidebarRight ? 'left' : 'right'}
          bind:size={secondaryWidth}
          oncollapse={(hidden) => hidden && (secondaryVisible = false)}
          min={SIDEBAR_MIN}
          max={Math.max(SIDEBAR_MIN, windowWidth - EDITOR_ROOM - (sidebarVisible ? sidebarWidth : 0))}
          defaultSize={SECONDARY_DEFAULT}
          label="secondary side bar"
          bind:node={sashNodes.s2}
          start={crossing('s2', 'start')}
          end={crossing('s2', 'end')}
        />{/if}
      <div class="secondary-place" style:width={secondaryMaximized ? null : `${secondaryWidth - GUTTER}px`}>
        <Panel
          name="Secondary Side Bar"
          part="secondary"
          views={partViews('secondary')}
          bind:active={viewActive.secondary}
          onclose={() => (secondaryVisible = false)}
          closeKey={keyOf('toggle-secondary-side-bar')}
          maximized={!!secondaryMaximized}
          onmaximize={() => maximizeSecondary(!secondaryMaximized)}
        >
          {#snippet actions()}{@render containerActions(shownView('secondary'))}{/snippet}
          {@render containerBody(shownView('secondary'), 'secondary')}
        </Panel>
        {#if pageMenu && openDownload}
          <Menu
            entries={downloadMenu(openDownload)}
            x={pageMenu.x}
            y={pageMenu.y}
            alignRight
            selectFirst={pageMenu.keyboard}
            onclose={() => (pageMenu = null)}
          />
        {/if}
      </div>
    {/if}
  </div>
  <!-- A container's content and, while it holds one view, that view's actions (its title's: VS Code's single view
       has no header; several have theirs in their panes' headers). -->
  {#snippet containerActions(c: string)}
    {#if c === 'explorer'}
      {#each [['Add a Game...', 'add', addGame], ['Refresh Explorer', 'refresh', () => void loadLocations()], ['Collapse Folders in Explorer', 'collapse-all', () => explorer?.collapseAll()]] as const as [label, icon, run] (label)}
        <button class="icon-button" aria-label={label} use:hover={{ text: label }} onclick={() => run()}>
          <span class="codicon codicon-{icon}"></span>
        </button>
      {/each}
    {/if}
    {#if c === 'conflicts' && conflicts.length}
      <button
        class="icon-button"
        aria-label="Collapse All"
        use:hover={{ text: 'Collapse All' }}
        onclick={() => conflictsTree?.collapseAll()}
      >
        <span class="codicon codicon-collapse-all"></span>
      </button>
    {/if}
    {#if c === 'tools' && current}
      <ToolStart
        label={toolName(chosenTool)}
        runLabel={toolRunLabel(chosenTool)}
        cannot={toolProblem(chosenTool)}
        choices={toolChoices}
        onrun={() => void runTool(chosenTool)}
      />
      <button class="icon-button" aria-label="Add Tool..." use:hover={{ text: 'Add Tool...' }} onclick={addTool}>
        <span class="codicon codicon-add"></span>
      </button>
    {/if}
    {#if shownViews(c).length === 1}{@render viewActions(shownViews(c)[0])}{/if}
  {/snippet}
  {#snippet containerBody(c: string, at: Location)}
    {#if c === 'explorer'}<ExplorerTree
        bind:this={explorer}
        {locations}
        bind:folded={locationsFolded}
        openGame={current?.game.id ?? ''}
        title={locationTitle}
        menu={locationMenu}
        onopen={(row) => void openLocation(row)}
        onpick={pickLocation}
        onkey={locationKey}
      />{/if}
    {#if c === 'conflicts'}<ConflictsTree
        bind:this={conflictsTree}
        {conflicts}
        menu={conflictMenu}
        onkey={conflictKey}
        onopen={(row) => void showInModList(row.mod)}
      />{/if}
    {#if c === 'collections'}
      {#if current}{@const game = current.game.id}<CollectionsView
          bind:this={collectionsView}
          {game}
          browse={(search, offset) => call<CollectionsFound | null>('collections', { game, search, offset })}
          onopen={(card) => void openCollection(game, card)}
          menu={(card) => collectionMenu(game, card.slug, () => void openCollection(game, card))}
          installed={installedCollections}
          onopeninstalled={(c) => void openCollectionSlug(game, c.slug)}
          onupdate={(c) => void reviewCollectionUpdate(c)}
          installedMenu={(c) =>
            collectionMenu(game, c.slug, () => void openCollectionSlug(game, c.slug), [
              {
                label: c.latest !== null && c.latest > c.revision ? `Update to Revision ${c.latest}` : 'Update',
                disabled: c.latest === null || c.latest <= c.revision,
                run: () => void reviewCollectionUpdate(c),
              },
            ])}
        />{/if}
    {/if}
    {#if c === 'tools'}
      {#if current}<ToolsView
          bind:this={toolsView}
          game={current.game.name}
          gameExe={toolsList.gameExe}
          tools={toolsList.tools}
          bind:chosen={chosenTool}
          canRun={toolProblem}
          onrun={(i) => void runTool(i)}
          onchange={(tools) => void saveTools(tools)}
          onprogram={(i) => void changeToolProgram(i)}
          onarguments={(i) => editTool(i, 'arguments')}
          onstartin={(i) => editTool(i, 'startIn')}
          onoutput={chooseToolOutput}
          onreveal={(i) => void call('reveal_tool', { game: current?.game.id, index: i < 0 ? null : i })}
        />{/if}
    {/if}
    <!-- (a container with a tree of its own: under it only the views moved into it) -->
    {#if !TREES.includes(c) || shownViews(c).length}<ViewPanes
        container={c}
        views={shownViews(c)}
        location={at}
        horizontal={at === 'panel' && panelAcross}
        label={(v) => VIEW_LABELS[v] ?? v}
        body={viewBody}
        paneActions={viewActions}
        bind:sections
      />{/if}
  {/snippet}
  <!-- The views, whichever part holds them: their title actions and their content. -->
  {#snippet viewActions(id: string)}
    {#if id === 'output'}<OutputActions
        {output}
        bind:filterBox={outputFilter}
        filterInHeader={!outputNarrow}
        defaultLevel={settings['log-level']}
        onsetdefault={(level) => changeSetting('log-level', level)}
      />
    {:else if id === 'download' && openDownload}
      <button
        class="icon-button"
        aria-label="Open on Nexus Mods"
        use:hover={{ text: 'Open on Nexus Mods' }}
        disabled={openDownload.modId === null || !nexusDomain}
        onclick={() => openDownload && openOnNexus(openDownload)}
      >
        <span class="codicon codicon-link-external"></span>
      </button>
    {/if}
  {/snippet}
  {#snippet viewBody(id: string)}
    {#if id === 'output'}<OutputView
        bind:this={outputView}
        bind:narrow={outputNarrow}
        bind:filterBox={outputFilter}
        {output}
        onfind={() => outputFilter?.focus()}
      />
    {:else if id === 'download' && openDownload}
      <ModPage
        download={openDownload}
        page={openDownload.modId === null ? undefined : nexusPages[openDownload.modId]}
        {nexusDomain}
        oninstall={(a) => installMods([`${downloads?.folder ?? ''}\\${a.file}`])}
        onmanage={(at) => (pageMenu = at)}
        onlink={(url) => void call('open_link', { url })}
        update={rowUpdates[openDownload.key]}
        {getLabel}
        onget={(file) => {
          const id = openDownload?.modId;
          if (id != null) void (file ? getFile(id, file.fileId) : getMod(id));
        }}
        files={openDownload.modId === null ? null : (pageFiles[openDownload.modId] ?? null)}
        bind:tab={pageTab}
        requirements={profileModOf(openDownload)?.requirements}
        onrequirement={(r, action) => {
          const mod = openDownload && profileModOf(openDownload);
          if (mod) runRequirement(mod.name, r, action);
        }}
        onupdate={() => openDownload && updateDownload(openDownload)}
      />
    {/if}
  {/snippet}
  {#if viewDrag.overlay}
    <!-- VS Code's drop overlay over a container's content (viewPaneContainer.ts ViewPaneDropOverlay): where the
         dragged views would go; after its first place it glides from pane to pane (paneview.css:147-160). -->
    <div
      class="view-drop-overlay"
      class:panel={viewDrag.overlay.panel}
      style:left="{viewDrag.overlay.x}px"
      style:top="{viewDrag.overlay.y}px"
      style:width="{viewDrag.overlay.w}px"
      style:height="{viewDrag.overlay.h}px"
      use:settled
    ></div>
  {/if}
  {#if viewDrag.image}
    <!-- A dragged view's tab under the pointer (the browser's drag image of the tab, in VS Code). -->
    <div
      class="view-drag-image"
      style:left="{viewDrag.image.x}px"
      style:top="{viewDrag.image.y}px"
      use:holds={viewDrag.image.node}
    ></div>
  {/if}
  {#if statusBarVisible}<StatusBar
      profile={current?.game.profile ?? '—'}
      game={gameLabel}
      {enabled}
      total={mods.length}
      conflicts={overwriting}
      onconflicts={() => {
        sideView = 'conflicts';
        sidebarVisible = true;
      }}
      updates={(current && homeUpdates[current.game.id]) || 0}
      onupdates={() => {
        sideView = 'downloads';
        sidebarVisible = true;
      }}
      message={statusMessage}
      progress={progress.text}
      bell={{
        icon: notifications.bellIcon,
        tip: notifications.bellTip,
        side: BELL_SIDE[settings['notifications-position']],
        run: () => notifications.toggle(),
      }}
      api={apiItem}
      bind:hidden={hiddenStatusItems}
      onhide={() => (statusBarVisible = false)}
    />{/if}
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
  /* The parts in a grid (its areas, columns and rows set inline: `grid` above). */
  .body {
    flex: 1;
    display: grid;
    min-height: 0;
    padding: 0 var(--gutter) var(--gutter);
  }
  .body > :global(nav.activity) {
    grid-area: act;
  }
  .body > :global(aside.sidebar) {
    grid-area: side;
  }
  .body > :global([aria-label='Resize side bar']) {
    grid-area: s1;
  }
  .body > :global([aria-label='Resize panel']) {
    grid-area: hs;
  }
  .body > :global([aria-label='Resize secondary side bar']) {
    grid-area: s2;
  }
  .editor.hidden {
    display: none;
  }
  .panel-place {
    grid-area: pan;
    display: flex;
    min-height: 0;
  }
  /* The secondary side bar: a panel card in the side bar's colour (auxiliaryBarPart.css: sideBar.background;
     measured live, 1.146). */
  .view-drop-overlay {
    position: fixed;
    z-index: 10000;
    pointer-events: none;
    background: var(--side-bar-drop);
  }
  .view-drop-overlay.panel {
    background: var(--panel-section-drop);
  }
  .view-drop-overlay:global(.moving) {
    transition:
      top 70ms ease-out,
      left 70ms ease-out,
      width 70ms ease-out,
      height 70ms ease-out;
  }
  .view-drag-image {
    position: fixed;
    z-index: 1000;
    opacity: 0.6;
    pointer-events: none;
  }
  .secondary-place {
    grid-area: aux;
    --panel-bg: var(--surface);
    flex: none;
    display: flex;
    min-width: 0;
  }
  /* The editor card (modernUI/editorBorder.css): a real 1 px border, 8 px corners. */
  /* Files dragged over the window (editordroptarget.css: over the whole group, editorGroup.dropBackground, fading in
     over 150 ms; High Contrast: a 2 px dashed outline in activeContrastBorder). Above the editor's content. */
  .drop-overlay {
    position: absolute;
    inset: 0;
    z-index: 50;
    pointer-events: none;
    opacity: 0;
    background: var(--editor-drop);
    transition: opacity 150ms ease-out;
  }
  .drop-overlay.dropping {
    opacity: 1;
  }
  :global(:root[data-theme$='-hc']) .drop-overlay {
    outline: 2px dashed var(--contrast-active-border);
    outline-offset: -2px;
  }
  @media (prefers-reduced-motion: reduce) {
    .drop-overlay {
      transition: none;
    }
  }
  .editor {
    grid-area: ed;
    position: relative;
    min-height: 0;
    min-width: 0;
    display: flex;
    flex-direction: column;
    background: var(--editor-bg);
    border: 1px solid var(--surface-border);
    border-radius: var(--radius-l);
    overflow: hidden;
  }
</style>
